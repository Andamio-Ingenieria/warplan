use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use sysinfo::{Pid, Signal, System};
use tauri::{AppHandle, Emitter};

use crate::models::{
    PortConflictDetectedEvent, ProjectConfig, ProjectLogEvent, ProjectRuntime, ProjectStatus,
};
use crate::ports::{extract_bind_error_port, find_external_port_occupant};
use crate::wsl::{parse_wsl_path, shell_single_quote};

/// Representa un proceso activo lanzado mediante PTY
struct ActiveProcess {
    pid: Option<u32>,
    project_path: String,
    command: String,
    is_build: bool,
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

    /// Promueve un proyecto en estado `Starting` a `Running` si aún sigue iniciando
    pub fn promote_to_running(&self, project_id: &str) -> Option<ProjectRuntime> {
        let mut map = self.runtimes.lock().unwrap();
        let runtime = map.get_mut(project_id)?;
        if runtime.status == ProjectStatus::Starting {
            runtime.status = ProjectStatus::Running;
            return Some(runtime.clone());
        }
        None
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
    pub fn start_project(
        &self,
        app: &AppHandle,
        project: &ProjectConfig,
        port_override: Option<u16>,
        extra_env: &[(String, String)],
    ) -> Result<(), String> {
        {
            let procs = self.processes.lock().unwrap();
            if procs.contains_key(&project.id) {
                return Err("El proyecto ya se encuentra en ejecución".to_string());
            }
        }

        let is_wsl = parse_wsl_path(&project.path).is_some();
        let project_dir = Path::new(&project.path);
        if !is_wsl && !project_dir.exists() {
            return Err(format!("La carpeta del proyecto no existe: {}", project.path));
        }

        let effective_port = port_override.or(project.web_port);
        let effective_command = match port_override {
            Some(port) => apply_port_override(&project.command, port),
            None => project.command.clone(),
        };

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 30,
                cols: 120,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("No se pudo abrir PTY: {e}"))?;

        let cmd = build_shell_command(&effective_command, &project.path, project_dir, port_override, extra_env);
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("No se pudo iniciar '{}': {e}", effective_command))?;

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
                    command: effective_command,
                    is_build: false,
                    master: pair.master,
                    killer,
                    stopping_manually: false,
                },
            );
        }

        let runtime = ProjectRuntime {
            project_id: project.id.clone(),
            status: ProjectStatus::Starting,
            pid,
            ports: Vec::new(),
            effective_web_port: effective_port,
            last_error: None,
        };
        self.set_runtime(runtime.clone());
        let _ = app.emit("runtime-updated", &runtime);

        // Sondeo rápido para pasar de Starting -> Running apenas el servidor responda
        let manager_probe = self.clone();
        let app_probe = app.clone();
        let project_id_probe = project.id.clone();
        thread::spawn(move || {
            for _ in 0..25 {
                thread::sleep(Duration::from_millis(400));

                let current = manager_probe.get_runtime(&project_id_probe);
                if current.status != ProjectStatus::Starting {
                    return;
                }

                if let Some(port) = effective_port {
                    if is_local_port_reachable(port) {
                        if let Some(promoted) = manager_probe.promote_to_running(&project_id_probe) {
                            let _ = app_probe.emit("runtime-updated", &promoted);
                        }
                        return;
                    }
                }
            }

            // Si tras 10 s el proceso sigue vivo (ej. worker sin puerto), pasa a Running
            if let Some(promoted) = manager_probe.promote_to_running(&project_id_probe) {
                let _ = app_probe.emit("runtime-updated", &promoted);
            }
        });

        // Hilo dedicado para transmitir logs ANSI en vivo al frontend y guardar la cola para detectar errores de puerto
        let app_logs = app.clone();
        let project_id_logs = project.id.clone();
        let log_tail = Arc::new(Mutex::new(String::new()));
        let log_tail_writer = log_tail.clone();
        thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = String::from_utf8_lossy(&buffer[..n]).to_string();
                        {
                            let mut tail = log_tail_writer.lock().unwrap();
                            tail.push_str(&chunk);
                            if tail.len() > 8192 {
                                let mut cut = tail.len() - 4096;
                                while !tail.is_char_boundary(cut) {
                                    cut += 1;
                                }
                                tail.drain(..cut);
                            }
                        }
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
            let mut bind_conflict_port: Option<u16> = None;
            if !was_manual {
                if let Ok(status) = exit_status {
                    if !status.success() {
                        next_runtime.status = ProjectStatus::Error;
                        // Damos un instante al hilo lector para volcar las últimas líneas del PTY
                        thread::sleep(Duration::from_millis(80));
                        let tail_snapshot = log_tail.lock().unwrap().clone();
                        if let Some(port) = extract_bind_error_port(&tail_snapshot) {
                            bind_conflict_port = Some(port);
                            next_runtime.last_error =
                                Some(format!("Puerto :{port} ya está en uso"));
                        } else {
                            next_runtime.last_error = Some(format!(
                                "El proceso finalizó con código {}",
                                status.exit_code()
                            ));
                        }
                    }
                }
            }

            manager.set_runtime(next_runtime.clone());
            let _ = app_wait.emit("runtime-updated", &next_runtime);

            if let Some(port) = bind_conflict_port {
                let managed_pids: Vec<u32> = manager
                    .active_projects_info()
                    .into_iter()
                    .filter(|(id, _)| id != &project_id_wait)
                    .filter_map(|(_, pid)| pid)
                    .collect();
                let occupant = find_external_port_occupant(port, &managed_pids);
                let _ = app_wait.emit(
                    "port-conflict-detected",
                    PortConflictDetectedEvent {
                        project_id: project_id_wait,
                        port,
                        occupant,
                    },
                );
            }
        });

        Ok(())
    }

    /// Ejecuta el comando de build opcional de un proyecto dentro de un PTY
    pub fn build_project(
        &self,
        app: &AppHandle,
        project: &ProjectConfig,
    ) -> Result<(), String> {
        let build_cmd = project
            .build_command
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "El proyecto no tiene comando de build configurado".to_string())?
            .to_string();

        {
            let procs = self.processes.lock().unwrap();
            if procs.contains_key(&project.id) {
                return Err("El proyecto ya tiene un proceso activo en ejecución".to_string());
            }
        }

        let is_wsl = parse_wsl_path(&project.path).is_some();
        let project_dir = Path::new(&project.path);
        if !is_wsl && !project_dir.exists() {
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

        let cmd = build_shell_command(&build_cmd, &project.path, project_dir, None, &[]);
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("No se pudo iniciar build '{}': {e}", build_cmd))?;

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
                    command: build_cmd.clone(),
                    is_build: true,
                    master: pair.master,
                    killer,
                    stopping_manually: false,
                },
            );
        }

        let runtime = ProjectRuntime {
            project_id: project.id.clone(),
            status: ProjectStatus::Building,
            pid,
            ports: Vec::new(),
            effective_web_port: None,
            last_error: None,
        };
        self.set_runtime(runtime.clone());
        let _ = app.emit("runtime-updated", &runtime);

        let _ = app.emit(
            "project-log",
            ProjectLogEvent {
                project_id: project.id.clone(),
                chunk: format!("\r\n\x1b[36m[Warplan Build] $ {build_cmd}\x1b[0m\r\n"),
            },
        );

        // Hilo dedicado para transmitir logs ANSI del build al frontend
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

        // Hilo dedicado para esperar la finalización del build
        let manager = self.clone();
        let app_wait = app.clone();
        let project_id_wait = project.id.clone();
        let project_path_wait = project.path.clone();
        let build_cmd_wait = build_cmd;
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
                    if status.success() {
                        // Si el build ejecutó `docker compose run`, detenemos contenedores auxiliares levantados
                        if build_uses_compose_run(&build_cmd_wait) {
                            let _ = app_wait.emit(
                                "project-log",
                                ProjectLogEvent {
                                    project_id: project_id_wait.clone(),
                                    chunk: "\r\n\x1b[33m[Warplan Build] Limpiando contenedores auxiliares del build...\x1b[0m\r\n".to_string(),
                                },
                            );
                            run_docker_compose_stop(&project_path_wait);
                        }
                        let _ = app_wait.emit(
                            "project-log",
                            ProjectLogEvent {
                                project_id: project_id_wait.clone(),
                                chunk: "\r\n\x1b[32m[Warplan Build] Completado correctamente\x1b[0m\r\n".to_string(),
                            },
                        );
                    } else {
                        next_runtime.status = ProjectStatus::Error;
                        next_runtime.last_error = Some(format!(
                            "El build finalizó con código {}",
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
        let (pid, project_path, command, is_build, mut killer, mut writer) = {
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
                active.is_build,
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
            if !is_build && uses_docker_compose(&project_path, &command) {
                run_docker_compose_stop(&project_path);
            }

            let stopped = ProjectRuntime::stopped(id_owned);
            manager.set_runtime(stopped.clone());
            let _ = app_stop.emit("runtime-updated", &stopped);
        });

        Ok(())
    }

    /// Detiene todos los proyectos activos al cerrar Warplan
    pub fn stop_all(&self) {
        let active_pids: Vec<(Option<u32>, String, String, bool)> = {
            let mut procs = self.processes.lock().unwrap();
            procs
                .values_mut()
                .map(|p| {
                    p.stopping_manually = true;
                    let _ = p.killer.kill();
                    (
                        p.pid,
                        p.project_path.clone(),
                        p.command.clone(),
                        p.is_build,
                    )
                })
                .collect()
        };

        for (pid, path, cmd, is_build) in active_pids {
            if let Some(root) = pid {
                kill_process_tree(root);
            }
            if !is_build && uses_docker_compose(&path, &cmd) {
                run_docker_compose_stop(&path);
            }
        }
    }
}

