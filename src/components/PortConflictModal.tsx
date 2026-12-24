import { useEffect, useRef } from "react";
import { AlertTriangle, X } from "lucide-react";
import type { ExternalPortOccupant, ProjectConfig } from "../types";

interface PortConflictModalProps {
  isOpen: boolean;
  targetProject: ProjectConfig | null;
  conflictingProject: ProjectConfig | null;
  externalOccupant: ExternalPortOccupant | null;
  port: number | null;
  suggestedPort: number | null;
  onCancel: () => void;
  onStartAnyway: () => void;
  onStartOnOtherPort: () => void;
  onStopAndStart: () => void;
}

/**
 * Diálogo nativo que advierte cuando otro proyecto o proceso externo ocupa el mismo puerto
 */
export function PortConflictModal({
  isOpen,
  targetProject,
  conflictingProject,
  externalOccupant,
  port,
  suggestedPort,
  onCancel,
  onStartAnyway,
  onStartOnOtherPort,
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

  const occupantLabel = conflictingProject
    ? conflictingProject.name
    : externalOccupant?.dockerContainer
      ? `contenedor Docker ${externalOccupant.dockerContainer}`
      : externalOccupant
        ? `${externalOccupant.processName}${externalOccupant.pid ? ` (PID ${externalOccupant.pid})` : ""}`
        : "un proceso externo";

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby="conflict-modal-title"
      onClose={onCancel}
      className="m-auto w-full max-w-xl rounded-2xl border border-zinc-200 bg-white p-0 text-zinc-900 shadow-2xl dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-100"
    >
      <div className="flex items-center justify-between border-b border-zinc-200 px-5 py-4 dark:border-zinc-800">
        <div className="flex items-center gap-2.5">
          <AlertTriangle className="h-4 w-4 text-amber-600 dark:text-amber-400" />
          <h1 id="conflict-modal-title" className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
            Puerto :{port} en uso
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

      <div className="space-y-3 p-5 text-xs leading-relaxed text-zinc-700 dark:text-zinc-300">
        <p>
          {conflictingProject ? "El proyecto " : "El proceso externo "}
          <span className="font-semibold text-zinc-900 dark:text-zinc-100">{occupantLabel}</span>{" "}
          ya está ocupando el puerto{" "}
          <span className="font-mono tabular-nums text-amber-700 dark:text-amber-300">:{port}</span>.
        </p>
        <p className="text-zinc-500 dark:text-zinc-400">
          Puedes {conflictingProject ? "detener" : "terminar"}{" "}
          <span className="font-medium text-zinc-800 dark:text-zinc-200">{occupantLabel}</span>{" "}
          para liberar el puerto
          {suggestedPort ? (
            <>
              , o levantar{" "}
              <span className="font-medium text-zinc-800 dark:text-zinc-200">
                {targetProject?.name}
              </span>{" "}
              en el siguiente puerto libre (
              <span className="font-mono tabular-nums text-emerald-700 dark:text-emerald-400">
                :{suggestedPort}
              </span>
              )
            </>
          ) : null}
          .
        </p>
        {externalOccupant?.restartPolicy === "always" && (
          <p className="rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-[11px] text-amber-800 dark:text-amber-200">
            Este contenedor tiene{" "}
            <span className="font-mono">restart: always</span>. Detenerlo lo libera ahora, pero
            volverá a iniciar al reiniciar Docker.
          </p>
        )}
      </div>

      <div className="flex items-center justify-between gap-2 border-t border-zinc-200 px-5 py-4 dark:border-zinc-800">
        <button
          type="button"
          onClick={onCancel}
          className="whitespace-nowrap rounded-lg border border-zinc-300 px-3.5 py-2 text-xs font-medium text-zinc-700 transition-colors hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
        >
          Cancelar
        </button>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onStartAnyway}
            className="whitespace-nowrap rounded-lg border border-zinc-300 px-3.5 py-2 text-xs font-medium text-zinc-700 transition-colors hover:bg-zinc-100 dark:border-zinc-700 dark:text-zinc-300 dark:hover:bg-zinc-800"
          >
            Iniciar igual
          </button>
          {suggestedPort && (
            <button
              type="button"
              onClick={onStartOnOtherPort}
              className="whitespace-nowrap rounded-lg border border-emerald-600/45 bg-emerald-500/12 px-3.5 py-2 font-mono text-xs font-medium tabular-nums text-emerald-700 transition-colors hover:bg-emerald-500/20 dark:border-emerald-500/45 dark:text-emerald-300"
            >
              Levantar en :{suggestedPort}
            </button>
          )}
          <button
            type="button"
            autoFocus
            onClick={onStopAndStart}
            className="whitespace-nowrap rounded-lg bg-emerald-600 px-3.5 py-2 text-xs font-semibold text-white transition-colors hover:bg-emerald-500 dark:bg-emerald-500 dark:text-zinc-950 dark:hover:bg-emerald-400"
          >
            {conflictingProject ? "Detener e iniciar" : "Terminar e iniciar"}
          </button>
        </div>
      </div>
    </dialog>
  );
}
