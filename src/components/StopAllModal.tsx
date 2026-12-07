import { useEffect, useRef } from "react";
import { Radiation, X } from "lucide-react";

interface StopAllModalProps {
  isOpen: boolean;
  activeCount: number;
  onCancel: () => void;
  onConfirm: () => void;
}

/**
 * Diálogo nativo de confirmación antes de apagar todos los servidores activos
 */
export function StopAllModal({
  isOpen,
  activeCount,
  onCancel,
  onConfirm,
}: StopAllModalProps) {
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
      aria-labelledby="stop-all-modal-title"
      onClose={onCancel}
      className="m-auto w-full max-w-sm rounded-2xl border border-zinc-800 bg-zinc-900 p-0 text-zinc-100 shadow-2xl"
    >
      <div className="flex items-center justify-between border-b border-zinc-800 px-5 py-4">
        <div className="flex items-center gap-2.5">
          <Radiation className="h-4 w-4 text-rose-400" />
          <h1 id="stop-all-modal-title" className="text-sm font-semibold text-zinc-100">
            Apagar todos los servidores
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

      <div className="p-5 text-xs leading-relaxed text-zinc-300">
        Se detendrán{" "}
        <span className="font-mono font-semibold tabular-nums text-zinc-100">
          {activeCount}
        </span>{" "}
        servidor(es) activo(s) y sus contenedores asociados.
      </div>

      <div className="flex justify-end gap-2 border-t border-zinc-800 px-5 py-4">
        <button
          type="button"
          autoFocus
          onClick={onCancel}
          className="rounded-lg border border-zinc-700 px-3.5 py-2 text-xs font-medium text-zinc-200 transition-colors hover:bg-zinc-800"
        >
          Cancelar
        </button>
        <button
          type="button"
          onClick={onConfirm}
          className="rounded-lg bg-rose-500 px-3.5 py-2 text-xs font-semibold text-zinc-950 transition-colors hover:bg-rose-400"
        >
          Apagar todo
        </button>
      </div>
    </dialog>
  );
}
