use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use sysinfo::{Pid, Signal, System};
use tauri::{AppHandle, Emitter};

use crate::models::{ProjectConfig, ProjectLogEvent, ProjectRuntime, ProjectStatus};

/// Representa un proceso activo lanzado mediante PTY
struct ActiveProcess {
    pid: Option<u32>,
    project_path: String,
    command: String,
    master: Box<dyn MasterPty + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    stopping_manually: bool,
}

/// Gestor centralizado de procesos y estados en vivo de los proyectos
#[derive(Clone, Default)]
pub struct ProcessManager {
    processes: Arc<Mutex<HashMap<String, ActiveProcess>>>,
    runtimes: Arc<Mutex<HashMap<String, ProjectRuntime>>>,
}

impl ProcessManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Obtiene una copia del estado en vivo de todos los proyectos conocidos
    pub fn snapshot_runtimes(&self, project_ids: &[String]) -> Vec<ProjectRuntime> {
        let map = self.runtimes.lock().unwrap();
        project_ids
            .iter()
            .map(|id| {
                map.get(id)
                    .cloned()
                    .unwrap_or_else(|| ProjectRuntime::stopped(id.clone()))
            })
            .collect()
    }

    /// Obtiene el runtime de un proyecto específico
    pub fn get_runtime(&self, project_id: &str) -> ProjectRuntime {
        let map = self.runtimes.lock().unwrap();
        map.get(project_id)
            .cloned()
            .unwrap_or_else(|| ProjectRuntime::stopped(project_id))
    }

    /// Actualiza el estado y opcionalmente los puertos de un proyecto
    pub fn set_runtime(&self, runtime: ProjectRuntime) {
        let mut map = self.runtimes.lock().unwrap();
        map.insert(runtime.project_id.clone(), runtime);
    }

    /// Retorna los IDs y PIDs de todos los proyectos que están corriendo o iniciando
    pub fn active_projects_info(&self) -> Vec<(String, Option<u32>)> {
        let map = self.runtimes.lock().unwrap();
        map.values()
            .filter(|r| matches!(r.status, ProjectStatus::Running | ProjectStatus::Starting))
            .map(|r| (r.project_id.clone(), r.pid))
            .collect()
    }

    /// Inicia el servidor de un proyecto dentro de un pseudo-terminal (PTY)
    pub fn start_project(&self, app: &AppHandle, project: &ProjectConfig) -> Result<(), String> {
        {
            let procs = self.processes.lock().unwrap();
            if procs.contains_key(&project.id) {
                return Err("El proyecto ya se encuentra en ejecución".to_string());
            }
        }

        let project_dir = Path::new(&project.path);
        if !project_dir.exists() {
            return Err(format!("La carpeta del proyecto no existe: {}", project.path));
        }

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 30,
                cols: 120,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("No se pudo abrir PTY: {e}"))?;

        let cmd = build_shell_command(&project.command, project_dir);
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("No se pudo iniciar '{}': {e}", project.command))?;

        let pid = child.process_id();
        let killer = child.clone_killer();
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("No se pudo leer salida del PTY: {e}"))?;

        {
            let mut procs = self.processes.lock().unwrap();
            procs.insert(
                project.id.clone(),
                ActiveProcess {
                    pid,
                    project_path: project.path.clone(),
                    command: project.command.clone(),
                    master: pair.master,
                    killer,
                    stopping_manually: false,
                },
            );
        }

        let runtime = ProjectRuntime {
            project_id: project.id.clone(),
            status: ProjectStatus::Running,
            pid,
            ports: Vec::new(),
            last_error: None,
        };
        self.set_runtime(runtime.clone());
        let _ = app.emit("runtime-updated", &runtime);

        // Hilo dedicado para transmitir logs ANSI en vivo al frontend
        let app_logs = app.clone();
        let project_id_logs = project.id.clone();
        thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = String::from_utf8_lossy(&buffer[..n]).to_string();
                        let _ = app_logs.emit(
                            "project-log",
                            ProjectLogEvent {
                                project_id: project_id_logs.clone(),
                                chunk,
                            },
                        );
                    }
                    Err(_) => break,
                }
            }
        });

        // Hilo dedicado para esperar la finalización del proceso hijo
        let manager = self.clone();
        let app_wait = app.clone();
        let project_id_wait = project.id.clone();
        thread::spawn(move || {
            let exit_status = child.wait();
            let was_manual = {
                let mut procs = manager.processes.lock().unwrap();
                procs
                    .remove(&project_id_wait)
                    .map(|p| p.stopping_manually)
                    .unwrap_or(false)
            };

            let mut next_runtime = ProjectRuntime::stopped(project_id_wait.clone());
            if !was_manual {
                if let Ok(status) = exit_status {
                    if !status.success() {
                        next_runtime.status = ProjectStatus::Error;
                        next_runtime.last_error = Some(format!(
                            "El proceso finalizó con código {}",
                            status.exit_code()
                        ));
                    }
                }
            }

            manager.set_runtime(next_runtime.clone());
            let _ = app_wait.emit("runtime-updated", &next_runtime);
        });

        Ok(())
    }

    /// Detiene el servidor de un proyecto y todos sus subprocesos hijos
    pub fn stop_project(&self, app: &AppHandle, project_id: &str) -> Result<(), String> {
        let (pid, project_path, command, mut killer, mut writer) = {
            let mut procs = self.processes.lock().unwrap();
            let Some(active) = procs.get_mut(project_id) else {
                // Si ya no está activo, aseguramos estado detenido
                let stopped = ProjectRuntime::stopped(project_id);
                self.set_runtime(stopped.clone());
                let _ = app.emit("runtime-updated", &stopped);
                return Ok(());
            };
            active.stopping_manually = true;
            let writer = active.master.take_writer().ok();
            // Clonamos killer tomando uno nuevo si existe o usando el guardado
            let killer = active.killer.clone_killer();
            (
                active.pid,
                active.project_path.clone(),
                active.command.clone(),
                killer,
                writer,
            )
        };

        // 1. Enviar Ctrl+C (SIGINT) por el PTY para cierre ordenado (Docker Compose, Vite, Rails)
        if let Some(ref mut w) = writer {
            use std::io::Write;
            let _ = w.write_all(b"\x03");
            let _ = w.flush();
        }

        // Hilo de apagado progresivo para no bloquear la UI
        let manager = self.clone();
        let app_stop = app.clone();
        let id_owned = project_id.to_string();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(900));

            // Si sigue vivo, terminamos el árbol de procesos completo
            if let Some(root_pid) = pid {
                kill_process_tree(root_pid);
            }
            let _ = killer.kill();

            // Si el proyecto usa Docker Compose (directo o vía make server), bajamos los contenedores
            if uses_docker_compose(&project_path, &command) {
                let _ = std::process::Command::new("docker")
                    .args(["compose", "down"])
                    .current_dir(&project_path)
                    .output();
            }

            let stopped = ProjectRuntime::stopped(id_owned);
            manager.set_runtime(stopped.clone());
            let _ = app_stop.emit("runtime-updated", &stopped);
        });

        Ok(())
    }

    /// Detiene todos los proyectos activos al cerrar Warplan
    pub fn stop_all(&self) {
        let active_pids: Vec<(Option<u32>, String, String)> = {
            let mut procs = self.processes.lock().unwrap();
            procs
                .values_mut()
                .map(|p| {
                    p.stopping_manually = true;
                    let _ = p.killer.kill();
                    (p.pid, p.project_path.clone(), p.command.clone())
                })
                .collect()
        };

        for (pid, path, cmd) in active_pids {
            if let Some(root) = pid {
                kill_process_tree(root);
            }
            if uses_docker_compose(&path, &cmd) {
                let _ = std::process::Command::new("docker")
                    .args(["compose", "down"])
                    .current_dir(path)
                    .output();
            }
        }
    }
}

