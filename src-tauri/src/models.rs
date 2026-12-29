use serde::{Deserialize, Serialize};

/// Posición de un proyecto dentro del Mapa de Guerra
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

impl Default for Position {
    fn default() -> Self {
        Self { x: 100.0, y: 100.0 }
    }
}

/// Pestaña de terminal extra persistida por proyecto
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedTerminalTab {
    pub id: String,
    pub title: String,
    /// Comando que se escribe en la terminal al iniciar el proyecto (Ctrl+C al detenerlo)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

/// Configuración persistida de un proyecto en Warplan
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectConfig {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub path: String,
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_command: Option<String>,
    pub web_port: Option<u16>,
    pub stack: Vec<String>,
    pub position: Position,
    #[serde(default)]
    pub extra_terminals: Vec<SavedTerminalTab>,
}

/// Conexión visual entre dos proyectos en el Mapa de Guerra (ej. Frontend -> API)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub label: Option<String>,
}

/// Terreno por defecto del Mapa de Guerra
fn default_map_terrain() -> String {
    "dark".to_string()
}

/// Tema visual por defecto de Warplan
fn default_theme() -> String {
    "dark".to_string()
}

/// Estado completo persistido en warplan.json
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WarplanStore {
    pub proxy_port: u16,
    pub projects: Vec<ProjectConfig>,
    #[serde(default)]
    pub edges: Vec<ProjectEdge>,
    #[serde(default = "default_map_terrain")]
    pub map_terrain: String,
    #[serde(default = "default_theme")]
    pub theme: String,
}

impl Default for WarplanStore {
    fn default() -> Self {
        Self {
            proxy_port: 8080,
            projects: Vec::new(),
            edges: Vec::new(),
            map_terrain: default_map_terrain(),
            theme: default_theme(),
        }
    }
}

/// Origen de un puerto detectado
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PortSource {
    Local,
    Docker,
}

/// Información de un puerto abierto por un proyecto
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PortInfo {
    pub port: u16,
    pub service: String,
    pub source: PortSource,
    pub conflict: bool,
}

/// Estado de ejecución en vivo de un proyecto
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProjectStatus {
    Stopped,
    Starting,
    Running,
    Building,
    Error,
}

/// Estado en tiempo real (en memoria) de un proyecto
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRuntime {
    pub project_id: String,
    pub status: ProjectStatus,
    pub pid: Option<u32>,
    pub ports: Vec<PortInfo>,
    pub effective_web_port: Option<u16>,
    pub last_error: Option<String>,
}

impl ProjectRuntime {
    pub fn stopped(project_id: impl Into<String>) -> Self {
        Self {
            project_id: project_id.into(),
            status: ProjectStatus::Stopped,
            pid: None,
            ports: Vec::new(),
            effective_web_port: None,
            last_error: None,
        }
    }
}

/// Resultado de la detección automática al seleccionar una carpeta
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedProjectInfo {
    pub suggested_name: String,
    pub suggested_slug: String,
    pub suggested_command: String,
    pub suggested_build_command: Option<String>,
    pub stack: Vec<String>,
    pub suggested_port: Option<u16>,
}

/// Evento emitido hacia el frontend con logs del PTY
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectLogEvent {
    pub project_id: String,
    pub chunk: String,
}

/// Información sobre un proceso o contenedor externo que ocupa un puerto
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalPortOccupant {
    pub port: u16,
    pub pid: Option<u32>,
    pub process_name: String,
    pub docker_container: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restart_policy: Option<String>,
    /// Distro de WSL donde vive el ocupante (Docker/servicios de WSL no se ven desde Windows)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wsl_distro: Option<String>,
}

/// Evento emitido cuando un servidor falla al iniciar por un puerto ya ocupado
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortConflictDetectedEvent {
    pub project_id: String,
    pub port: u16,
    pub occupant: Option<ExternalPortOccupant>,
}

/// Estado en vivo de una sesión de terminal extra
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSessionInfo {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub alive: bool,
}

/// Evento emitido hacia el frontend con salida ANSI de una terminal extra
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalOutputEvent {
    pub terminal_id: String,
    pub project_id: String,
    pub seq: u64,
    pub chunk: String,
}

/// Evento emitido cuando finaliza la shell de una terminal extra
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalExitEvent {
    pub terminal_id: String,
    pub project_id: String,
    pub exit_code: Option<u32>,
}

/// Sugerencia de autocompletado para el compositor de comandos
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CompletionItem {
    pub value: String,
    pub label: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}
