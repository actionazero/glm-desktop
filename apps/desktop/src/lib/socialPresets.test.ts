import { describe, expect, it } from "vitest";
import {
  CUSTOM_PRESET_ID,
  SOCIAL_PRESETS,
  clampCustomDimension,
  customBounds,
  groupedSocialPresets,
  presetSearchText,
  reduceRatio,
  requireSocialPreset,
  resolvePresetDimensions,
  safeAreaFits,
  socialPresetById,
} from "../../../../plugins-ui/gallery/src/lib/socialPresets";

describe("catalogue des presets réseaux sociaux", () => {
  it("expose des identifiants uniques et des ratios cohérents", () => {
    const ids = SOCIAL_PRESETS.map((preset) => preset.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const preset of SOCIAL_PRESETS) {
      expect(preset.width).toBeGreaterThan(0);
      expect(preset.height).toBeGreaterThan(0);
      expect(preset.label_key.length).toBeGreaterThan(3);
      expect(preset.usage_key.length).toBeGreaterThan(3);
      if (preset.customizable) continue;
      expect(preset.ratio).toBe(reduceRatio(preset.width, preset.height));
      expect(preset.ratio).toMatch(/^\d+:\d+$/);
    }
  });

  it("définit des zones sûres contenues dans les dimensions", () => {
    for (const preset of SOCIAL_PRESETS) {
      expect(safeAreaFits(preset), preset.id).toBe(true);
    }
    const story = socialPresetById("instagram-story");
    expect(story?.safe_area).toBeTruthy();
    expect(story?.safe_area?.y).toBe(250);
    const banner = socialPresetById("youtube-banner");
    expect(banner?.safe_area).toEqual({ x: 507, y: 508, width: 1546, height: 423 });
    const xHeader = socialPresetById("x-header");
    expect(xHeader?.safe_area).toEqual({ x: 0, y: 75, width: 1500, height: 350 });
  });

  it("couvre toutes les plateformes demandées et les formats génériques", () => {
    const platforms = new Set(SOCIAL_PRESETS.map((preset) => preset.platform));
    for (const platform of [
      "instagram",
      "tiktok",
      "youtube",
      "x",
      "linkedin",
      "facebook",
      "pinterest",
      "threads",
      "generic",
    ]) {
      expect(platforms.has(platform as never), platform).toBe(true);
    }
    expect(socialPresetById("instagram-post")?.width).toBe(1080);
    expect(socialPresetById("tiktok-poster")?.height).toBe(1920);
    expect(socialPresetById("youtube-thumbnail")?.width).toBe(1280);
    expect(socialPresetById("youtube-thumbnail")?.height).toBe(720);
    expect(socialPresetById("x-post")?.width).toBe(1600);
    expect(socialPresetById("linkedin-cover")?.width).toBe(1584);
    expect(socialPresetById("facebook-cover")?.width).toBe(851);
    expect(socialPresetById("pinterest-pin")?.height).toBe(1500);
    expect(socialPresetById("threads-post")?.width).toBe(1080);
    for (const value of [512, 768, 1024, 1280, 1536]) {
      expect(socialPresetById(`square-${value}`)?.width).toBe(value);
    }
    expect(groupedSocialPresets().map((group) => group.platform)).toEqual([
      "instagram",
      "tiktok",
      "youtube",
      "x",
      "linkedin",
      "facebook",
      "pinterest",
      "threads",
      "generic",
    ]);
  });

  it("valide les dimensions personnalisées dans les bornes 128–4096", () => {
    const bounds = customBounds(CUSTOM_PRESET_ID);
    expect(bounds).toEqual({ min: 128, max: 4096 });
    expect(clampCustomDimension(10)).toBe(128);
    expect(clampCustomDimension(99_999)).toBe(4096);
    expect(clampCustomDimension(Number.NaN)).toBe(1024);
    const resolved = resolvePresetDimensions(CUSTOM_PRESET_ID, 1500, 42);
    expect(resolved.width).toBe(1500);
    expect(resolved.height).toBe(128);
    const generic = resolvePresetDimensions("square-512", 2000, 2000);
    expect(generic.width).toBe(512);
    expect(generic.height).toBe(512);
    expect(requireSocialPreset("inconnu").id).toBe("square-1024");
    expect(presetSearchText(requireSocialPreset("instagram-story"))).toContain("1080x1920");
  });
});
