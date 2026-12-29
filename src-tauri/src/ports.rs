use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::TcpListener;
use std::path::Path;

use netstat2::{
    get_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, TcpState,
};
use serde::Deserialize;
use sysinfo::{Pid, System};

use crate::models::{ExternalPortOccupant, PortInfo, PortSource, ProjectConfig};
use crate::process::collect_descendants;
use crate::wsl::{hidden_command, parse_wsl_path};

#[derive(Debug, Deserialize)]
struct DockerPsEntry {
    #[serde(rename = "Service", default)]
    service: String,
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "State", default)]
    state: String,
    #[serde(rename = "Publishers", default)]
    publishers: Option<Vec<DockerPublisher>>,
}

#[derive(Debug, Deserialize)]
struct DockerPublisher {
    #[serde(rename = "PublishedPort", default)]
    published_port: u16,
}

/// Escanea todos los puertos locales (árbol de PIDs) y Docker Compose de un proyecto
pub fn scan_project_ports(
    project: &ProjectConfig,
    root_pid: Option<u32>,
    wsl_listeners: &HashMap<String, Vec<WslListener>>,
) -> Vec<PortInfo> {
    let mut found: BTreeMap<u16, PortInfo> = BTreeMap::new();

    // 0. Proyectos en WSL: sus procesos (Rails, Django, Node...) escuchan dentro de WSL y no
    //    aparecen en el árbol de procesos de Windows; se asignan por carpeta de trabajo
    if let Some(wsl) = parse_wsl_path(&project.path) {
        let root = wsl.linux_path.trim_end_matches('/');
        for listener in wsl_listeners.get(&wsl.distro).into_iter().flatten() {
            let inside = listener.cwd == root || listener.cwd.starts_with(&format!("{root}/"));
            if inside {
                found.entry(listener.port).or_insert(PortInfo {
                    port: listener.port,
                    service: listener.process.clone(),
                    source: PortSource::Local,
                    conflict: false,
                });
            }
        }
    }

    // 1. Puertos de procesos locales descendientes del PID raíz
    if let Some(pid) = root_pid {
        for info in scan_local_tree_ports(pid) {
            found.entry(info.port).or_insert(info);
        }
    }

    // 2. Puertos publicados por Docker Compose si el proyecto tiene archivo compose
    let dir = Path::new(&project.path);
    if has_compose_file(dir) {
        for info in scan_docker_compose_ports(&project.path, dir) {
            found.insert(info.port, info);
        }
    }

    found.into_values().collect()
}

/// Marca el flag `conflict = true` en cualquier puerto ocupado por más de un proyecto activo
pub fn mark_port_conflicts(ports_by_project: &mut HashMap<String, Vec<PortInfo>>) {
    let mut counts: HashMap<u16, usize> = HashMap::new();

    for list in ports_by_project.values() {
        let unique_ports: HashSet<u16> = list.iter().map(|p| p.port).collect();
        for port in unique_ports {
            *counts.entry(port).or_insert(0) += 1;
        }
    }

    for list in ports_by_project.values_mut() {
        for item in list.iter_mut() {
            item.conflict = counts.get(&item.port).copied().unwrap_or(0) > 1;
        }
    }
}

/// Busca si un puerto está ocupado en LISTEN por un proceso externo a los PIDs gestionados por Warplan
pub fn find_external_port_occupant(
    port: u16,
    managed_root_pids: &[u32],
) -> Option<ExternalPortOccupant> {
    let mut sys = System::new_all();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let mut managed_pids: HashSet<u32> = HashSet::new();
    for root_pid in managed_root_pids {
        managed_pids.insert(*root_pid);
        for child in collect_descendants(&sys, Pid::from_u32(*root_pid)) {
            managed_pids.insert(child.as_u32());
        }
    }

    let af_flags = AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6;
    let proto_flags = ProtocolFlags::TCP;
    let sockets = get_sockets_info(af_flags, proto_flags).ok()?;

    let mut external_pid: Option<u32> = None;
    for sock in sockets {
        let ProtocolSocketInfo::Tcp(tcp) = sock.protocol_socket_info else {
            continue;
        };
        if tcp.state != TcpState::Listen || tcp.local_port != port {
            continue;
        }
        // Si pertenece a un proyecto gestionado por Warplan, no es externo
        if sock.associated_pids.iter().any(|p| managed_pids.contains(p)) {
            return None;
        }
        if let Some(pid) = sock.associated_pids.first().copied() {
            external_pid = Some(pid);
            break;
        }
    }

    let docker_info = find_docker_container_on_port(port);
    let (docker_container, restart_policy) = match docker_info {
        Some((name, policy)) => (Some(name), policy),
        None => (None, None),
    };
    if external_pid.is_none() && docker_container.is_none() {
        return None;
    }

    let process_name = external_pid
        .and_then(|pid| sys.process(Pid::from_u32(pid)))
        .map(|p| p.name().to_string_lossy().to_string())
        .unwrap_or_else(|| {
            if docker_container.is_some() {
                "docker".to_string()
            } else {
                "proceso externo".to_string()
            }
        });

    Some(ExternalPortOccupant {
        port,
        pid: external_pid,
        process_name,
        docker_container,
        restart_policy,
        wsl_distro: None,
    })
}

