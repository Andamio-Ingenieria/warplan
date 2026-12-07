import { useCallback, useEffect, useMemo, useState } from "react";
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
  type NodeChange,
} from "@xyflow/react";
import { AlertTriangle, Plus, Radio, Shield } from "lucide-react";

import { LogsDrawer } from "./components/LogsDrawer";
import { ProjectModal } from "./components/ProjectModal";
import { ProjectNode, type WarplanNode } from "./components/ProjectNode";
import type {
  InitialWarplanState,
  ProjectConfig,
  ProjectLogEvent,
  ProjectRuntime,
  WarplanStore,
} from "./types";
import { countConflictingPorts } from "./utils/formatters";

const nodeTypes = {
  projectNode: ProjectNode,
};

export function App() {
  const [store, setStore] = useState<WarplanStore>({
    proxyPort: 8080,
    projects: [],
    edges: [],
  });
  const [runtimes, setRuntimes] = useState<Record<string, ProjectRuntime>>({});
  const [logsByProject, setLogsByProject] = useState<Record<string, string>>({});
  const [nodes, setNodes] = useState<WarplanNode[]>([]);

  const [selectedLogsId, setSelectedLogsId] = useState<string | null>(null);
  const [modalOpen, setModalOpen] = useState(false);
  const [editingProject, setEditingProject] = useState<ProjectConfig | null>(null);
  const [bannerError, setBannerError] = useState<string | null>(null);

  const handleStart = useCallback(async (projectId: string) => {
    setBannerError(null);
    setSelectedLogsId(projectId);
    try {
      await invoke("start_project", { projectId });
    } catch (err) {
      setBannerError(String(err));
    }
  }, []);

  const handleStop = useCallback(async (projectId: string) => {
    setBannerError(null);
    try {
      await invoke("stop_project", { projectId });
    } catch (err) {
      setBannerError(String(err));
    }
  }, []);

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

  const handleEdit = useCallback((project: ProjectConfig) => {
    setEditingProject(project);
    setModalOpen(true);
  }, []);

  // Cargar estado inicial y suscribirse a eventos en tiempo real del backend Rust
  useEffect(() => {
    let unlistenRuntime: (() => void) | undefined;
    let unlistenBatch: (() => void) | undefined;
    let unlistenLogs: (() => void) | undefined;

    async function init() {
      const initial = await invoke<InitialWarplanState>("load_warplan_state");
      setStore(initial.store);

      const rtMap: Record<string, ProjectRuntime> = {};
      for (const rt of initial.runtimes) {
        rtMap[rt.projectId] = rt;
      }
      setRuntimes(rtMap);

      unlistenRuntime = await listen<ProjectRuntime>("runtime-updated", (event) => {
        const rt = event.payload;
        setRuntimes((prev) => ({ ...prev, [rt.projectId]: rt }));
      });

      unlistenBatch = await listen<ProjectRuntime[]>("runtimes-batch", (event) => {
        setRuntimes((prev) => {
          const next = { ...prev };
          for (const rt of event.payload) {
            next[rt.projectId] = rt;
          }
          return next;
        });
      });

      unlistenLogs = await listen<ProjectLogEvent>("project-log", (event) => {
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
      });
    }

    void init();

    return () => {
      unlistenRuntime?.();
      unlistenBatch?.();
      unlistenLogs?.();
    };
  }, []);

  // Sincronizar nodos de React Flow cuando cambian proyectos, runtimes o selección de logs
  useEffect(() => {
    setNodes(
      store.projects.map((project) => ({
        id: project.id,
        type: "projectNode",
        position: project.position,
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
          onStart: handleStart,
          onStop: handleStop,
          onOpenLogs: setSelectedLogsId,
          onEdit: handleEdit,
          onDelete: handleDelete,
          onOpenUrl: handleOpenUrl,
        },
      })),
    );
  }, [
    store.projects,
    store.proxyPort,
    runtimes,
    selectedLogsId,
    handleStart,
    handleStop,
    handleEdit,
    handleDelete,
    handleOpenUrl,
  ]);

  const flowEdges: Edge[] = useMemo(
    () =>
      store.edges.map((e) => ({
        id: e.id,
        source: e.source,
        target: e.target,
        animated: true,
        style: { stroke: "#34d399", strokeWidth: 2 },
      })),
    [store.edges],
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

  const onConnect = useCallback(async (connection: Connection) => {
    if (!connection.source || !connection.target) return;
    const nextStore = await invoke<WarplanStore>("add_project_edge", {
      source: connection.source,
      target: connection.target,
    });
    setStore(nextStore);
  }, []);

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

  const activeCount = useMemo(
    () =>
      Object.values(runtimes).filter(
        (r) => r.status === "running" || r.status === "starting",
      ).length,
    [runtimes],
  );

  const conflictCount = useMemo(() => countConflictingPorts(runtimes), [runtimes]);

  const selectedProject = useMemo(
    () => store.projects.find((p) => p.id === selectedLogsId) ?? null,
    [store.projects, selectedLogsId],
  );

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-zinc-950 text-zinc-100">
      {/* Barra superior táctica */}
      <header className="flex shrink-0 items-center justify-between border-b border-zinc-800 bg-zinc-900/95 px-5 py-3">
        <div className="flex items-center gap-3">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-emerald-500/12 ring-1 ring-emerald-500/35">
            <Shield className="h-5 w-5 text-emerald-400" />
          </div>
          <div>
            <h1 className="text-sm font-semibold tracking-tight text-zinc-100">
              Warplan
            </h1>
            <p className="font-mono text-[11px] text-zinc-400">
              Mapa local · *.localhost:{store.proxyPort}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2 rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 font-mono text-xs tabular-nums">
            <Radio
              className={`h-3.5 w-3.5 ${
                activeCount > 0 ? "text-emerald-400" : "text-zinc-500"
              }`}
            />
            <span className="text-zinc-300">{activeCount} activos</span>
          </div>

          {conflictCount > 0 && (
            <div className="flex items-center gap-1.5 rounded-lg border border-amber-500/45 bg-amber-500/10 px-3 py-1.5 font-mono text-xs tabular-nums text-amber-300">
              <AlertTriangle className="h-3.5 w-3.5" />
              <span>{conflictCount} conflicto(s) de puerto</span>
            </div>
          )}

          <button
            type="button"
            onClick={() => {
              setEditingProject(null);
              setModalOpen(true);
            }}
            className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-3.5 py-2 text-xs font-semibold text-zinc-950 transition-colors hover:bg-emerald-400"
          >
            <Plus className="h-4 w-4" />
            Nuevo proyecto
          </button>
        </div>
      </header>

      {bannerError && (
        <div className="flex items-center justify-between border-b border-rose-500/40 bg-rose-500/10 px-5 py-2 text-xs text-rose-300">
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
      <main className="relative min-h-0 flex-1">
        {store.projects.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-3 text-center">
            <div className="max-w-md rounded-2xl border border-zinc-800 bg-zinc-900/80 p-8">
              <Shield className="mx-auto h-10 w-10 text-emerald-400" />
              <h2 className="mt-3 text-base font-medium text-zinc-100">
                Tu Mapa de Guerra está vacío
              </h2>
              <p className="mt-1.5 text-xs leading-relaxed text-zinc-400">
                Agrega tu primer proyecto local para detectar su stack, asignar una URL
                <code className="mx-1 text-emerald-400">*.localhost</code> y controlar su
                servidor y puertos en vivo.
              </p>
              <button
                type="button"
                onClick={() => {
                  setEditingProject(null);
                  setModalOpen(true);
                }}
                className="mt-4 inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-4 py-2 text-xs font-semibold text-zinc-950 transition-colors hover:bg-emerald-400"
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
            onNodesChange={onNodesChange}
            onNodeDragStop={onNodeDragStop}
            onConnect={onConnect}
            onEdgesDelete={onEdgesDelete}
            fitView
            colorMode="dark"
          >
            <Background
              variant={BackgroundVariant.Dots}
              gap={22}
              size={1.1}
              color="#27272a"
            />
            <Controls />
            <MiniMap
              nodeColor="#10b981"
              maskColor="rgba(9, 9, 11, 0.78)"
            />
          </ReactFlow>
        )}
      </main>

      {/* Panel de logs xterm.js */}
      <LogsDrawer
        project={selectedProject}
        runtime={selectedProject ? runtimes[selectedProject.id] ?? null : null}
        logsBuffer={selectedProject ? logsByProject[selectedProject.id] ?? "" : ""}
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
    </div>
  );
}
export default App;
