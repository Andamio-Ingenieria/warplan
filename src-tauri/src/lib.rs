pub mod compose;
pub mod detector;
pub mod models;
pub mod ports;
pub mod process;
pub mod proxy;
pub mod storage;
pub mod terminal_assist;
pub mod terminals;
pub mod wsl;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

use crate::detector::detect_project;
use crate::models::{
    CompletionItem, DetectedProjectInfo, ExternalPortOccupant, Position, ProjectConfig,
    ProjectEdge, ProjectRuntime, ProjectStatus, SavedTerminalTab, TerminalSessionInfo,
    WarplanStore,
};
use crate::ports::{
    find_external_port_occupant, find_next_available_port as find_next_free_port,
    find_wsl_port_occupant, scan_wsl_listeners, WslListener,
    infer_effective_web_port, mark_port_conflicts,
    scan_project_ports,
};
use crate::process::{env_exports, kill_process_tree, ProcessManager};
use crate::proxy::{bind_proxy_listener, serve_proxy_listener, ProxyState};
use crate::storage::{
    add_edge, default_store_path, load_store, remove_edge, remove_project, save_store,
    update_project_position as store_update_position, upsert_project as store_upsert_project,
};
use crate::terminal_assist::{
    complete_input, default_history_path, get_merged_history, record_project_command,
};
use crate::terminals::TerminalManager;
use crate::wsl::parse_wsl_path;

/// Estado global compartido de Warplan en Tauri
pub struct AppState {
    pub store_path: PathBuf,
    pub history_path: PathBuf,
    pub store: Mutex<WarplanStore>,
    pub proxy_projects: Arc<RwLock<Vec<ProjectConfig>>>,
    pub proxy_shutdown: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    pub process_manager: ProcessManager,
    pub terminal_manager: TerminalManager,
}

impl AppState {
    fn sync_proxy_projects(&self, store: &WarplanStore) {
        let mut guard = self.proxy_projects.write().unwrap();
        *guard = store.projects.clone();
    }
}

/// DTO inicial enviado al frontend al abrir la aplicación
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialWarplanState {
    pub store: WarplanStore,
    pub runtimes: Vec<ProjectRuntime>,
}

#[tauri::command]
fn load_warplan_state(state: State<AppState>) -> Result<InitialWarplanState, String> {
    let store = state.store.lock().unwrap().clone();
    let ids: Vec<String> = store.projects.iter().map(|p| p.id.clone()).collect();
    let runtimes = state.process_manager.snapshot_runtimes(&ids);
    Ok(InitialWarplanState { store, runtimes })
}

#[tauri::command]
fn detect_folder(path: String) -> Result<DetectedProjectInfo, String> {
    let dir = Path::new(&path);
    if !dir.exists() || !dir.is_dir() {
        return Err("La ruta seleccionada no es una carpeta válida".to_string());
    }
    Ok(detect_project(dir))
}

#[tauri::command]
fn save_project(
    state: State<AppState>,
    mut project: ProjectConfig,
) -> Result<WarplanStore, String> {
    if project.id.trim().is_empty() {
        project.id = Uuid::new_v4().to_string();
    }
    let slug_source = if project.slug.trim().is_empty() {
        project.name.clone()
    } else {
        project.slug.clone()
    };
    project.slug = detector::slugify(&slug_source);
    project.build_command = project
        .build_command
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let mut store = state.store.lock().unwrap();
    // Preservar terminales extra persistidas si el formulario de edición no las envió
    if project.extra_terminals.is_empty() {
        if let Some(existing) = store.projects.iter().find(|p| p.id == project.id) {
            project.extra_terminals = existing.extra_terminals.clone();
        }
    }
    store_upsert_project(&mut store, project);
    save_store(&state.store_path, &store)?;
    state.sync_proxy_projects(&store);
    Ok(store.clone())
}

#[tauri::command]
fn update_project_position(
    state: State<AppState>,
    project_id: String,
    position: Position,
) -> Result<(), String> {
    let mut store = state.store.lock().unwrap();
    if store_update_position(&mut store, &project_id, position) {
        save_store(&state.store_path, &store)?;
        state.sync_proxy_projects(&store);
    }
    Ok(())
}