/// Puerto en escucha dentro de WSL con su proceso y carpeta de trabajo
#[derive(Debug, Clone, PartialEq)]
pub struct WslListener {
    pub port: u16,
    pub process: String,
    pub cwd: String,
}

/// Lista lo que escucha dentro de una distro de WSL (`ss -Hltnp` + `/proc/<pid>/cwd`).
/// Solo ve procesos del usuario de WSL (Docker y servicios del sistema van por otro lado).
pub fn scan_wsl_listeners(distro: &str) -> Vec<WslListener> {
    let wsl = |args: &[String]| {
        hidden_command("wsl.exe")
            .args(["-d", distro, "--"])
            .args(args)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
    };
    let Some(ss) = wsl(&["ss".into(), "-Hltnp".into()]) else {
        return Vec::new();
    };
    let sockets = parse_ss_listeners(&ss);
    if sockets.is_empty() {
        return Vec::new();
    }

    let pids: HashSet<u32> = sockets.iter().map(|(_, _, pid)| *pid).collect();
    let mut stat_args = vec!["stat".to_string(), "-c".to_string(), "%N".to_string()];
    stat_args.extend(pids.iter().map(|pid| format!("/proc/{pid}/cwd")));
    let cwds = parse_proc_cwds(&wsl(&stat_args).unwrap_or_default());

    let mut seen = HashSet::new();
    sockets
        .into_iter()
        .filter(|(port, _, _)| seen.insert(*port))
        .filter_map(|(port, process, pid)| {
            Some(WslListener {
                port,
                process,
                cwd: cwds.get(&pid)?.clone(),
            })
        })
        .collect()
}

/// `LISTEN 0 5 0.0.0.0:3000 0.0.0.0:* users:(("ruby",pid=123,fd=5))` -> (3000, "ruby", 123)
fn parse_ss_listeners(raw: &str) -> Vec<(u16, String, u32)> {
    raw.lines()
        .filter_map(|line| {
            let port = line.split_whitespace().nth(3)?.rsplit(':').next()?.parse().ok()?;
            let users = line.split_once("users:((\"")?.1;
            let name = users.split('"').next()?.to_string();
            let pid = users.split_once("pid=")?.1.split(|c: char| !c.is_ascii_digit()).next()?;
            Some((port, name, pid.parse().ok()?))
        })
        .collect()
}

/// `'/proc/123/cwd' -> '/home/x/app'` -> {123: "/home/x/app"}
fn parse_proc_cwds(raw: &str) -> HashMap<u32, String> {
    raw.lines()
        .filter_map(|line| {
            let (link, target) = line.split_once(" -> ")?;
            let pid = link.trim_matches('\'').strip_prefix("/proc/")?.strip_suffix("/cwd")?;
            Some((pid.parse().ok()?, target.trim_matches('\'').to_string()))
        })
        .collect()
}

