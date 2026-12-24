use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::models::DetectedProjectInfo;
use crate::wsl::parse_wsl_path;

/// Convierte un nombre de carpeta o proyecto en un slug válido para subdominio *.localhost
pub fn slugify(input: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;

    for ch in input.chars().flat_map(|c| c.to_lowercase()) {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }

    let trimmed = slug.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "proyecto".to_string()
    } else {
        trimmed
    }
}

/// Inspecciona una carpeta local para inferir stack tecnológico, comando sugerido y puerto probable
pub fn detect_project(path: &Path) -> DetectedProjectInfo {
    let folder_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("proyecto");

    let suggested_name = folder_name.to_string();
    let suggested_slug = slugify(folder_name);

    let mut stack: Vec<String> = Vec::new();
    let mut suggested_command: Option<String> = None;
    let mut suggested_build_command: Option<String> = None;
    let mut suggested_port: Option<u16> = None;

    // 1. Revisar Makefile (prioridad al patrón make server / make up)
    let makefile_path = path.join("Makefile");
    if makefile_path.exists() {
        if let Ok(content) = fs::read_to_string(&makefile_path) {
            if has_make_target(&content, "server") {
                suggested_command = Some("make server".to_string());
            } else if has_make_target(&content, "up") {
                suggested_command = Some("make up".to_string());
            } else if has_make_target(&content, "dev") {
                suggested_command = Some("make dev".to_string());
            }

            if has_make_target(&content, "build") {
                suggested_build_command = Some("make build".to_string());
            }
        }
        push_unique(&mut stack, "Make");
    }

    // 2. Revisar Docker Compose
    let compose_files = [
        "docker-compose.yml",
        "docker-compose.yaml",
        "compose.yml",
        "compose.yaml",
    ];
    let compose_path = compose_files
        .iter()
        .map(|name| path.join(name))
        .find(|p| p.exists());

    if let Some(compose_file) = compose_path {
        push_unique(&mut stack, "Docker");
        if suggested_command.is_none() {
            suggested_command = Some("docker compose up".to_string());
        }
        if let Ok(content) = fs::read_to_string(&compose_file) {
            if suggested_build_command.is_none() && has_compose_build(&content) {
                suggested_build_command = Some("docker compose build".to_string());
            }
            let env_vars = load_dotenv_vars(path);
            if let Some(port) = detect_compose_web_port(&content, &env_vars) {
                suggested_port.get_or_insert(port);
            }
        }
    }

    // 3. Revisar Ruby / Rails (Gemfile)
    let gemfile_path = path.join("Gemfile");
    if gemfile_path.exists() {
        let content = fs::read_to_string(&gemfile_path).unwrap_or_default();
        if content.contains("rails") {
            push_unique(&mut stack, "Rails");
            suggested_port.get_or_insert(3000);
            if suggested_command.is_none() {
                suggested_command = Some("bundle exec rails s".to_string());
            }
        } else {
            push_unique(&mut stack, "Ruby");
        }
    }

    // 4. Revisar Python (pyproject.toml / manage.py / requirements.txt)
    if path.join("manage.py").exists() {
        push_unique(&mut stack, "Django");
        suggested_port.get_or_insert(8000);
        if suggested_command.is_none() {
            suggested_command = Some("python manage.py runserver".to_string());
        }
    } else if path.join("pyproject.toml").exists() || path.join("requirements.txt").exists() {
        push_unique(&mut stack, "Python");
        suggested_port.get_or_insert(8000);
    }

    // 5. Revisar Node.js / Frontend (package.json)
    let pkg_path = path.join("package.json");
    if pkg_path.exists() {
        if let Ok(content) = fs::read_to_string(&pkg_path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                let deps = collect_json_keys(&json, &["dependencies", "devDependencies"]);
                if deps.iter().any(|d| d == "next") {
                    push_unique(&mut stack, "Next.js");
                    suggested_port.get_or_insert(3000);
                } else if deps.iter().any(|d| d == "vite") {
                    push_unique(&mut stack, "Vite");
                    suggested_port.get_or_insert(5173);
                } else if deps.iter().any(|d| d == "react") {
                    push_unique(&mut stack, "React");
                    suggested_port.get_or_insert(3000);
                } else {
                    push_unique(&mut stack, "Node.js");
                    suggested_port.get_or_insert(3000);
                }

                if suggested_command.is_none() {
                    if json.get("scripts").and_then(|s| s.get("dev")).is_some() {
                        suggested_command = Some("npm run dev".to_string());
                    } else if json.get("scripts").and_then(|s| s.get("start")).is_some() {
                        suggested_command = Some("npm start".to_string());
                    }
                }

                if suggested_build_command.is_none()
                    && json.get("scripts").and_then(|s| s.get("build")).is_some()
                {
                    suggested_build_command = Some(detect_node_build_command(path));
                }
            } else {
                push_unique(&mut stack, "Node.js");
            }
        }
    }

    // 6. Revisar Rust (Cargo.toml)
    if path.join("Cargo.toml").exists() {
        push_unique(&mut stack, "Rust");
        if suggested_command.is_none() {
            suggested_command = Some("cargo run".to_string());
        }
        if suggested_build_command.is_none() {
            suggested_build_command = Some("cargo build".to_string());
        }
    }

    // 7. Revisar Go (go.mod)
    if path.join("go.mod").exists() {
        push_unique(&mut stack, "Go");
        suggested_port.get_or_insert(8080);
        if suggested_command.is_none() {
            suggested_command = Some("go run .".to_string());
        }
        if suggested_build_command.is_none() {
            suggested_build_command = Some("go build ./...".to_string());
        }
    }

    if stack.is_empty() {
        stack.push("Custom".to_string());
    }

    if let Some(raw_path) = path.to_str() {
        if parse_wsl_path(raw_path).is_some() {
            push_unique(&mut stack, "WSL");
        }
    }

    DetectedProjectInfo {
        suggested_name,
        suggested_slug,
        suggested_command: suggested_command.unwrap_or_else(|| "npm run dev".to_string()),
        suggested_build_command,
        stack,
        suggested_port,
    }
}

