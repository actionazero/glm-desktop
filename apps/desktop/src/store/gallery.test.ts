import { beforeEach, describe, expect, it } from "vitest";
import {
  MAX_RECENT_PRESETS,
  useGalleryStore,
} from "../../../../plugins-ui/gallery/src/store/gallery";

beforeEach(() => {
  localStorage.clear();
  useGalleryStore.setState({
    selectedPresetId: "square-1024",
    recentPresetIds: [],
    customWidth: 1024,
    customHeight: 1024,
    anchor: "center",
    enrichPrompt: false,
    showGuides: false,
    exportFormat: "png",
    exportQuality: 90,
    declinePresetIds: [],
    declineStrategies: {},
  });
});

describe("useGalleryStore", () => {
  it("sélectionne un preset, mémorise les 3 derniers et ignore les inconnus", () => {
    const store = useGalleryStore.getState();
    store.selectPreset("instagram-story");
    store.selectPreset("youtube-thumbnail");
    store.selectPreset("x-post");
    store.selectPreset("instagram-story");
    expect(useGalleryStore.getState().selectedPresetId).toBe("instagram-story");
    expect(useGalleryStore.getState().recentPresetIds).toEqual([
      "instagram-story",
      "x-post",
      "youtube-thumbnail",
    ]);
    expect(useGalleryStore.getState().recentPresetIds).toHaveLength(MAX_RECENT_PRESETS);
    store.selectPreset("preset-inexistant");
    expect(useGalleryStore.getState().selectedPresetId).toBe("instagram-story");
  });

  it("persiste le preset, les favoris et les options d'export", () => {
    const store = useGalleryStore.getState();
    store.setCustomDimensions(999, 100);
    store.selectPreset("youtube-banner");
    store.setAnchor("top");
    store.setEnrichPrompt(true);
    store.setShowGuides(true);
    store.setExportFormat("jpeg");
    store.setExportQuality(250);
    const saved = JSON.parse(localStorage.getItem("glm-desktop/gallery") ?? "{}");
    expect(saved.state.selectedPresetId).toBe("youtube-banner");
    expect(saved.state.recentPresetIds).toContain("youtube-banner");
    expect(saved.state.anchor).toBe("top");
    expect(saved.state.enrichPrompt).toBe(true);
    expect(saved.state.showGuides).toBe(true);
    expect(saved.state.exportFormat).toBe("jpeg");
    expect(saved.state.exportQuality).toBe(100);
  });

  it("valide les dimensions personnalisées et bascule sur Personnalisé", () => {
    const store = useGalleryStore.getState();
    store.setCustomDimensions(99999, 2);
    const state = useGalleryStore.getState();
    expect(state.selectedPresetId).toBe("custom");
    expect(state.customWidth).toBe(4096);
    expect(state.customHeight).toBe(128);
    store.setCustomDimensions(Number.NaN, 1500);
    expect(useGalleryStore.getState().customWidth).toBe(4096);
    expect(useGalleryStore.getState().customHeight).toBe(1500);
  });

  it("gère la sélection de déclinaison et les stratégies par défaut", () => {
    const store = useGalleryStore.getState();
    store.toggleDeclinePreset("youtube-banner");
    store.toggleDeclinePreset("instagram-post");
    expect(useGalleryStore.getState().declinePresetIds).toEqual([
      "youtube-banner",
      "instagram-post",
    ]);
    expect(useGalleryStore.getState().declineStrategies["youtube-banner"]).toBe("regenerate");
    expect(useGalleryStore.getState().declineStrategies["instagram-post"]).toBe("derive");
    store.setDeclineStrategy("youtube-banner", "derive");
    expect(useGalleryStore.getState().declineStrategies["youtube-banner"]).toBe("derive");
    store.toggleDeclinePreset("custom");
    expect(useGalleryStore.getState().declinePresetIds).toHaveLength(2);
    store.toggleDeclinePreset("youtube-banner");
    expect(useGalleryStore.getState().declinePresetIds).toEqual(["instagram-post"]);
    expect(useGalleryStore.getState().declineStrategies["youtube-banner"]).toBeUndefined();
    store.clearDecline();
    expect(useGalleryStore.getState().declinePresetIds).toEqual([]);
  });
});
