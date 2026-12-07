import type { ProjectRuntime, ProjectStatus } from "../types";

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
    case "error":
      return "Error";
    case "stopped":
    default:
      return "Detenido";
  }
}