fn has_make_target(makefile: &str, target: &str) -> bool {
    let prefix = format!("{target}:");
    makefile
        .lines()
        .any(|line| line.trim_start().starts_with(&prefix))
}

fn has_compose_build(compose: &str) -> bool {
    compose.lines().any(|line| {
        let trimmed = line.trim_start();
        !trimmed.starts_with('#') && trimmed.starts_with("build:")
    })
}

/// Lee variables simples KEY=VALUE desde `.env` (si existe) para resolver puertos parametrizados
fn load_dotenv_vars(dir: &Path) -> HashMap<String, String> {
    let mut vars = HashMap::new();
    let Ok(content) = fs::read_to_string(dir.join(".env")) else {
        return vars;
    };
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let cleaned = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        if let Some((key, val)) = cleaned.split_once('=') {
            let k = key.trim();
            let v = val.trim().trim_matches('"').trim_matches('\'');
            if !k.is_empty() {
                vars.insert(k.to_string(), v.to_string());
            }
        }
    }
    vars
}

/// Resuelve expresiones tipo `${APP_PORT:-3000}` o `${APP_PORT}` usando `.env` y valor por defecto
fn resolve_compose_vars(input: &str, env_vars: &HashMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = input;

    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let expr = &after[..end];
        let (var_name, default_val) = if let Some((k, d)) = expr.split_once(":-") {
            (k.trim(), Some(d.trim()))
        } else if let Some((k, d)) = expr.split_once('-') {
            (k.trim(), Some(d.trim()))
        } else {
            (expr.trim(), None)
        };

        if let Some(val) = env_vars.get(var_name).filter(|v| !v.is_empty()) {
            out.push_str(val);
        } else if let Some(def) = default_val {
            out.push_str(def);
        }
        rest = &after[end + 1..];
    }

    out.push_str(rest);
    out
}

/// Extrae el puerto web fijo publicado por Docker Compose (omite servicios de DB/cache y puertos efímeros)
fn detect_compose_web_port(compose: &str, env_vars: &HashMap<String, String>) -> Option<u16> {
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
        "db",
        "database",
    ];
    let mut current_service = String::new();
    let mut in_services = false;
    let mut in_ports = false;
    let mut service_indent: Option<usize> = None;
    let mut fallback: Option<u16> = None;

    for raw_line in compose.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw_line.len() - raw_line.trim_start().len();

        if indent == 0 {
            in_services = trimmed == "services:";
            in_ports = false;
            service_indent = None;
            continue;
        }
        if !in_services {
            continue;
        }

        if service_indent.is_none() || indent == service_indent.unwrap() {
            if let Some(name) = trimmed.strip_suffix(':') {
                service_indent = Some(indent);
                current_service = name.trim().to_lowercase();
                in_ports = false;
                continue;
            }
        }

        if trimmed == "ports:" {
            in_ports = true;
            continue;
        }

        if in_ports && trimmed.starts_with('-') {
            let spec = trimmed
                .trim_start_matches('-')
                .trim()
                .trim_matches('"')
                .trim_matches('\'');
            let resolved = resolve_compose_vars(spec, env_vars);
            // Ignorar puertos efímeros (sin ':' de host:contenedor)
            let Some((host_part, _container_part)) = resolved.rsplit_once(':') else {
                continue;
            };
            let host_port_str = host_part.rsplit(':').next().unwrap_or(host_part).trim();
            let Ok(port) = host_port_str.parse::<u16>() else {
                continue;
            };
            if port == 0 {
                continue;
            }

            let is_db = db_names.iter().any(|name| current_service.contains(name));
            if is_db {
                continue;
            }
            if ["app", "web", "frontend", "server", "api"]
                .iter()
                .any(|name| current_service.contains(name))
            {
                return Some(port);
            }
            fallback.get_or_insert(port);
        } else if in_ports && !trimmed.starts_with('-') {
            in_ports = false;
        }
    }

    fallback
}

