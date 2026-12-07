import { describe, expect, it } from "vitest";
import { resolveTerrain, TERRAIN_OPTIONS } from "./terrains";

describe("terrains", () => {
  it("expone los 5 terrenos configurables con grafito por defecto", () => {
    expect(TERRAIN_OPTIONS.map((t) => t.id)).toEqual([
      "dark",
      "island",
      "desert",
      "city",
      "hell",
    ]);
    expect(resolveTerrain(undefined).id).toBe("dark");
    expect(resolveTerrain("inexistente").id).toBe("dark");
  });

  it("resuelve correctamente cada terreno válido", () => {
    const hell = resolveTerrain("hell");
    expect(hell.id).toBe("hell");
    expect(hell.imageUrl).toBe("/terrains/hell.jpg");
  });
});
