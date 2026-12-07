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
        setWebPort(editingProject.webPort ? String(editingProject.webPort) : "");
        setStackText(editingProject.stack.join(", "));
      } else {
        setName("");
        setSlug("");
        setPath("");
        setCommand("make server");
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
      className="m-auto w-full max-w-lg rounded-2xl border border-zinc-800 bg-zinc-900 p-0 text-zinc-100 shadow-2xl"
    >
      <div className="flex items-center justify-between border-b border-zinc-800 px-5 py-4">
        <h1 id="project-modal-title" className="text-base font-medium text-zinc-100">
          {editingProject ? "Editar proyecto" : "Agregar proyecto al mapa"}
        </h1>
        <button
          type="button"
          onClick={onClose}
          aria-label="Cerrar diálogo"
          className="rounded-lg p-1 text-zinc-400 transition-colors hover:bg-zinc-800 hover:text-zinc-200"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      <form onSubmit={handleSubmit} className="space-y-4 p-5">
        <div>
          <label className="mb-1.5 block text-xs font-medium text-slate-300">
            Carpeta local del proyecto
          </label>
          <div className="flex gap-2">
            <input
              type="text"
              value={path}
              onChange={(e) => setPath(e.target.value)}
              placeholder="/Users/daniel/Desktop/Personal/mi-proyecto"
              className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-slate-100 focus:border-emerald-500 focus:outline-none"
            />
            <button
              type="button"
              onClick={handleBrowseFolder}
              className="inline-flex shrink-0 items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-800 px-3 py-2 text-xs font-medium text-slate-200 hover:bg-slate-700"
            >
              <FolderSearch className="h-4 w-4 text-emerald-400" />
              Explorar
            </button>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-3">
          <div>
            <label className="mb-1.5 block text-xs font-medium text-slate-300">
              Nombre del proyecto
            </label>
            <input
              type="text"
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Ej. MCM Industrial"
              className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-slate-100 focus:border-emerald-500 focus:outline-none"
            />
          </div>

          <div>
            <label className="mb-1.5 block text-xs font-medium text-slate-300">
              Subdominio (*.localhost)
            </label>
            <input
              type="text"
              value={slug}
              onChange={(e) =>
                setSlug(e.target.value.toLowerCase().replace(/[^a-z0-9-]/g, "-"))
              }
              placeholder="mcm-industrial"
              className="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 font-mono text-sm text-emerald-300 focus:border-emerald-500 focus:outline-none"
            />
          </div>
        </div>

        <div>
          <label className="mb-1.5 block text-xs font-medium text-slate-300">
            Comando de arranque
          </label>
          <input
            type="text"
            value={command}
            onChange={(e) => setCommand(e.target.value)}
            placeholder="make server | docker compose up | npm run dev | rails s"
            className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-sm text-emerald-300 focus:border-emerald-500 focus:outline-none"
          />
        </div>

        <div className="grid grid-cols-2 gap-3">
          <div>
            <label className="mb-1.5 block text-xs font-medium text-slate-300">
              Stack tecnológico (separado por comas)
            </label>
            <input
              type="text"
              value={stackText}
              onChange={(e) => setStackText(e.target.value)}
              placeholder="Rails, Docker, PostgreSQL"
              className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-slate-200 focus:border-emerald-500 focus:outline-none"
            />
          </div>

          <div>
            <label className="mb-1.5 block text-xs font-medium text-slate-300">
              Puerto web principal (opcional)
            </label>
            <input
              type="number"
              value={webPort}
              onChange={(e) => setWebPort(e.target.value)}
              placeholder="Autodetectar (ej. 3000)"
              className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 font-mono text-xs text-slate-200 focus:border-emerald-500 focus:outline-none"
            />
          </div>
        </div>

        {error && (
          <p className="rounded-lg border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-xs text-rose-300">
            {error}
          </p>
        )}

        <div className="flex justify-end gap-2 border-t border-slate-800 pt-4">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-slate-700 px-4 py-2 text-xs font-medium text-slate-300 hover:bg-slate-800"
          >
            Cancelar
          </button>
          <button
            type="submit"
            disabled={saving}
            className="rounded-lg bg-emerald-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-emerald-400 disabled:opacity-50"
          >
            {saving ? "Guardando..." : editingProject ? "Guardar cambios" : "Agregar al mapa"}
          </button>
        </div>
      </form>
    </dialog>
  );
}