fn detect_node_build_command(path: &Path) -> String {
    if path.join("pnpm-lock.yaml").exists() {
        "pnpm run build".to_string()
    } else if path.join("yarn.lock").exists() {
        "yarn build".to_string()
    } else if path.join("bun.lockb").exists() || path.join("bun.lock").exists() {
        "bun run build".to_string()
    } else {
        "npm run build".to_string()
    }
}

fn push_unique(list: &mut Vec<String>, item: &str) {
    if !list.iter().any(|existing| existing == item) {
        list.push(item.to_string());
    }
}

fn collect_json_keys(json: &serde_json::Value, sections: &[&str]) -> Vec<String> {
    let mut keys = Vec::new();
    for section in sections {
        if let Some(obj) = json.get(*section).and_then(|v| v.as_object()) {
            keys.extend(obj.keys().cloned());
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn slugify_normaliza_espacios_y_mayusculas() {
        assert_eq!(slugify("MCM Industrial_v2"), "mcm-industrial-v2");
        assert_eq!(slugify("___"), "proyecto");
    }

    #[test]
    fn detecta_makefile_server_y_docker_rails() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("Makefile"), "server:\n\tdocker compose up\n").unwrap();
        fs::write(dir.path().join("docker-compose.yml"), "services:\n  app:\n").unwrap();
        fs::write(dir.path().join("Gemfile"), "gem 'rails'\n").unwrap();

        let info = detect_project(dir.path());
        assert_eq!(info.suggested_command, "make server");
        assert!(info.stack.contains(&"Docker".to_string()));
        assert!(info.stack.contains(&"Rails".to_string()));
        assert_eq!(info.suggested_port, Some(3000));
    }

    #[test]
    fn detecta_proyecto_vite_sin_makefile() {
        let dir = tempdir().unwrap();
        fs::write(
            dir.path().join("package.json"),
            r#"{"scripts":{"dev":"vite"},"devDependencies":{"vite":"^6.0.0"}}"#,
        )
        .unwrap();

        let info = detect_project(dir.path());
        assert_eq!(info.suggested_command, "npm run dev");
        assert_eq!(info.suggested_build_command, None);
        assert!(info.stack.contains(&"Vite".to_string()));
        assert_eq!(info.suggested_port, Some(5173));
    }

    #[test]
    fn detecta_build_cuando_aplica_y_none_cuando_no() {
        // Caso 1: Makefile con target build
        let dir_make = tempdir().unwrap();
        fs::write(
            dir_make.path().join("Makefile"),
            "server:\n\tgo run .\nbuild:\n\tgo build .\n",
        )
        .unwrap();
        assert_eq!(
            detect_project(dir_make.path()).suggested_build_command.as_deref(),
            Some("make build")
        );

        // Caso 2: Docker Compose solo con image (sin build:) -> None
        let dir_img = tempdir().unwrap();
        fs::write(
            dir_img.path().join("docker-compose.yml"),
            "services:\n  db:\n    image: postgres:16\n",
        )
        .unwrap();
        assert_eq!(detect_project(dir_img.path()).suggested_build_command, None);

        // Caso 3: Docker Compose con build: -> docker compose build
        let dir_compose_build = tempdir().unwrap();
        fs::write(
            dir_compose_build.path().join("compose.yml"),
            "services:\n  app:\n    build: .\n",
        )
        .unwrap();
        assert_eq!(
            detect_project(dir_compose_build.path())
                .suggested_build_command
                .as_deref(),
            Some("docker compose build")
        );

        // Caso 4: package.json con script build y pnpm-lock.yaml
        let dir_node = tempdir().unwrap();
        fs::write(
            dir_node.path().join("package.json"),
            r#"{"scripts":{"dev":"vite","build":"vite build"}}"#,
        )
        .unwrap();
        fs::write(dir_node.path().join("pnpm-lock.yaml"), "").unwrap();
        assert_eq!(
            detect_project(dir_node.path()).suggested_build_command.as_deref(),
            Some("pnpm run build")
        );

        // Caso 5: Rails sin Makefile ni compose -> None
        let dir_rails = tempdir().unwrap();
        fs::write(dir_rails.path().join("Gemfile"), "gem 'rails'\n").unwrap();
        assert_eq!(detect_project(dir_rails.path()).suggested_build_command, None);
    }

    #[test]
    fn resuelve_puerto_compose_desde_dotenv_y_omite_db_y_efimeros() {
        let dir = tempdir().unwrap();
        fs::write(
            dir.path().join("docker-compose.yml"),
            r#"services:
  postgres:
    ports:
      - "${POSTGRES_PORT:-5432}:5432"
  redis:
    ports:
      - "6379"
  app:
    build: .
    ports:
      - "${APP_PORT:-3000}:3000"
"#,
        )
        .unwrap();
        fs::write(dir.path().join(".env"), "APP_PORT=3010\nPOSTGRES_PORT=5440\n").unwrap();

        let info = detect_project(dir.path());
        assert_eq!(info.suggested_port, Some(3010));
    }
}
