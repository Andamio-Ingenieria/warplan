//! Arranque de proyectos Docker Compose sin tocar el repo: remapea los puertos de host
//! ocupados por otro proceso/proyecto con un override propio (`COMPOSE_FILE`) y expone la
//! lista de servicios para las pestañas de logs por contenedor.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use crate::models::ProjectConfig;
use crate::ports::{compose_config_json, is_port_free, scan_docker_compose_ports};
use crate::wsl::{hidden_command, parse_wsl_path};

const BASE_FILES: [&str; 4] = [
    "compose.yaml",
    "compose.yml",
    "docker-compose.yaml",
    "docker-compose.yml",
];
const OVERRIDE_FILES: [&str; 4] = [
    "compose.override.yaml",
    "compose.override.yml",
    "docker-compose.override.yaml",
    "docker-compose.override.yml",
];

/// Resultado de preparar un proyecto Compose antes de iniciarlo
#[derive(Debug, Default)]
pub struct ComposeStart {
    /// Variables a exportar en la shell del proyecto (`COMPOSE_FILE`, `PGPORT`, `REDIS_URL`)
    pub env: Vec<(String, String)>,
    /// Servicios declarados en el compose (una pestaña de logs por cada uno)
    pub services: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct PortEntry {
    target: u16,
    published: Option<u16>,
    host_ip: Option<String>,
    protocol: String,
}

/// Lee el compose del proyecto y, si algún puerto de host está ocupado, escribe un override
/// en `override_dir` que lo mueve al siguiente libre. Si el proyecto no usa Compose, no hace nada.
pub fn prepare(
    project: &ProjectConfig,
    port_override: Option<u16>,
    override_dir: &Path,
) -> ComposeStart {
    let dir = Path::new(&project.path);
    let Some(base) = BASE_FILES.iter().find(|f| dir.join(f).exists()) else {
        return ComposeStart::default();
    };
    let Some(mut services) = compose_config_json(&project.path).and_then(|raw| parse_services(&raw))
    else {
        return ComposeStart::default();
    };
    let names: Vec<String> = services.keys().cloned().collect();

    // Puertos que ya publica este mismo proyecto (contenedores corriendo): no son conflicto
    let own: HashSet<u16> = scan_docker_compose_ports(&project.path, dir)
        .iter()
        .map(|p| p.port)
        .collect();
    let listening = listening_ports(&project.path);
    let is_busy = |port: u16| match &listening {
        Some(set) => set.contains(&port),
        None => !is_port_free(port),
    };

    let remaps = plan_remaps(&mut services, project.web_port, port_override, &own, is_busy);
    if remaps.is_empty() {
        return ComposeStart {
            env: Vec::new(),
            services: names,
        };
    }

    let override_path = override_dir.join(format!("{}.yml", project.id));
    let written = std::fs::create_dir_all(override_dir)
        .and_then(|_| std::fs::write(&override_path, render_override(&services, &remaps)));
    if written.is_err() {
        return ComposeStart {
            env: Vec::new(),
            services: names,
        };
    }

    let is_wsl = parse_wsl_path(&project.path).is_some();
    let separator = if is_wsl || cfg!(not(windows)) { ":" } else { ";" };
    let mut files = vec![base.to_string()];
    if let Some(local_override) = OVERRIDE_FILES.iter().find(|f| dir.join(f).exists()) {
        files.push(local_override.to_string());
    }
    files.push(if is_wsl {
        windows_to_wsl_path(&override_path)
    } else {
        override_path.to_string_lossy().to_string()
    });

    let mut env = vec![("COMPOSE_FILE".to_string(), files.join(separator))];
    // Apps que corren fuera de Docker (ej. Rails en el host) se conectan al puerto nuevo.
    // ponytail: solo Postgres (PGPORT) y Redis (REDIS_URL, db 0); otros servicios no se reexportan.
    for (_, target, new_port) in &remaps {
        match target {
            5432 => env.push(("PGPORT".to_string(), new_port.to_string())),
            6379 => env.push((
                "REDIS_URL".to_string(),
                format!("redis://localhost:{new_port}/0"),
            )),
            _ => {}
        }
    }

    ComposeStart {
        env,
        services: names,
    }
}

/// Decide qué puertos mover. El puerto web solo cambia si el usuario eligió uno alternativo
/// (diálogo de conflicto); el resto se mueve al siguiente libre si está ocupado por otro.
/// Devuelve (servicio, puerto del contenedor, puerto nuevo) y actualiza `services`.
fn plan_remaps(
    services: &mut BTreeMap<String, Vec<PortEntry>>,
    web_port: Option<u16>,
    port_override: Option<u16>,
    own: &HashSet<u16>,
    is_busy: impl Fn(u16) -> bool,
) -> Vec<(String, u16, u16)> {
    let mut taken: HashSet<u16> = services
        .values()
        .flatten()
        .filter_map(|e| e.published)
        .collect();
    let mut remaps = Vec::new();

    for (name, entries) in services.iter_mut() {
        for entry in entries.iter_mut() {
            let Some(published) = entry.published else {
                continue;
            };
            let new_port = if web_port == Some(published) {
                port_override.filter(|p| *p != published)
            } else if !own.contains(&published) && is_busy(published) {
                (published.saturating_add(1)..=published.saturating_add(200))
                    .find(|p| !taken.contains(p) && !is_busy(*p))
            } else {
                None
            };
            if let Some(new_port) = new_port {
                taken.insert(new_port);
                entry.published = Some(new_port);
                remaps.push((name.clone(), entry.target, new_port));
            }
        }
    }
    remaps
}

/// Parsea `docker compose config --format json` en servicio -> puertos
fn parse_services(raw: &str) -> Option<BTreeMap<String, Vec<PortEntry>>> {
    let json: serde_json::Value = serde_json::from_str(raw).ok()?;
    let services = json.get("services")?.as_object()?;

    Some(
        services
            .iter()
            .map(|(name, svc)| {
                let ports = svc
                    .get("ports")
                    .and_then(|p| p.as_array())
                    .map(|entries| entries.iter().filter_map(parse_port_entry).collect())
                    .unwrap_or_default();
                (name.clone(), ports)
            })
            .collect(),
    )
}

fn parse_port_entry(entry: &serde_json::Value) -> Option<PortEntry> {
    let target = u16::try_from(entry.get("target")?.as_u64()?).ok()?;
    let published = match entry.get("published") {
        Some(serde_json::Value::String(s)) => s.trim().parse::<u16>().ok(),
        Some(serde_json::Value::Number(n)) => n.as_u64().and_then(|v| u16::try_from(v).ok()),
        _ => None,
    }
    .filter(|p| *p > 0);
    Some(PortEntry {
        target,
        published,
        host_ip: entry
            .get("host_ip")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        protocol: entry
            .get("protocol")
            .and_then(|v| v.as_str())
            .unwrap_or("tcp")
            .to_string(),
    })
}

/// Override que reemplaza (`!override`) la lista completa de puertos de cada servicio remapeado
fn render_override(
    services: &BTreeMap<String, Vec<PortEntry>>,
    remaps: &[(String, u16, u16)],
) -> String {
    let touched: HashSet<&str> = remaps.iter().map(|(name, _, _)| name.as_str()).collect();
    let mut yaml = String::from("# Generado por Warplan: puertos remapeados por conflicto\nservices:\n");
    for (name, entries) in services.iter().filter(|(n, _)| touched.contains(n.as_str())) {
        yaml.push_str(&format!("  {name}:\n    ports: !override\n"));
        for e in entries {
            let mapping = match (e.host_ip.as_deref(), e.published) {
                (Some(ip), Some(p)) => format!("{ip}:{p}:{}", e.target),
                (None, Some(p)) => format!("{p}:{}", e.target),
                (_, None) => e.target.to_string(),
            };
            yaml.push_str(&format!("      - \"{mapping}/{}\"\n", e.protocol));
        }
    }
    yaml
}

/// Puertos en escucha dentro de WSL (`ss -Hltn`), donde Docker publica los contenedores.
/// Fuera de WSL devuelve `None` y se usa el chequeo local de bind.
fn listening_ports(project_path: &str) -> Option<HashSet<u16>> {
    wsl_listening_ports(&parse_wsl_path(project_path)?.distro)
}

/// Puertos TCP en escucha dentro de una distro de WSL
pub fn wsl_listening_ports(distro: &str) -> Option<HashSet<u16>> {
    let output = hidden_command("wsl.exe")
        .args(["-d", distro, "--", "ss", "-Hltn"])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| parse_ss_ports(&String::from_utf8_lossy(&output.stdout)))
}

