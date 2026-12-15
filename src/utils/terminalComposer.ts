import type { CompletionItem } from "../types";

/**
 * Construye el payload a enviar al PTY: una línea con `\r`, o multilínea envuelta en bracketed paste
 */
export function buildPtyCommandPayload(command: string): string {
  const normalized = command.replace(/\r\n/g, "\n").replace(/\r/g, "\n");
  if (!normalized.includes("\n")) {
    return `${normalized}\r`;
  }
  return `\x1b[200~${normalized}\x1b[201~\r`;
}

/**
 * Calcula el sufijo de ghost text inline a partir del historial (solo en entrada de una línea)
 */
export function computeGhostSuffix(input: string, history: string[]): string {
  if (!input || input.includes("\n")) return "";
  const match = history.find(
    (entry) => !entry.includes("\n") && entry.length > input.length && entry.startsWith(input),
  );
  return match ? match.slice(input.length) : "";
}

/**
 * Indica si el cursor está en la primera o última línea de un textarea multilínea
 */
export function getCursorLineBounds(
  value: string,
  selectionStart: number,
  selectionEnd: number,
): { onFirstLine: boolean; onLastLine: boolean } {
  if (selectionStart !== selectionEnd) {
    return { onFirstLine: false, onLastLine: false };
  }
  const before = value.slice(0, selectionStart);
  const after = value.slice(selectionStart);
  return {
    onFirstLine: !before.includes("\n"),
    onLastLine: !after.includes("\n"),
  };
}

/**
 * Inserta una sugerencia de autocompletado reemplazando el token actual bajo el cursor
 */
export function applyCompletionToInput(
  input: string,
  cursorPos: number,
  item: CompletionItem,
): { nextValue: string; nextCursor: number } {
  const before = input.slice(0, cursorPos);
  const after = input.slice(cursorPos);

  const lastNewline = before.lastIndexOf("\n");
  const lineStart = lastNewline === -1 ? 0 : lastNewline + 1;
  const lineBefore = before.slice(lineStart);

  // Para historial o scripts completos en primer token, reemplazar toda la línea antes del cursor
  const tokensBefore = lineBefore.trimStart().split(/\s+/).filter(Boolean);
  const endsWithSpace = /\s$/.test(lineBefore);
  const isFirstToken = tokensBefore.length <= 1 && !endsWithSpace;

  if (isFirstToken && (item.kind === "history" || item.kind === "script")) {
    const leadingSpacesMatch = lineBefore.match(/^\s*/);
    const leading = leadingSpacesMatch ? leadingSpacesMatch[0] : "";
    const prefix = input.slice(0, lineStart) + leading;
    const nextValue = `${prefix}${item.value}${after}`;
    return { nextValue, nextCursor: prefix.length + item.value.length };
  }

  // Reemplazar solo el último token parcial antes del cursor
  const match = lineBefore.match(/([^\s]*)$/);
  const tokenLen = match ? match[1].length : 0;
  const replaceStart = cursorPos - tokenLen;
  const nextValue = `${input.slice(0, replaceStart)}${item.value}${after}`;
  return { nextValue, nextCursor: replaceStart + item.value.length };
}
