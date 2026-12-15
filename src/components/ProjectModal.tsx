import { useEffect, useRef, useState, type FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderSearch, X } from "lucide-react";
import type { DetectedProjectInfo, ProjectConfig } from "../types";

interface ProjectModalProps {
  isOpen: boolean;
  editingProject: ProjectConfig | null;
  onClose: () => void;
  onSave: (project: ProjectConfig) => Promise<void>;
}

/**
 * Modal nativo (<dialog>) para crear o editar un proyecto del Mapa de Guerra
 */
export function ProjectModal({
  isOpen,
  editingProject,
  onClose,
  onSave,
}: ProjectModalProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);

  const [name, setName] = useState("");
  const [slug, setSlug] = useState("");
  const [path, setPath] = useState("");
  const [command, setCommand] = useState("make server");
  const [buildCommand, setBuildCommand] = useState("");
  const [webPort, setWebPort] = useState("");
  const [stackText, setStackText] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (isOpen) {
      if (editingProject) {
        setName(editingProject.name);
        setSlug(editingProject.slug);
        setPath(editingProject.path);
        setCommand(editingProject.command);
        setBuildCommand(editingProject.buildCommand ?? "");
        setWebPort(editingProject.webPort ? String(editingProject.webPort) : "");
        setStackText(editingProject.stack.join(", "));
      } else {
        setName("");
        setSlug("");
        setPath("");
        setCommand("make server");
        setBuildCommand("");
        setWebPort("");
        setStackText("");
      }
      setError(null);

      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close();
    }
  }, [isOpen, editingProject]);

  async function handleBrowseFolder() {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "Selecciona la carpeta del proyecto",
      });
      if (!selected || Array.isArray(selected)) return;

      setPath(selected);
      const detected = await invoke<DetectedProjectInfo>("detect_folder", {
        path: selected,
      });

      if (!name.trim()) setName(detected.suggestedName);
      if (!slug.trim()) setSlug(detected.suggestedSlug);
      setCommand(detected.suggestedCommand);
      setBuildCommand(detected.suggestedBuildCommand ?? "");
      setStackText(detected.stack.join(", "));
      if (detected.suggestedPort) {
        setWebPort(String(detected.suggestedPort));
      }
    } catch (err) {
      setError(String(err));
    }
  }

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    if (!name.trim() || !path.trim() || !command.trim()) {
      setError("Nombre, carpeta y comando son obligatorios.");
      return;
    }

    const parsedPort = webPort.trim() ? Number(webPort.trim()) : null;
    if (parsedPort !== null && (Number.isNaN(parsedPort) || parsedPort < 1 || parsedPort > 65535)) {
      setError("El puerto web debe estar entre 1 y 65535.");
      return;
    }

    const stack = stackText
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);

    setSaving(true);
    setError(null);
    try {
      await onSave({
        id: editingProject?.id ?? "",
        name: name.trim(),
        slug: slug.trim(),
        path: path.trim(),
        command: command.trim(),
        buildCommand: buildCommand.trim() || null,
        webPort: parsedPort,
        stack: stack.length > 0 ? stack : ["Custom"],
        position: editingProject?.position ?? {
          x: 120 + Math.floor(Math.random() * 180),
          y: 120 + Math.floor(Math.random() * 140),
        },
      });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby="project-modal-title"
      onClose={onClose}
      className="m-auto w-full max-w-lg rounded-2xl border border-zinc-200 bg-white p-0 text-zinc-900 shadow-2xl dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-100"
    >
      <div className="flex items-center justify-between border-b border-zinc-200 px-5 py-4 dark:border-zinc-800">
        <h1 id="project-modal-title" className="text-base font-medium text-zinc-900 dark:text-zinc-100">
          {editingProject ? "Editar proyecto" : "Agregar proyecto al mapa"}
        </h1>
        <button
          type="button"
          onClick={onClose}
          aria-label="Cerrar diálogo"
          className="rounded-lg p-1 text-zinc-500 transition-colors hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      <form onSubmit={handleSubmit} className="space-y-4 p-5">
        <div>
          <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-slate-300">
            Carpeta local del proyecto
          </label>
          <div className="flex gap-2">
            <input
              type="text"
              value={path}
              onChange={(e) => setPath(e.target.value)}
              placeholder="/Users/daniel/Desktop/Personal/mi-proyecto"
              className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-2 font-mono text-xs text-zinc-900 focus:border-emerald-500 focus:outline-none dark:border-slate-700 dark:bg-slate-950 dark:text-slate-100"
            />
            <button
              type="button"
              onClick={handleBrowseFolder}
              className="inline-flex shrink-0 items-center gap-1.5 rounded-lg border border-zinc-300 bg-zinc-100 px-3 py-2 text-xs font-medium text-zinc-800 hover:bg-zinc-200 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
            >
              <FolderSearch className="h-4 w-4 text-emerald-600 dark:text-emerald-400" />
              Explorar
            </button>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-3">
          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-slate-300">
              Nombre del proyecto
            </label>
            <input
              type="text"
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Ej. MCM Industrial"
              className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-2 text-sm text-zinc-900 focus:border-emerald-500 focus:outline-none dark:border-slate-700 dark:bg-slate-950 dark:text-slate-100"
            />
          </div>

          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-slate-300">
              Subdominio (*.localhost)
            </label>
            <input
              type="text"
              value={slug}
              onChange={(e) =>
                setSlug(e.target.value.toLowerCase().replace(/[^a-z0-9-]/g, "-"))
              }
              placeholder="mcm-industrial"
              className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-2 font-mono text-sm text-emerald-700 focus:border-emerald-500 focus:outline-none dark:border-zinc-700 dark:bg-zinc-950 dark:text-emerald-300"
            />
          </div>
        </div>

        <div>
          <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-slate-300">
            Comando de arranque
          </label>
          <input
            type="text"
            value={command}
            onChange={(e) => setCommand(e.target.value)}
            placeholder="make server | docker compose up | npm run dev | rails s"
            className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-2 font-mono text-sm text-emerald-700 focus:border-emerald-500 focus:outline-none dark:border-slate-700 dark:bg-slate-950 dark:text-emerald-300"
          />
        </div>

        <div>
          <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-slate-300">
            Comando de build (opcional)
          </label>
          <input
            type="text"
            value={buildCommand}
            onChange={(e) => setBuildCommand(e.target.value)}
            placeholder="make build | docker compose build | npm run build"
            className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-2 font-mono text-sm text-sky-700 focus:border-emerald-500 focus:outline-none dark:border-slate-700 dark:bg-slate-950 dark:text-sky-300"
          />
        </div>

        <div className="grid grid-cols-2 gap-3">
          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-slate-300">
              Stack tecnológico (separado por comas)
            </label>
            <input
              type="text"
              value={stackText}
              onChange={(e) => setStackText(e.target.value)}
              placeholder="Rails, Docker, PostgreSQL"
              className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-2 text-xs text-zinc-800 focus:border-emerald-500 focus:outline-none dark:border-slate-700 dark:bg-slate-950 dark:text-slate-200"
            />
          </div>

          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-700 dark:text-slate-300">
              Puerto web principal (opcional)
            </label>
            <input
              type="number"
              value={webPort}
              onChange={(e) => setWebPort(e.target.value)}
              placeholder="Autodetectar (ej. 3000)"
              className="w-full rounded-lg border border-zinc-300 bg-zinc-50 px-3 py-2 font-mono text-xs text-zinc-800 focus:border-emerald-500 focus:outline-none dark:border-slate-700 dark:bg-slate-950 dark:text-slate-200"
            />
          </div>
        </div>

        {error && (
          <p className="rounded-lg border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-xs text-rose-700 dark:text-rose-300">
            {error}
          </p>
        )}

        <div className="flex justify-end gap-2 border-t border-zinc-200 pt-4 dark:border-slate-800">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-zinc-300 px-4 py-2 text-xs font-medium text-zinc-700 hover:bg-zinc-100 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
          >
            Cancelar
          </button>
          <button
            type="submit"
            disabled={saving}
            className="rounded-lg bg-emerald-600 px-4 py-2 text-xs font-semibold text-white hover:bg-emerald-500 disabled:opacity-50 dark:bg-emerald-500 dark:text-slate-950 dark:hover:bg-emerald-400"
          >
            {saving ? "Guardando..." : editingProject ? "Guardar cambios" : "Agregar al mapa"}
          </button>
        </div>
      </form>
    </dialog>
  );
}
