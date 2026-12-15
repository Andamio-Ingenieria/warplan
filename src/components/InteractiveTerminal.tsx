import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Terminal as XTerm } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { RotateCw, TerminalSquare } from "lucide-react";
import type { ThemeMode } from "../types";
import { CommandComposer } from "./CommandComposer";

interface InteractiveTerminalProps {
  projectId: string;
  projectPath: string;
  terminalId: string;
  outputBuffer: string;
  alive: boolean;
  theme: ThemeMode;
  onEnsureSession: (terminalId: string, cols: number, rows: number) => void;
}

function getTerminalTheme(theme: ThemeMode, showCursor: boolean) {
  const cursorColor = showCursor
    ? theme === "light"
      ? "#059669"
      : "#34d399"
    : "transparent";

  return theme === "light"
    ? {
        background: "#fafafa",
        foreground: "#18181b",
        cursor: cursorColor,
        cursorAccent: showCursor ? "#fafafa" : "transparent",
      }
    : {
        background: "#09090b",
        foreground: "#e4e4e7",
        cursor: cursorColor,
        cursorAccent: showCursor ? "#09090b" : "transparent",
      };
}

function getFolderLabel(path: string): string {
  const normalized = path.replace(/[\\/]+$/, "");
  const parts = normalized.split(/[\\/]/);
  return parts[parts.length - 1] || normalized || "~";
}

/**
 * Terminal interactiva xterm.js conectada a un PTY real, con CommandComposer inferior
 * y cambio automático a modo Raw PTY para programas de pantalla completa (vim, htop, etc.)
 */
export function InteractiveTerminal({
  projectId,
  projectPath,
  terminalId,
  outputBuffer,
  alive,
  theme,
  onEnsureSession,
}: InteractiveTerminalProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const composerInputRef = useRef<HTMLTextAreaElement>(null);
  const termRef = useRef<XTerm | null>(null);
  const fitRef = useRef<FitAddon | null>(null);
  const writtenLengthRef = useRef<number>(0);

  const [rawMode, setRawMode] = useState(false);
  const rawModeRef = useRef(rawMode);
  rawModeRef.current = rawMode;

  const ensureRef = useRef(onEnsureSession);
  ensureRef.current = onEnsureSession;
  const promptLabel = getFolderLabel(projectPath);

  // Inicializar xterm.js y asegurar sesión PTY para la pestaña activa
  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const term = new XTerm({
      convertEol: false,
      cursorBlink: false,
      cursorInactiveStyle: "none",
      disableStdin: true,
      fontSize: 12,
      fontFamily: "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace",
      theme: getTerminalTheme(theme, false),
    });
    const fitAddon = new FitAddon();
    term.loadAddon(fitAddon);
    term.open(container);
    fitAddon.fit();

    termRef.current = term;
    fitRef.current = fitAddon;
    writtenLengthRef.current = 0;

    ensureRef.current(terminalId, term.cols, term.rows);

    const dataDisposable = term.onData((data) => {
      if (!rawModeRef.current) return;
      void invoke("write_terminal_input", { terminalId, data }).catch(() => {});
    });

    const resizeObserver = new ResizeObserver(() => {
      fitAddon.fit();
      void invoke("resize_terminal", {
        terminalId,
        cols: term.cols,
        rows: term.rows,
      }).catch(() => {});
    });
    resizeObserver.observe(container);

    return () => {
      resizeObserver.disconnect();
      dataDisposable.dispose();
      term.dispose();
      termRef.current = null;
      fitRef.current = null;
      writtenLengthRef.current = 0;
    };
  }, [terminalId]);

  // Sincronizar tema, visibilidad del cursor y stdin según modo Composer vs Raw PTY
  useEffect(() => {
    const term = termRef.current;
    if (!term) return;
    term.options.disableStdin = !rawMode;
    term.options.cursorBlink = rawMode;
    term.options.cursorInactiveStyle = rawMode ? "outline" : "none";
    term.options.theme = getTerminalTheme(theme, rawMode);
  }, [theme, rawMode]);

  // Escribir chunks nuevos en xterm.js y detectar alternate screen para TUI
  useEffect(() => {
    const term = termRef.current;
    if (!term) return;

    if (outputBuffer.length < writtenLengthRef.current) {
      term.clear();
      writtenLengthRef.current = 0;
    }

    if (outputBuffer.length > writtenLengthRef.current) {
      const delta = outputBuffer.slice(writtenLengthRef.current);
      term.write(delta);
      writtenLengthRef.current = outputBuffer.length;

      if (delta.includes("\x1b[?1049h")) {
        setRawMode(true);
        term.focus();
      } else if (delta.includes("\x1b[?1049l")) {
        setRawMode(false);
      }
    }
  }, [outputBuffer]);

  function handleRestartShell() {
    const term = termRef.current;
    onEnsureSession(terminalId, term?.cols ?? 100, term?.rows ?? 24);
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div
        ref={containerRef}
        onClick={() => {
          if (rawMode) {
            termRef.current?.focus();
            return;
          }
          // Si el usuario hace click en la salida sin seleccionar texto, llevar el foco al Composer
          if (!termRef.current?.hasSelection()) {
            composerInputRef.current?.focus();
          }
        }}
        className="min-h-0 flex-1 p-2"
      />

      {!alive && (
        <div className="flex items-center justify-between border-t border-amber-500/30 bg-amber-500/10 px-3 py-1.5 text-xs text-amber-700 dark:text-amber-300">
          <span>La sesión de shell ha finalizado.</span>
          <button
            type="button"
            onClick={handleRestartShell}
            className="inline-flex items-center gap-1 rounded bg-amber-600 px-2 py-0.5 text-[11px] font-medium text-white hover:bg-amber-500"
          >
            <RotateCw className="h-3 w-3" />
            Reiniciar shell
          </button>
        </div>
      )}

      {rawMode ? (
        <div className="flex items-center justify-between border-t border-zinc-200 bg-zinc-100 px-3 py-1.5 text-xs text-zinc-700 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-300">
          <span className="inline-flex items-center gap-1.5 font-mono text-[11px]">
            <TerminalSquare className="h-3.5 w-3.5 text-emerald-500" />
            Modo Directo (Raw PTY) activo — las teclas van directo a la terminal
          </span>
          <button
            type="button"
            onClick={() => setRawMode(false)}
            className="rounded border border-zinc-300 px-2 py-0.5 text-[11px] font-medium hover:bg-zinc-200 dark:border-zinc-700 dark:hover:bg-zinc-800"
          >
            Volver al Editor
          </button>
        </div>
      ) : (
        <CommandComposer
          projectId={projectId}
          terminalId={terminalId}
          promptLabel={promptLabel}
          alive={alive}
          inputRef={composerInputRef}
          onEnableRawMode={() => {
            setRawMode(true);
            termRef.current?.focus();
          }}
        />
      )}
    </div>
  );
}
