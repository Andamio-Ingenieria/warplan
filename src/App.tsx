import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Background,
  BackgroundVariant,
  Controls,
  MiniMap,
  ReactFlow,
  applyNodeChanges,
  type Connection,
  type Edge,
  type MiniMapNodeProps,
  type NodeChange,
  type ReactFlowInstance,
  type Viewport,
} from "@xyflow/react";
import {
  AlertTriangle,
  Check,
  Map as MapIcon,
  Moon,
  Pencil,
  Plus,
  Radiation,
  Radio,
  Sun,
  X,
} from "lucide-react";

import { ActivePortsPanel } from "./components/ActivePortsPanel";
import { BuildConfirmModal } from "./components/BuildConfirmModal";
import { DeletableEdge, type WarplanEdge } from "./components/DeletableEdge";
import { UpdateButton } from "./components/UpdateButton";
import { LogsDrawer } from "./components/LogsDrawer";
import { PortConflictModal } from "./components/PortConflictModal";
import { ProjectModal } from "./components/ProjectModal";
import { ProjectNode, type WarplanNode } from "./components/ProjectNode";
import { StopAllModal } from "./components/StopAllModal";
import type {
  ExternalPortOccupant,
  InitialWarplanState,
  PortConflictDetectedEvent,
  ProjectConfig,
  ProjectLogEvent,
  ProjectRuntime,
  SavedTerminalTab,
  TerminalExitEvent,
  ContainerLogsEvent,
  TerminalOutputEvent,
  TerminalSessionInfo,
  ThemeMode,
  WarplanStore,
} from "./types";
import {
  collectActivePortsList,
  computeFocusViewportTarget,
  countConflictingPorts,
  findSharedPortBetweenProjects,
  findStartPortConflict,
  getConnectedProjectGroup,
  getProjectColor,
  getProjectInitials,
} from "./utils/formatters";
import {
  getTerrainThemeClasses,
  resolveTerrain,
  TERRAIN_OPTIONS,
  type TerrainId,
} from "./utils/terrains";

const nodeTypes = {
  projectNode: ProjectNode,
};

const edgeTypes = {
  warplanEdge: DeletableEdge,
};

