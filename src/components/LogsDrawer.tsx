import { useEffect, useRef, useState } from "react";
import { Terminal as XTerm } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { Box, Eraser, Plus, RotateCw, Terminal, X } from "lucide-react";
import type { ProjectConfig, ProjectRuntime, SavedTerminalTab, ThemeMode } from "../types";
import { InteractiveTerminal } from "./InteractiveTerminal";

interface LogsDrawerProps {
  project: ProjectConfig | null;
  runtime: ProjectRuntime | null;
  logsBuffer: string;
  activeTabId: string;
  extraTerminals: SavedTerminalTab[];
  /** Una pestaña de logs por servicio de Docker Compose (solo mientras el proyecto corre) */
  containerTabs: SavedTerminalTab[];
  terminalBuffers: Record<string, string>;
  aliveTerminals: Record<string, boolean>;
  theme: ThemeMode;
  onSelectTab: (tabId: string) => void;
  onCreateTerminal: (projectId: string) => void;
  onCloseTerminal: (projectId: string, terminalId: string) => void;
  onRenameTerminal: (projectId: string, terminalId: string, title: string) => void;
  onSetTerminalCommand: (projectId: string, terminalId: string, command: string) => void;
  onEnsureTerminal: (projectId: string, terminalId: string, cols: number, rows: number) => void;
  onClearTerminal: (terminalId: string) => void;
  onClear: (projectId: string) => void;
  onRestart: (projectId: string) => void;
  onClose: () => void;
}

function getTerminalTheme(theme: ThemeMode) {
  return theme === "light"
    ? {
        background: "#fafafa",
        foreground: "#18181b",
        cursor: "#059669",
      }
    : {
        background: "#09090b",
        foreground: "#e4e4e7",
        cursor: "#34d399",
      };
}

/**
 * Panel inferior deslizable y redimensionable con pestaña de Logs (server/build)
 * y N terminales extras interactivas por proyecto
 */
