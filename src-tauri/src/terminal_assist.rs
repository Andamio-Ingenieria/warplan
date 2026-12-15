use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::CompletionItem;

const MAX_PROJECT_HISTORY: usize = 500;

/// Calcula la ruta del archivo de historial por proyecto junto a `warplan.json`
pub fn default_history_path(store_path: &Path) -> PathBuf {
    store_path.with_file_name("terminal-history.json")
}

/// Parsea `.zsh_history` soportando formato extendido (`: ts:0;cmd`) y continuaciones multilínea (`\`)
pub fn parse_zsh_history_bytes(bytes: &[u8]) -> Vec<String> {
    let raw = String::from_utf8_lossy(bytes);
    let mut entries = Vec::new();
    let mut current = String::new();
    let mut continuing = false;

    for line in raw.lines() {
        if continuing {
            if let Some(stripped) = line.strip_suffix('\\') {
                current.push('\n');
                current.push_str(stripped);
            } else {
                current.push('\n');
                current.push_str(line);
                let trimmed = current.trim().to_string();
                if !trimmed.is_empty() {
                    entries.push(trimmed);
                }
                current.clear();
                continuing = false;
            }
            continue;
        }

        let cmd_part = if line.starts_with(": ") {
            if let Some(semi_idx) = line.find(';') {
                &line[semi_idx + 1..]
            } else {
                line
            }
        } else {
            line
        };

        if let Some(stripped) = cmd_part.strip_suffix('\\') {
            current = stripped.to_string();
            continuing = true;
        } else {
            let trimmed = cmd_part.trim().to_string();
            if !trimmed.is_empty() {
                entries.push(trimmed);
            }
        }
    }

    if continuing && !current.trim().is_empty() {
        entries.push(current.trim().to_string());
    }

    entries
}

/// Parsea `.bash_history` ignorando marcas de tiempo `#1700000000`
pub fn parse_bash_history_bytes(bytes: &[u8]) -> Vec<String> {
    let raw = String::from_utf8_lossy(bytes);
    raw.lines()
        .filter(|line| !line.starts_with('#'))
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// Lee el historial de la shell del sistema operativo (más reciente primero)
fn read_os_shell_history() -> Vec<String> {
    let mut collected = Vec::new();

    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        let zsh_path = home.join(".zsh_history");
        if let Ok(bytes) = fs::read(&zsh_path) {
            let mut parsed = parse_zsh_history_bytes(&bytes);
            parsed.reverse();
            collected.extend(parsed);
        }

        let bash_path = home.join(".bash_history");
        if let Ok(bytes) = fs::read(&bash_path) {
            let mut parsed = parse_bash_history_bytes(&bytes);
            parsed.reverse();
            collected.extend(parsed);
        }
    }

    #[cfg(windows)]
    if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
        let ps_history = appdata
            .join("Microsoft")
            .join("Windows")
            .join("PowerShell")
            .join("PSReadLine")
            .join("ConsoleHost_history.txt");
        if let Ok(bytes) = fs::read(&ps_history) {
            let mut parsed = parse_bash_history_bytes(&bytes);
            parsed.reverse();
            collected.extend(parsed);
        }
    }

    collected
}