#[tauri::command]
fn delete_project(
    app: AppHandle,
    state: State<AppState>,
    project_id: String,
) -> Result<WarplanStore, String> {
    let _ = state.process_manager.stop_project(&app, &project_id);
    state.terminal_manager.close_project_terminals(&project_id);
    let mut store = state.store.lock().unwrap();
    remove_project(&mut store, &project_id);
    save_store(&state.store_path, &store)?;
    state.sync_proxy_projects(&store);
    Ok(store.clone())
}

#[tauri::command]
fn add_project_edge(
    state: State<AppState>,
    source: String,
    target: String,
) -> Result<WarplanStore, String> {
    let mut store = state.store.lock().unwrap();
    add_edge(
        &mut store,
        ProjectEdge {
            id: format!("{source}->{target}"),
            source,
            target,
            label: None,
        },
    );
    save_store(&state.store_path, &store)?;
    Ok(store.clone())
}

#[tauri::command]
fn delete_project_edge(state: State<AppState>, edge_id: String) -> Result<WarplanStore, String> {
    let mut store = state.store.lock().unwrap();
    remove_edge(&mut store, &edge_id);
    save_store(&state.store_path, &store)?;
    Ok(store.clone())
}

#[tauri::command]
fn start_project(
    app: AppHandle,
    state: State<AppState>,
    project_id: String,
    port_override: Option<u16>,
) -> Result<(), String> {
    let project = {
        let store = state.store.lock().unwrap();
        store
            .projects
            .iter()
            .find(|p| p.id == project_id)
            .cloned()
            .ok_or_else(|| "Proyecto no encontrado".to_string())?
    };
    // Puertos de Compose ocupados se remapean con un override propio (sin tocar el repo)
    let override_dir = state
        .store_path
        .parent()
        .map(|dir| dir.join("compose-overrides"))
        .unwrap_or_default();
    let compose = compose::prepare(&project, port_override, &override_dir);
    state
        .process_manager
        .start_project(&app, &project, port_override, &compose.env)?;
    start_companion_terminals(&app, &state, &project, &compose);
    Ok(())
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ContainerLogsEvent {
    project_id: String,
    tabs: Vec<SavedTerminalTab>,
}

/// Terminales que acompañan al server:
/// - extras con comando de inicio: se abren y se escribe el comando (con el mismo entorno del server);
/// - una pestaña de logs por servicio de Docker Compose (`docker compose logs -f <servicio>`).
// Si el server principal muere solo, estas siguen corriendo hasta "Detener".
fn start_companion_terminals(
    app: &AppHandle,
    state: &AppState,
    project: &ProjectConfig,
    compose: &compose::ComposeStart,
) {
    // Los comandos se escriben en bash/zsh; la PowerShell nativa de Windows no aplica
    let posix_shell = parse_wsl_path(&project.path).is_some() || cfg!(unix);
    let open = |id: &str, title: &str, cmd: &str| {
        let spawned = state.terminal_manager.spawn_terminal(
            app,
            project,
            id.to_string(),
            title.to_string(),
            120,
            30,
        );
        if spawned.is_ok() {
            let _ = state.terminal_manager.write_input(id, &format!("{cmd}\r"));
        }
    };

    for tab in &project.extra_terminals {
        let Some(cmd) = tab.command.as_deref().map(str::trim).filter(|c| !c.is_empty()) else {
            continue;
        };
        let env = if posix_shell { env_exports(&compose.env) } else { String::new() };
        open(&tab.id, &tab.title, &format!("{env}{cmd}"));
    }

    if !posix_shell || compose.services.is_empty() {
        return;
    }
    let tabs: Vec<SavedTerminalTab> = compose
        .services
        .iter()
        .map(|service| {
            let id = compose::container_log_id(&project.id, service);
            let quoted_service = crate::wsl::shell_single_quote(service);
            // Reintenta: el contenedor puede no existir aún o reiniciarse
            open(
                &id,
                service,
                &format!(
                    "clear; while :; do docker compose logs -f --tail 200 --no-log-prefix {quoted_service}; sleep 2; done"
                ),
            );
            SavedTerminalTab {
                id,
                title: service.clone(),
                command: None,
            }
        })
        .collect();
    let _ = app.emit(
        "container-logs",
        ContainerLogsEvent {
            project_id: project.id.clone(),
            tabs,
        },
    );
}

/// Al detener: Ctrl+C a las extras con comando (quedan abiertas con su log) y cierre de las
/// pestañas de logs por contenedor.
fn stop_companion_terminals(app: &AppHandle, state: &AppState, project_id: &str) {
    let extras: Vec<String> = {
        let store = state.store.lock().unwrap();
        store
            .projects
            .iter()
            .find(|p| p.id == project_id)
            .map(|p| {
                p.extra_terminals
                    .iter()
                    .filter(|t| t.command.as_deref().is_some_and(|c| !c.trim().is_empty()))
                    .map(|t| t.id.clone())
                    .collect()
            })
            .unwrap_or_default()
    };
    for id in extras {
        let _ = state.terminal_manager.write_input(&id, "\x03");
    }

    let log_prefix = compose::container_log_id(project_id, "");
    for session in state.terminal_manager.list_sessions(Some(project_id)) {
        if session.id.starts_with(&log_prefix) {
            state.terminal_manager.close_terminal(&session.id);
        }
    }
    let _ = app.emit(
        "container-logs",
        ContainerLogsEvent {
            project_id: project_id.to_string(),
            tabs: Vec::new(),
        },
    );
}

#[tauri::command]
fn build_project(
    app: AppHandle,
    state: State<AppState>,
    project_id: String,
) -> Result<(), String> {
    let project = {
        let store = state.store.lock().unwrap();
        store
            .projects
            .iter()
            .find(|p| p.id == project_id)
            .cloned()
            .ok_or_else(|| "Proyecto no encontrado".to_string())?
    };
    state.process_manager.build_project(&app, &project)
}

/// Abre uno o varios proyectos (un grupo de relaciones) en una sola ventana de VS Code.
/// Solo existe en el build de Windows (`#[cfg(windows)]`): rutas WSL van como URI
/// `vscode-remote://wsl+...` (Remote - WSL), el resto como ruta local.
#[tauri::command]
fn open_in_vscode(state: State<AppState>, project_ids: Vec<String>) -> Result<(), String> {
    let paths: Vec<String> = {
        let store = state.store.lock().unwrap();
        project_ids
            .iter()
            .filter_map(|id| store.projects.iter().find(|p| &p.id == id))
            .map(|p| p.path.clone())
            .collect()
    };
    if paths.is_empty() {
        return Err("Proyecto no encontrado".to_string());
    }
    // Varios repos: si hay un .code-workspace (con sus colores/settings) se abre ese
    let workspace = if paths.len() > 1 {
        let dirs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        find_code_workspace(&dirs)
    } else {
        None
    };

    #[cfg(windows)]
    {
        // Rust escapa los argumentos de .cmd de forma segura (o falla, nunca inyecta)
        let mut cmd = crate::wsl::hidden_command("code.cmd");
        match workspace {
            Some(ws) => push_vscode_target(&mut cmd, "--file-uri", &ws.to_string_lossy()),
            None => {
                for path in &paths {
                    push_vscode_target(&mut cmd, "--folder-uri", path);
                }
            }
        }
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("No se pudo abrir VS Code: {e}"))
    }

    #[cfg(not(windows))]
    {
        let _ = workspace;
        Err("Abrir en VS Code solo está disponible en Windows".to_string())
    }
}

