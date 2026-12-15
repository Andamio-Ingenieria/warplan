import { describe, expect, it } from "vitest";
import {
  applyCompletionToInput,
  buildPtyCommandPayload,
  computeGhostSuffix,
  getCursorLineBounds,
} from "./terminalComposer";

describe("terminalComposer helpers", () => {
  it("envía comandos de una línea con \\r y multilínea con bracketed paste", () => {
    expect(buildPtyCommandPayload("git status")).toBe("git status\r");
    expect(buildPtyCommandPayload("echo 1\necho 2")).toBe(
      "\x1b[200~echo 1\necho 2\x1b[201~\r",
    );
  });

  it("calcula el sufijo ghost text desde el historial", () => {
    const history = ["git status", "git commit -m 'feat'"];
    expect(computeGhostSuffix("git st", history)).toBe("atus");
    expect(computeGhostSuffix("echo 1\necho 2", history)).toBe("");
    expect(computeGhostSuffix("unknown", history)).toBe("");
  });

  it("detecta si el cursor está en primera o última línea", () => {
    expect(getCursorLineBounds("uno\ndos\ntres", 1, 1)).toEqual({
      onFirstLine: true,
      onLastLine: false,
    });
    expect(getCursorLineBounds("uno\ndos\ntres", 5, 5)).toEqual({
      onFirstLine: false,
      onLastLine: false,
    });
    expect(getCursorLineBounds("uno\ndos\ntres", 10, 10)).toEqual({
      onFirstLine: false,
      onLastLine: true,
    });
  });

  it("aplica sugerencias de autocompletado de rutas y scripts", () => {
    const pathApplied = applyCompletionToInput("cat src/ap", 10, {
      value: "src/app.ts",
      label: "app.ts",
      kind: "path",
    });
    expect(pathApplied).toEqual({
      nextValue: "cat src/app.ts",
      nextCursor: 14,
    });

    const scriptApplied = applyCompletionToInput("npm", 3, {
      value: "npm run dev",
      label: "npm run dev",
      kind: "script",
    });
    expect(scriptApplied).toEqual({
      nextValue: "npm run dev",
      nextCursor: 11,
    });
  });
});