fn load_project_history_map(history_path: &Path) -> HashMap<String, Vec<String>> {
    let Ok(raw) = fs::read_to_string(history_path) else {
        return HashMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

/// Registra un comando ejecutado en el historial propio del proyecto
pub fn record_project_command(
    history_path: &Path,
    project_id: &str,
    command: &str,
) -> Result<(), String> {
    let cleaned = command.trim();
    if cleaned.is_empty() {
        return Ok(());
    }

    let mut map = load_project_history_map(history_path);
    let list = map.entry(project_id.to_string()).or_default();
    list.retain(|item| item != cleaned);
    list.insert(0, cleaned.to_string());
    list.truncate(MAX_PROJECT_HISTORY);

    if let Some(parent) = history_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Error creando carpeta de historial: {e}"))?;
    }
    let json = serde_json::to_string_pretty(&map)
        .map_err(|e| format!("Error serializando historial: {e}"))?;
    fs::write(history_path, json).map_err(|e| format!("Error guardando historial: {e}"))
}

/// Combina historial del proyecto + historial del sistema operativo (deduplicado, más reciente primero)
pub fn get_merged_history(
    history_path: &Path,
    project_id: &str,
    query: Option<&str>,
    limit: usize,
) -> Vec<String> {
    let map = load_project_history_map(history_path);
    let project_entries = map.get(project_id).cloned().unwrap_or_default();
    let os_entries = read_os_shell_history();

    let filter = query.map(|q| q.trim().to_lowercase()).unwrap_or_default();
    let mut seen = HashSet::new();
    let mut result = Vec::new();

    for entry in project_entries.into_iter().chain(os_entries.into_iter()) {
        if !filter.is_empty() && !entry.to_lowercase().contains(&filter) {
            continue;
        }
        if seen.insert(entry.clone()) {
            result.push(entry);
            if result.len() >= limit {
                break;
            }
        }
    }

    result
}

/// Lee scripts de `package.json` en `cwd`
fn read_package_scripts(cwd: &Path) -> Vec<String> {
    let pkg_path = cwd.join("package.json");
    let Ok(raw) = fs::read_to_string(pkg_path) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return Vec::new();
    };
    let Some(scripts) = json.get("scripts").and_then(|s| s.as_object()) else {
        return Vec::new();
    };
    scripts.keys().cloned().collect()
}

/// Lee targets simples de `Makefile` en `cwd`
fn read_makefile_targets(cwd: &Path) -> Vec<String> {
    let make_path = cwd.join("Makefile");
    let Ok(raw) = fs::read_to_string(make_path) else {
        return Vec::new();
    };
    raw.lines()
        .filter_map(|line| {
            if line.starts_with('\t') || line.starts_with('#') || line.starts_with('.') {
                return None;
            }
            let colon_idx = line.find(':')?;
            if line[colon_idx..].starts_with(":=") {
                return None;
            }
            let target = line[..colon_idx].trim();
            if target.is_empty() || target.contains(' ') || target.contains('$') {
                None
            } else {
                Some(target.to_string())
            }
        })
        .collect()
}

/// Lista archivos y carpetas que coinciden con un prefijo relativo o absoluto
fn complete_paths(cwd: &Path, token: &str, limit: usize) -> Vec<CompletionItem> {
    let (dir_prefix, file_prefix, search_dir) = if let Some(rest) = token.strip_prefix("~/") {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
            return Vec::new();
        };
        let (sub_dir, name_prefix) = match rest.rfind('/') {
            Some(idx) => (&rest[..=idx], &rest[idx + 1..]),
            None => ("", rest),
        };
        (
            format!("~/{sub_dir}"),
            name_prefix.to_string(),
            home.join(sub_dir),
        )
    } else if token.starts_with('/') {
        let (sub_dir, name_prefix) = match token.rfind('/') {
            Some(idx) => (&token[..=idx], &token[idx + 1..]),
            None => ("/", token),
        };
        (
            sub_dir.to_string(),
            name_prefix.to_string(),
            PathBuf::from(sub_dir),
        )
    } else {
        let normalized = token.replace('\\', "/");
        let (sub_dir, name_prefix) = match normalized.rfind('/') {
            Some(idx) => (&normalized[..=idx], &normalized[idx + 1..]),
            None => ("", normalized.as_str()),
        };
        (
            sub_dir.to_string(),
            name_prefix.to_string(),
            cwd.join(sub_dir),
        )
    };

    let Ok(entries) = fs::read_dir(&search_dir) else {
        return Vec::new();
    };

    let show_hidden = file_prefix.starts_with('.');
    let mut dirs = Vec::new();
    let mut files = Vec::new();

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        if !file_prefix.is_empty() && !name.to_lowercase().starts_with(&file_prefix.to_lowercase())
        {
            continue;
        }

        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let value = if is_dir {
            format!("{dir_prefix}{name}/")
        } else {
            format!("{dir_prefix}{name}")
        };
        let item = CompletionItem {
            value,
            label: if is_dir { format!("{name}/") } else { name },
            kind: if is_dir {
                "dir".to_string()
            } else {
                "path".to_string()
            },
            detail: None,
        };
        if is_dir {
            dirs.push(item);
        } else {
            files.push(item);
        }
    }

    dirs.sort_by(|a, b| a.label.cmp(&b.label));
    files.sort_by(|a, b| a.label.cmp(&b.label));
    dirs.into_iter().chain(files).take(limit).collect()
}