/// Agrega una carpeta o workspace a la línea de comandos de VS Code.
/// URI remota explícita para WSL: `code .` desde WSL a veces
/// abre la carpeta como UNC local (file://wsl.localhost/...) y no aplica sus settings.
#[cfg(windows)]
fn push_vscode_target(cmd: &mut std::process::Command, uri_flag: &str, path: &str) {
    match crate::wsl::parse_wsl_path(path) {
        // Solo escapa espacios; agregar percent-encoding completo si aparecen rutas con #, % o ?.
        Some(wsl) => {
            cmd.arg(uri_flag).arg(format!(
                "vscode-remote://wsl+{}{}",
                wsl.distro.to_lowercase(),
                wsl.linux_path.replace(' ', "%20")
            ));
        }
        None => {
            cmd.arg(path);
        }
    }
}

/// Busca un `.code-workspace` en las carpetas del grupo y, si todas comparten padre, en él
/// (útil cuando un workspace compartido vive en la carpeta que agrupa back y front).
// Gana el primero que aparece, sin validar que sus `folders` cubran todo el grupo.
fn find_code_workspace(dirs: &[PathBuf]) -> Option<PathBuf> {
    let parent = dirs
        .first()?
        .parent()
        .filter(|p| dirs.iter().all(|d| d.parent() == Some(*p)));
    dirs.iter().map(PathBuf::as_path).chain(parent).find_map(|dir| {
        std::fs::read_dir(dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "code-workspace"))
    })
}