export function App() {
  const [store, setStore] = useState<WarplanStore>({
    proxyPort: 8080,
    projects: [],
    edges: [],
    mapTerrain: "dark",
    theme: "dark",
  });
  const [runtimes, setRuntimes] = useState<Record<string, ProjectRuntime>>({});
  const [logsByProject, setLogsByProject] = useState<Record<string, string>>({});
  const [activeTabByProject, setActiveTabByProject] = useState<Record<string, string>>({});
  const [terminalBuffers, setTerminalBuffers] = useState<Record<string, string>>({});
  const [containerTabsByProject, setContainerTabsByProject] = useState<
    Record<string, SavedTerminalTab[]>
  >({});
  const [aliveTerminals, setAliveTerminals] = useState<Record<string, boolean>>({});
  const lastTerminalSeqRef = useRef<Record<string, number>>({});
  const [nodes, setNodes] = useState<WarplanNode[]>([]);

  const [selectedLogsId, setSelectedLogsId] = useState<string | null>(null);
  const [modalOpen, setModalOpen] = useState(false);
  const [stopAllConfirmOpen, setStopAllConfirmOpen] = useState(false);
  const [exitConfirmOpen, setExitConfirmOpen] = useState(false);
  const [pendingBuildProject, setPendingBuildProject] = useState<ProjectConfig | null>(null);
  const [damagedIds, setDamagedIds] = useState<Record<string, boolean>>({});
  const [editingProject, setEditingProject] = useState<ProjectConfig | null>(null);
  const [bannerError, setBannerError] = useState<string | null>(null);
  const [bannerWarning, setBannerWarning] = useState<string | null>(null);
  const [editingProxyPort, setEditingProxyPort] = useState(false);
  const [proxyPortDraft, setProxyPortDraft] = useState("8080");
  const [viewport, setViewport] = useState<Viewport>({ x: 0, y: 0, zoom: 1 });
  const flowInstanceRef = useRef<ReactFlowInstance<WarplanNode, WarplanEdge> | null>(null);
  const nodesRef = useRef<WarplanNode[]>([]);
  nodesRef.current = nodes;
  const storeRef = useRef<WarplanStore>(store);
  storeRef.current = store;
  const runtimesRef = useRef<Record<string, ProjectRuntime>>(runtimes);
  runtimesRef.current = runtimes;
  const [pendingConflict, setPendingConflict] = useState<{
    target: ProjectConfig;
    conflictMemberId: string;
    groupIds: string[];
    conflicting: ProjectConfig | null;
    externalOccupant: ExternalPortOccupant | null;
    port: number;
    suggestedPort: number | null;
  } | null>(null);

  const runStartGroup = useCallback(
    async (
      primaryId: string,
      groupIds: string[],
      portOverrideByProject?: Record<string, number>,
    ) => {
      setBannerError(null);
      setSelectedLogsId(primaryId);
      for (const id of groupIds) {
        const rt = runtimes[id];
        if (rt && (rt.status === "running" || rt.status === "starting")) {
          continue;
        }
        try {
          await invoke("start_project", {
            projectId: id,
            portOverride: portOverrideByProject?.[id] ?? null,
          });
        } catch (err) {
          setBannerError(String(err));
        }
      }
    },
    [runtimes],
  );

  const openConflictDialog = useCallback(
    async (params: {
      target: ProjectConfig;
      conflictMemberId: string;
      groupIds: string[];
      conflicting: ProjectConfig | null;
      externalOccupant: ExternalPortOccupant | null;
      port: number;
      allowAlternatePort?: boolean;
    }) => {
      const canUseAlternate = params.allowAlternatePort !== false;
      let suggestedPort: number | null = null;
      if (canUseAlternate) {
        try {
          suggestedPort = await invoke<number | null>("find_next_available_port", {
            basePort: params.port,
          });
        } catch {
          suggestedPort = params.port + 1;
        }
      }
      setPendingConflict({ ...params, suggestedPort });
    },
    [aliveTerminals],
  );

  const handleStart = useCallback(
    async (projectId: string) => {
      const target = store.projects.find((p) => p.id === projectId);
      if (!target) return;

      const groupIds = getConnectedProjectGroup(projectId, store.edges);
      const groupSet = new Set(groupIds);

      // Revisar conflicto de puertos contra proyectos externos al grupo
      const externalProjects = store.projects.filter((p) => !groupSet.has(p.id));
      for (const id of groupIds) {
        const member = store.projects.find((p) => p.id === id);
        if (!member) continue;
        const conflict = findStartPortConflict(
          member,
          [member, ...externalProjects],
          runtimes,
        );
        if (conflict) {
          await openConflictDialog({
            target,
            conflictMemberId: member.id,
            groupIds,
            conflicting: conflict.conflictingProject,
            externalOccupant: null,
            port: conflict.port,
          });
          return;
        }
      }

      // Revisar si algún puerto fijo del grupo (Docker Compose resuelto con .env + webPort) está ocupado externamente
      for (const id of groupIds) {
        const member = store.projects.find((p) => p.id === id);
        if (!member) continue;
        try {
          const externals = await invoke<ExternalPortOccupant[]>(
            "check_project_port_conflicts",
            { projectId: member.id },
          );
          if (externals.length > 0) {
            const first = externals[0];
            await openConflictDialog({
              target,
              conflictMemberId: member.id,
              groupIds,
              conflicting: null,
              externalOccupant: first,
              port: first.port,
              allowAlternatePort: member.webPort === first.port,
            });
            return;
          }
        } catch {
          // Si falla la inspección externa, continuamos con el arranque normal
        }
      }

      await runStartGroup(projectId, groupIds);
    },
    [store.projects, store.edges, runtimes, runStartGroup, openConflictDialog],
  );

  const handleStop = useCallback(
    async (projectId: string) => {
      setBannerError(null);
      const groupIds = getConnectedProjectGroup(projectId, store.edges);
      for (const id of groupIds) {
        try {
          await invoke("stop_project", { projectId: id });
        } catch (err) {
          setBannerError(String(err));
        }
      }
    },
    [store.edges],
  );

  const triggerDamage = useCallback((projectIds: string[]) => {
    if (projectIds.length === 0) return;
    setDamagedIds((prev) => {
      const next = { ...prev };
      for (const id of projectIds) {
        next[id] = true;
      }
      return next;
    });
    setTimeout(() => {
      setDamagedIds((prev) => {
        const next = { ...prev };
        for (const id of projectIds) {
          delete next[id];
        }
        return next;
      });
    }, 520);
  }, []);

  const runBuildProject = useCallback(async (projectId: string) => {
    setBannerError(null);
    setSelectedLogsId(projectId);
    try {
      await invoke("build_project", { projectId });
    } catch (err) {
      setBannerError(String(err));
    }
  }, []);

  const handleBuild = useCallback(
    async (projectId: string) => {
      const target = store.projects.find((p) => p.id === projectId);
      if (!target || !target.buildCommand?.trim()) return;

      const rt = runtimes[projectId];
      if (rt && (rt.status === "running" || rt.status === "starting")) {
        setPendingBuildProject(target);
        return;
      }

      await runBuildProject(projectId);
    },
    [store.projects, runtimes, runBuildProject],
  );

  const handleStopAll = useCallback(async () => {
    setBannerError(null);
    const activeIds = Object.values(runtimes)
      .filter((r) => r.status === "running" || r.status === "starting")
      .map((r) => r.projectId);
    triggerDamage(activeIds);
    try {
      await invoke("stop_all_projects");
    } catch (err) {
      setBannerError(String(err));
    }
  }, [runtimes, triggerDamage]);

  const handleRestart = useCallback(
    async (projectId: string) => {
      await handleStop(projectId);
      setTimeout(() => {
        void handleStart(projectId);
      }, 1100);
    },
    [handleStart, handleStop],
  );

  const handleDelete = useCallback(async (projectId: string) => {
    try {
      const nextStore = await invoke<WarplanStore>("delete_project", { projectId });
      setStore(nextStore);
      setSelectedLogsId((prev) => (prev === projectId ? null : prev));
    } catch (err) {
      setBannerError(String(err));
    }
  }, []);

  const handleOpenUrl = useCallback(async (url: string) => {
    try {
      await openUrl(url);
    } catch (err) {
      setBannerError(String(err));
    }
  }, []);

  // Abre el grupo conectado por relaciones en una sola ventana de VS Code
  const handleOpenInVscode = useCallback(
    async (projectId: string) => {
      try {
        await invoke("open_in_vscode", {
          projectIds: getConnectedProjectGroup(projectId, store.edges),
        });
      } catch (err) {
        setBannerError(String(err));
      }
    },
    [store.edges],
  );

  const handleCreateTerminal = useCallback(async (projectId: string) => {
    try {
      const res = await invoke<{ session: TerminalSessionInfo; store: WarplanStore }>(
        "create_project_terminal",
        { projectId, cols: 100, rows: 24, title: null },
      );
      setStore(res.store);
      lastTerminalSeqRef.current[res.session.id] = 0;
      setAliveTerminals((prev) => ({ ...prev, [res.session.id]: true }));
      setSelectedLogsId(projectId);
      setActiveTabByProject((prev) => ({ ...prev, [projectId]: res.session.id }));
    } catch (err) {
      setBannerError(String(err));
    }
  }, []);

  const handleCloseTerminal = useCallback(
    async (projectId: string, terminalId: string) => {
      try {
        const nextStore = await invoke<WarplanStore>("close_project_terminal", {
          projectId,
          terminalId,
        });
        setStore(nextStore);
        setAliveTerminals((prev) => {
          const copy = { ...prev };
          delete copy[terminalId];
          return copy;
        });
        setTerminalBuffers((prev) => {
          const copy = { ...prev };
          delete copy[terminalId];
          return copy;
        });
        setActiveTabByProject((prev) => {
          if (prev[projectId] !== terminalId) return prev;
          const project = nextStore.projects.find((p) => p.id === projectId);
          const fallback = project?.extraTerminals?.[0]?.id ?? "logs";
          return { ...prev, [projectId]: fallback };
        });
      } catch (err) {
        setBannerError(String(err));
      }
    },
    [aliveTerminals],
  );

  const handleRenameTerminal = useCallback(
    async (projectId: string, terminalId: string, title: string) => {
      try {
        const nextStore = await invoke<WarplanStore>("rename_project_terminal", {
          projectId,
          terminalId,
          title,
        });
        setStore(nextStore);
      } catch (err) {
        setBannerError(String(err));
      }
    },
    [aliveTerminals],
  );

  const handleSetTerminalCommand = useCallback(
    async (projectId: string, terminalId: string, command: string) => {
      try {
        const nextStore = await invoke<WarplanStore>("set_project_terminal_command", {
          projectId,
          terminalId,
          command,
        });
        setStore(nextStore);
      } catch (err) {
        setBannerError(String(err));
      }
    },
    [],
  );

  const handleEnsureTerminal = useCallback(
    async (projectId: string, terminalId: string, cols: number, rows: number) => {
      try {
        const session = await invoke<TerminalSessionInfo>("ensure_project_terminal", {
          projectId,
          terminalId,
          cols,
          rows,
        });
        if (!aliveTerminals[session.id]) {
          lastTerminalSeqRef.current[session.id] = 0;
        }
        setAliveTerminals((prev) => ({ ...prev, [session.id]: session.alive }));
      } catch (err) {
        setAliveTerminals((prev) => ({ ...prev, [terminalId]: false }));
        setBannerError(String(err));
      }
    },
    [aliveTerminals],
  );

  const handleOpenLogs = useCallback((projectId: string) => {
    setSelectedLogsId(projectId);
    setActiveTabByProject((prev) => ({ ...prev, [projectId]: "logs" }));
  }, []);

  const handleOpenShell = useCallback(
    (projectId: string) => {
      const project = store.projects.find((p) => p.id === projectId);
      const saved = project?.extraTerminals ?? [];
      if (saved.length > 0) {
        setSelectedLogsId(projectId);
        setActiveTabByProject((prev) => {
          const current = prev[projectId];
          const exists = saved.some((t) => t.id === current);
          return { ...prev, [projectId]: exists ? current : saved[0].id };
        });
      } else {
        void handleCreateTerminal(projectId);
      }
    },
    [store.projects, handleCreateTerminal],
  );

  const handleEdit = useCallback((project: ProjectConfig) => {
    setEditingProject(project);
    setModalOpen(true);
  }, []);

  // Cargar estado inicial y suscribirse a eventos en tiempo real del backend Rust
  useEffect(() => {
    let cancelled = false;
    const unlisteners: Array<() => void> = [];

    function registerUnlisten(fn: () => void) {
      if (cancelled) {
        fn();
      } else {
        unlisteners.push(fn);
      }
    }

    async function init() {
      const initial = await invoke<InitialWarplanState>("load_warplan_state");
      if (cancelled) return;
      setStore(initial.store);

      const rtMap: Record<string, ProjectRuntime> = {};
      for (const rt of initial.runtimes) {
        rtMap[rt.projectId] = rt;
      }
      setRuntimes(rtMap);

      try {
        const activeSessions = await invoke<TerminalSessionInfo[]>("list_project_terminals", {
          projectId: null,
        });
        if (!cancelled) {
          const aliveMap: Record<string, boolean> = {};
          for (const s of activeSessions) {
            aliveMap[s.id] = s.alive;
          }
          setAliveTerminals(aliveMap);
        }
      } catch {
        // Ignorar si no hay sesiones previas
      }

      registerUnlisten(
        await listen<ProjectRuntime>("runtime-updated", (event) => {
          const rt = event.payload;
          setRuntimes((prev) => ({ ...prev, [rt.projectId]: rt }));
        }),
      );

      registerUnlisten(
        await listen<ProjectRuntime[]>("runtimes-batch", (event) => {
          setRuntimes((prev) => {
            const next = { ...prev };
            for (const rt of event.payload) {
              next[rt.projectId] = rt;
            }
            return next;
          });
        }),
      );

      registerUnlisten(
        await listen<ProjectLogEvent>("project-log", (event) => {
          const { projectId, chunk } = event.payload;
          setLogsByProject((prev) => {
            const existing = prev[projectId] ?? "";
            // Limitar buffer a 120 KB por proyecto para mantener bajo consumo de RAM
            const combined = existing + chunk;
            return {
              ...prev,
              [projectId]: combined.length > 120_000 ? combined.slice(-100_000) : combined,
            };
          });
        }),
      );

      registerUnlisten(
        await listen<PortConflictDetectedEvent>("port-conflict-detected", (event) => {
          const { projectId, port, occupant } = event.payload;
          const currentStore = storeRef.current;
          const currentRuntimes = runtimesRef.current;
          const target = currentStore.projects.find((p) => p.id === projectId);
          if (!target) return;

          const groupIds = getConnectedProjectGroup(projectId, currentStore.edges);
          const conflicting =
            currentStore.projects.find((other) => {
              if (other.id === projectId) return false;
              const rt = currentRuntimes[other.id];
              const isActive = rt && (rt.status === "running" || rt.status === "starting");
              return (
                Boolean(isActive) &&
                (other.webPort === port || rt.ports.some((p) => p.port === port))
              );
            }) ?? null;

          void openConflictDialog({
            target,
            conflictMemberId: target.id,
            groupIds,
            conflicting,
            externalOccupant: conflicting ? null : occupant,
            port,
            allowAlternatePort: target.webPort === port,
          });
        }),
      );

      registerUnlisten(
        await listen<TerminalOutputEvent>("terminal-output", (event) => {
          const { terminalId, seq, chunk } = event.payload;
          const prevSeq = lastTerminalSeqRef.current[terminalId] ?? 0;
          if (seq <= prevSeq) return;
          lastTerminalSeqRef.current[terminalId] = seq;
          // Las terminales con comando de inicio las abre el backend: si emite salida, está viva
          setAliveTerminals((prev) => (prev[terminalId] ? prev : { ...prev, [terminalId]: true }));

          setTerminalBuffers((prev) => {
            const existing = prev[terminalId] ?? "";
            const combined = existing + chunk;
            return {
              ...prev,
              [terminalId]: combined.length > 200_000 ? combined.slice(-160_000) : combined,
            };
          });
        }),
      );

      registerUnlisten(
        await listen("exit-requested", () => setExitConfirmOpen(true)),
      );

      registerUnlisten(
        await listen<ContainerLogsEvent>("container-logs", (event) => {
          const { projectId, tabs } = event.payload;
          setContainerTabsByProject((prev) => ({ ...prev, [projectId]: tabs }));
          // Si la pestaña activa era de un contenedor que ya no existe, volver a Logs
          if (tabs.length === 0) {
            setActiveTabByProject((prev) =>
              prev[projectId]?.startsWith("logs:") ? { ...prev, [projectId]: "logs" } : prev,
            );
          }
        }),
      );

      registerUnlisten(
        await listen<TerminalExitEvent>("terminal-exit", (event) => {
          const { terminalId } = event.payload;
          lastTerminalSeqRef.current[terminalId] = 0;
          setAliveTerminals((prev) => ({ ...prev, [terminalId]: false }));
        }),
      );
    }

    void init();

    return () => {
      cancelled = true;
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  // Sincronizar nodos de React Flow preservando `measured` y estado interno para no ocultar nodos
  useEffect(() => {
    setNodes((prevNodes) => {
      const prevById = new Map(prevNodes.map((n) => [n.id, n]));
      return store.projects.map((project) => {
        const existing = prevById.get(project.id);
        return {
          ...existing,
          id: project.id,
          type: "projectNode",
          position: existing?.dragging ? existing.position : project.position,
          data: {
            project,
            runtime: runtimes[project.id] ?? {
              projectId: project.id,
              status: "stopped",
              pid: null,
              ports: [],
              lastError: null,
            },
            proxyPort: store.proxyPort,
            selectedForLogs: selectedLogsId === project.id,
            isDamaged: Boolean(damagedIds[project.id]),
            onStart: handleStart,
            onStop: handleStop,
            onBuild: handleBuild,
            onOpenLogs: handleOpenLogs,
            onOpenShell: handleOpenShell,
            onEdit: handleEdit,
            onDelete: handleDelete,
            onOpenUrl: handleOpenUrl,
            onOpenInVscode: handleOpenInVscode,
          },
        };
      });
    });
  }, [
    store.projects,
    store.proxyPort,
    runtimes,
    selectedLogsId,
    damagedIds,
    handleStart,
    handleStop,
    handleBuild,
    handleOpenLogs,
    handleOpenShell,
    handleEdit,
    handleDelete,
    handleOpenUrl,
    handleOpenInVscode,
  ]);

  const handleDeleteEdge = useCallback(async (edgeId: string) => {
    try {
      const nextStore = await invoke<WarplanStore>("delete_project_edge", {
        edgeId,
      });
      setStore(nextStore);
    } catch (err) {
      setBannerError(String(err));
    }
  }, []);

  const flowEdges: WarplanEdge[] = useMemo(
    () =>
      store.edges.map((e) => {
        const src = store.projects.find((p) => p.id === e.source);
        const dst = store.projects.find((p) => p.id === e.target);
        const sharedPort =
          src && dst ? findSharedPortBetweenProjects(src, dst, runtimes) : null;

        return {
          id: e.id,
          type: "warplanEdge",
          source: e.source,
          target: e.target,
          animated: true,
          data: { onDeleteEdge: handleDeleteEdge },
          style: {
            stroke: sharedPort ? "#f59e0b" : "#34d399",
            strokeWidth: 2,
          },
        };
      }),
    [store.edges, store.projects, runtimes, handleDeleteEdge],
  );

  const onNodesChange = useCallback((changes: NodeChange<WarplanNode>[]) => {
    setNodes((nds) => applyNodeChanges(changes, nds));
  }, []);

  const onNodeDragStop = useCallback((_: unknown, node: WarplanNode) => {
    void invoke("update_project_position", {
      projectId: node.id,
      position: node.position,
    });
    setStore((prev) => ({
      ...prev,
      projects: prev.projects.map((p) =>
        p.id === node.id ? { ...p, position: node.position } : p,
      ),
    }));
  }, []);

  const onConnect = useCallback(
    async (connection: Connection) => {
      if (!connection.source || !connection.target) return;
      const src = store.projects.find((p) => p.id === connection.source);
      const dst = store.projects.find((p) => p.id === connection.target);

      if (src && dst) {
        const sharedPort = findSharedPortBetweenProjects(src, dst, runtimes);
        if (sharedPort) {
          setBannerWarning(
            `Advertencia: "${src.name}" y "${dst.name}" usan el puerto :${sharedPort}. Al iniciarlos juntos generarán conflicto de puertos.`,
          );
        }
      }

      const nextStore = await invoke<WarplanStore>("add_project_edge", {
        source: connection.source,
        target: connection.target,
      });
      setStore(nextStore);
    },
    [store.projects, runtimes],
  );

  const onEdgesDelete = useCallback(async (deleted: Edge[]) => {
    for (const edge of deleted) {
      const nextStore = await invoke<WarplanStore>("delete_project_edge", {
        edgeId: edge.id,
      });
      setStore(nextStore);
    }
  }, []);

  async function handleSaveProject(project: ProjectConfig) {
    const nextStore = await invoke<WarplanStore>("save_project", { project });
    setStore(nextStore);
  }

  async function handleTerrainChange(terrain: TerrainId) {
    setStore((prev) => ({ ...prev, mapTerrain: terrain }));
    try {
      const nextStore = await invoke<WarplanStore>("update_map_terrain", {
        terrain,
      });
      setStore(nextStore);
    } catch (err) {
      setBannerError(String(err));
    }
  }

  const activeTheme: ThemeMode = store.theme === "light" ? "light" : "dark";

  // Sincronizar clase .dark, meta color-scheme y caché local
  useEffect(() => {
    document.documentElement.classList.toggle("dark", activeTheme === "dark");
    const meta = document.querySelector('meta[name="color-scheme"]');
    if (meta) {
      meta.setAttribute("content", activeTheme);
    }
    try {
      localStorage.setItem("warplan-theme", activeTheme);
    } catch {
      // Ignorar si el almacenamiento local no está disponible
    }
  }, [activeTheme]);

  async function handleToggleTheme() {
    const nextTheme: ThemeMode = activeTheme === "dark" ? "light" : "dark";
    setStore((prev) => ({ ...prev, theme: nextTheme }));
    try {
      const nextStore = await invoke<WarplanStore>("update_theme", {
        theme: nextTheme,
      });
      setStore(nextStore);
    } catch (err) {
      setBannerError(String(err));
    }
  }

  async function handleSaveProxyPort() {
    const parsed = Number(proxyPortDraft.trim());
    if (Number.isNaN(parsed) || parsed < 1 || parsed > 65535) {
      setBannerError("El puerto del proxy debe estar entre 1 y 65535.");
      return;
    }

    try {
      const nextStore = await invoke<WarplanStore>("update_proxy_port", {
        proxyPort: parsed,
      });
      setStore(nextStore);
      setEditingProxyPort(false);
      setBannerError(null);
    } catch (err) {
      setBannerError(String(err));
    }
  }

  const activeTerrain = useMemo(
    () => resolveTerrain(store.mapTerrain),
    [store.mapTerrain],
  );

  const terrainTheme = useMemo(
    () => getTerrainThemeClasses(activeTerrain, activeTheme),
    [activeTerrain, activeTheme],
  );

  const activeCount = useMemo(
    () =>
      Object.values(runtimes).filter(
        (r) => r.status === "running" || r.status === "starting",
      ).length,
    [runtimes],
  );

  const conflictCount = useMemo(() => countConflictingPorts(runtimes), [runtimes]);

  const activePortsList = useMemo(
    () => collectActivePortsList(store.projects, runtimes),
    [store.projects, runtimes],
  );

  const selectedProject = useMemo(
    () => store.projects.find((p) => p.id === selectedLogsId) ?? null,
    [store.projects, selectedLogsId],
  );

  const projectsById = useMemo(() => {
    const map: Record<string, ProjectConfig> = {};
    for (const p of store.projects) {
      map[p.id] = p;
    }
    return map;
  }, [store.projects]);

  const focusProjectNode = useCallback((projectId: string) => {
    const instance = flowInstanceRef.current;
    if (!instance) return;

    const node = nodesRef.current.find((n) => n.id === projectId);
    if (!node) return;

    const target = computeFocusViewportTarget(
      node.position,
      node.measured ?? {},
      instance.getZoom(),
    );
    void instance.setCenter(target.centerX, target.centerY, {
      zoom: target.zoom,
      duration: 450,
    });
  }, []);

  const renderMiniMapNode = useCallback(
    ({ id, x, y, width, height, color }: MiniMapNodeProps) => {
      const project = projectsById[id];
      const initials = project ? getProjectInitials(project.name) : "PR";
      const fill = color || getProjectColor(id);
      const fontSize = Math.max(42, Math.min(width, height) * 0.42);

      return (
        <g
          onClick={(e) => {
            e.stopPropagation();
            focusProjectNode(id);
          }}
          style={{ cursor: "pointer" }}
        >
          <title>{project?.name ?? "Proyecto"}</title>
          <rect
            x={x}
            y={y}
            width={width}
            height={height}
            rx={16}
            fill={fill}
            fillOpacity={0.88}
            stroke="#09090b"
            strokeWidth={6}
          />
          <text
            x={x + width / 2}
            y={y + height / 2}
            textAnchor="middle"
            dominantBaseline="central"
            fill="#09090b"
            fontWeight="700"
            fontSize={fontSize}
            fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace"
          >
            {initials}
          </text>
        </g>
      );
    },
    [projectsById, focusProjectNode],
  );

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
      {/* Barra superior táctica */}
      <header className="flex shrink-0 items-center justify-between border-b border-zinc-200 bg-white/95 px-5 py-3 dark:border-zinc-800 dark:bg-zinc-900/95">
        <div className="flex items-center gap-3">
          <img
            src="/logo.svg"
            alt="Warplan"
            className="h-9 w-9 rounded-xl ring-1 ring-zinc-200 dark:ring-zinc-800"
          />
          <div>
            <h1 className="text-sm font-semibold tracking-tight text-zinc-900 dark:text-zinc-100">
              Warplan
            </h1>
            <div className="flex items-center gap-1 font-mono text-[11px] text-zinc-500 dark:text-zinc-400">
              <span>Mapa local · *.localhost</span>
              {editingProxyPort ? (
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    void handleSaveProxyPort();
                  }}
                  className="inline-flex items-center gap-1"
                >
                  <span>:</span>
                  <input
                    type="number"
                    min={1}
                    max={65535}
                    autoFocus
                    aria-label="Puerto del proxy local"
                    value={proxyPortDraft}
                    onChange={(e) => setProxyPortDraft(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Escape") {
                        setEditingProxyPort(false);
                      }
                    }}
                    className="w-16 rounded border border-emerald-500 bg-white px-1.5 py-0.5 font-mono text-[11px] tabular-nums text-zinc-900 focus:outline-none dark:bg-zinc-950 dark:text-zinc-100"
                  />
                  <button
                    type="submit"
                    title="Aplicar puerto del proxy"
                    aria-label="Aplicar puerto del proxy"
                    className="rounded p-0.5 text-emerald-600 hover:bg-emerald-500/15 dark:text-emerald-400"
                  >
                    <Check className="h-3 w-3" />
                  </button>
                  <button
                    type="button"
                    onClick={() => setEditingProxyPort(false)}
                    title="Cancelar"
                    aria-label="Cancelar"
                    className="rounded p-0.5 text-zinc-500 hover:bg-zinc-200 dark:hover:bg-zinc-800"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </form>
              ) : (
                <button
                  type="button"
                  onClick={() => {
                    setProxyPortDraft(String(store.proxyPort));
                    setEditingProxyPort(true);
                  }}
                  title="Cambiar puerto del proxy local"
                  className="inline-flex items-center gap-1 rounded px-1 py-0.5 tabular-nums transition-colors hover:bg-zinc-100 hover:text-zinc-900 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
                >
                  <span>:{store.proxyPort}</span>
                  <Pencil className="h-2.5 w-2.5 opacity-70" />
                </button>
              )}
            </div>
          </div>
        </div>

        <div className="flex items-center gap-3">
          <UpdateButton />

          <button
            type="button"
            onClick={() => void handleToggleTheme()}
            title={activeTheme === "dark" ? "Cambiar a modo claro" : "Cambiar a modo oscuro"}
            aria-label={activeTheme === "dark" ? "Cambiar a modo claro" : "Cambiar a modo oscuro"}
            className="flex items-center justify-center rounded-lg border border-zinc-200 bg-zinc-50 p-2 text-zinc-600 transition-colors hover:bg-zinc-100 hover:text-zinc-900 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
          >
            {activeTheme === "dark" ? (
              <Sun className="h-3.5 w-3.5" />
            ) : (
              <Moon className="h-3.5 w-3.5" />
            )}
          </button>

          <label
            className="flex items-center gap-1.5 rounded-lg border border-zinc-200 bg-zinc-50 px-2.5 py-1.5 text-xs text-zinc-700 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300"
            title="Terreno del mapa"
          >
            <MapIcon className="h-3.5 w-3.5 text-zinc-500 dark:text-zinc-400" />
            <select
              aria-label="Terreno del mapa"
              value={activeTerrain.id}
              onChange={(e) => void handleTerrainChange(e.target.value as TerrainId)}
              className="cursor-pointer bg-transparent text-xs text-zinc-800 focus:outline-none dark:text-zinc-200"
            >
              {TERRAIN_OPTIONS.map((option) => (
                <option
                  key={option.id}
                  value={option.id}
                  className="bg-white text-zinc-900 dark:bg-zinc-900 dark:text-zinc-100"
                >
                  {option.label}
                </option>
              ))}
            </select>
          </label>

          <div className="flex items-center gap-2 rounded-lg border border-zinc-200 bg-zinc-50 px-3 py-1.5 font-mono text-xs tabular-nums dark:border-zinc-800 dark:bg-zinc-950">
            <Radio
              className={`h-3.5 w-3.5 ${
                activeCount > 0 ? "text-emerald-600 dark:text-emerald-400" : "text-zinc-400 dark:text-zinc-500"
              }`}
            />
            <span className="text-zinc-700 dark:text-zinc-300">{activeCount} activos</span>
          </div>

          {conflictCount > 0 && (
            <div className="flex items-center gap-1.5 rounded-lg border border-amber-500/50 bg-amber-500/12 px-3 py-1.5 font-mono text-xs tabular-nums text-amber-800 dark:border-amber-500/45 dark:bg-amber-500/10 dark:text-amber-300">
              <AlertTriangle className="h-3.5 w-3.5" />
              <span>{conflictCount} conflicto(s) de puerto</span>
            </div>
          )}

          <button
            type="button"
            onClick={() => setStopAllConfirmOpen(true)}
            disabled={activeCount === 0}
            title="Apagar todos los servidores activos"
            className="inline-flex items-center gap-1.5 rounded-lg border border-rose-500/40 bg-rose-500/12 px-3 py-2 text-xs font-medium text-rose-700 transition-colors hover:bg-rose-500/20 disabled:cursor-not-allowed disabled:opacity-35 dark:text-rose-300"
          >
            <Radiation className="h-4 w-4" />
            Apagar todo
          </button>

          <button
            type="button"
            onClick={() => {
              setEditingProject(null);
              setModalOpen(true);
            }}
            className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-600 px-3.5 py-2 text-xs font-semibold text-white transition-colors hover:bg-emerald-500 dark:bg-emerald-500 dark:text-zinc-950 dark:hover:bg-emerald-400"
          >
            <Plus className="h-4 w-4" />
            Nuevo proyecto
          </button>
        </div>
      </header>

      {bannerWarning && (
        <div className="flex items-center justify-between border-b border-amber-500/40 bg-amber-500/12 px-5 py-2 text-xs text-amber-800 dark:bg-amber-500/10 dark:text-amber-300">
          <div className="flex items-center gap-2">
            <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
            <span>{bannerWarning}</span>
          </div>
          <button
            type="button"
            onClick={() => setBannerWarning(null)}
            className="font-semibold hover:underline"
          >
            Entendido
          </button>
        </div>
      )}

      {bannerError && (
        <div className="flex items-center justify-between border-b border-rose-500/40 bg-rose-500/12 px-5 py-2 text-xs text-rose-700 dark:bg-rose-500/10 dark:text-rose-300">
          <span>{bannerError}</span>
          <button
            type="button"
            onClick={() => setBannerError(null)}
            className="font-semibold hover:underline"
          >
            Cerrar
          </button>
        </div>
      )}

      {/* Canvas interactivo del Mapa de Guerra */}
      <main className="relative min-h-0 flex-1 overflow-hidden">
        {/* Capa de terreno navegable (sigue pan y zoom del mapa) + velo de contraste */}
        {activeTerrain.imageUrl && (
          <div
            aria-hidden="true"
            className="pointer-events-none absolute -left-[2400px] -top-[2400px] h-[6400px] w-[6400px] will-change-transform"
            style={{
              backgroundImage: `url(${activeTerrain.imageUrl})`,
              backgroundRepeat: "repeat",
              backgroundSize: "1280px auto",
              transformOrigin: "2400px 2400px",
              transform: `translate3d(${viewport.x}px, ${viewport.y}px, 0) scale(${viewport.zoom})`,
            }}
          />
        )}
        <div
          aria-hidden="true"
          className={`pointer-events-none absolute inset-0 ${terrainTheme.overlayClass}`}
        />

        {store.projects.length === 0 ? (
          <div className="relative z-10 flex h-full flex-col items-center justify-center gap-3 text-center">
            <div className="max-w-md rounded-2xl border border-zinc-200 bg-white/90 p-8 backdrop-blur-sm dark:border-zinc-800 dark:bg-zinc-900/85">
              <img
                src="/logo.svg"
                alt="Warplan"
                className="mx-auto h-11 w-11 rounded-xl ring-1 ring-zinc-200 dark:ring-zinc-800"
              />
              <h2 className="mt-3 text-base font-medium text-zinc-900 dark:text-zinc-100">
                Tu Mapa de Guerra está vacío
              </h2>
              <p className="mt-1.5 text-xs leading-relaxed text-zinc-600 dark:text-zinc-400">
                Agrega tu primer proyecto local para detectar su stack, asignar una URL
                <code className="mx-1 text-emerald-700 dark:text-emerald-400">*.localhost</code> y controlar su
                servidor y puertos en vivo.
              </p>
              <button
                type="button"
                onClick={() => {
                  setEditingProject(null);
                  setModalOpen(true);
                }}
                className="mt-4 inline-flex items-center gap-1.5 rounded-lg bg-emerald-600 px-4 py-2 text-xs font-semibold text-white transition-colors hover:bg-emerald-500 dark:bg-emerald-500 dark:text-zinc-950 dark:hover:bg-emerald-400"
              >
                <Plus className="h-4 w-4" />
                Agregar primer proyecto
              </button>
            </div>
          </div>
        ) : (
          <ReactFlow
            nodes={nodes}
            edges={flowEdges}
            nodeTypes={nodeTypes}
            edgeTypes={edgeTypes}
            onNodesChange={onNodesChange}
            onNodeDragStop={onNodeDragStop}
            onConnect={onConnect}
            onEdgesDelete={onEdgesDelete}
            onNodeClick={(event, node) => {
              const targetEl = event.target as HTMLElement | null;
              if (targetEl?.closest("button, a")) return;
              focusProjectNode(node.id);
            }}
            onInit={(instance) => {
              flowInstanceRef.current = instance;
              setViewport(instance.getViewport());
            }}
            onMove={(_, nextViewport) => setViewport(nextViewport)}
            fitView
            colorMode={activeTheme}
            className="relative z-10"
            style={{ backgroundColor: "transparent" }}
          >
            <Background
              variant={BackgroundVariant.Dots}
              gap={22}
              size={1.1}
              color={terrainTheme.dotColor}
              bgColor="transparent"
            />
            <Controls />
            <MiniMap
              pannable
              zoomable
              nodeColor={(node) => getProjectColor(node.id)}
              nodeComponent={renderMiniMapNode}
              maskColor={
                activeTheme === "light"
                  ? "rgba(244, 244, 245, 0.72)"
                  : "rgba(9, 9, 11, 0.78)"
              }
            />
          </ReactFlow>
        )}

        {/* Listado vertical de puertos en uso sobre el minimapa */}
        {store.projects.length > 0 && (
          <ActivePortsPanel
            entries={activePortsList}
            onSelectProject={(id) => {
              setSelectedLogsId(id);
              focusProjectNode(id);
            }}
          />
        )}
      </main>

      {/* Panel de logs y terminales extras xterm.js */}
      <LogsDrawer
        project={selectedProject}
        runtime={selectedProject ? runtimes[selectedProject.id] ?? null : null}
        logsBuffer={selectedProject ? logsByProject[selectedProject.id] ?? "" : ""}
        activeTabId={selectedProject ? activeTabByProject[selectedProject.id] ?? "logs" : "logs"}
        extraTerminals={selectedProject?.extraTerminals ?? []}
        containerTabs={selectedProject ? containerTabsByProject[selectedProject.id] ?? [] : []}
        terminalBuffers={terminalBuffers}
        aliveTerminals={aliveTerminals}
        theme={activeTheme}
        onSelectTab={(tabId) => {
          if (!selectedProject) return;
          setActiveTabByProject((prev) => ({ ...prev, [selectedProject.id]: tabId }));
        }}
        onCreateTerminal={(pid) => void handleCreateTerminal(pid)}
        onCloseTerminal={(pid, tid) => void handleCloseTerminal(pid, tid)}
        onRenameTerminal={(pid, tid, title) => void handleRenameTerminal(pid, tid, title)}
        onSetTerminalCommand={(pid, tid, cmd) => void handleSetTerminalCommand(pid, tid, cmd)}
        onEnsureTerminal={(pid, tid, cols, rows) => void handleEnsureTerminal(pid, tid, cols, rows)}
        onClearTerminal={(tid) =>
          setTerminalBuffers((prev) => ({
            ...prev,
            [tid]: "",
          }))
        }
        onClear={(id) =>
          setLogsByProject((prev) => ({
            ...prev,
            [id]: "",
          }))
        }
        onRestart={handleRestart}
        onClose={() => setSelectedLogsId(null)}
      />

      {/* Modal nativo de creación/edición */}
      <ProjectModal
        isOpen={modalOpen}
        editingProject={editingProject}
        onClose={() => setModalOpen(false)}
        onSave={handleSaveProject}
      />

      {/* Modal de alerta cuando otro proyecto activo ocupa el mismo puerto */}
      <PortConflictModal
        isOpen={pendingConflict !== null}
        targetProject={pendingConflict?.target ?? null}
        conflictingProject={pendingConflict?.conflicting ?? null}
        externalOccupant={pendingConflict?.externalOccupant ?? null}
        port={pendingConflict?.port ?? null}
        suggestedPort={pendingConflict?.suggestedPort ?? null}
        onCancel={() => setPendingConflict(null)}
        onStartAnyway={() => {
          const conflict = pendingConflict;
          setPendingConflict(null);
          if (conflict) {
            void runStartGroup(conflict.target.id, conflict.groupIds);
          }
        }}
        onStartOnOtherPort={() => {
          const conflict = pendingConflict;
          setPendingConflict(null);
          if (conflict && conflict.suggestedPort) {
            void runStartGroup(conflict.target.id, conflict.groupIds, {
              [conflict.conflictMemberId]: conflict.suggestedPort,
            });
          }
        }}
        onStopAndStart={() => {
          const conflict = pendingConflict;
          setPendingConflict(null);
          if (!conflict) return;
          void (async () => {
            try {
              if (conflict.conflicting) {
                triggerDamage(
                  getConnectedProjectGroup(conflict.conflicting.id, store.edges),
                );
                await handleStop(conflict.conflicting.id);
              } else if (conflict.externalOccupant) {
                await invoke("kill_external_port_occupant", {
                  pid: conflict.externalOccupant.pid,
                  dockerContainer: conflict.externalOccupant.dockerContainer,
                  wslDistro: conflict.externalOccupant.wslDistro ?? null,
                });
              }
            } catch (err) {
              setBannerError(String(err));
            }
            setTimeout(() => {
              void runStartGroup(conflict.target.id, conflict.groupIds);
            }, 1200);
          })();
        }}
      />

      {/* Aviso al cerrar Warplan con servidores corriendo */}
      <StopAllModal
        isOpen={exitConfirmOpen}
        activeCount={activeCount}
        exiting
        onCancel={() => setExitConfirmOpen(false)}
        onConfirm={() => {
          setExitConfirmOpen(false);
          void invoke("quit_app");
        }}
      />

      {/* Modal de confirmación para apagar todos los servidores */}
      <StopAllModal
        isOpen={stopAllConfirmOpen}
        activeCount={activeCount}
        onCancel={() => setStopAllConfirmOpen(false)}
        onConfirm={() => {
          setStopAllConfirmOpen(false);
          void handleStopAll();
        }}
      />

      {/* Modal de advertencia al ejecutar build con el servidor activo */}
      <BuildConfirmModal
        project={pendingBuildProject}
        onCancel={() => setPendingBuildProject(null)}
        onConfirm={() => {
          const target = pendingBuildProject;
          setPendingBuildProject(null);
          if (!target) return;
          triggerDamage([target.id]);
          void (async () => {
            try {
              await invoke("stop_project", { projectId: target.id });
            } catch (err) {
              setBannerError(String(err));
              return;
            }
            setTimeout(() => {
              void runBuildProject(target.id);
            }, 1100);
          })();
        }}
      />
    </div>
  );
}
export default App;