/// Determina si un proyecto usa Docker Compose por comando o archivos en su carpeta
fn uses_docker_compose(project_path: &str, command: &str) -> bool {
    if command.contains("docker") && command.contains("compose") {
        return true;
    }
    let dir = Path::new(project_path);
    dir.join("docker-compose.yml").exists()
        || dir.join("docker-compose.yaml").exists()
        || dir.join("compose.yml").exists()
        || dir.join("compose.yaml").exists()
}

/// Construye el comando usando la shell del sistema para heredar PATH completo (nvm, rbenv, homebrew)
fn build_shell_command(command: &str, working_dir: &Path) -> CommandBuilder {
    #[cfg(unix)]
    {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string());
        let mut cmd = CommandBuilder::new(shell);
        cmd.args(["-ilc", command]);
        cmd.cwd(working_dir);
        cmd.env("TERM", "xterm-256color");
        cmd
    }

    #[cfg(windows)]
    {
        let mut cmd = CommandBuilder::new("cmd.exe");
        cmd.args(["/C", command]);
        cmd.cwd(working_dir);
        cmd
    }
}

/// Recorre y termina un PID raíz y todos sus procesos descendientes
pub fn kill_process_tree(root_pid: u32) {
    let mut sys = System::new_all();
    sys.refresh_all();

    let root = Pid::from_u32(root_pid);
    let descendants = collect_descendants(&sys, root);

    // Terminamos primero los hijos y luego la raíz
    for pid in descendants.into_iter().rev() {
        if let Some(proc_) = sys.process(pid) {
            if !proc_.kill_with(Signal::Term).unwrap_or(false) {
                proc_.kill();
            }
        }
    }

    if let Some(proc_) = sys.process(root) {
        if !proc_.kill_with(Signal::Term).unwrap_or(false) {
            proc_.kill();
        }
    }
}

/// Recopila todos los PIDs hijos (directos e indirectos) de un PID raíz
pub fn collect_descendants(sys: &System, root: Pid) -> Vec<Pid> {
    let mut result = Vec::new();
    let mut visited = HashSet::new();
    let mut queue = vec![root];

    while let Some(current) = queue.pop() {
        for (pid, proc_) in sys.processes() {
            if proc_.parent() == Some(current) && visited.insert(*pid) {
                result.push(*pid);
                queue.push(*pid);
            }
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_por_defecto_esta_detenido() {
        let manager = ProcessManager::new();
        let snap = manager.snapshot_runtimes(&["p1".to_string()]);
        assert_eq!(snap.len(), 1);
        assert_eq!(snap[0].status, ProjectStatus::Stopped);
        assert!(snap[0].ports.is_empty());
    }
}