#[tauri::command]
fn find_next_available_port(state: State<AppState>, base_port: u16) -> Option<u16> {
    let store = state.store.lock().unwrap();
    let ids: Vec<String> = store.projects.iter().map(|p| p.id.clone()).collect();
    let runtimes = state.process_manager.snapshot_runtimes(&ids);

    let mut reserved = HashSet::new();
    // Lo que escucha dentro de WSL (Docker, servers de proyectos WSL) no se ve desde Windows
    let distros: HashSet<String> = store
        .projects
        .iter()
        .filter_map(|p| parse_wsl_path(&p.path))
        .map(|w| w.distro)
        .collect();
    for distro in distros {
        reserved.extend(compose::wsl_listening_ports(&distro).unwrap_or_default());
    }
    for rt in runtimes {
        if matches!(rt.status, ProjectStatus::Running | ProjectStatus::Starting) {
            if let Some(p) = rt.effective_web_port {
                reserved.insert(p);
            }
            for port_info in rt.ports {
                reserved.insert(port_info.port);
            }
        }
    }

    find_next_free_port(base_port, &reserved)
}

#[tauri::command]
fn stop_project(
    app: AppHandle,
    state: State<AppState>,
    project_id: String,
) -> Result<(), String> {
    stop_companion_terminals(&app, &state, &project_id);
    state.process_manager.stop_project(&app, &project_id)
}

/// Sale de Warplan tras la confirmación del frontend (`ExitRequested` detiene los servidores)
#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn stop_all_projects(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let active_ids: Vec<String> = state
        .process_manager
        .active_projects_info()
        .into_iter()
        .map(|(id, _)| id)
        .collect();

    for project_id in active_ids {
        stop_companion_terminals(&app, &state, &project_id);
        let _ = state.process_manager.stop_project(&app, &project_id);
    }
    Ok(())
}

#[tauri::command]
async fn update_proxy_port(
    state: State<'_, AppState>,
    proxy_port: u16,
) -> Result<WarplanStore, String> {
    if proxy_port == 0 {
        return Err("El puerto del proxy debe estar entre 1 y 65535".to_string());
    }

    let current_port = {
        let store = state.store.lock().unwrap();
        store.proxy_port
    };
    if proxy_port == current_port {
        return Ok(state.store.lock().unwrap().clone());
    }

    // Validar que el nuevo puerto esté libre antes de apagar el proxy actual
    let listener = bind_proxy_listener(proxy_port).await?;
    let (tx, rx) = tokio::sync::oneshot::channel();

    {
        let mut guard = state.proxy_shutdown.lock().unwrap();
        if let Some(old_tx) = guard.take() {
            let _ = old_tx.send(());
        }
        *guard = Some(tx);
    }

    let proxy_state = ProxyState {
        projects: state.proxy_projects.clone(),
        process_manager: state.process_manager.clone(),
    };
    tauri::async_runtime::spawn(async move {
        serve_proxy_listener(listener, proxy_state, rx).await;
    });

    let mut store = state.store.lock().unwrap();
    store.proxy_port = proxy_port;
    save_store(&state.store_path, &store)?;
    Ok(store.clone())
}

#[tauri::command]
fn update_map_terrain(state: State<AppState>, terrain: String) -> Result<WarplanStore, String> {
    let valid = matches!(
        terrain.as_str(),
        "dark" | "island" | "desert" | "city" | "hell"
    );
    if !valid {
        return Err("Terreno no válido".to_string());
    }

    let mut store = state.store.lock().unwrap();
    store.map_terrain = terrain;
    save_store(&state.store_path, &store)?;
    Ok(store.clone())
}