fn parse_ss_ports(raw: &str) -> HashSet<u16> {
    raw.lines()
        .filter_map(|line| line.split_whitespace().nth(3)?.rsplit(':').next()?.parse().ok())
        .collect()
}

/// `C:\Users\x\AppData\...` -> `/mnt/c/Users/x/AppData/...`
// ponytail: asume el automount por defecto de WSL en /mnt.
fn windows_to_wsl_path(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    match raw.split_once(":/") {
        Some((drive, rest)) if drive.len() == 1 => {
            format!("/mnt/{}/{rest}", drive.to_lowercase())
        }
        _ => raw,
    }
}

/// Id estable de la pestaña de logs de un servicio
pub fn container_log_id(project_id: &str, service: &str) -> String {
    format!("logs:{project_id}:{service}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"{"services":{
        "app":{"ports":[{"target":3000,"published":"3000","protocol":"tcp"}]},
        "postgres":{"ports":[{"target":5432,"published":"5432","protocol":"tcp"}]},
        "redis":{"ports":[{"target":6379,"published":"6379","host_ip":"127.0.0.1","protocol":"tcp"}]},
        "worker":{}
    }}"#;

    #[test]
    fn remapea_solo_puertos_ocupados_por_otros() {
        let mut services = parse_services(CONFIG).unwrap();
        let busy: HashSet<u16> = [5432, 5433, 6379].into();
        let own: HashSet<u16> = [6379].into();
        let remaps = plan_remaps(&mut services, Some(3000), None, &own, |p| busy.contains(&p));

        // 5432 ocupado -> 5433 también -> 5434; redis es del propio proyecto; web sin override
        assert_eq!(remaps, vec![("postgres".to_string(), 5432, 5434)]);
        let yaml = render_override(&services, &remaps);
        assert!(yaml.contains("  postgres:\n    ports: !override\n      - \"5434:5432/tcp\"\n"));
        assert!(!yaml.contains("redis"));
    }

    #[test]
    fn puerto_web_usa_el_override_elegido() {
        let mut services = parse_services(CONFIG).unwrap();
        let remaps = plan_remaps(&mut services, Some(3000), Some(3001), &HashSet::new(), |_| false);
        assert_eq!(remaps, vec![("app".to_string(), 3000, 3001)]);
    }

    #[test]
    fn conserva_host_ip_y_parsea_ss() {
        let mut services = parse_services(CONFIG).unwrap();
        let remaps = plan_remaps(&mut services, None, None, &HashSet::new(), |p| p == 6379);
        assert!(render_override(&services, &remaps).contains("\"127.0.0.1:6380:6379/tcp\""));

        let ss = "LISTEN 0 4096 0.0.0.0:5432 0.0.0.0:*\nLISTEN 0 244 127.0.0.1:5433 0.0.0.0:*\nLISTEN 0 4096 [::]:6379 [::]:*\n";
        assert_eq!(parse_ss_ports(ss), [5432, 5433, 6379].into());
        assert_eq!(
            windows_to_wsl_path(Path::new(r"C:\Users\jp\AppData\Roaming\warplan\x.yml")),
            "/mnt/c/Users/jp/AppData/Roaming/warplan/x.yml"
        );
    }
}
