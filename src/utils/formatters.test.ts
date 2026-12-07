import { describe, expect, it } from "vitest";
import { buildProjectUrl, countConflictingPorts, statusLabel } from "./formatters";

describe("formatters", () => {
  it("construye URLs locales con o sin puerto según proxyPort", () => {
    expect(buildProjectUrl("mi-api", 8080)).toBe("http://mi-api.localhost:8080");
    expect(buildProjectUrl("mi-api", 80)).toBe("http://mi-api.localhost");
  });

  it("cuenta puertos únicos en conflicto entre runtimes", () => {
    const count = countConflictingPorts({
      p1: {
        projectId: "p1",
        status: "running",
        pid: 100,
        ports: [
          { port: 3000, service: "web", source: "local", conflict: true },
          { port: 5432, service: "db", source: "docker", conflict: false },
        ],
        lastError: null,
      },
      p2: {
        projectId: "p2",
        status: "running",
        pid: 200,
        ports: [{ port: 3000, service: "node", source: "local", conflict: true }],
        lastError: null,
      },
    });
    expect(count).toBe(1);
  });

  it("traduce correctamente las etiquetas de estado", () => {
    expect(statusLabel("running")).toBe("Activo");
    expect(statusLabel("stopped")).toBe("Detenido");
    expect(statusLabel("error")).toBe("Error");
  });
});