#[tauri::command]
fn update_theme(state: State<AppState>, theme: String) -> Result<WarplanStore, String> {
    if theme != "dark" && theme != "light" {
        return Err("Tema no válido".to_string());
    }

    let mut store = state.store.lock().unwrap();
    store.theme = theme;
    save_store(&state.store_path, &store)?;
    Ok(store.clone())
}

#[tauri::command]
fn check_external_port_occupant(
    state: State<AppState>,
    port: u16,
) -> Option<ExternalPortOccupant> {
    let managed_pids: Vec<u32> = state
        .process_manager
        .active_projects_info()
        .into_iter()
        .filter_map(|(_, pid)| pid)
        .collect();
    find_external_port_occupant(port, &managed_pids)
}

/// Inspecciona todos los puertos fijos del proyecto (Docker Compose resuelto con .env + webPort) antes de iniciar
#[tauri::command]
fn check_project_port_conflicts(
    state: State<AppState>,
    project_id: String,
) -> Vec<ExternalPortOccupant> {
    let project = {
        let store = state.store.lock().unwrap();
        store.projects.iter().find(|p| p.id == project_id).cloned()
    };
    let Some(project) = project else {
        return Vec::new();
    };

    let managed_pids: Vec<u32> = state
        .process_manager
        .active_projects_info()
        .into_iter()
        .filter_map(|(_, pid)| pid)
        .collect();

    // Solo el puerto web pide confirmación: los demás puertos de Compose (Postgres, Redis...)
    // se remapean automáticamente al iniciar (ver `compose::prepare`)
    let wsl = parse_wsl_path(&project.path);
    project
        .web_port
        .into_iter()
        .filter_map(|port| match &wsl {
            Some(wsl) => find_wsl_port_occupant(&wsl.distro, port),
            None => find_external_port_occupant(port, &managed_pids),
        })
        .collect()
}

#[tauri::command]
fn kill_external_port_occupant(
    pid: Option<u32>,
    docker_container: Option<String>,
    wsl_distro: Option<String>,
) -> Result<(), String> {
    // Si pertenece a un contenedor Docker, detenemos solo ese contenedor (no el daemon de Docker)
    if let Some(container) = docker_container {
        let mut cmd = match &wsl_distro {
            Some(distro) => {
                let mut c = crate::wsl::hidden_command("wsl.exe");
                c.args(["-d", distro, "--", "docker"]);
                c
            }
            None => crate::wsl::hidden_command("docker"),
        };
        let output = cmd
            .args(["stop", &container])
            .output()
            .map_err(|e| format!("Error deteniendo contenedor {container}: {e}"))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("No se pudo detener {container}: {err}"));
        }
        return Ok(());
    }

    if let Some(target_pid) = pid {
        kill_process_tree(target_pid);
        return Ok(());
    }

    Err("No se recibió PID ni contenedor para detener".to_string())
}

/// Inicia el radar periódico de puertos locales y Docker para proyectos activos
fn spawn_port_monitor(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(2500)).await;

            let state = app.state::<AppState>();
            let active = state.process_manager.active_projects_info();
            if active.is_empty() {
                continue;
            }

            let projects_snapshot: Vec<ProjectConfig> = {
                let guard = state.proxy_projects.read().unwrap();
                guard.clone()
            };

            // Escaneo bloqueante en pool dedicado de Tokio para no frenar el runtime
            let projects_for_infer = projects_snapshot.clone();
            let mut ports_by_project = tokio::task::spawn_blocking(move || {
                // Un escaneo de WSL por distro con proyectos activos (no uno por proyecto)
                let wsl_listeners: HashMap<String, Vec<WslListener>> = active
                    .iter()
                    .filter_map(|(id, _)| projects_snapshot.iter().find(|p| &p.id == id))
                    .filter_map(|p| parse_wsl_path(&p.path).map(|w| w.distro))
                    .collect::<HashSet<_>>()
                    .into_iter()
                    .map(|distro| {
                        let listeners = scan_wsl_listeners(&distro);
                        (distro, listeners)
                    })
                    .collect();
                let mut result = HashMap::new();
                for (project_id, pid) in active {
                    if let Some(proj) = projects_snapshot.iter().find(|p| p.id == project_id) {
                        let scanned = scan_project_ports(proj, pid, &wsl_listeners);
                        result.insert(project_id, scanned);
                    }
                }
                mark_port_conflicts(&mut result);
                result
            })
            .await
            .unwrap_or_default();

            let mut updated_runtimes = Vec::new();
            for (project_id, ports) in ports_by_project.drain() {
                let mut runtime = state.process_manager.get_runtime(&project_id);
                let should_promote =
                    runtime.status == ProjectStatus::Starting && !ports.is_empty();
                let inferred_web_port = projects_for_infer
                    .iter()
                    .find(|p| p.id == project_id)
                    .and_then(|proj| infer_effective_web_port(proj, &ports));
                let web_port_changed = inferred_web_port.is_some()
                    && inferred_web_port != runtime.effective_web_port;

                if matches!(
                    runtime.status,
                    ProjectStatus::Running | ProjectStatus::Starting
                ) && (runtime.ports != ports || should_promote || web_port_changed)
                {
                    if should_promote {
                        runtime.status = ProjectStatus::Running;
                    }
                    if let Some(next_web_port) = inferred_web_port {
                        runtime.effective_web_port = Some(next_web_port);
                    }
                    runtime.ports = ports;
                    state.process_manager.set_runtime(runtime.clone());
                    updated_runtimes.push(runtime);
                }
            }

            if !updated_runtimes.is_empty() {
                let _ = app.emit("runtimes-batch", &updated_runtimes);
            }
        }
    });
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct CreateTerminalResponse {
    session: TerminalSessionInfo,
    store: WarplanStore,
}

