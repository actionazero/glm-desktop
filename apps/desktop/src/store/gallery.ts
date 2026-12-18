import { create } from "zustand";
import { persist } from "zustand/middleware";
import {
  CUSTOM_PRESET_ID,
  DEFAULT_PRESET_ID,
  clampCustomDimension,
  customBounds,
  requireSocialPreset,
  socialPresetById,
  type PresetStrategy,
  type SocialPreset,
} from "../lib/socialPresets";

export type ImageAnchor = "center" | "top" | "bottom";
export const MAX_RECENT_PRESETS = 3;

export interface GalleryState {
  selectedPresetId: string;
  recentPresetIds: string[];
  customWidth: number;
  customHeight: number;
  anchor: ImageAnchor;
  enrichPrompt: boolean;
  showGuides: boolean;
  exportFormat: "png" | "jpeg";
  exportQuality: number;
  declinePresetIds: string[];
  declineStrategies: Record<string, PresetStrategy>;

  selectPreset: (id: string) => void;
  setCustomDimensions: (width: number, height: number) => void;
  setAnchor: (anchor: ImageAnchor) => void;
  setEnrichPrompt: (enabled: boolean) => void;
  setShowGuides: (enabled: boolean) => void;
  setExportFormat: (format: "png" | "jpeg") => void;
  setExportQuality: (quality: number) => void;
  toggleDeclinePreset: (id: string) => void;
  setDeclineStrategy: (id: string, strategy: PresetStrategy) => void;
  clearDecline: () => void;
}

function recordRecent(recent: string[], id: string): string[] {
  return [id, ...recent.filter((entry) => entry !== id)].slice(0, MAX_RECENT_PRESETS);
}

export const useGalleryStore = create<GalleryState>()(
  persist(
    (set, get) => ({
      selectedPresetId: DEFAULT_PRESET_ID,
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

      selectPreset: (id) => {
        const preset = socialPresetById(id);
        if (!preset) return;
        set((state) => ({
          selectedPresetId: preset.id,
          recentPresetIds: recordRecent(state.recentPresetIds, preset.id),
          customWidth: preset.customizable
            ? clampCustomDimension(state.customWidth, preset.width, customBounds(preset.id))
            : state.customWidth,
          customHeight: preset.customizable
            ? clampCustomDimension(state.customHeight, preset.height, customBounds(preset.id))
            : state.customHeight,
        }));
      },

      setCustomDimensions: (width, height) => {
        const bounds = customBounds(CUSTOM_PRESET_ID);
        const current = get().selectedPresetId;
        set((state) => ({
          customWidth: clampCustomDimension(width, state.customWidth, bounds),
          customHeight: clampCustomDimension(height, state.customHeight, bounds),
          selectedPresetId:
            socialPresetById(current)?.customizable === true ? current : CUSTOM_PRESET_ID,
        }));
      },

      setAnchor: (anchor) => set({ anchor }),
      setEnrichPrompt: (enabled) => set({ enrichPrompt: enabled }),
      setShowGuides: (enabled) => set({ showGuides: enabled }),
      setExportFormat: (format) => set({ exportFormat: format }),
      setExportQuality: (quality) => {
        if (!Number.isFinite(quality)) return;
        set({ exportQuality: Math.min(100, Math.max(10, Math.round(quality))) });
      },

      toggleDeclinePreset: (id) => {
        const preset = socialPresetById(id);
        if (!preset || preset.customizable) return;
        set((state) => {
          if (state.declinePresetIds.includes(id)) {
            const strategies = Object.fromEntries(
              Object.entries(state.declineStrategies).filter(([key]) => key !== id),
            );
            return {
              declinePresetIds: state.declinePresetIds.filter((entry) => entry !== id),
              declineStrategies: strategies,
            };
          }
          return {
            declinePresetIds: [...state.declinePresetIds, id],
            declineStrategies: {
              ...state.declineStrategies,
              [id]: state.declineStrategies[id] ?? preset.default_strategy,
            },
          };
        });
      },

      setDeclineStrategy: (id, strategy) => {
        const preset = socialPresetById(id);
        if (!preset || !get().declinePresetIds.includes(id)) return;
        set((state) => ({
          declineStrategies: { ...state.declineStrategies, [id]: strategy },
        }));
      },

      clearDecline: () => set({ declinePresetIds: [], declineStrategies: {} }),
    }),
    {
      name: "glm-desktop/gallery",
      version: 1,
      partialize: (state) => ({
        selectedPresetId: state.selectedPresetId,
        recentPresetIds: state.recentPresetIds,
        customWidth: state.customWidth,
        customHeight: state.customHeight,
        anchor: state.anchor,
        enrichPrompt: state.enrichPrompt,
        showGuides: state.showGuides,
        exportFormat: state.exportFormat,
        exportQuality: state.exportQuality,
      }),
    },
  ),
);

export function selectedPreset(state: Pick<GalleryState, "selectedPresetId">): SocialPreset {
  return requireSocialPreset(state.selectedPresetId);
}