/// Detecta si un comando de build usa `docker compose run` (puede dejar servicios auxiliares encendidos)
fn build_uses_compose_run(build_cmd: &str) -> bool {
    let lower = build_cmd.to_lowercase();
    (lower.contains("docker compose") || lower.contains("docker-compose")) && lower.contains(" run ")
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

/// Verifica si un puerto local ya acepta conexiones TCP en IPv4 o IPv6
fn is_local_port_reachable(port: u16) -> bool {
    let timeout = Duration::from_millis(120);
    let v4 = SocketAddr::from(([127, 0, 0, 1], port));
    if TcpStream::connect_timeout(&v4, timeout).is_ok() {
        return true;
    }
    let v6 = SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 1], port));
    TcpStream::connect_timeout(&v6, timeout).is_ok()
}

/// Ejecuta `docker compose stop` en local o dentro de WSL si la ruta pertenece a WSL.
/// `stop` y no `down`: `down` borra los contenedores y con ellos los volúmenes anónimos
/// (ej. un Postgres con el volumen montado en una ruta incorrecta pierde la base).
fn run_docker_compose_stop(project_path: &str) {
    if let Some(wsl) = parse_wsl_path(project_path) {
        let _ = crate::wsl::hidden_command("wsl.exe")
            .args([
                "-d",
                &wsl.distro,
                "--cd",
                &wsl.linux_path,
                "--",
                "docker",
                "compose",
                "stop",
            ])
            .output();
    } else {
        let _ = crate::wsl::hidden_command("docker")
            .args(["compose", "stop"])
            .current_dir(project_path)
            .output();
    }
}