#[tauri::command]
fn create_project_terminal(
    app: AppHandle,
    state: State<AppState>,
    project_id: String,
    cols: Option<u16>,
    rows: Option<u16>,
    title: Option<String>,
) -> Result<CreateTerminalResponse, String> {
    let terminal_id = Uuid::new_v4().to_string();
    let (project_snapshot, next_store, resolved_title) = {
        let mut store = state.store.lock().unwrap();
        let project = store
            .projects
            .iter_mut()
            .find(|p| p.id == project_id)
            .ok_or_else(|| "Proyecto no encontrado".to_string())?;

        let next_index = project.extra_terminals.len() + 1;
        let resolved_title = title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Shell {next_index}"));

        project.extra_terminals.push(SavedTerminalTab {
            id: terminal_id.clone(),
            title: resolved_title.clone(),
            command: None,
        });
        let snapshot = project.clone();
        save_store(&state.store_path, &store)?;
        (snapshot, store.clone(), resolved_title)
    };

    let session = match state.terminal_manager.spawn_terminal(
        &app,
        &project_snapshot,
        terminal_id.clone(),
        resolved_title,
        cols.unwrap_or(100),
        rows.unwrap_or(24),
    ) {
        Ok(s) => s,
        Err(err) => {
            // Revertir la pestaña si falló el spawn del PTY
            let mut store = state.store.lock().unwrap();
            if let Some(project) = store.projects.iter_mut().find(|p| p.id == project_id) {
                project.extra_terminals.retain(|t| t.id != terminal_id);
                let _ = save_store(&state.store_path, &store);
            }
            return Err(err);
        }
    };

    Ok(CreateTerminalResponse {
        session,
        store: next_store,
    })
}

#[tauri::command]
fn ensure_project_terminal(
    app: AppHandle,
    state: State<AppState>,
    project_id: String,
    terminal_id: String,
    cols: Option<u16>,
    rows: Option<u16>,
) -> Result<TerminalSessionInfo, String> {
    let (project_snapshot, title) = {
        let store = state.store.lock().unwrap();
        let project = store
            .projects
            .iter()
            .find(|p| p.id == project_id)
            .ok_or_else(|| "Proyecto no encontrado".to_string())?;
        let title = project
            .extra_terminals
            .iter()
            .find(|t| t.id == terminal_id)
            .map(|t| t.title.clone())
            .unwrap_or_else(|| "Shell".to_string());
        (project.clone(), title)
    };

    state.terminal_manager.spawn_terminal(
        &app,
        &project_snapshot,
        terminal_id,
        title,
        cols.unwrap_or(100),
        rows.unwrap_or(24),
    )
}

#[tauri::command]
fn list_project_terminals(
    state: State<AppState>,
    project_id: Option<String>,
) -> Vec<TerminalSessionInfo> {
    state.terminal_manager.list_sessions(project_id.as_deref())
}

