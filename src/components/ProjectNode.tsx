import { Handle, Position, type Node, type NodeProps } from "@xyflow/react";
import {
  AlertTriangle,
  Code2,
  Container,
  ExternalLink,
  Folder,
  Hammer,
  Loader2,
  Pencil,
  Play,
  Square,
  Terminal,
  TerminalSquare,
  Trash2,
} from "lucide-react";
import type { ProjectConfig, ProjectRuntime } from "../types";
import { buildProjectUrl, statusLabel } from "../utils/formatters";
import { TechIcon } from "./TechIcon";

export interface ProjectNodeData extends Record<string, unknown> {
  project: ProjectConfig;
  runtime: ProjectRuntime;
  proxyPort: number;
  selectedForLogs: boolean;
  isDamaged: boolean;
  onStart: (id: string) => void;
  onStop: (id: string) => void;
  onBuild: (id: string) => void;
  onOpenLogs: (id: string) => void;
  onOpenShell: (id: string) => void;
  onEdit: (project: ProjectConfig) => void;
  onDelete: (id: string) => void;
  onOpenUrl: (url: string) => void;
  onOpenInVscode: (id: string) => void;
}

// ponytail: el backend solo implementa open_in_vscode en Windows; WebView2 reporta "Windows" en el UA
const IS_WINDOWS = navigator.userAgent.includes("Windows");

export type WarplanNode = Node<ProjectNodeData, "projectNode">;

/**
 * Elige la tecnología más representativa para el ícono principal de la tarjeta
 */
function pickPrimaryTech(stack: string[]): string {
  const priority = ["Rails", "Ruby", "Next.js", "React", "Vite", "Django", "Python", "Rust", "Go", "Node.js", "Docker", "Make"];
  for (const candidate of priority) {
    if (stack.some((t) => t.toLowerCase() === candidate.toLowerCase())) {
      return candidate;
    }
  }
  return stack[0] ?? "Custom";
}

/**
 * Tarjeta táctica que representa un proyecto dentro del Mapa de Guerra
 */
