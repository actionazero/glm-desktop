import { beforeEach, describe, expect, it } from "vitest";
import {
  loadPaletteFavorites,
  loadPaletteRecent,
  recordPaletteRecent,
  savePaletteFavorites,
  togglePaletteFavorite,
} from "./palettePrefs";

beforeEach(() => window.localStorage.clear());

describe("palettePrefs", () => {
  it("épingle/désépingle les favoris et conserve les 5 derniers récents", () => {
    expect(loadPaletteFavorites()).toEqual([]);
    expect(savePaletteFavorites(["action:a", "action:a", "action:b"])).toEqual([
      "action:a",
      "action:b",
    ]);
    expect(loadPaletteFavorites()).toEqual(["action:a", "action:b"]);
    expect(togglePaletteFavorite(["action:a", "action:b"], "action:a")).toEqual(["action:b"]);
    expect(togglePaletteFavorite(["action:b"], "action:c")).toEqual(["action:b", "action:c"]);
    expect(loadPaletteFavorites()).toEqual(["action:b", "action:c"]);

    let recent: string[] = [];
    for (const id of ["a", "b", "c", "d", "e", "f"]) recent = recordPaletteRecent(recent, id);
    expect(recent).toEqual(["f", "e", "d", "c", "b"]);
    expect(loadPaletteRecent()).toEqual(["f", "e", "d", "c", "b"]);
    expect(recordPaletteRecent(recent, "c")).toEqual(["c", "f", "e", "d", "b"]);
  });
});
