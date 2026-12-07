import { useEffect, useRef } from "react";
import { Terminal as XTerm } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { Eraser, RotateCw, X } from "lucide-react";
import type { ProjectConfig, ProjectRuntime } from "../types";

interface LogsDrawerProps {
  project: ProjectConfig | null;
  runtime: ProjectRuntime | null;
  logsBuffer: string;
  onClear: (projectId: string) => void;
  onRestart: (projectId: string) => void;
  onClose: () => void;
}

/**
 * Panel inferior deslizable con terminal xterm.js para visualizar logs ANSI en tiempo real
 */
export function LogsDrawer({
  project,
  runtime,
  logsBuffer,
  onClear,
  onRestart,
  onClose,
}: LogsDrawerProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const termRef = useRef<XTerm | null>(null);
  const writtenLengthRef = useRef<number>(0);

  // Inicializar instancia de xterm al cambiar de proyecto seleccionado
  useEffect(() => {
    if (!project || !containerRef.current) return;

    const term = new XTerm({
      convertEol: true,
      cursorBlink: false,
      disableStdin: true,
      fontSize: 12,
      fontFamily: "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace",
      theme: {
        background: "#09090b",
        foreground: "#e4e4e7",
        cursor: "#34d399",
      },
    });
    const fitAddon = new FitAddon();
    term.loadAddon(fitAddon);
    term.open(containerRef.current);
    fitAddon.fit();

    termRef.current = term;
    writtenLengthRef.current = 0;

    const handleResize = () => fitAddon.fit();
    window.addEventListener("resize", handleResize);

    return () => {
      window.removeEventListener("resize", handleResize);
      term.dispose();
      termRef.current = null;
      writtenLengthRef.current = 0;
    };
  }, [project?.id]);

  // Escribir únicamente los chunks nuevos en xterm sin re-renderizar todo
  useEffect(() => {
    const term = termRef.current;
    if (!term) return;

    if (logsBuffer.length < writtenLengthRef.current) {
      term.clear();
      writtenLengthRef.current = 0;
    }

    if (logsBuffer.length > writtenLengthRef.current) {
      const delta = logsBuffer.slice(writtenLengthRef.current);
      term.write(delta);
      writtenLengthRef.current = logsBuffer.length;
    }
  }, [logsBuffer]);

  if (!project) return null;

  const isRunning = runtime?.status === "running" || runtime?.status === "starting";

  return (
    <section className="flex h-72 shrink-0 flex-col border-t border-zinc-800 bg-zinc-950">
      <div className="flex items-center justify-between border-b border-zinc-800 bg-zinc-900/95 px-4 py-2">
        <div className="flex items-center gap-3">
          <span className="font-mono text-xs font-medium text-emerald-400">
            Logs · {project.name}
          </span>
          <span className="font-mono text-[11px] text-zinc-400">
            $ {project.command}
          </span>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => onRestart(project.id)}
            disabled={!isRunning}
            className="inline-flex items-center gap-1 rounded-md border border-zinc-700 px-2.5 py-1 text-xs text-zinc-300 transition-colors hover:bg-zinc-800 disabled:opacity-40"
          >
            <RotateCw className="h-3.5 w-3.5" />
            Reiniciar
          </button>
          <button
            type="button"
            onClick={() => onClear(project.id)}
            className="inline-flex items-center gap-1 rounded-md border border-zinc-700 px-2.5 py-1 text-xs text-zinc-300 transition-colors hover:bg-zinc-800"
          >
            <Eraser className="h-3.5 w-3.5" />
            Limpiar
          </button>
          <button
            type="button"
            onClick={onClose}
            aria-label="Cerrar panel de logs"
            className="rounded-md p-1 text-zinc-400 transition-colors hover:bg-zinc-800 hover:text-zinc-200"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      <div ref={containerRef} className="min-h-0 flex-1 p-2" />
    </section>
  );
}
