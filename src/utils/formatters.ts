import type { ProjectConfig, ProjectEdge, ProjectRuntime, ProjectStatus } from "../types";

const MINIMAP_PALETTE = [
  "#10b981", // esmeralda
  "#f59e0b", // ámbar
  "#14b8a6", // teal
  "#f43f5e", // coral
  "#8b5cf6", // violeta
  "#84cc16", // lima
  "#ec4899", // rosa
  "#eab308", // oro
];

/**
 * Genera hasta 2 iniciales a partir del nombre del proyecto (ej. "MCM Industrial" -> "MI")
 */
export function getProjectInitials(name: string): string {
  const words = name
    .trim()
    .split(/[\s_-]+/)
    .filter(Boolean);
  if (words.length === 0) return "PR";
  if (words.length === 1) {
    // Si es CamelCase como "OutdoorIndex", priorizar mayúsculas internas si existen
    const capitals = words[0].match(/[A-Z]/g);
    if (capitals && capitals.length >= 2) {
      return `${capitals[0]}${capitals[1]}`;
    }
    return words[0].slice(0, 2).toUpperCase();
  }
  return `${words[0][0]}${words[1][0]}`.toUpperCase();
}

/**
 * Asigna un color determinístico por proyecto para identificarlo en el minimapa
 */
export function getProjectColor(projectId: string): string {
  let hash = 0;
  for (let i = 0; i < projectId.length; i++) {
    hash = (hash * 31 + projectId.charCodeAt(i)) >>> 0;
  }
  return MINIMAP_PALETTE[hash % MINIMAP_PALETTE.length];
}

export interface StartPortConflict {
  port: number;
  conflictingProject: ProjectConfig;
}

/**
 * Detecta si otro proyecto actualmente activo ocupa el mismo puerto web que el proyecto a iniciar
 */
export function findStartPortConflict(
  targetProject: ProjectConfig,
  allProjects: ProjectConfig[],
  runtimes: Record<string, ProjectRuntime>,
): StartPortConflict | null {
  if (!targetProject.webPort) return null;
  const targetPort = targetProject.webPort;

  for (const other of allProjects) {
    if (other.id === targetProject.id) continue;
    const rt = runtimes[other.id];
    const isActive = rt && (rt.status === "running" || rt.status === "starting");
    if (!isActive) continue;

    const usesSamePort =
      other.webPort === targetPort ||
      rt.ports.some((p) => p.port === targetPort);

    if (usesSamePort) {
      return { port: targetPort, conflictingProject: other };
    }
  }

  return null;
}

/**
 * Obtiene todos los IDs de proyectos conectados en el mismo grupo (componente conexo)
 */
export function getConnectedProjectGroup(
  startProjectId: string,
  edges: ProjectEdge[],
): string[] {
  const visited = new Set<string>([startProjectId]);
  const queue = [startProjectId];

  while (queue.length > 0) {
    const current = queue.shift()!;
    for (const edge of edges) {
      if (edge.source === current && !visited.has(edge.target)) {
        visited.add(edge.target);
        queue.push(edge.target);
      } else if (edge.target === current && !visited.has(edge.source)) {
        visited.add(edge.source);
        queue.push(edge.source);
      }
    }
  }

  return Array.from(visited);
}

/**
 * Detecta si dos proyectos comparten el mismo puerto web o alguno de sus puertos activos
 */
export function findSharedPortBetweenProjects(
  a: ProjectConfig,
  b: ProjectConfig,
  runtimes: Record<string, ProjectRuntime>,
): number | null {
  const portsA = new Set<number>();
  if (a.webPort) portsA.add(a.webPort);
  for (const p of runtimes[a.id]?.ports ?? []) {
    portsA.add(p.port);
  }

  if (b.webPort && portsA.has(b.webPort)) {
    return b.webPort;
  }
  for (const p of runtimes[b.id]?.ports ?? []) {
    if (portsA.has(p.port)) {
      return p.port;
    }
  }

  return null;
}

export interface ActivePortEntry {
  port: number;
  service: string;
  source: "local" | "docker";
  conflict: boolean;
  /** Puerto web principal del proyecto (la app, no un servicio auxiliar) */
  isApp: boolean;
  projectId: string;
  projectName: string;
  projectColor: string;
}

/**
 * Consolida y ordena por puerto todos los puertos en uso de los proyectos activos
 */
export function collectActivePortsList(
  projects: ProjectConfig[],
  runtimes: Record<string, ProjectRuntime>,
): ActivePortEntry[] {
  const entries: ActivePortEntry[] = [];

  for (const project of projects) {
    const rt = runtimes[project.id];
    if (!rt || (rt.status !== "running" && rt.status !== "starting")) {
      continue;
    }

    for (const p of rt.ports) {
      entries.push({
        port: p.port,
        service: p.service,
        source: p.source,
        conflict: p.conflict,
        isApp: p.port === (rt.effectiveWebPort ?? project.webPort),
        projectId: project.id,
        projectName: project.name,
        projectColor: getProjectColor(project.id),
      });
    }
  }

  return entries.sort((a, b) => a.port - b.port || a.projectName.localeCompare(b.projectName));
}

export interface FocusViewportTarget {
  centerX: number;
  centerY: number;
  zoom: number;
}

/**
 * Calcula el centro del nodo y un nivel de zoom moderado que mantenga visibles a los vecinos cercanos
 */
export function computeFocusViewportTarget(
  position: { x: number; y: number },
  dimensions: { width?: number; height?: number },
  currentZoom: number,
): FocusViewportTarget {
  const width = dimensions.width ?? 320;
  const height = dimensions.height ?? 230;
  const zoom = currentZoom >= 0.85 && currentZoom <= 1.05 ? currentZoom : 0.9;

  return {
    centerX: position.x + width / 2,
    centerY: position.y + height / 2,
    zoom,
  };
}

/**
 * Construye la URL local del proyecto en el formato http://<slug>.localhost[:puerto]
 */
export function buildProjectUrl(slug: string, proxyPort: number): string {
  const cleanSlug = slug.trim() || "proyecto";
  if (proxyPort === 80) {
    return `http://${cleanSlug}.localhost`;
  }
  return `http://${cleanSlug}.localhost:${proxyPort}`;
}

/**
 * Cuenta cuántos puertos únicos presentan conflicto entre proyectos activos
 */
export function countConflictingPorts(runtimes: Record<string, ProjectRuntime>): number {
  const conflicted = new Set<number>();
  for (const runtime of Object.values(runtimes)) {
    for (const portInfo of runtime.ports) {
      if (portInfo.conflict) {
        conflicted.add(portInfo.port);
      }
    }
  }
  return conflicted.size;
}

/**
 * Retorna la etiqueta legible en español para el estado del servidor
 */
export function statusLabel(status: ProjectStatus): string {
  switch (status) {
    case "running":
      return "Activo";
    case "starting":
      return "Iniciando";
    case "building":
      return "Compilando";
    case "error":
      return "Error";
    case "stopped":
    default:
      return "Detenido";
  }
}
