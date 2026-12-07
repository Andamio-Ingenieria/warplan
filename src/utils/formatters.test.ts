import { describe, expect, it } from "vitest";
import {
  buildProjectUrl,
  countConflictingPorts,
  findStartPortConflict,
  getProjectColor,
  getProjectInitials,
  statusLabel,
} from "./formatters";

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

  it("extrae iniciales de nombres compuestos y CamelCase", () => {
    expect(getProjectInitials("MCM Industrial")).toBe("MI");
    expect(getProjectInitials("OutdoorIndex")).toBe("OI");
    expect(getProjectInitials("warplan")).toBe("WA");
  });

  it("genera colores determinísticos por proyecto", () => {
    expect(getProjectColor("proj-1")).toBe(getProjectColor("proj-1"));
  });

  it("detecta conflicto de puerto con otro proyecto activo antes de iniciar", () => {
    const p1 = {
      id: "1",
      name: "OutdoorIndex",
      slug: "oi",
      path: "/tmp/oi",
      command: "make server",
      webPort: 3000,
      stack: ["Rails"],
      position: { x: 0, y: 0 },
    };
    const p2 = {
      ...p1,
      id: "2",
      name: "MCM Industrial",
      slug: "mcm",
    };

    const conflict = findStartPortConflict(p2, [p1, p2], {
      "1": {
        projectId: "1",
        status: "running",
        pid: 100,
        ports: [{ port: 3000, service: "app", source: "docker", conflict: false }],
        lastError: null,
      },
    });

    expect(conflict?.port).toBe(3000);
    expect(conflict?.conflictingProject.id).toBe("1");
  });
});
