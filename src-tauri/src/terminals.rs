use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use sysinfo::{Pid, ProcessRefreshKind, RefreshKind, System};
use tauri::{AppHandle, Emitter};

use crate::models::{
    ProjectConfig, TerminalExitEvent, TerminalOutputEvent, TerminalSessionInfo,
};
use crate::process::kill_process_tree;
use crate::wsl::parse_wsl_path;

/// Sesión interactiva activa de una terminal extra respaldada por PTY
struct ShellSession {
    id: String,
    project_id: String,
    title: String,
    pid: Option<u32>,
    project_path: String,
    master: Box<dyn MasterPty + Send>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
}

/// Gestor de terminales extras interactivas por proyecto
#[derive(Clone, Default)]
pub struct TerminalManager {
    sessions: Arc<Mutex<HashMap<String, ShellSession>>>,
}

impl TerminalManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lista las sesiones activas (todas o filtradas por proyecto)
    pub fn list_sessions(&self, project_id: Option<&str>) -> Vec<TerminalSessionInfo> {
        let guard = self.sessions.lock().unwrap();
        guard
            .values()
            .filter(|s| project_id.map_or(true, |pid| s.project_id == pid))
            .map(|s| TerminalSessionInfo {
                id: s.id.clone(),
                project_id: s.project_id.clone(),
                title: s.title.clone(),
                alive: true,
            })
            .collect()
    }

    /// Inicia una nueva sesión PTY interactiva o retorna la existente si ya está viva
    pub fn spawn_terminal(
        &self,
        app: &AppHandle,
        project: &ProjectConfig,
        terminal_id: String,
        title: String,
        cols: u16,
        rows: u16,
    ) -> Result<TerminalSessionInfo, String> {
        {
            let guard = self.sessions.lock().unwrap();
            if let Some(existing) = guard.get(&terminal_id) {
                return Ok(TerminalSessionInfo {
                    id: existing.id.clone(),
                    project_id: existing.project_id.clone(),
                    title: existing.title.clone(),
                    alive: true,
                });
            }
        }

        let is_wsl = parse_wsl_path(&project.path).is_some();
        let project_dir = Path::new(&project.path);
        if !is_wsl && !project_dir.exists() {
            return Err(format!(
                "La carpeta del proyecto no existe: {}",
                project.path
            ));
        }

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(5),
                cols: cols.max(20),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("No se pudo abrir PTY para terminal extra: {e}"))?;

        let cmd = build_interactive_shell_command(&project.path, project_dir);
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("No se pudo iniciar shell interactiva: {e}"))?;

        let pid = child.process_id();
        let killer = child.clone_killer();
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("No se pudo leer salida del PTY: {e}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("No se pudo abrir entrada del PTY: {e}"))?;

        {
            let mut guard = self.sessions.lock().unwrap();
            guard.insert(
                terminal_id.clone(),
                ShellSession {
                    id: terminal_id.clone(),
                    project_id: project.id.clone(),
                    title: title.clone(),
                    pid,
                    project_path: project.path.clone(),
                    master: pair.master,
                    writer: Arc::new(Mutex::new(writer)),
                    killer,
                },
            );
        }

        // Hilo dedicado para transmitir salida ANSI de la shell al frontend
        let app_out = app.clone();
        let tid_out = terminal_id.clone();
        let pid_out = project.id.clone();
        thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            let mut seq: u64 = 0;
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(n) => {
                        seq += 1;
                        let chunk = String::from_utf8_lossy(&buffer[..n]).to_string();
                        let _ = app_out.emit(
                            "terminal-output",
                            TerminalOutputEvent {
                                terminal_id: tid_out.clone(),
                                project_id: pid_out.clone(),
                                seq,
                                chunk,
                            },
                        );
                    }
                    Err(_) => break,
                }
            }
        });

        // Hilo dedicado para limpiar la sesión cuando la shell termina
        let manager = self.clone();
        let app_wait = app.clone();
        let tid_wait = terminal_id.clone();
        let pid_wait = project.id.clone();
        thread::spawn(move || {
            let exit_code = child.wait().ok().map(|s| s.exit_code());
            {
                let mut guard = manager.sessions.lock().unwrap();
                guard.remove(&tid_wait);
            }
            let _ = app_wait.emit(
                "terminal-exit",
                TerminalExitEvent {
                    terminal_id: tid_wait,
                    project_id: pid_wait,
                    exit_code,
                },
            );
        });

        Ok(TerminalSessionInfo {
            id: terminal_id,
            project_id: project.id.clone(),
            title,
            alive: true,
        })
    }

    /// Envía texto o secuencias de control al PTY de una terminal
    pub fn write_input(&self, terminal_id: &str, data: &str) -> Result<(), String> {
        let writer = {
            let guard = self.sessions.lock().unwrap();
            let session = guard
                .get(terminal_id)
                .ok_or_else(|| "La sesión de terminal no está activa".to_string())?;
            session.writer.clone()
        };

        let mut w = writer.lock().unwrap();
        w.write_all(data.as_bytes())
            .map_err(|e| format!("Error escribiendo en terminal: {e}"))?;
        w.flush()
            .map_err(|e| format!("Error enviando buffer de terminal: {e}"))?;
        Ok(())
    }

    /// Redimensiona el PTY cuando cambia el tamaño del contenedor xterm.js
    pub fn resize(&self, terminal_id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let guard = self.sessions.lock().unwrap();
        let session = guard
            .get(terminal_id)
            .ok_or_else(|| "La sesión de terminal no está activa".to_string())?;
        session
            .master
            .resize(PtySize {
                rows: rows.max(5),
                cols: cols.max(20),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Error redimensionando PTY: {e}"))
    }

    /// Actualiza el título en memoria de una sesión activa
    pub fn rename_session(&self, terminal_id: &str, title: &str) {
        let mut guard = self.sessions.lock().unwrap();
        if let Some(session) = guard.get_mut(terminal_id) {
            session.title = title.to_string();
        }
    }

    /// Obtiene el directorio de trabajo actual real del proceso shell (fallback al path del proyecto)
    pub fn get_session_cwd(&self, terminal_id: &str) -> Option<String> {
        let (pid, fallback_path) = {
            let guard = self.sessions.lock().unwrap();
            let session = guard.get(terminal_id)?;
            (session.pid, session.project_path.clone())
        };

        if let Some(raw_pid) = pid {
            if parse_wsl_path(&fallback_path).is_none() {
                let mut sys = System::new_with_specifics(
                    RefreshKind::nothing().with_processes(ProcessRefreshKind::everything()),
                );
                let sys_pid = Pid::from_u32(raw_pid);
                sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[sys_pid]), true);
                if let Some(proc_) = sys.process(sys_pid) {
                    if let Some(cwd) = proc_.cwd() {
                        return Some(cwd.to_string_lossy().to_string());
                    }
                }
            }
        }

        Some(fallback_path)
    }

    /// Cierra y termina el árbol de procesos de una terminal específica
    pub fn close_terminal(&self, terminal_id: &str) {
        let removed = {
            let mut guard = self.sessions.lock().unwrap();
            guard.remove(terminal_id)
        };

        if let Some(mut session) = removed {
            if let Some(pid) = session.pid {
                kill_process_tree(pid);
            }
            let _ = session.killer.kill();
        }
    }

    /// Cierra todas las terminales pertenecientes a un proyecto
    pub fn close_project_terminals(&self, project_id: &str) {
        let to_close: Vec<ShellSession> = {
            let mut guard = self.sessions.lock().unwrap();
            let ids: Vec<String> = guard
                .values()
                .filter(|s| s.project_id == project_id)
                .map(|s| s.id.clone())
                .collect();
            ids.into_iter().filter_map(|id| guard.remove(&id)).collect()
        };

        for mut session in to_close {
            if let Some(pid) = session.pid {
                kill_process_tree(pid);
            }
            let _ = session.killer.kill();
        }
    }

    /// Cierra todas las terminales activas al salir de Warplan
    pub fn close_all(&self) {
        let all: Vec<ShellSession> = {
            let mut guard = self.sessions.lock().unwrap();
            guard.drain().map(|(_, v)| v).collect()
        };

        for mut session in all {
            if let Some(pid) = session.pid {
                kill_process_tree(pid);
            }
            let _ = session.killer.kill();
        }
    }
}

/// Construye el comando para abrir una shell interactiva del sistema (o WSL) en la carpeta del proyecto
fn build_interactive_shell_command(raw_path: &str, working_dir: &Path) -> CommandBuilder {
    if let Some(wsl) = parse_wsl_path(raw_path) {
        let mut cmd = CommandBuilder::new("wsl.exe");
        cmd.args(["-d", &wsl.distro, "--cd", &wsl.linux_path]);
        return cmd;
    }

    #[cfg(unix)]
    {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string());
        let mut cmd = CommandBuilder::new(shell);
        cmd.args(["-il"]);
        cmd.cwd(working_dir);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd
    }

    #[cfg(windows)]
    {
        let mut cmd = CommandBuilder::new("powershell.exe");
        cmd.args(["-NoLogo"]);
        cmd.cwd(working_dir);
        cmd
    }
}
