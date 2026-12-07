import type { ThemeMode } from "../types";

export type TerrainId = "dark" | "island" | "desert" | "city" | "hell";

export interface TerrainOption {
  id: TerrainId;
  label: string;
  imageUrl: string | null;
  overlayDark: string;
  overlayLight: string;
  dotColorDark: string;
  dotColorLight: string;
}

export const TERRAIN_OPTIONS: TerrainOption[] = [
  {
    id: "dark",
    label: "Grafito / Papel",
    imageUrl: null,
    overlayDark: "bg-zinc-950",
    overlayLight: "bg-zinc-100",
    dotColorDark: "#27272a",
    dotColorLight: "#d4d4d8",
  },
  {
    id: "island",
    label: "Isla",
    imageUrl: "/terrains/island.jpg",
    overlayDark: "bg-zinc-950/60",
    overlayLight: "bg-zinc-100/55",
    dotColorDark: "#334155",
    dotColorLight: "#94a3b8",
  },
  {
    id: "desert",
    label: "Desierto",
    imageUrl: "/terrains/desert.jpg",
    overlayDark: "bg-zinc-950/60",
    overlayLight: "bg-zinc-100/55",
    dotColorDark: "#44403c",
    dotColorLight: "#a8a29e",
  },
  {
    id: "city",
    label: "Ciudad",
    imageUrl: "/terrains/city.jpg",
    overlayDark: "bg-zinc-950/60",
    overlayLight: "bg-zinc-100/55",
    dotColorDark: "#3f3f46",
    dotColorLight: "#a1a1aa",
  },
  {
    id: "hell",
    label: "Infierno",
    imageUrl: "/terrains/hell.jpg",
    overlayDark: "bg-zinc-950/60",
    overlayLight: "bg-zinc-100/55",
    dotColorDark: "#451a1a",
    dotColorLight: "#fca5a5",
  },
];

/**
 * Resuelve la configuración visual del terreno con fallback seguro a "dark"
 */
export function resolveTerrain(terrainId?: string | null): TerrainOption {
  return (
    TERRAIN_OPTIONS.find((item) => item.id === terrainId) ?? TERRAIN_OPTIONS[0]
  );
}

/**
 * Retorna las clases de velo y color de grilla según el tema activo
 */
export function getTerrainThemeClasses(
  terrain: TerrainOption,
  theme: ThemeMode,
): { overlayClass: string; dotColor: string } {
  return theme === "light"
    ? { overlayClass: terrain.overlayLight, dotColor: terrain.dotColorLight }
    : { overlayClass: terrain.overlayDark, dotColor: terrain.dotColorDark };
}
