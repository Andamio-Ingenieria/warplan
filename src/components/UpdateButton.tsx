import { useEffect, useState } from "react";
import { Download, Loader2 } from "lucide-react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

/**
 * Botón discreto en la barra superior que verifica actualizaciones en segundo plano
 * mediante tauri-plugin-updater y permite descargar, instalar y reiniciar Warplan.
 */
export function UpdateButton() {
  const [update, setUpdate] = useState<Update | null>(null);
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    const timer = window.setTimeout(() => {
      void check()
        .then((available) => {
          if (active && available) {
            setUpdate(available);
          }
        })
        .catch(() => {
          // En dev, sin conexión o en Linux .deb/.rpm no hay feed aplicable
        });
    }, 2500);

    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, []);

  if (!update) {
    return null;
  }

  async function handleInstall() {
    if (!update || installing) return;
    setInstalling(true);
    setError(null);
    setProgress(0);

    let total = 0;
    let downloaded = 0;

    try {
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") {
          total = event.data.contentLength ?? 0;
        } else if (event.event === "Progress") {
          downloaded += event.data.chunkLength;
          if (total > 0) {
            setProgress(Math.min(100, Math.round((downloaded / total) * 100)));
          }
        } else if (event.event === "Finished") {
          setProgress(100);
        }
      });
      await relaunch();
    } catch (err) {
      setError(String(err));
      setInstalling(false);
      setProgress(null);
    }
  }

  return (
    <button
      type="button"
      onClick={() => void handleInstall()}
      disabled={installing}
      title={error ? `Error actualizando: ${error}` : `Actualizar a Warplan v${update.version}`}
      className="inline-flex items-center gap-1.5 rounded-lg border border-sky-500/45 bg-sky-500/12 px-3 py-2 text-xs font-medium text-sky-700 transition-colors hover:bg-sky-500/20 disabled:cursor-wait disabled:opacity-75 dark:text-sky-300"
    >
      {installing ? (
        <>
          <Loader2 className="h-3.5 w-3.5 animate-spin" />
          <span>{progress !== null ? `${progress}%` : "Instalando..."}</span>
        </>
      ) : (
        <>
          <Download className="h-3.5 w-3.5" />
          <span>v{update.version} disponible</span>
        </>
      )}
    </button>
  );
}
