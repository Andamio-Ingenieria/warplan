export type TerrainId = "dark" | "island" | "desert" | "city" | "hell";

export interface TerrainOption {
  id: TerrainId;
  label: string;
  imageUrl: string | null;
  overlayClass: string;
  dotColor: string;
}

export const TERRAIN_OPTIONS: TerrainOption[] = [
  {
    id: "dark",
    label: "Grafito",
    imageUrl: null,
    overlayClass: "bg-zinc-950",
    dotColor: "#27272a",
  },
  {
    id: "island",
    label: "Isla",
    imageUrl: "/terrains/island.jpg",
    overlayClass: "bg-zinc-950/60",
    dotColor: "#334155",
  },
  {
    id: "desert",
    label: "Desierto",
    imageUrl: "/terrains/desert.jpg",
    overlayClass: "bg-zinc-950/60",
    dotColor: "#44403c",
  },
  {
    id: "city",
    label: "Ciudad",
    imageUrl: "/terrains/city.jpg",
    overlayClass: "bg-zinc-950/60",
    dotColor: "#3f3f46",
  },
  {
    id: "hell",
    label: "Infierno",
    imageUrl: "/terrains/hell.jpg",
    overlayClass: "bg-zinc-950/60",
    dotColor: "#451a1a",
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
