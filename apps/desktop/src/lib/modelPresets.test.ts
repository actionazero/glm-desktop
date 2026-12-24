import { describe, expect, it } from "vitest";
import { localModelPresetsForVram, recommendedVramTier } from "./modelPresets";

describe("presets de modèles locaux par palier VRAM", () => {
  it("choisit le palier adapté à la VRAM", () => {
    expect(recommendedVramTier(null)).toBe(6);
    expect(recommendedVramTier(6144)).toBe(6);
    expect(recommendedVramTier(8192)).toBe(6);
    expect(recommendedVramTier(12288)).toBe(12);
    expect(recommendedVramTier(16384)).toBe(16);
    expect(recommendedVramTier(24576)).toBe(24);
  });

  it("propose les modèles du palier courant", () => {
    const small = localModelPresetsForVram(6144);
    expect(small.tierGb).toBe(6);
    expect(small.presets.map((preset) => preset.name)).toEqual(["gemma4:e2b", "lfm3:1.7b"]);

    const medium = localModelPresetsForVram(16384);
    expect(medium.tierGb).toBe(16);
    expect(medium.presets.every((preset) => preset.tierGb === 16)).toBe(true);
  });
});