/// Adapta comandos comunes cuando el usuario elige iniciar en un puerto alternativo
pub fn apply_port_override(command: &str, port: u16) -> String {
    let trimmed = command.trim();
    if let Some(replaced) = replace_explicit_port(trimmed, port) {
        return replaced;
    }
    let lower = trimmed.to_lowercase();

    if (lower.contains("rails s") || lower.contains("rails server"))
        && !lower.contains(" -p")
        && !lower.contains("--port")
    {
        return format!("{trimmed} -p {port}");
    }

    if lower.contains("manage.py runserver") && !trimmed.contains(':') {
        return format!("{trimmed} 0.0.0.0:{port}");
    }

    if lower.contains("vite") && !lower.contains("--port") {
        return format!("{trimmed} --port {port}");
    }

    trimmed.to_string()
}

/// Reemplaza un puerto explícito del comando (`-p N`, `--port N`, `--port=N`, o el
/// `[host:]N` de `runserver`); si no lo hubiera, el puerto alternativo no se aplicaría.
// ponytail: toca cualquier `-p <número>` de la cadena (ej. `ssh -p 22`), no solo el del server.
fn replace_explicit_port(command: &str, port: u16) -> Option<String> {
    let is_port = |t: &str| t.parse::<u16>().is_ok();
    let mut tokens: Vec<String> = command.split(' ').map(str::to_string).collect();
    let mut replaced = false;
    for i in 0..tokens.len() {
        let prev = if i > 0 { tokens[i - 1].as_str() } else { "" };
        let next = if (prev == "-p" || prev == "--port") && is_port(&tokens[i]) {
            Some(port.to_string())
        } else if tokens[i].strip_prefix("--port=").is_some_and(is_port) {
            Some(format!("--port={port}"))
        } else if prev == "runserver" {
            match tokens[i].rsplit_once(':') {
                Some((host, p)) if is_port(p) => Some(format!("{host}:{port}")),
                None if is_port(&tokens[i]) => Some(port.to_string()),
                _ => None,
            }
        } else {
            None
        };
        if let Some(next) = next {
            tokens[i] = next;
            replaced = true;
        }
    }
    replaced.then(|| tokens.join(" "))
}

