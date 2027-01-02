import { describe, expect, it } from "vitest";
import {
  buildProjectUrl,
  collectActivePortsList,
  computeFocusViewportTarget,
  countConflictingPorts,
  findSharedPortBetweenProjects,
  findStartPortConflict,
  getConnectedProjectGroup,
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
    expect(statusLabel("building")).toBe("Compilando");
    expect(statusLabel("stopped")).toBe("Detenido");
    expect(statusLabel("error")).toBe("Error");
  });

  it("extrae iniciales de nombres compuestos y CamelCase", () => {
    expect(getProjectInitials("Mi Proyecto")).toBe("MP");
    expect(getProjectInitials("WebPortal")).toBe("WP");
    expect(getProjectInitials("warplan")).toBe("WA");
  });

  it("genera colores determinísticos por proyecto", () => {
    expect(getProjectColor("proj-1")).toBe(getProjectColor("proj-1"));
  });

  it("detecta conflicto de puerto con otro proyecto activo antes de iniciar", () => {
    const p1 = {
      id: "1",
      name: "Web Portal",
      slug: "web-portal",
      path: "/tmp/web-portal",
      command: "make server",
      webPort: 3000,
      stack: ["Rails"],
      position: { x: 0, y: 0 },
    };
    const p2 = {
      ...p1,
      id: "2",
      name: "API Core",
      slug: "api-core",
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

  it("obtiene el grupo completo de proyectos conectados por aristas", () => {
    const group = getConnectedProjectGroup("a", [
      { id: "a->b", source: "a", target: "b" },
      { id: "b->c", source: "b", target: "c" },
      { id: "x->y", source: "x", target: "y" },
    ]);
    expect(group.sort()).toEqual(["a", "b", "c"]);
  });

  it("detecta puerto compartido al conectar dos proyectos", () => {
    const a = {
      id: "a",
      name: "Front",
      slug: "front",
      path: "/tmp/a",
      command: "npm run dev",
      webPort: 3000,
      stack: ["React"],
      position: { x: 0, y: 0 },
    };
    const b = { ...a, id: "b", name: "Back", slug: "back", webPort: 3000 };
    expect(findSharedPortBetweenProjects(a, b, {})).toBe(3000);
  });

  it("consolida y ordena los puertos activos de todos los proyectos", () => {
    const a = {
      id: "a",
      name: "Front",
      slug: "front",
      path: "/tmp/a",
      command: "npm run dev",
      webPort: 5173,
      stack: ["Vite"],
      position: { x: 0, y: 0 },
    };
    const b = { ...a, id: "b", name: "API", slug: "api", webPort: 3000 };

    const list = collectActivePortsList([a, b], {
      a: {
        projectId: "a",
        status: "running",
        pid: 1,
        ports: [{ port: 5173, service: "vite", source: "local", conflict: false }],
        lastError: null,
      },
      b: {
        projectId: "b",
        status: "running",
        pid: 2,
        ports: [
          { port: 5432, service: "postgres", source: "docker", conflict: false },
          { port: 3000, service: "web", source: "docker", conflict: false },
        ],
        lastError: null,
      },
    });

    expect(list.map((e) => e.port)).toEqual([3000, 5173, 5432]);
  });

  it("calcula el centro y zoom moderado al enfocar un nodo", () => {
    const far = computeFocusViewportTarget({ x: 100, y: 200 }, {}, 0.4);
    expect(far).toEqual({ centerX: 260, centerY: 315, zoom: 0.9 });

    const alreadyNear = computeFocusViewportTarget(
      { x: 100, y: 200 },
      { width: 320, height: 240 },
      0.95,
    );
    expect(alreadyNear).toEqual({ centerX: 260, centerY: 320, zoom: 0.95 });
  });
});
