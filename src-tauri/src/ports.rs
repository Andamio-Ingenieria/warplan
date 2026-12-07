use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;

use netstat2::{
    get_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, TcpState,
};
use serde::Deserialize;
use sysinfo::{Pid, System};

use crate::models::{ExternalPortOccupant, PortInfo, PortSource, ProjectConfig};
use crate::process::collect_descendants;
use crate::wsl::parse_wsl_path;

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
pub fn scan_project_ports(project: &ProjectConfig, root_pid: Option<u32>) -> Vec<PortInfo> {
    let mut found: BTreeMap<u16, PortInfo> = BTreeMap::new();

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

    let docker_container = find_docker_container_on_port(port);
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
    })
}

/// Consulta si algún contenedor Docker en ejecución publica el puerto indicado
fn find_docker_container_on_port(port: u16) -> Option<String> {
    let filter = format!("publish={port}");
    let output = Command::new("docker")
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
    Some(name)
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

fn is_port_free(port: u16) -> bool {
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
fn scan_docker_compose_ports(project_path: &str, dir: &Path) -> Vec<PortInfo> {
    let output_res = if let Some(wsl) = parse_wsl_path(project_path) {
        Command::new("wsl.exe")
            .args([
                "-d",
                &wsl.distro,
                "--cd",
                &wsl.linux_path,
                "--",
                "docker",
                "compose",
                "ps",
                "--format",
                "json",
            ])
            .output()
    } else {
        Command::new("docker")
            .args(["compose", "ps", "--format", "json"])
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
}
