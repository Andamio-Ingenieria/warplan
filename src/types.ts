import type { TerrainId } from "./utils/terrains";

export interface Position {
  x: number;
  y: number;
}

export interface SavedTerminalTab {
  id: string;
  title: string;
  /** Comando que se ejecuta en esta terminal al iniciar el proyecto */
  command?: string;
}

export interface ProjectConfig {
  id: string;
  name: string;
  slug: string;
  path: string;
  command: string;
  buildCommand?: string | null;
  webPort: number | null;
  stack: string[];
  position: Position;
  extraTerminals?: SavedTerminalTab[];
}

export interface ProjectEdge {
  id: string;
  source: string;
  target: string;
  label?: string | null;
}

export type ThemeMode = "dark" | "light";

export interface WarplanStore {
  proxyPort: number;
  projects: ProjectConfig[];
  edges: ProjectEdge[];
  mapTerrain?: TerrainId;
  theme?: ThemeMode;
}

export type PortSource = "local" | "docker";

export interface PortInfo {
  port: number;
  service: string;
  source: PortSource;
  conflict: boolean;
}

export type ProjectStatus = "stopped" | "starting" | "running" | "building" | "error";

export interface ProjectRuntime {
  projectId: string;
  status: ProjectStatus;
  pid: number | null;
  ports: PortInfo[];
  effectiveWebPort?: number | null;
  lastError: string | null;
}

export interface InitialWarplanState {
  store: WarplanStore;
  runtimes: ProjectRuntime[];
}

export interface DetectedProjectInfo {
  suggestedName: string;
  suggestedSlug: string;
  suggestedCommand: string;
  suggestedBuildCommand: string | null;
  stack: string[];
  suggestedPort: number | null;
}

export interface ProjectLogEvent {
  projectId: string;
  chunk: string;
}

export interface ExternalPortOccupant {
  port: number;
  pid: number | null;
  processName: string;
  dockerContainer: string | null;
  restartPolicy?: string | null;
  /** Distro de WSL donde vive el ocupante */
  wslDistro?: string | null;
}

export interface PortConflictDetectedEvent {
  projectId: string;
  port: number;
  occupant: ExternalPortOccupant | null;
}

export interface TerminalSessionInfo {
  id: string;
  projectId: string;
  title: string;
  alive: boolean;
}

export interface TerminalOutputEvent {
  terminalId: string;
  projectId: string;
  seq: number;
  chunk: string;
}

/** Pestañas de logs por servicio de Docker Compose de un proyecto (vacío al detenerlo) */
export interface ContainerLogsEvent {
  projectId: string;
  tabs: SavedTerminalTab[];
}

export interface TerminalExitEvent {
  terminalId: string;
  projectId: string;
  exitCode: number | null;
}

export type CompletionKind = "history" | "path" | "dir" | "script" | "command";

export interface CompletionItem {
  value: string;
  label: string;
  kind: CompletionKind;
  detail?: string | null;
}