export function LogsDrawer({
  project,
  runtime,
  logsBuffer,
  activeTabId,
  extraTerminals,
  containerTabs,
  terminalBuffers,
  aliveTerminals,
  theme,
  onSelectTab,
  onCreateTerminal,
  onCloseTerminal,
  onRenameTerminal,
  onSetTerminalCommand,
  onEnsureTerminal,
  onClearTerminal,
  onClear,
  onRestart,
  onClose,
}: LogsDrawerProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const termRef = useRef<XTerm | null>(null);
  const writtenLengthRef = useRef<number>(0);

  const [drawerHeight, setDrawerHeight] = useState(320);
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState("");

  const isLogsTab = activeTabId === "logs";
  const activeShellTab = !isLogsTab
    ? extraTerminals.find((t) => t.id === activeTabId) ??
      containerTabs.find((t) => t.id === activeTabId) ??
      null
    : null;
  const isExtraTab = !!activeShellTab && extraTerminals.some((t) => t.id === activeShellTab.id);

  // Inicializar instancia de xterm de solo lectura para la pestaña Logs
  useEffect(() => {
    if (!project || !isLogsTab || !containerRef.current) return;

    const term = new XTerm({
      convertEol: true,
      cursorBlink: false,
      disableStdin: true,
      fontSize: 12,
      fontFamily: "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace",
      theme: getTerminalTheme(theme),
    });
    const fitAddon = new FitAddon();
    term.loadAddon(fitAddon);
    term.open(containerRef.current);
    fitAddon.fit();

    termRef.current = term;
    writtenLengthRef.current = 0;

    const resizeObserver = new ResizeObserver(() => fitAddon.fit());
    resizeObserver.observe(containerRef.current);

    return () => {
      resizeObserver.disconnect();
      term.dispose();
      termRef.current = null;
      writtenLengthRef.current = 0;
    };
  }, [project?.id, isLogsTab]);

  // Actualizar colores de xterm en vivo al alternar modo claro/oscuro
  useEffect(() => {
    if (termRef.current) {
      termRef.current.options.theme = getTerminalTheme(theme);
    }
  }, [theme]);

  // Escribir únicamente los chunks nuevos en xterm sin re-renderizar todo
  useEffect(() => {
    const term = termRef.current;
    if (!term || !isLogsTab) return;

    if (logsBuffer.length < writtenLengthRef.current) {
      term.clear();
      writtenLengthRef.current = 0;
    }

    if (logsBuffer.length > writtenLengthRef.current) {
      const delta = logsBuffer.slice(writtenLengthRef.current);
      term.write(delta);
      writtenLengthRef.current = logsBuffer.length;
    }
  }, [logsBuffer, isLogsTab]);

  if (!project) return null;

  const isRunning = runtime?.status === "running" || runtime?.status === "starting";
  const isBuilding = runtime?.status === "building";
  const activeCommand =
    isBuilding && project.buildCommand ? project.buildCommand : project.command;

  function startResize(e: React.MouseEvent) {
    e.preventDefault();
    const startY = e.clientY;
    const startHeight = drawerHeight;
    const maxHeight = Math.round(window.innerHeight * 0.75);

    function onMove(ev: MouseEvent) {
      const next = Math.min(maxHeight, Math.max(220, startHeight + (startY - ev.clientY)));
      setDrawerHeight(next);
    }

    function onUp() {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    }

    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  }

  function commitRename(terminalId: string) {
    if (project && renameDraft.trim()) {
      onRenameTerminal(project.id, terminalId, renameDraft.trim());
    }
    setRenamingId(null);
  }

  return (
    <section
      style={{ height: drawerHeight }}
      className="flex shrink-0 flex-col border-t border-zinc-200 bg-zinc-50 dark:border-zinc-800 dark:bg-zinc-950"
    >
      {/* Borde superior arrastrable para redimensionar altura */}
      <div
        onMouseDown={startResize}
        title="Arrastra para ajustar altura"
        className="h-1.5 w-full cursor-row-resize bg-transparent transition-colors hover:bg-emerald-500/40"
      />

      <div className="flex items-center justify-between gap-2 border-b border-zinc-200 bg-white/95 px-3 py-1.5 dark:border-zinc-800 dark:bg-zinc-900/95">
        {/* Barra de pestañas: Logs + N Shells */}
        <div className="flex min-w-0 flex-1 items-center gap-1.5 overflow-x-auto">
          <span className="mr-1 shrink-0 font-mono text-xs font-semibold text-zinc-700 dark:text-zinc-200">
            {project.name}
          </span>

          <button
            type="button"
            onClick={() => onSelectTab("logs")}
            className={`inline-flex shrink-0 items-center gap-1.5 rounded-md px-2.5 py-1 font-mono text-xs transition-colors ${
              isLogsTab
                ? "bg-emerald-500/15 font-medium text-emerald-700 dark:text-emerald-300"
                : "text-zinc-600 hover:bg-zinc-100 dark:text-zinc-400 dark:hover:bg-zinc-800"
            }`}
          >
            Logs
            {isLogsTab && (
              <span className="hidden max-w-[180px] truncate text-[10px] text-zinc-500 sm:inline dark:text-zinc-400">
                $ {activeCommand}
              </span>
            )}
          </button>

          {containerTabs.map((tab) => (
            <button
              key={tab.id}
              type="button"
              onClick={() => onSelectTab(tab.id)}
              title={`Logs del contenedor ${tab.title}`}
              className={`inline-flex shrink-0 items-center gap-1.5 rounded-md px-2 py-1 font-mono text-xs transition-colors ${
                activeTabId === tab.id
                  ? "bg-sky-500/15 font-medium text-sky-700 dark:text-sky-300"
                  : "text-zinc-600 hover:bg-zinc-100 dark:text-zinc-400 dark:hover:bg-zinc-800"
              }`}
            >
              <Box className="h-3 w-3 opacity-75" />
              {tab.title}
            </button>
          ))}

          {extraTerminals.map((tab) => {
            const isActive = activeTabId === tab.id;
            const isAlive = aliveTerminals[tab.id] ?? false;

            return (
              <div
                key={tab.id}
                onClick={() => onSelectTab(tab.id)}
                onDoubleClick={() => {
                  setRenamingId(tab.id);
                  setRenameDraft(tab.title);
                }}
                className={`group inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-md px-2 py-1 font-mono text-xs transition-colors ${
                  isActive
                    ? "bg-emerald-500/15 font-medium text-emerald-700 dark:text-emerald-300"
                    : "text-zinc-600 hover:bg-zinc-100 dark:text-zinc-400 dark:hover:bg-zinc-800"
                }`}
              >
                <span
                  className={`h-1.5 w-1.5 rounded-full ${
                    isAlive ? "bg-emerald-500" : "bg-zinc-400 dark:bg-zinc-600"
                  }`}
                />
                <Terminal className="h-3 w-3 opacity-75" />
                {renamingId === tab.id ? (
                  <input
                    autoFocus
                    type="text"
                    value={renameDraft}
                    onChange={(e) => setRenameDraft(e.target.value)}
                    onBlur={() => commitRename(tab.id)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") commitRename(tab.id);
                      if (e.key === "Escape") setRenamingId(null);
                    }}
                    onClick={(e) => e.stopPropagation()}
                    className="w-20 rounded border border-emerald-500 bg-white px-1 text-xs text-zinc-900 outline-none dark:bg-zinc-950 dark:text-zinc-100"
                  />
                ) : (
                  <span title="Doble clic para renombrar">{tab.title}</span>
                )}
                <button
                  type="button"
                  aria-label={`Cerrar ${tab.title}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    onCloseTerminal(project.id, tab.id);
                  }}
                  className="rounded p-0.5 text-zinc-400 opacity-70 hover:bg-zinc-200 hover:text-zinc-900 group-hover:opacity-100 dark:hover:bg-zinc-700 dark:hover:text-zinc-100"
                >
                  <X className="h-3 w-3" />
                </button>
              </div>
            );
          })}

          <button
            type="button"
            onClick={() => onCreateTerminal(project.id)}
            title="Abrir nueva terminal extra"
            className="inline-flex shrink-0 items-center gap-1 rounded-md border border-dashed border-zinc-300 px-2 py-1 text-xs text-zinc-600 transition-colors hover:border-emerald-500 hover:text-emerald-600 dark:border-zinc-700 dark:text-zinc-400 dark:hover:border-emerald-500 dark:hover:text-emerald-400"
          >
            <Plus className="h-3.5 w-3.5" />
          </button>
        </div>

        {/* Acciones contextuales */}
        <div className="flex shrink-0 items-center gap-2">
          {isLogsTab ? (
            <>
              <button
                type="button"
                onClick={() => onRestart(project.id)}
                disabled={!isRunning}
                className="inline-flex items-center gap-1 rounded-md border border-zinc-300 px-2.5 py-1 text-xs text-zinc-700 transition-colors hover:bg-zinc-100 disabled:opacity-40 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
              >
                <RotateCw className="h-3.5 w-3.5" />
                Reiniciar
              </button>
              <button
                type="button"
                onClick={() => onClear(project.id)}
                className="inline-flex items-center gap-1 rounded-md border border-zinc-300 px-2.5 py-1 text-xs text-zinc-700 transition-colors hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
              >
                <Eraser className="h-3.5 w-3.5" />
                Limpiar
              </button>
            </>
          ) : (
            activeShellTab && (
              <>
                {/* No controlado: se guarda al salir del campo o con Enter */}
                {isExtraTab && (
                  <input
                    key={activeShellTab.id}
                    type="text"
                    defaultValue={activeShellTab.command ?? ""}
                    placeholder="comando al iniciar (opcional)"
                    title="Se ejecuta en esta terminal al iniciar el proyecto y recibe Ctrl+C al detenerlo"
                    onBlur={(e) => {
                      if (e.target.value.trim() !== (activeShellTab.command ?? "")) {
                        onSetTerminalCommand(project.id, activeShellTab.id, e.target.value);
                      }
                    }}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") e.currentTarget.blur();
                    }}
                    className="w-64 rounded-md border border-zinc-300 bg-white px-2 py-1 font-mono text-xs text-zinc-800 outline-none focus:border-emerald-500 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-200"
                  />
                )}
                <button
                  type="button"
                  onClick={() => onClearTerminal(activeShellTab.id)}
                  className="inline-flex items-center gap-1 rounded-md border border-zinc-300 px-2.5 py-1 text-xs text-zinc-700 transition-colors hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
                >
                  <Eraser className="h-3.5 w-3.5" />
                  Limpiar
                </button>
              </>
            )
          )}
          <button
            type="button"
            onClick={onClose}
            aria-label="Cerrar panel inferior"
            className="rounded-md p-1 text-zinc-500 transition-colors hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      {isLogsTab || !activeShellTab ? (
        <div ref={containerRef} className="min-h-0 flex-1 p-2" />
      ) : (
        <InteractiveTerminal
          key={activeShellTab.id}
          projectId={project.id}
          projectPath={project.path}
          terminalId={activeShellTab.id}
          outputBuffer={terminalBuffers[activeShellTab.id] ?? ""}
          alive={aliveTerminals[activeShellTab.id] ?? true}
          theme={theme}
          onEnsureSession={(tid, cols, rows) =>
            onEnsureTerminal(project.id, tid, cols, rows)
          }
        />
      )}
    </section>
  );
}
