import { useState } from "react";
import { AlertTriangle, ChevronDown, ChevronUp, Container } from "lucide-react";
import type { ActivePortEntry } from "../utils/formatters";

interface ActivePortsPanelProps {
  entries: ActivePortEntry[];
  onSelectProject: (projectId: string) => void;
}

/**
 * Panel vertical flotante ubicado sobre el minimapa con todos los puertos en uso
 */
export function ActivePortsPanel({
  entries,
  onSelectProject,
}: ActivePortsPanelProps) {
  const [collapsed, setCollapsed] = useState(false);

  return (
    <aside
      aria-label="Puertos en uso"
      className="pointer-events-auto absolute right-3.5 top-3.5 z-20 flex w-60 max-h-[calc(100%-200px)] flex-col overflow-hidden rounded-xl border border-zinc-200 bg-white/95 shadow-lg backdrop-blur-sm dark:border-zinc-800 dark:bg-zinc-900/95"
    >
      <button
        type="button"
        onClick={() => setCollapsed((prev) => !prev)}
        className="flex items-center justify-between border-b border-zinc-200/90 px-3 py-2 text-left transition-colors hover:bg-zinc-100/80 dark:border-zinc-800/90 dark:hover:bg-zinc-800/60"
      >
        <div className="flex items-center gap-2">
          <span className="text-xs font-medium text-zinc-800 dark:text-zinc-200">
            Puertos en uso
          </span>
          <span className="rounded bg-zinc-100 px-1.5 py-0.5 font-mono text-[10px] tabular-nums text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300">
            {entries.length}
          </span>
        </div>
        {collapsed ? (
          <ChevronDown className="h-3.5 w-3.5 text-zinc-500 dark:text-zinc-400" />
        ) : (
          <ChevronUp className="h-3.5 w-3.5 text-zinc-500 dark:text-zinc-400" />
        )}
      </button>

      {!collapsed && (
        <div className="overflow-y-auto p-1.5">
          {entries.length === 0 ? (
            <p className="px-2 py-2 font-mono text-[11px] text-zinc-500">
              Sin puertos activos
            </p>
          ) : (
            <ul className="space-y-1">
              {entries.map((item) => (
                <li key={`${item.projectId}-${item.source}-${item.port}-${item.service}`}>
                  <button
                    type="button"
                    onClick={() => onSelectProject(item.projectId)}
                    title={`Abrir logs de ${item.projectName}`}
                    className={`flex w-full items-center justify-between gap-2 rounded-lg px-2 py-1.5 text-left transition-colors hover:bg-zinc-100 dark:hover:bg-zinc-800/80 ${
                      item.conflict ? "bg-amber-500/12 dark:bg-amber-500/10" : ""
                    }`}
                  >
                    <div className="flex min-w-0 items-center gap-2">
                      <span
                        className="h-2 w-2 shrink-0 rounded-full"
                        style={{ backgroundColor: item.projectColor }}
                      />
                      <span
                        className={`font-mono text-[11px] font-medium tabular-nums ${
                          item.conflict
                            ? "text-amber-700 dark:text-amber-300"
                            : "text-zinc-900 dark:text-zinc-100"
                        }`}
                      >
                        :{item.port}
                      </span>
                      {item.isApp && (
                        <span className="shrink-0 rounded bg-emerald-500/15 px-1 py-px text-[9px] font-semibold uppercase tracking-wide text-emerald-700 dark:text-emerald-300">
                          app
                        </span>
                      )}
                      <span className="truncate text-[11px] text-zinc-500 dark:text-zinc-400">
                        {item.service}
                      </span>
                    </div>

                    <div className="flex shrink-0 items-center gap-1">
                      {item.conflict ? (
                        <AlertTriangle className="h-3 w-3 text-amber-600 dark:text-amber-400" />
                      ) : item.source === "docker" ? (
                        <Container className="h-3 w-3 text-zinc-400 dark:text-zinc-500" />
                      ) : null}
                      <span className="max-w-[68px] truncate text-[10px] text-zinc-500">
                        {item.projectName}
                      </span>
                    </div>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </aside>
  );
}
