import { useEffect, useRef } from "react";
import { AlertTriangle, X } from "lucide-react";
import type { ProjectConfig } from "../types";

interface PortConflictModalProps {
  isOpen: boolean;
  targetProject: ProjectConfig | null;
  conflictingProject: ProjectConfig | null;
  port: number | null;
  onCancel: () => void;
  onStartAnyway: () => void;
  onStopAndStart: () => void;
}

/**
 * Diálogo nativo que advierte cuando otro proyecto activo ocupa el mismo puerto
 */
export function PortConflictModal({
  isOpen,
  targetProject,
  conflictingProject,
  port,
  onCancel,
  onStartAnyway,
  onStopAndStart,
}: PortConflictModalProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (isOpen) {
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close();
    }
  }, [isOpen]);

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby="conflict-modal-title"
      onClose={onCancel}
      className="m-auto w-full max-w-md rounded-2xl border border-zinc-800 bg-zinc-900 p-0 text-zinc-100 shadow-2xl"
    >
      <div className="flex items-center justify-between border-b border-zinc-800 px-5 py-4">
        <div className="flex items-center gap-2.5">
          <AlertTriangle className="h-4 w-4 text-amber-400" />
          <h1 id="conflict-modal-title" className="text-sm font-semibold text-zinc-100">
            Puerto :{port} en uso
          </h1>
        </div>
        <button
          type="button"
          onClick={onCancel}
          aria-label="Cerrar diálogo"
          className="rounded-lg p-1 text-zinc-400 transition-colors hover:bg-zinc-800 hover:text-zinc-200"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="space-y-3 p-5 text-xs leading-relaxed text-zinc-300">
        <p>
          El proyecto{" "}
          <span className="font-semibold text-zinc-100">
            {conflictingProject?.name}
          </span>{" "}
          ya está corriendo en el puerto{" "}
          <span className="font-mono text-amber-300">:{port}</span>.
        </p>
        <p className="text-zinc-400">
          ¿Quieres detener{" "}
          <span className="font-medium text-zinc-200">
            {conflictingProject?.name}
          </span>{" "}
          antes de iniciar{" "}
          <span className="font-medium text-zinc-200">
            {targetProject?.name}
          </span>
          ?
        </p>
      </div>

      <div className="flex flex-wrap justify-end gap-2 border-t border-zinc-800 px-5 py-4">
        <button
          type="button"
          onClick={onCancel}
          className="rounded-lg border border-zinc-700 px-3.5 py-2 text-xs font-medium text-zinc-300 transition-colors hover:bg-zinc-800"
        >
          Cancelar
        </button>
        <button
          type="button"
          onClick={onStartAnyway}
          className="rounded-lg border border-zinc-700 px-3.5 py-2 text-xs font-medium text-zinc-300 transition-colors hover:bg-zinc-800"
        >
          Iniciar igual
        </button>
        <button
          type="button"
          autoFocus
          onClick={onStopAndStart}
          className="rounded-lg bg-emerald-500 px-3.5 py-2 text-xs font-semibold text-zinc-950 transition-colors hover:bg-emerald-400"
        >
          Detener e iniciar
        </button>
      </div>
    </dialog>
  );
}
