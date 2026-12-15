import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CornerDownLeft, History, Keyboard, Search, Sparkles } from "lucide-react";
import type { CompletionItem } from "../types";
import {
  applyCompletionToInput,
  buildPtyCommandPayload,
  computeGhostSuffix,
  getCursorLineBounds,
} from "../utils/terminalComposer";

interface CommandComposerProps {
  projectId: string;
  terminalId: string;
  promptLabel: string;
  alive: boolean;
  inputRef?: React.RefObject<HTMLTextAreaElement>;
  onEnableRawMode: () => void;
}

/**
 * Editor de comandos estilo Warp acoplado al PTY: soporta edición libre, pegado multilínea,
 * historial unificado (↑/↓ y Ctrl+R) y autocompletado (ghost text + Tab)
 */
export function CommandComposer({
  projectId,
  terminalId,
  promptLabel,
  alive,
  inputRef,
  onEnableRawMode,
}: CommandComposerProps) {
  const [value, setValue] = useState("");
  const [history, setHistory] = useState<string[]>([]);
  const [historyIndex, setHistoryIndex] = useState<number>(-1);
  const draftRef = useRef<string>("");
  const internalRef = useRef<HTMLTextAreaElement>(null);
  const textareaRef = inputRef ?? internalRef;

  const [completions, setCompletions] = useState<CompletionItem[]>([]);
  const [completionIndex, setCompletionIndex] = useState(0);
  const [showCompletions, setShowCompletions] = useState(false);

  const [searchOpen, setSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<string[]>([]);
  const [searchIndex, setSearchIndex] = useState(0);
  const searchInputRef = useRef<HTMLInputElement>(null);

  const loadHistory = useCallback(async () => {
    try {
      const items = await invoke<string[]>("get_shell_history", {
        projectId,
        query: null,
        limit: 150,
      });
      setHistory(items);
    } catch {
      // Ignorar si aún no hay historial disponible
    }
  }, [projectId]);

  useEffect(() => {
    void loadHistory();
  }, [loadHistory, terminalId]);

  // Enfocar automáticamente el composer al abrir o cambiar de pestaña Shell
  useEffect(() => {
    if (!alive) return;
    const frame = requestAnimationFrame(() => {
      textareaRef.current?.focus();
    });
    return () => cancelAnimationFrame(frame);
  }, [terminalId, alive, textareaRef]);

  // Auto-ajustar altura del textarea entre 1 y 8 líneas
  useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = "auto";
    const maxHeight = 160;
    el.style.height = `${Math.min(el.scrollHeight, maxHeight)}px`;
  }, [value]);

  // Enfoque al abrir búsqueda incremental Ctrl+R
  useEffect(() => {
    if (!searchOpen) return;
    searchInputRef.current?.focus();
    void (async () => {
      try {
        const items = await invoke<string[]>("get_shell_history", {
          projectId,
          query: searchQuery || null,
          limit: 30,
        });
        setSearchResults(items);
        setSearchIndex(0);
      } catch {
        setSearchResults([]);
      }
    })();
  }, [searchOpen, searchQuery, projectId]);

  const ghostSuffix = useMemo(() => {
    const el = textareaRef.current;
    const atEnd = el ? el.selectionStart === value.length && el.selectionEnd === value.length : true;
    if (!atEnd || showCompletions) return "";
    return computeGhostSuffix(value, history);
  }, [value, history, showCompletions]);

  const sendInterrupt = useCallback(async () => {
    if (!alive) return;
    try {
      await invoke("write_terminal_input", { terminalId, data: "\x03" });
    } catch {
      // Ignorar si la sesión ya cerró
    }
  }, [alive, terminalId]);

  const submitCommand = useCallback(async () => {
    if (!alive) return;
    const raw = value;
    const payload = buildPtyCommandPayload(raw);

    setValue("");
    setHistoryIndex(-1);
    draftRef.current = "";
    setShowCompletions(false);

    try {
      await invoke("write_terminal_input", { terminalId, data: payload });
      if (raw.trim().length > 0) {
        await invoke("record_terminal_command", { projectId, command: raw });
        void loadHistory();
      }
    } catch {
      // Ignorar error si el PTY cerró justo al enviar
    }
  }, [alive, value, terminalId, projectId, loadHistory]);

  const triggerAutocomplete = useCallback(async () => {
    const el = textareaRef.current;
    const cursorPos = el?.selectionStart ?? value.length;

    try {
      const items = await invoke<CompletionItem[]>("complete_terminal_input", {
        projectId,
        terminalId,
        input: value,
        cursorPos,
      });

      if (items.length === 0) {
        if (ghostSuffix) {
          setValue((prev) => prev + ghostSuffix);
        }
        setShowCompletions(false);
        return;
      }

      if (items.length === 1) {
        const applied = applyCompletionToInput(value, cursorPos, items[0]);
        setValue(applied.nextValue);
        setShowCompletions(false);
        requestAnimationFrame(() => {
          textareaRef.current?.setSelectionRange(applied.nextCursor, applied.nextCursor);
        });
        return;
      }

      setCompletions(items);
      setCompletionIndex(0);
      setShowCompletions(true);
    } catch {
      setShowCompletions(false);
    }
  }, [projectId, terminalId, value, ghostSuffix]);

  const acceptCompletion = useCallback(
    (item: CompletionItem) => {
      const el = textareaRef.current;
      const cursorPos = el?.selectionStart ?? value.length;
      const applied = applyCompletionToInput(value, cursorPos, item);
      setValue(applied.nextValue);
      setShowCompletions(false);
      requestAnimationFrame(() => {
        textareaRef.current?.focus();
        textareaRef.current?.setSelectionRange(applied.nextCursor, applied.nextCursor);
      });
    },
    [value],
  );

  function handleKeyDown(e: React.KeyboardEvent<HTMLTextAreaElement>) {
    const el = e.currentTarget;

    // Ctrl+R -> búsqueda incremental en historial
    if (e.ctrlKey && e.key.toLowerCase() === "r") {
      e.preventDefault();
      setSearchQuery(value.trim());
      setSearchOpen((prev) => !prev);
      return;
    }

    // Ctrl+Space -> abrir menú de autocompletado
    if (e.ctrlKey && e.key === " ") {
      e.preventDefault();
      void triggerAutocomplete();
      return;
    }

    // Ctrl+C sin texto seleccionado -> enviar SIGINT al PTY
    if (e.ctrlKey && !e.metaKey && e.key.toLowerCase() === "c") {
      const hasSelection = el.selectionStart !== el.selectionEnd;
      if (!hasSelection) {
        e.preventDefault();
        void sendInterrupt();
        return;
      }
    }

    // Navegación cuando el popup de autocompletado está abierto
    if (showCompletions && completions.length > 0) {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setCompletionIndex((idx) => (idx + 1) % completions.length);
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        setCompletionIndex((idx) => (idx - 1 + completions.length) % completions.length);
        return;
      }
      if (e.key === "Tab" || (e.key === "Enter" && !e.shiftKey)) {
        e.preventDefault();
        acceptCompletion(completions[completionIndex]);
        return;
      }
      if (e.key === "Escape") {
        e.preventDefault();
        setShowCompletions(false);
        return;
      }
    }

    // Tab -> autocompletar
    if (e.key === "Tab") {
      e.preventDefault();
      void triggerAutocomplete();
      return;
    }

    // Flecha derecha al final acepta ghost text
    if (
      e.key === "ArrowRight" &&
      ghostSuffix &&
      el.selectionStart === value.length &&
      el.selectionEnd === value.length
    ) {
      e.preventDefault();
      setValue((prev) => prev + ghostSuffix);
      return;
    }

    // Enter estilo Warp: Enter envía siempre; Shift+Enter inserta nueva línea
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void submitCommand();
      return;
    }

    // Navegación de historial con ↑ / ↓ cuando el cursor está en primera / última línea
    const { onFirstLine, onLastLine } = getCursorLineBounds(
      value,
      el.selectionStart,
      el.selectionEnd,
    );

    if (e.key === "ArrowUp" && onFirstLine && history.length > 0) {
      e.preventDefault();
      if (historyIndex === -1) {
        draftRef.current = value;
      }
      const nextIdx = Math.min(historyIndex + 1, history.length - 1);
      setHistoryIndex(nextIdx);
      setValue(history[nextIdx]);
      setShowCompletions(false);
      return;
    }

    if (e.key === "ArrowDown" && onLastLine && historyIndex >= 0) {
      e.preventDefault();
      const nextIdx = historyIndex - 1;
      setHistoryIndex(nextIdx);
      setValue(nextIdx === -1 ? draftRef.current : history[nextIdx]);
      setShowCompletions(false);
    }
  }

  return (
    <div className="relative border-t border-zinc-200 bg-white px-3 py-2 dark:border-zinc-800 dark:bg-zinc-900">
      {/* Popover de búsqueda incremental Ctrl+R */}
      {searchOpen && (
        <div className="absolute bottom-full left-3 right-3 z-30 mb-1.5 rounded-lg border border-zinc-200 bg-white p-2 shadow-xl dark:border-zinc-700 dark:bg-zinc-900">
          <div className="flex items-center gap-2 border-b border-zinc-200 pb-1.5 dark:border-zinc-800">
            <Search className="h-3.5 w-3.5 text-emerald-500" />
            <input
              ref={searchInputRef}
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape") {
                  e.preventDefault();
                  setSearchOpen(false);
                  textareaRef.current?.focus();
                } else if (e.key === "ArrowDown" && searchResults.length > 0) {
                  e.preventDefault();
                  setSearchIndex((i) => (i + 1) % searchResults.length);
                } else if (e.key === "ArrowUp" && searchResults.length > 0) {
                  e.preventDefault();
                  setSearchIndex((i) => (i - 1 + searchResults.length) % searchResults.length);
                } else if (e.key === "Enter" && searchResults[searchIndex]) {
                  e.preventDefault();
                  setValue(searchResults[searchIndex]);
                  setSearchOpen(false);
                  textareaRef.current?.focus();
                }
              }}
              placeholder="Buscar en historial (Enter para insertar, Esc para cerrar)..."
              className="w-full bg-transparent font-mono text-xs text-zinc-900 outline-none dark:text-zinc-100"
            />
          </div>
          <div className="mt-1 max-h-40 overflow-y-auto">
            {searchResults.length === 0 ? (
              <p className="px-2 py-1.5 text-xs text-zinc-500">Sin coincidencias en el historial.</p>
            ) : (
              searchResults.map((cmd, idx) => (
                <button
                  key={`${cmd}-${idx}`}
                  type="button"
                  onClick={() => {
                    setValue(cmd);
                    setSearchOpen(false);
                    textareaRef.current?.focus();
                  }}
                  className={`block w-full truncate rounded px-2 py-1 text-left font-mono text-xs ${
                    idx === searchIndex
                      ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                      : "text-zinc-700 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
                  }`}
                >
                  {cmd}
                </button>
              ))
            )}
          </div>
        </div>
      )}

      {/* Menú de autocompletado (Tab / Ctrl+Space) */}
      {showCompletions && completions.length > 0 && (
        <div className="absolute bottom-full left-3 z-30 mb-1.5 max-h-52 w-[420px] max-w-[calc(100%-1.5rem)] overflow-y-auto rounded-lg border border-zinc-200 bg-white p-1 shadow-xl dark:border-zinc-700 dark:bg-zinc-900">
          {completions.map((item, idx) => (
            <button
              key={`${item.kind}-${item.value}`}
              type="button"
              onClick={() => acceptCompletion(item)}
              className={`flex w-full items-center justify-between gap-2 rounded px-2 py-1 text-left font-mono text-xs ${
                idx === completionIndex
                  ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                  : "text-zinc-700 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
              }`}
            >
              <span className="truncate">{item.label}</span>
              <span className="shrink-0 rounded bg-zinc-100 px-1.5 py-0.5 text-[10px] text-zinc-500 dark:bg-zinc-800 dark:text-zinc-400">
                {item.detail ?? item.kind}
              </span>
            </button>
          ))}
        </div>
      )}

      <div className="flex items-start gap-2 rounded-lg border border-zinc-200 bg-zinc-50 px-2.5 py-1.5 transition-colors focus-within:border-emerald-500/70 focus-within:ring-1 focus-within:ring-emerald-500/30 dark:border-zinc-700/80 dark:bg-zinc-950">
        <span className="flex shrink-0 items-center gap-1.5 py-1 font-mono text-xs leading-5">
          <span className="max-w-[120px] truncate text-zinc-500 dark:text-zinc-400">
            {promptLabel}
          </span>
          <span className="font-semibold text-emerald-600 dark:text-emerald-400">❯</span>
        </span>

        <div className="relative min-w-0 flex-1">
          {/* Ghost text inline alineado con el textarea cuando es una sola línea */}
          {ghostSuffix && (
            <div
              aria-hidden="true"
              className="pointer-events-none absolute inset-0 overflow-hidden whitespace-pre py-1 font-mono text-xs leading-5 text-transparent"
            >
              <span>{value}</span>
              <span className="text-zinc-400 dark:text-zinc-600">{ghostSuffix}</span>
            </div>
          )}

          <textarea
            ref={textareaRef}
            rows={1}
            value={value}
            disabled={!alive}
            onChange={(e) => {
              setValue(e.target.value);
              setHistoryIndex(-1);
              setShowCompletions(false);
            }}
            onKeyDown={handleKeyDown}
            placeholder={
              alive
                ? "Escribe o pega comandos multilínea (Enter envía · Shift+Enter nueva línea · Tab completa · Ctrl+R historial)"
                : "La shell finalizó. Reinicia para seguir escribiendo."
            }
            className="relative z-10 block w-full resize-none bg-transparent py-1 font-mono text-xs leading-5 text-zinc-900 outline-none placeholder:text-zinc-400 disabled:opacity-50 dark:text-zinc-100 dark:placeholder:text-zinc-500"
          />
        </div>

        <div className="flex shrink-0 items-center gap-1 py-0.5">
          <button
            type="button"
            title="Buscar en historial (Ctrl+R)"
            onClick={() => {
              setSearchQuery(value.trim());
              setSearchOpen((prev) => !prev);
            }}
            className="rounded p-1 text-zinc-500 hover:bg-zinc-100 hover:text-zinc-800 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
          >
            <History className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Autocompletar (Tab)"
            disabled={!alive}
            onClick={() => void triggerAutocomplete()}
            className="rounded p-1 text-zinc-500 hover:bg-zinc-100 hover:text-zinc-800 disabled:opacity-40 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
          >
            <Sparkles className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Enviar Ctrl+C al proceso actual"
            disabled={!alive}
            onClick={() => void sendInterrupt()}
            className="rounded border border-zinc-200 px-1.5 py-0.5 font-mono text-[10px] text-zinc-600 hover:bg-zinc-100 disabled:opacity-40 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
          >
            ^C
          </button>
          <button
            type="button"
            title="Cambiar a modo directo (Raw PTY)"
            onClick={onEnableRawMode}
            className="inline-flex items-center gap-1 rounded border border-zinc-200 px-1.5 py-0.5 text-[10px] text-zinc-600 hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
          >
            <Keyboard className="h-3 w-3" />
            Raw
          </button>
          <button
            type="button"
            title="Enviar comando (Enter)"
            disabled={!alive}
            onClick={() => void submitCommand()}
            className="inline-flex items-center gap-1 rounded bg-emerald-600 px-2 py-1 text-[11px] font-medium text-white hover:bg-emerald-500 disabled:opacity-40"
          >
            <CornerDownLeft className="h-3 w-3" />
          </button>
        </div>
      </div>
    </div>
  );
}
