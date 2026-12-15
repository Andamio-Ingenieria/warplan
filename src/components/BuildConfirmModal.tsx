import { useEffect, useRef } from "react";
import { Hammer, X } from "lucide-react";
import type { ProjectConfig } from "../types";

interface BuildConfirmModalProps {
  project: ProjectConfig | null;
  onCancel: () => void;
  onConfirm: () => void;
}

/**
 * Diálogo de advertencia antes de detener el servidor activo para ejecutar el build
 */
export function BuildConfirmModal({
  project,
  onCancel,
  onConfirm,
}: BuildConfirmModalProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (project) {
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close();
    }
  }, [project]);

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby="build-confirm-modal-title"
      onClose={onCancel}
      className="m-auto w-full max-w-sm rounded-2xl border border-zinc-200 bg-white p-0 text-zinc-900 shadow-2xl dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-100"
    >
      <div className="flex items-center justify-between border-b border-zinc-200 px-5 py-4 dark:border-zinc-800">
        <div className="flex items-center gap-2.5">
          <Hammer className="h-4 w-4 text-amber-600 dark:text-amber-400" />
          <h1 id="build-confirm-modal-title" className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
            Detener servidor y compilar
          </h1>
        </div>
        <button
          type="button"
          onClick={onCancel}
          aria-label="Cerrar diálogo"
          className="rounded-lg p-1 text-zinc-500 transition-colors hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-200"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="space-y-2 p-5 text-xs leading-relaxed text-zinc-700 dark:text-zinc-300">
        <p>
          El servidor de{" "}
          <span className="font-semibold text-zinc-900 dark:text-zinc-100">
            {project?.name}
          </span>{" "}
          está activo. Para ejecutar el build primero se detendrá el servidor.
        </p>
        {project?.buildCommand && (
          <div className="rounded-lg border border-zinc-200 bg-zinc-100 px-2.5 py-1.5 font-mono text-[11px] text-sky-700 dark:border-zinc-800 dark:bg-zinc-950 dark:text-sky-300">
            $ {project.buildCommand}
          </div>
        )}
      </div>

      <div className="flex justify-end gap-2 border-t border-zinc-200 px-5 py-4 dark:border-zinc-800">
        <button
          type="button"
          autoFocus
          onClick={onCancel}
          className="rounded-lg border border-zinc-300 px-3.5 py-2 text-xs font-medium text-zinc-700 transition-colors hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-200 dark:hover:bg-zinc-800"
        >
          Cancelar
        </button>
        <button
          type="button"
          onClick={onConfirm}
          className="rounded-lg bg-amber-600 px-3.5 py-2 text-xs font-semibold text-white transition-colors hover:bg-amber-500 dark:bg-amber-500 dark:text-zinc-950 dark:hover:bg-amber-400"
        >
          Detener y compilar
        </button>
      </div>
    </dialog>
  );
}