/// Lista binarios ejecutables en `$PATH` que comienzan con `prefix`
fn complete_path_commands(prefix: &str, limit: usize) -> Vec<CompletionItem> {
    if prefix.is_empty() {
        return Vec::new();
    }
    let Some(path_var) = std::env::var_os("PATH") else {
        return Vec::new();
    };

    let mut seen = HashSet::new();
    let mut results = Vec::new();
    let lower_prefix = prefix.to_lowercase();

    for dir in std::env::split_paths(&path_var) {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.to_lowercase().starts_with(&lower_prefix) && seen.insert(name.clone()) {
                results.push(CompletionItem {
                    value: name.clone(),
                    label: name,
                    kind: "command".to_string(),
                    detail: Some("PATH".to_string()),
                });
                if results.len() >= limit {
                    return results;
                }
            }
        }
    }

    results
}

/// Calcula sugerencias de autocompletado según el texto actual y la posición del cursor
pub fn complete_input(
    history_path: &Path,
    project_id: &str,
    cwd: &str,
    input: &str,
    cursor_pos: usize,
) -> Vec<CompletionItem> {
    let clamped = cursor_pos.min(input.len());
    let mut safe_idx = clamped;
    while safe_idx > 0 && !input.is_char_boundary(safe_idx) {
        safe_idx -= 1;
    }

    let before_cursor = &input[..safe_idx];
    let current_line = before_cursor
        .rsplit('\n')
        .next()
        .unwrap_or(before_cursor);

    let ends_with_space = current_line.ends_with(char::is_whitespace);
    let mut tokens: Vec<&str> = current_line.split_whitespace().collect();
    let current_token = if ends_with_space {
        ""
    } else {
        tokens.pop().unwrap_or("")
    };

    let cwd_path = Path::new(cwd);
    let mut items = Vec::new();
    let mut seen_values = HashSet::new();

    let is_first_token = tokens.is_empty();
    let looks_like_path = current_token.contains('/') || current_token.contains('\\') || current_token.starts_with('.');

    if is_first_token && !looks_like_path {
        // 1. Coincidencias de historial reciente
        if !current_token.is_empty() {
            let history = get_merged_history(history_path, project_id, Some(current_token), 12);
            for cmd in history {
                if cmd.to_lowercase().starts_with(&current_token.to_lowercase())
                    && seen_values.insert(cmd.clone())
                {
                    items.push(CompletionItem {
                        value: cmd.clone(),
                        label: cmd,
                        kind: "history".to_string(),
                        detail: Some("historial".to_string()),
                    });
                }
            }
        }

        // 2. Scripts del proyecto (npm run / make)
        for script in read_package_scripts(cwd_path) {
            let full = format!("npm run {script}");
            if (current_token.is_empty()
                || full.to_lowercase().starts_with(&current_token.to_lowercase())
                || script.to_lowercase().starts_with(&current_token.to_lowercase()))
                && seen_values.insert(full.clone())
            {
                items.push(CompletionItem {
                    value: full.clone(),
                    label: full,
                    kind: "script".to_string(),
                    detail: Some("package.json".to_string()),
                });
            }
        }
        for target in read_makefile_targets(cwd_path) {
            let full = format!("make {target}");
            if (current_token.is_empty()
                || full.to_lowercase().starts_with(&current_token.to_lowercase())
                || target.to_lowercase().starts_with(&current_token.to_lowercase()))
                && seen_values.insert(full.clone())
            {
                items.push(CompletionItem {
                    value: full.clone(),
                    label: full,
                    kind: "script".to_string(),
                    detail: Some("Makefile".to_string()),
                });
            }
        }

        // 3. Ejecutables en $PATH
        for cmd_item in complete_path_commands(current_token, 12) {
            if seen_values.insert(cmd_item.value.clone()) {
                items.push(cmd_item);
            }
        }
    } else {
        // Sugerir scripts si el comando anterior es `npm run`, `pnpm`, `yarn` o `make`
        if !looks_like_path {
            let is_npm_run = tokens.len() >= 2 && tokens[0] == "npm" && tokens[1] == "run";
            let is_pkg_runner = tokens.len() == 1 && matches!(tokens[0], "pnpm" | "yarn");
            if is_npm_run || is_pkg_runner {
                for script in read_package_scripts(cwd_path) {
                    if (current_token.is_empty()
                        || script.to_lowercase().starts_with(&current_token.to_lowercase()))
                        && seen_values.insert(script.clone())
                    {
                        items.push(CompletionItem {
                            value: script.clone(),
                            label: script,
                            kind: "script".to_string(),
                            detail: Some("package.json".to_string()),
                        });
                    }
                }
            } else if tokens.len() == 1 && tokens[0] == "make" {
                for target in read_makefile_targets(cwd_path) {
                    if (current_token.is_empty()
                        || target.to_lowercase().starts_with(&current_token.to_lowercase()))
                        && seen_values.insert(target.clone())
                    {
                        items.push(CompletionItem {
                            value: target.clone(),
                            label: target,
                            kind: "script".to_string(),
                            detail: Some("Makefile".to_string()),
                        });
                    }
                }
            }
        }

        // Completado de rutas en el cwd actual
        for path_item in complete_paths(cwd_path, current_token, 20) {
            if seen_values.insert(path_item.value.clone()) {
                items.push(path_item);
            }
        }
    }

    items.truncate(25);
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parsea_zsh_history_extendido_y_multilinea() {
        let raw = b": 1700000001:0;git status\n: 1700000002:0;echo hola \\\nmundo\nls -la\n";
        let parsed = parse_zsh_history_bytes(raw);
        assert_eq!(parsed, vec!["git status", "echo hola \nmundo", "ls -la"]);
    }

    #[test]
    fn registra_y_deduplica_historial_por_proyecto() {
        let dir = tempdir().unwrap();
        let hist_file = dir.path().join("terminal-history.json");

        record_project_command(&hist_file, "p1", "npm test").unwrap();
        record_project_command(&hist_file, "p1", "git status").unwrap();
        record_project_command(&hist_file, "p1", "npm test").unwrap();

        let map = load_project_history_map(&hist_file);
        assert_eq!(map.get("p1").unwrap(), &vec!["npm test", "git status"]);
    }

    #[test]
    fn autocompleta_rutas_y_scripts_en_cwd() {
        let dir = tempdir().unwrap();
        let hist_file = dir.path().join("terminal-history.json");
        fs::create_dir(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("src").join("app.ts"), "").unwrap();
        fs::write(
            dir.path().join("package.json"),
            r#"{"scripts":{"dev":"vite","build":"tsc"}}"#,
        )
        .unwrap();

        let path_items = complete_input(
            &hist_file,
            "p1",
            dir.path().to_str().unwrap(),
            "cat src/ap",
            10,
        );
        assert!(path_items.iter().any(|i| i.value == "src/app.ts"));

        let script_items = complete_input(
            &hist_file,
            "p1",
            dir.path().to_str().unwrap(),
            "npm run d",
            9,
        );
        assert!(script_items.iter().any(|i| i.value == "dev" && i.kind == "script"));
    }
}