/// Ocupante de un puerto dentro de WSL: ahí escuchan Docker y los servers de proyectos WSL,
/// que no aparecen en los sockets de Windows (y `docker` no existe del lado Windows).
pub fn find_wsl_port_occupant(distro: &str, port: u16) -> Option<ExternalPortOccupant> {
    let wsl = |args: &[&str]| {
        hidden_command("wsl.exe")
            .args(["-d", distro, "--"])
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
    };
    let listening = wsl(&["ss", "-Hltnp", &format!("sport = :{port}")])?;
    let line = listening.lines().find(|l| !l.trim().is_empty())?;
    let docker_container = wsl(&[
        "docker",
        "ps",
        "--filter",
        &format!("publish={port}"),
        "--format",
        "{{.Names}}",
    ])
    .and_then(|out| out.lines().map(str::trim).find(|l| !l.is_empty()).map(str::to_string));
    // `users:(("puma",pid=123,fd=5))` solo aparece si el proceso es del mismo usuario
    let process_name = match &docker_container {
        Some(_) => "docker".to_string(),
        None => line
            .split("((\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .unwrap_or("proceso en WSL")
            .to_string(),
    };

    Some(ExternalPortOccupant {
        port,
        pid: None,
        process_name,
        docker_container,
        restart_policy: None,
        wsl_distro: Some(distro.to_string()),
    })
}

/// Consulta si algún contenedor Docker en ejecución publica el puerto indicado y su política de reinicio
fn find_docker_container_on_port(port: u16) -> Option<(String, Option<String>)> {
    let filter = format!("publish={port}");
    let output = hidden_command("docker")
        .args(["ps", "--filter", &filter, "--format", "{{.Names}}"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?
        .to_string();

    let restart_policy = hidden_command("docker")
        .args([
            "inspect",
            "--format",
            "{{.HostConfig.RestartPolicy.Name}}",
            &name,
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty());

    Some((name, restart_policy))
}

/// Extrae el puerto en conflicto desde logs de error típicos de Docker, Go, Node, Ruby o Python
pub fn extract_bind_error_port(text: &str) -> Option<u16> {
    let lower = text.to_lowercase();

    // Patrón Docker: "Bind for 0.0.0.0:5432 failed: port is already allocated"
    if let Some(pos) = lower.rfind("bind for ") {
        let rest = &lower[pos + "bind for ".len()..];
        let segment = rest.split_whitespace().next().unwrap_or("");
        if let Some(port) = parse_trailing_port(segment) {
            return Some(port);
        }
    }

    // Patrón Docker Desktop/OrbStack: "exposing port TCP 0.0.0.0:5432"
    if let Some(pos) = lower.rfind("exposing port tcp ") {
        let rest = &lower[pos + "exposing port tcp ".len()..];
        let segment = rest.split_whitespace().next().unwrap_or("");
        if let Some(port) = parse_trailing_port(segment) {
            return Some(port);
        }
    }

    // Patrón genérico: líneas con "address already in use" / "eaddrinuse" / "port is already allocated"
    for line in lower.lines().rev() {
        if line.contains("address already in use")
            || line.contains("eaddrinuse")
            || line.contains("port is already allocated")
        {
            if let Some(port) = extract_port_from_error_line(line) {
                return Some(port);
            }
        }
    }

    None
}

fn parse_trailing_port(token: &str) -> Option<u16> {
    let cleaned = token
        .trim_matches(|c: char| {
            !c.is_ascii_alphanumeric() && c != ':' && c != '.' && c != '[' && c != ']'
        })
        .trim_end_matches(':');
    let (_, after_colon) = cleaned.rsplit_once(':')?;
    let port: u16 = after_colon.parse().ok()?;
    if port > 0 { Some(port) } else { None }
}

fn extract_port_from_error_line(line: &str) -> Option<u16> {
    for token in line.split_whitespace().rev() {
        if let Some(port) = parse_trailing_port(token) {
            return Some(port);
        }
    }
    None
}

/// Resuelve los puertos de host fijos declarados en `docker compose config --format json`
pub fn list_compose_published_ports(project_path: &str) -> Vec<u16> {
    compose_config_json(project_path)
        .map(|raw| parse_compose_config_ports(&raw))
        .unwrap_or_default()
}

/// Ejecuta `docker compose config --format json` en la carpeta del proyecto (o dentro de WSL)
pub fn compose_config_json(project_path: &str) -> Option<String> {
    let dir = Path::new(project_path);
    let is_wsl = parse_wsl_path(project_path).is_some();
    if !is_wsl && !has_compose_file(dir) {
        return None;
    }

    let output = if let Some(wsl) = parse_wsl_path(project_path) {
        hidden_command("wsl.exe")
            .args([
                "-d",
                &wsl.distro,
                "--cd",
                &wsl.linux_path,
                "--",
                "docker",
                "compose",
                "config",
                "--format",
                "json",
            ])
            .output()
    } else {
        hidden_command("docker")
            .args(["compose", "config", "--format", "json"])
            .current_dir(dir)
            .output()
    }
    .ok()?;

    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).to_string())
}

/// Parsea `docker compose config --format json` extrayendo solo puertos de host fijos (omite efímeros)
pub fn parse_compose_config_ports(raw: &str) -> Vec<u16> {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let Some(services) = json.get("services").and_then(|s| s.as_object()) else {
        return Vec::new();
    };

    let mut ports = Vec::new();
    let mut seen = HashSet::new();
    for service in services.values() {
        let Some(port_entries) = service.get("ports").and_then(|p| p.as_array()) else {
            continue;
        };
        for entry in port_entries {
            let published = match entry.get("published") {
                Some(serde_json::Value::String(s)) => s.trim().parse::<u16>().ok(),
                Some(serde_json::Value::Number(n)) => n.as_u64().and_then(|v| u16::try_from(v).ok()),
                _ => None,
            };
            if let Some(p) = published {
                if p > 0 && seen.insert(p) {
                    ports.push(p);
                }
            }
        }
    }

    ports
}

/// Infiere el puerto web efectivo desde los puertos activos (cubre .env y puertos efímeros Docker)
pub fn infer_effective_web_port(project: &ProjectConfig, ports: &[PortInfo]) -> Option<u16> {
    if ports.is_empty() {
        return None;
    }

    // 1. Si el puerto configurado está activo, lo conservamos
    if let Some(configured) = project.web_port {
        if ports.iter().any(|p| p.port == configured) {
            return Some(configured);
        }
    }

    let web_names = ["app", "web", "frontend", "server", "api", "rails", "client", "ui"];
    let db_names = [
        "postgres",
        "postgresql",
        "mysql",
        "mariadb",
        "redis",
        "mongo",
        "mongodb",
        "elasticsearch",
        "opensearch",
        "rabbitmq",
        "kafka",
        "mailhog",
        "mailpit",
        "db",
        "database",
    ];

    let is_db = |service: &str| {
        let s = service.to_lowercase();
        db_names.iter().any(|name| s.contains(name))
    };

    // 2. Priorizar servicios Docker con nombre web típico (ej. app -> 3010 o efímero 32771)
    for p in ports {
        if p.source == PortSource::Docker {
            let s = p.service.to_lowercase();
            if web_names.iter().any(|name| s == *name || s.contains(name)) && !is_db(&s) {
                return Some(p.port);
            }
        }
    }

    // 3. Priorizar puertos web conocidos que no sean de DB/cache
    let preferred = [3000, 3001, 3010, 5173, 8000, 8080, 4000, 4200];
    for candidate in preferred {
        if ports.iter().any(|p| p.port == candidate && !is_db(&p.service)) {
            return Some(candidate);
        }
    }

    // 4. Primer puerto que no sea de DB/cache
    ports
        .iter()
        .find(|p| !is_db(&p.service))
        .map(|p| p.port)
}

/// Inspecciona sockets TCP en estado LISTEN pertenecientes al PID raíz o sus hijos
fn scan_local_tree_ports(root_pid: u32) -> Vec<PortInfo> {
    let mut sys = System::new_all();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let root = Pid::from_u32(root_pid);
    let mut pids: HashSet<u32> = HashSet::new();
    pids.insert(root_pid);
    for child in collect_descendants(&sys, root) {
        pids.insert(child.as_u32());
    }

    let af_flags = AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6;
    let proto_flags = ProtocolFlags::TCP;

    let Ok(sockets) = get_sockets_info(af_flags, proto_flags) else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for sock in sockets {
        let ProtocolSocketInfo::Tcp(tcp) = sock.protocol_socket_info else {
            continue;
        };
        if tcp.state != TcpState::Listen {
            continue;
        }
        if let Some(matched_pid) = sock
            .associated_pids
            .iter()
            .copied()
            .find(|p| pids.contains(p))
        {
            let proc_name = sys
                .process(Pid::from_u32(matched_pid))
                .map(|p| p.name().to_string_lossy().to_string())
                .unwrap_or_else(|| "local".to_string());

            result.push(PortInfo {
                port: tcp.local_port,
                service: proc_name,
                source: PortSource::Local,
                conflict: false,
            });
        }
    }

    result
}

fn has_compose_file(dir: &Path) -> bool {
    dir.join("docker-compose.yml").exists()
        || dir.join("docker-compose.yaml").exists()
        || dir.join("compose.yml").exists()
        || dir.join("compose.yaml").exists()
}

/// Busca el siguiente puerto TCP disponible a partir de `base_port + 1`
pub fn find_next_available_port(base_port: u16, reserved_ports: &HashSet<u16>) -> Option<u16> {
    let start = base_port.saturating_add(1);
    let end = base_port.saturating_add(200);

    for candidate in start..=end {
        if candidate == 0 || reserved_ports.contains(&candidate) {
            continue;
        }
        if is_port_free(candidate) {
            return Some(candidate);
        }
    }
    None
}

pub fn is_port_free(port: u16) -> bool {
    let v4_ok = TcpListener::bind(("127.0.0.1", port)).is_ok();
    if !v4_ok {
        return false;
    }
    // En sistemas con IPv6 habilitado, verificamos también [::1]
    match TcpListener::bind(("::1", port)) {
        Ok(_) => true,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => false,
        Err(_) => true,
    }
}

/// Ejecuta `docker compose ps --format json` en la carpeta del proyecto (o dentro de WSL)
pub fn scan_docker_compose_ports(project_path: &str, dir: &Path) -> Vec<PortInfo> {
    let output_res = if let Some(wsl) = parse_wsl_path(project_path) {
        hidden_command("wsl.exe")
            .args([
                "-d",
                &wsl.distro,
                "--cd",
                &wsl.linux_path,
                "--",
                "docker",
                "compose",
                "ps",
                "-a",
                "--status",
                "running",
                "--format",
                "json",
            ])
            .output()
    } else {
        // `-a --status running`: incluye contenedores one-off de `docker compose run`
        hidden_command("docker")
            .args(["compose", "ps", "-a", "--status", "running", "--format", "json"])
            .current_dir(dir)
            .output()
    };

    let Ok(output) = output_res else {
        return Vec::new();
    };

    if !output.status.success() {
        return Vec::new();
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_docker_compose_ps_json(&stdout)
}

/// Parsea la salida NDJSON o JSON array de `docker compose ps --format json`
pub fn parse_docker_compose_ps_json(raw: &str) -> Vec<PortInfo> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let entries: Vec<DockerPsEntry> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).unwrap_or_default()
    } else {
        trimmed
            .lines()
            .filter_map(|line| serde_json::from_str::<DockerPsEntry>(line.trim()).ok())
            .collect()
    };

    let mut ports = Vec::new();
    for entry in entries {
        if !entry.state.is_empty() && entry.state.to_lowercase() != "running" {
            continue;
        }
        let service_name = if !entry.service.is_empty() {
            entry.service
        } else if !entry.name.is_empty() {
            entry.name
        } else {
            "docker".to_string()
        };

        if let Some(publishers) = entry.publishers {
            let mut seen = HashSet::new();
            for pub_port in publishers {
                if pub_port.published_port > 0 && seen.insert(pub_port.published_port) {
                    ports.push(PortInfo {
                        port: pub_port.published_port,
                        service: service_name.clone(),
                        source: PortSource::Docker,
                        conflict: false,
                    });
                }
            }
        }
    }

    ports
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsea_listeners_de_wsl_con_pid_y_cwd() {
        let ss = "LISTEN 0 1024 0.0.0.0:3000 0.0.0.0:* users:((\"ruby\",pid=123,fd=5))\n\
                  LISTEN 0 4096 0.0.0.0:5432 0.0.0.0:*\n\
                  LISTEN 0 511 [::]:8080 [::]:* users:((\"node\",pid=77,fd=20),(\"node\",pid=78,fd=20))\n";
        assert_eq!(
            parse_ss_listeners(ss),
            vec![(3000, "ruby".to_string(), 123), (8080, "node".to_string(), 77)]
        );

        let stat = "'/proc/123/cwd' -> '/home/jp/dev/app'\n'/proc/1/cwd'\n";
        let cwds = parse_proc_cwds(stat);
        assert_eq!(cwds.get(&123).map(String::as_str), Some("/home/jp/dev/app"));
        assert_eq!(cwds.len(), 1);
    }

    #[test]
    fn asigna_puertos_de_wsl_por_carpeta_del_proyecto() {
        let project = ProjectConfig {
            id: "p".into(),
            name: "App".into(),
            slug: "app".into(),
            path: r"\\wsl.localhost\Ubuntu\home\jp\dev\app".into(),
            command: "x".into(),
            build_command: None,
            web_port: Some(3000),
            stack: Vec::new(),
            position: crate::models::Position { x: 0.0, y: 0.0 },
            extra_terminals: Vec::new(),
        };
        let listeners = HashMap::from([(
            "Ubuntu".to_string(),
            vec![
                WslListener { port: 3000, process: "ruby".into(), cwd: "/home/jp/dev/app".into() },
                WslListener { port: 3035, process: "node".into(), cwd: "/home/jp/dev/app/client".into() },
                WslListener { port: 4000, process: "ruby".into(), cwd: "/home/jp/dev/app-otro".into() },
            ],
        )]);
        let ports: Vec<u16> = scan_project_ports(&project, None, &listeners).iter().map(|p| p.port).collect();
        assert_eq!(ports, vec![3000, 3035]);
    }

    #[test]
    fn parsea_ndjson_de_docker_compose_ps() {
        let sample = r#"
{"Service":"web","State":"running","Publishers":[{"PublishedPort":3000}]}
{"Service":"db","State":"running","Publishers":[{"PublishedPort":5432},{"PublishedPort":5432}]}
{"Service":"worker","State":"exited","Publishers":[{"PublishedPort":9999}]}
"#;
        let parsed = parse_docker_compose_ps_json(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].service, "web");
        assert_eq!(parsed[0].port, 3000);
        assert_eq!(parsed[1].service, "db");
        assert_eq!(parsed[1].port, 5432);
    }

    #[test]
    fn detecta_conflictos_de_puertos_entre_proyectos() {
        let mut map = HashMap::new();
        map.insert(
            "p1".to_string(),
            vec![PortInfo {
                port: 3000,
                service: "web".into(),
                source: PortSource::Local,
                conflict: false,
            }],
        );
        map.insert(
            "p2".to_string(),
            vec![
                PortInfo {
                    port: 3000,
                    service: "node".into(),
                    source: PortSource::Local,
                    conflict: false,
                },
                PortInfo {
                    port: 5432,
                    service: "db".into(),
                    source: PortSource::Docker,
                    conflict: false,
                },
            ],
        );

        mark_port_conflicts(&mut map);
        assert!(map["p1"][0].conflict);
        assert!(map["p2"][0].conflict);
        assert!(!map["p2"][1].conflict);
    }

    #[test]
    fn busca_siguiente_puerto_disponible_saltando_ocupados() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let occupied = listener.local_addr().unwrap().port();

        let mut reserved = HashSet::new();
        reserved.insert(occupied + 1);

        let next = find_next_available_port(occupied - 1, &reserved).unwrap();
        assert!(next >= occupied + 2);
    }

    #[test]
    fn extrae_puerto_desde_errores_de_bind() {
        assert_eq!(
            extract_bind_error_port(
                "Error response from daemon: Bind for 0.0.0.0:5432 failed: port is already allocated"
            ),
            Some(5432)
        );
        assert_eq!(
            extract_bind_error_port("Error: listen EADDRINUSE: address already in use :::3010"),
            Some(3010)
        );
        assert_eq!(
            extract_bind_error_port("listen tcp :8080: bind: address already in use"),
            Some(8080)
        );
        assert_eq!(
            extract_bind_error_port(
                "ports are not available: exposing port TCP 0.0.0.0:5440 -> 0.0.0.0:0"
            ),
            Some(5440)
        );
        assert_eq!(extract_bind_error_port("All is well"), None);
    }

    #[test]
    fn parsea_compose_config_omitiendo_puertos_efimeros() {
        let sample = r#"{
  "services": {
    "app": {
      "ports": [{"mode":"ingress","target":3000,"published":"3010","protocol":"tcp"}]
    },
    "postgres": {
      "ports": [{"mode":"ingress","target":5432,"published":"5440","protocol":"tcp"}]
    },
    "redis": {
      "ports": [{"mode":"ingress","target":6379,"protocol":"tcp"}]
    }
  }
}"#;
        let parsed = parse_compose_config_ports(sample);
        assert!(parsed.contains(&3010));
        assert!(parsed.contains(&5440));
        assert_eq!(parsed.len(), 2);
    }

    #[test]
    fn infiere_effective_web_port_priorizando_servicio_web_sobre_db() {
        let proj = ProjectConfig {
            id: "p1".into(),
            name: "MCM".into(),
            slug: "mcm".into(),
            path: "/tmp".into(),
            command: "make server".into(),
            build_command: None,
            web_port: Some(3000),
            stack: vec![],
            position: crate::models::Position::default(),
            extra_terminals: vec![],
        };
        let ports = vec![
            PortInfo {
                port: 5440,
                service: "postgres".into(),
                source: PortSource::Docker,
                conflict: false,
            },
            PortInfo {
                port: 3010,
                service: "app".into(),
                source: PortSource::Docker,
                conflict: false,
            },
        ];
        assert_eq!(infer_effective_web_port(&proj, &ports), Some(3010));
    }
}