export function ProjectNode({ data }: NodeProps<WarplanNode>) {
  const {
    project,
    runtime,
    proxyPort,
    selectedForLogs,
    isDamaged,
    onStart,
    onStop,
    onBuild,
    onOpenLogs,
    onOpenShell,
    onEdit,
    onDelete,
    onOpenUrl,
    onOpenInVscode,
  } = data;

  const isStarting = runtime.status === "starting";
  const isRunning = runtime.status === "running";
  const isBuilding = runtime.status === "building";
  const isActive = isRunning || isStarting;
  const isBusy = isActive || isBuilding;
  const isError = runtime.status === "error";
  const hasBuildCommand = Boolean(project.buildCommand?.trim());
  const extraTerminalsCount = project.extraTerminals?.length ?? 0;
  const localUrl = buildProjectUrl(project.slug, proxyPort);
  const displayPort = runtime.effectiveWebPort ?? project.webPort;
  const isAltPort =
    Boolean(runtime.effectiveWebPort) &&
    Boolean(project.webPort) &&
    runtime.effectiveWebPort !== project.webPort;
  const hasConflict = runtime.ports.some((p) => p.conflict);
  const primaryTech = pickPrimaryTech(project.stack);

  return (
    <div
      className={`w-[320px] rounded-xl border bg-white/95 shadow-lg transition-colors dark:bg-zinc-900/95 ${
        isDamaged ? "warplan-damage " : ""
      }${
        hasConflict
          ? "border-amber-500/80 dark:border-amber-500/70"
          : isBuilding
            ? "border-sky-500/70 dark:border-sky-500/60"
            : isRunning
              ? "border-emerald-600/70 dark:border-emerald-500/60"
              : isStarting
                ? "border-amber-500/70 dark:border-amber-500/50"
                : isError
                  ? "border-rose-500/70 dark:border-rose-500/60"
                  : selectedForLogs
                    ? "border-zinc-400 dark:border-zinc-500"
                    : "border-zinc-200 dark:border-zinc-800"
      }`}
    >
      {/* Conectores para enlazar dependencias entre servicios (ej. Web -> API) */}
      <Handle
        type="target"
        position={Position.Left}
        className="!h-2.5 !w-2.5 !border-2 !border-white !bg-zinc-400 dark:!border-zinc-950"
      />
      <Handle
        type="source"
        position={Position.Right}
        className="!h-2.5 !w-2.5 !border-2 !border-white !bg-emerald-500 dark:!border-zinc-950"
      />

      {/* Cabecera de proyecto */}
      <div className="flex items-start justify-between gap-2 border-b border-zinc-200/90 px-4 py-3 dark:border-zinc-800/90">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <span
              title={statusLabel(runtime.status)}
              className={`h-2 w-2 shrink-0 rounded-full ${
                isBuilding
                  ? "bg-sky-500 dark:bg-sky-400"
                  : isRunning
                    ? "bg-emerald-500 dark:bg-emerald-400"
                    : isStarting
                      ? "bg-amber-500 dark:bg-amber-400"
                      : isError
                        ? "bg-rose-500"
                        : "bg-zinc-300 dark:bg-zinc-600"
              }`}
            />
            <TechIcon tech={primaryTech} className="h-4 w-4 shrink-0" />
            <h2 className="truncate text-sm font-medium tracking-tight text-zinc-900 dark:text-zinc-100">
              {project.name}
            </h2>
          </div>

          <div className="mt-1.5 flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => onOpenUrl(localUrl)}
              className="inline-flex min-w-0 items-center gap-1 truncate font-mono text-[11px] text-zinc-600 transition-colors hover:text-emerald-700 hover:underline dark:text-zinc-300 dark:hover:text-emerald-400"
              title={`Abrir ${localUrl}`}
            >
              <span className="truncate">{localUrl}</span>
              <ExternalLink className="h-3 w-3 shrink-0 text-zinc-400 dark:text-zinc-500" />
            </button>
            {displayPort && (
              <span
                title={`Proxy local :${proxyPort} → puerto del servidor :${displayPort}${isAltPort ? " (puerto alternativo)" : ""}`}
                className={`shrink-0 rounded px-1.5 py-0.5 font-mono text-[10px] tabular-nums ${
                  isAltPort
                    ? "bg-amber-500/15 text-amber-800 dark:text-amber-300"
                    : "bg-zinc-100 text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300"
                }`}
              >
                → :{displayPort}
              </span>
            )}
          </div>
        </div>

        {/* Botón principal Iniciar / Iniciando / Compilando / Detener */}
        <button
          type="button"
          onClick={() => (isBusy ? onStop(project.id) : onStart(project.id))}
          className={`nodrag inline-flex shrink-0 items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-medium ${
            isBuilding
              ? "bg-sky-500/12 text-sky-700 ring-1 ring-sky-500/35 transition-colors hover:bg-sky-500/20 dark:text-sky-300"
              : isStarting
                ? "warplan-boot-btn"
                : isRunning
                  ? "bg-rose-500/12 text-rose-700 ring-1 ring-rose-500/35 transition-colors hover:bg-rose-500/20 dark:text-rose-300"
                  : "bg-emerald-500/12 text-emerald-700 ring-1 ring-emerald-500/35 transition-colors hover:bg-emerald-500/20 dark:text-emerald-300"
          }`}
        >
          {isBuilding ? (
            <>
              <Loader2 className="h-3 w-3 animate-spin" />
              Cancelar
            </>
          ) : isStarting ? (
            <>
              <Loader2 className="h-3 w-3 animate-spin" />
              Iniciando
            </>
          ) : isRunning ? (
            <>
              <Square className="h-3 w-3 fill-current" />
              Detener
            </>
          ) : (
            <>
              <Play className="h-3 w-3 fill-current" />
              Iniciar
            </>
          )}
        </button>
      </div>

      {/* Cuerpo: Stack, comando y puertos */}
      <div className="space-y-3 px-4 py-3">
        {/* Badges de stack tecnológico con su ícono */}
        <div className="flex flex-wrap gap-1.5">
          {project.stack.map((tech) => (
            <span
              key={tech}
              className="inline-flex items-center gap-1.5 rounded-md border border-zinc-200 bg-zinc-100/80 px-2 py-0.5 text-[11px] font-normal text-zinc-700 dark:border-zinc-800 dark:bg-zinc-950/80 dark:text-zinc-300"
            >
              <TechIcon tech={tech} className="h-3 w-3 shrink-0" />
              <span>{tech}</span>
            </span>
          ))}
        </div>

        {/* Comando de arranque y ruta */}
        <div className="rounded-lg border border-zinc-200/90 bg-zinc-100 px-2.5 py-2 font-mono text-[11px] text-zinc-800 dark:border-zinc-800/90 dark:bg-zinc-950 dark:text-zinc-300">
          <div className="truncate text-emerald-700 dark:text-emerald-400">$ {project.command}</div>
          <div className="mt-0.5 flex items-center gap-1.5 truncate text-[10px] text-zinc-500">
            <Folder className="h-3 w-3 shrink-0" />
            <span className="truncate">{project.path}</span>
          </div>
        </div>

        {/* Puertos detectados en tiempo real */}
        <div>
          <div className="mb-1.5 flex items-center justify-between text-[11px] font-medium text-zinc-500 dark:text-zinc-400">
            <span>Puertos detectados</span>
            {runtime.pid && (
              <span className="font-mono text-[10px] tabular-nums text-zinc-500">
                PID {runtime.pid}
              </span>
            )}
          </div>

          {runtime.ports.length === 0 ? (
            <p className="font-mono text-[11px] text-zinc-500">
              {isActive ? "Escaneando puertos..." : "Sin puertos activos"}
            </p>
          ) : (
            <div className="flex flex-wrap gap-1.5">
              {runtime.ports.map((p) => (
                <span
                  key={`${p.source}-${p.service}-${p.port}`}
                  title={
                    p.conflict
                      ? `Conflicto: otro proyecto también usa el puerto ${p.port}`
                      : `${p.service} (${p.source})`
                  }
                  className={`inline-flex items-center gap-1 rounded-md px-2 py-0.5 font-mono text-[11px] tabular-nums ring-1 ${
                    p.conflict
                      ? "bg-amber-500/15 text-amber-800 ring-amber-500/50 dark:bg-amber-500/12 dark:text-amber-300 dark:ring-amber-500/45"
                      : "bg-zinc-100 text-zinc-800 ring-zinc-300 dark:bg-zinc-800/90 dark:text-zinc-200 dark:ring-zinc-700/80"
                  }`}
                >
                  {p.conflict ? (
                    <AlertTriangle className="h-3 w-3 text-amber-600 dark:text-amber-400" />
                  ) : p.source === "docker" ? (
                    <Container className="h-3 w-3 text-zinc-500 dark:text-zinc-400" />
                  ) : null}
                  <span>:{p.port}</span>
                  <span className="text-[10px] text-zinc-500 dark:text-zinc-400">{p.service}</span>
                </span>
              ))}
            </div>
          )}

          {runtime.lastError && (
            <p className="mt-1.5 truncate text-[11px] text-rose-600 dark:text-rose-400" title={runtime.lastError}>
              {runtime.lastError}
            </p>
          )}
        </div>
      </div>

      {/* Pie de acciones */}
      <div className="flex items-center justify-between border-t border-zinc-200/90 px-3 py-2 dark:border-zinc-800/90">
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => onOpenLogs(project.id)}
            className={`nodrag inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-xs transition-colors ${
              selectedForLogs
                ? "bg-emerald-500/15 text-emerald-700 dark:bg-emerald-500/12 dark:text-emerald-300"
                : "text-zinc-500 hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
            }`}
          >
            <Terminal className="h-3.5 w-3.5" />
            Logs
          </button>

          <button
            type="button"
            onClick={() => onOpenShell(project.id)}
            title="Abrir terminal extra del proyecto"
            className="nodrag inline-flex items-center gap-1 rounded-md px-2 py-1 text-xs text-zinc-500 transition-colors hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
          >
            <TerminalSquare className="h-3.5 w-3.5" />
            <span>Shell</span>
            {extraTerminalsCount > 0 && (
              <span className="rounded-full bg-emerald-500/15 px-1.5 py-0.2 font-mono text-[10px] font-medium text-emerald-700 dark:text-emerald-300">
                {extraTerminalsCount}
              </span>
            )}
          </button>

          {hasBuildCommand && (
            <button
              type="button"
              disabled={isBuilding}
              onClick={() => onBuild(project.id)}
              title={`Compilar: ${project.buildCommand}`}
              className="nodrag inline-flex items-center gap-1.5 rounded-md bg-sky-500/10 px-2 py-1 text-xs font-medium text-sky-700 ring-1 ring-sky-500/25 transition-colors hover:bg-sky-500/20 disabled:opacity-40 dark:text-sky-300 dark:ring-sky-500/30"
            >
              <Hammer className="h-3.5 w-3.5" />
              Build
            </button>
          )}
        </div>

        <div className="flex items-center gap-1">
          {IS_WINDOWS && (
            <button
              type="button"
              onClick={() => onOpenInVscode(project.id)}
              title="Abrir en VS Code"
              className="nodrag rounded-md p-1.5 text-zinc-500 transition-colors hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
            >
              <Code2 className="h-3.5 w-3.5" />
            </button>
          )}
          <button
            type="button"
            onClick={() => onEdit(project)}
            title="Editar proyecto"
            className="nodrag rounded-md p-1.5 text-zinc-500 transition-colors hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
          >
            <Pencil className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => onDelete(project.id)}
            title="Eliminar proyecto"
            className="nodrag rounded-md p-1.5 text-zinc-500 transition-colors hover:bg-rose-500/12 hover:text-rose-600 dark:text-zinc-400 dark:hover:text-rose-400"
          >
            <Trash2 className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </div>
  );
}