#[tauri::command]
fn rename_project_terminal(
    state: State<AppState>,
    project_id: String,
    terminal_id: String,
    title: String,
) -> Result<WarplanStore, String> {
    let clean = title.trim();
    if clean.is_empty() {
        return Err("El nombre de la terminal no puede estar vacío".to_string());
    }

    let mut store = state.store.lock().unwrap();
    let project = store
        .projects
        .iter_mut()
        .find(|p| p.id == project_id)
        .ok_or_else(|| "Proyecto no encontrado".to_string())?;

    if let Some(tab) = project.extra_terminals.iter_mut().find(|t| t.id == terminal_id) {
        tab.title = clean.to_string();
    }
    save_store(&state.store_path, &store)?;
    state.terminal_manager.rename_session(&terminal_id, clean);
    Ok(store.clone())
}

#[tauri::command]
fn set_project_terminal_command(
    state: State<AppState>,
    project_id: String,
    terminal_id: String,
    command: String,
) -> Result<WarplanStore, String> {
    let clean = command.trim();
    let mut store = state.store.lock().unwrap();
    let project = store
        .projects
        .iter_mut()
        .find(|p| p.id == project_id)
        .ok_or_else(|| "Proyecto no encontrado".to_string())?;

    if let Some(tab) = project.extra_terminals.iter_mut().find(|t| t.id == terminal_id) {
        tab.command = (!clean.is_empty()).then(|| clean.to_string());
    }
    save_store(&state.store_path, &store)?;
    Ok(store.clone())
}

#[tauri::command]
fn write_terminal_input(
    state: State<AppState>,
    terminal_id: String,
    data: String,
) -> Result<(), String> {
    state.terminal_manager.write_input(&terminal_id, &data)
}

#[tauri::command]
fn resize_terminal(
    state: State<AppState>,
    terminal_id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    state.terminal_manager.resize(&terminal_id, cols, rows)
}

#[tauri::command]
fn close_project_terminal(
    state: State<AppState>,
    project_id: String,
    terminal_id: String,
) -> Result<WarplanStore, String> {
    state.terminal_manager.close_terminal(&terminal_id);
    let mut store = state.store.lock().unwrap();
    if let Some(project) = store.projects.iter_mut().find(|p| p.id == project_id) {
        project.extra_terminals.retain(|t| t.id != terminal_id);
    }
    save_store(&state.store_path, &store)?;
    Ok(store.clone())
}

#[tauri::command]
fn get_shell_history(
    state: State<AppState>,
    project_id: String,
    query: Option<String>,
    limit: Option<usize>,
) -> Vec<String> {
    get_merged_history(
        &state.history_path,
        &project_id,
        query.as_deref(),
        limit.unwrap_or(100),
    )
}

#[tauri::command]
fn record_terminal_command(
    state: State<AppState>,
    project_id: String,
    command: String,
) -> Result<(), String> {
    record_project_command(&state.history_path, &project_id, &command)
}

#[tauri::command]
fn complete_terminal_input(
    state: State<AppState>,
    project_id: String,
    terminal_id: Option<String>,
    input: String,
    cursor_pos: usize,
) -> Vec<CompletionItem> {
    let cwd = terminal_id
        .as_deref()
        .and_then(|tid| state.terminal_manager.get_session_cwd(tid))
        .or_else(|| {
            let store = state.store.lock().unwrap();
            store
                .projects
                .iter()
                .find(|p| p.id == project_id)
                .map(|p| p.path.clone())
        })
        .unwrap_or_default();

    if cwd.is_empty() {
        return Vec::new();
    }

    complete_input(&state.history_path, &project_id, &cwd, &input, cursor_pos)
}

