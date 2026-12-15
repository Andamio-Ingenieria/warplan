use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::models::{Position, ProjectConfig, ProjectEdge, WarplanStore};

/// Obtiene la ruta al archivo de configuración persistente `warplan.json`
pub fn default_store_path() -> Result<PathBuf, String> {
    let dirs = ProjectDirs::from("com", "warplan", "Warplan")
        .ok_or_else(|| "No se pudo determinar el directorio de configuración".to_string())?;
    Ok(dirs.config_dir().join("warplan.json"))
}

/// Carga la configuración desde disco o retorna una por defecto si no existe
pub fn load_store(path: &Path) -> Result<WarplanStore, String> {
    if !path.exists() {
        return Ok(WarplanStore::default());
    }
    let raw = fs::read_to_string(path).map_err(|e| format!("Error leyendo warplan.json: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("Error parseando warplan.json: {e}"))
}

/// Guarda la configuración completa en disco creando carpetas padre si es necesario
pub fn save_store(path: &Path, store: &WarplanStore) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Error creando directorio de configuración: {e}"))?;
    }
    let json = serde_json::to_string_pretty(store)
        .map_err(|e| format!("Error serializando warplan.json: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Error escribiendo warplan.json: {e}"))
}

/// Inserta o actualiza un proyecto dentro del store
pub fn upsert_project(store: &mut WarplanStore, project: ProjectConfig) {
    if let Some(existing) = store.projects.iter_mut().find(|p| p.id == project.id) {
        *existing = project;
    } else {
        store.projects.push(project);
    }
}

/// Actualiza las coordenadas de un proyecto en el Mapa de Guerra
pub fn update_project_position(
    store: &mut WarplanStore,
    project_id: &str,
    position: Position,
) -> bool {
    if let Some(project) = store.projects.iter_mut().find(|p| p.id == project_id) {
        project.position = position;
        true
    } else {
        false
    }
}

/// Elimina un proyecto y sus conexiones asociadas del Mapa de Guerra
pub fn remove_project(store: &mut WarplanStore, project_id: &str) -> bool {
    let before = store.projects.len();
    store.projects.retain(|p| p.id != project_id);
    store
        .edges
        .retain(|e| e.source != project_id && e.target != project_id);
    store.projects.len() != before
}

/// Inserta una conexión visual entre dos proyectos (evitando duplicados)
pub fn add_edge(store: &mut WarplanStore, edge: ProjectEdge) {
    let exists = store
        .edges
        .iter()
        .any(|e| e.source == edge.source && e.target == edge.target);
    if !exists {
        store.edges.push(edge);
    }
}

/// Elimina una conexión visual por su ID
pub fn remove_edge(store: &mut WarplanStore, edge_id: &str) {
    store.edges.retain(|e| e.id != edge_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn sample_project(id: &str) -> ProjectConfig {
        ProjectConfig {
            id: id.to_string(),
            name: "API".to_string(),
            slug: "api".to_string(),
            path: "/tmp/api".to_string(),
            command: "make server".to_string(),
            build_command: None,
            web_port: Some(3000),
            stack: vec!["Rails".to_string()],
            position: Position { x: 10.0, y: 20.0 },
            extra_terminals: Vec::new(),
        }
    }

    #[test]
    fn guarda_y_carga_store_en_disco() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("warplan.json");

        let mut store = WarplanStore::default();
        upsert_project(&mut store, sample_project("p1"));
        save_store(&file, &store).unwrap();

        let loaded = load_store(&file).unwrap();
        assert_eq!(loaded.projects.len(), 1);
        assert_eq!(loaded.projects[0].slug, "api");
        assert_eq!(loaded.proxy_port, 8080);
    }

    #[test]
    fn elimina_proyecto_y_sus_conexiones() {
        let mut store = WarplanStore::default();
        upsert_project(&mut store, sample_project("p1"));
        upsert_project(&mut store, sample_project("p2"));
        add_edge(
            &mut store,
            ProjectEdge {
                id: "e1".to_string(),
                source: "p1".to_string(),
                target: "p2".to_string(),
                label: None,
            },
        );

        assert!(remove_project(&mut store, "p1"));
        assert_eq!(store.projects.len(), 1);
        assert!(store.edges.is_empty());
    }

    #[test]
    fn carga_store_legacy_sin_map_terrain_con_fallback_dark() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("warplan.json");
        fs::write(&file, r#"{"proxyPort":8080,"projects":[],"edges":[]}"#).unwrap();

        let loaded = load_store(&file).unwrap();
        assert_eq!(loaded.map_terrain, "dark");
        assert_eq!(loaded.theme, "dark");
    }
}