/// Construye el comando usando la shell del sistema (o `wsl.exe` en rutas UNC de WSL en Windows)
fn build_shell_command(
    command: &str,
    raw_path: &str,
    working_dir: &Path,
    port_override: Option<u16>,
    extra_env: &[(String, String)],
) -> CommandBuilder {
    if let Some(wsl) = parse_wsl_path(raw_path) {
        let mut full_cmd = env_exports(extra_env);
        if let Some(port) = port_override {
            full_cmd.push_str(&format!(
                "export PORT={port} APP_PORT={port} VITE_PORT={port} WEB_PORT={port}; "
            ));
        }
        full_cmd.push_str(command);
        let mut cmd = CommandBuilder::new("wsl.exe");
        cmd.args([
            "-d",
            &wsl.distro,
            "--cd",
            &wsl.linux_path,
            "--",
            "bash",
            "-lic",
            &full_cmd,
        ]);
        // Evitar pasar una ruta UNC como cwd de Windows (cmd.exe la rechaza)
        let _ = shell_single_quote(&wsl.linux_path);
        return cmd;
    }

    #[cfg(unix)]
    {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string());
        let mut cmd = CommandBuilder::new(shell);
        cmd.args(["-ilc", command]);
        cmd.cwd(working_dir);
        cmd.env("TERM", "xterm-256color");
        for (key, value) in extra_env {
            cmd.env(key, value);
        }
        if let Some(port) = port_override {
            let port_str = port.to_string();
            cmd.env("PORT", &port_str);
            cmd.env("APP_PORT", &port_str);
            cmd.env("VITE_PORT", &port_str);
            cmd.env("WEB_PORT", &port_str);
        }
        cmd
    }

    #[cfg(windows)]
    {
        let mut cmd = CommandBuilder::new("cmd.exe");
        cmd.args(["/C", command]);
        cmd.cwd(working_dir);
        for (key, value) in extra_env {
            cmd.env(key, value);
        }
        if let Some(port) = port_override {
            let port_str = port.to_string();
            cmd.env("PORT", &port_str);
            cmd.env("APP_PORT", &port_str);
            cmd.env("VITE_PORT", &port_str);
            cmd.env("WEB_PORT", &port_str);
        }
        cmd
    }
}

/// `export K='v'; ...` para anteponer a un comando de bash (WSL)
pub fn env_exports(env: &[(String, String)]) -> String {
    env.iter()
        .map(|(key, value)| format!("export {key}={}; ", shell_single_quote(value)))
        .collect()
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

    #[test]
    fn promueve_proyecto_starting_a_running() {
        let manager = ProcessManager::new();
        manager.set_runtime(ProjectRuntime {
            project_id: "p1".into(),
            status: ProjectStatus::Starting,
            pid: Some(42),
            ports: vec![],
            effective_web_port: None,
            last_error: None,
        });

        let promoted = manager.promote_to_running("p1").unwrap();
        assert_eq!(promoted.status, ProjectStatus::Running);
        assert!(manager.promote_to_running("p1").is_none());
    }

    #[test]
    fn adapta_comandos_cuando_hay_port_override() {
        assert_eq!(apply_port_override("rails s", 3001), "rails s -p 3001");
        assert_eq!(
            apply_port_override("python manage.py runserver", 8001),
            "python manage.py runserver 0.0.0.0:8001"
        );
        assert_eq!(apply_port_override("make server", 3001), "make server");
        // Puertos explícitos se reemplazan en vez de quedar fijos
        assert_eq!(
            apply_port_override("docker compose up -d && bin/rails server -b 0.0.0.0 -p 3000", 3001),
            "docker compose up -d && bin/rails server -b 0.0.0.0 -p 3001"
        );
        assert_eq!(
            apply_port_override("npm run serve -- --port 3000", 3002),
            "npm run serve -- --port 3002"
        );
        assert_eq!(apply_port_override("vite --port=5173", 5174), "vite --port=5174");
        assert_eq!(
            apply_port_override("python manage.py runserver 0.0.0.0:8000", 8001),
            "python manage.py runserver 0.0.0.0:8001"
        );
        assert_eq!(
            apply_port_override("./manage.py runserver 8000", 8001),
            "./manage.py runserver 8001"
        );
        // `-p` sin número (ej. nombre de proyecto de compose) no se toca
        assert_eq!(apply_port_override("docker compose -p web up", 3001), "docker compose -p web up");
    }

    #[test]
    fn building_no_se_incluye_en_proyectos_activos_de_puertos() {
        let manager = ProcessManager::new();
        manager.set_runtime(ProjectRuntime {
            project_id: "b1".into(),
            status: ProjectStatus::Building,
            pid: Some(99),
            ports: vec![],
            effective_web_port: None,
            last_error: None,
        });
        assert!(manager.active_projects_info().is_empty());
    }

    #[test]
    fn detecta_build_con_docker_compose_run() {
        assert!(build_uses_compose_run("docker compose run --rm app bundle install"));
        assert!(build_uses_compose_run("docker-compose run --rm web npm ci"));
        assert!(!build_uses_compose_run("docker compose build"));
    }
}