/// Configura el ícono en la barra de menú / System Tray
fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "Abrir Mapa de Guerra", true, None::<&str>)?;
    let stop_all_item =
        MenuItem::with_id(app, "stop_all", "Detener todos los servidores", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Salir de Warplan", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show_item, &stop_all_item, &quit_item])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "stop_all" => {
                let state = app.state::<AppState>();
                let active_ids: Vec<String> = state
                    .process_manager
                    .active_projects_info()
                    .into_iter()
                    .map(|(id, _)| id)
                    .collect();
                for project_id in active_ids {
                    stop_companion_terminals(app, &state, &project_id);
                }
                state.process_manager.stop_all();
            }
            "quit" => {
                let state = app.state::<AppState>();
                if state.process_manager.active_projects_info().is_empty() {
                    app.exit(0);
                } else if let Some(window) = app.get_webview_window("main") {
                    // Con servidores activos, la confirmación la muestra el frontend
                    let _ = window.show();
                    let _ = window.set_focus();
                    let _ = window.emit("exit-requested", ());
                }
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let store_path = default_store_path().expect("No se pudo resolver ruta de warplan.json");
    let history_path = default_history_path(&store_path);
    let store = load_store(&store_path).unwrap_or_default();
    let proxy_port = store.proxy_port;
    let proxy_projects = Arc::new(RwLock::new(store.projects.clone()));
    let process_manager = ProcessManager::new();
    let terminal_manager = TerminalManager::new();

    let (proxy_tx, proxy_rx) = tokio::sync::oneshot::channel();

    let app_state = AppState {
        store_path,
        history_path,
        store: Mutex::new(store),
        proxy_projects: proxy_projects.clone(),
        proxy_shutdown: Mutex::new(Some(proxy_tx)),
        process_manager: process_manager.clone(),
        terminal_manager: terminal_manager.clone(),
    };

    let proxy_state = ProxyState {
        projects: proxy_projects,
        process_manager: process_manager.clone(),
    };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            load_warplan_state,
            detect_folder,
            save_project,
            update_project_position,
            delete_project,
            add_project_edge,
            delete_project_edge,
            start_project,
            build_project,
            open_in_vscode,
            find_next_available_port,
            stop_project,
            stop_all_projects,
            update_proxy_port,
            update_map_terrain,
            update_theme,
            check_external_port_occupant,
            check_project_port_conflicts,
            kill_external_port_occupant,
            create_project_terminal,
            ensure_project_terminal,
            list_project_terminals,
            rename_project_terminal,
            set_project_terminal_command,
            write_terminal_input,
            resize_terminal,
            close_project_terminal,
            get_shell_history,
            record_terminal_command,
            complete_terminal_input,
            quit_app,
        ])
        .on_window_event(|window, event| {
            // Con servidores activos, avisar antes de cerrar (salir los detiene a todos)
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                if !state.process_manager.active_projects_info().is_empty() {
                    api.prevent_close();
                    let _ = window.emit("exit-requested", ());
                }
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            let _ = setup_tray(&handle);
            spawn_port_monitor(handle);

            tauri::async_runtime::spawn(async move {
                match bind_proxy_listener(proxy_port).await {
                    Ok(listener) => serve_proxy_listener(listener, proxy_state, proxy_rx).await,
                    Err(err) => eprintln!("[Warplan Proxy] {err}"),
                }
            });

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Error al construir la aplicación Warplan");

    app.run(move |app_handle, event| {
        if let tauri::RunEvent::ExitRequested { .. } = event {
            let state = app_handle.state::<AppState>();
            state.process_manager.stop_all();
            state.terminal_manager.close_all();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_code_workspace_busca_en_repos_y_padre_comun() {
        let root = std::env::temp_dir().join(format!("warplan-ws-{}", std::process::id()));
        let (back, front) = (root.join("back"), root.join("front"));
        std::fs::create_dir_all(&back).unwrap();
        std::fs::create_dir_all(&front).unwrap();
        let dirs = [back.clone(), front.clone()];

        assert_eq!(find_code_workspace(&dirs), None);

        std::fs::write(root.join("grupo.code-workspace"), "{}").unwrap();
        assert_eq!(find_code_workspace(&dirs), Some(root.join("grupo.code-workspace")));

        // el de un repo gana al del padre
        std::fs::write(front.join("front.code-workspace"), "{}").unwrap();
        assert_eq!(find_code_workspace(&dirs), Some(front.join("front.code-workspace")));

        // sin padre común no se mira el padre
        std::fs::remove_file(front.join("front.code-workspace")).unwrap();
        assert_eq!(find_code_workspace(&[back, std::env::temp_dir()]), None);

        std::fs::remove_dir_all(&root).unwrap();
    }
}
