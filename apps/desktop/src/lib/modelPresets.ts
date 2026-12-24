export type LocalModelRole = "general" | "code" | "reasoning" | "planner";

export interface LocalModelPreset {
  name: string;
  label: string;
  sizeGb: number;
  role: LocalModelRole;
  tierGb: number;
}

export const LOCAL_MODEL_PRESETS: LocalModelPreset[] = [
  { name: "gemma4:e2b", label: "Gemma 4 E2B", sizeGb: 4.6, role: "general", tierGb: 6 },
  { name: "lfm3:1.7b", label: "LFM3 1.7B", sizeGb: 1.1, role: "planner", tierGb: 6 },
  { name: "qwen2.5-coder:7b", label: "Qwen2.5 Coder 7B", sizeGb: 4.7, role: "code", tierGb: 12 },
  { name: "llama3.1:8b", label: "Llama 3.1 8B", sizeGb: 4.9, role: "general", tierGb: 12 },
  { name: "qwen2.5-coder:14b", label: "Qwen2.5 Coder 14B", sizeGb: 9.0, role: "code", tierGb: 16 },
  { name: "qwen2.5:14b", label: "Qwen2.5 14B", sizeGb: 9.0, role: "general", tierGb: 16 },
  { name: "qwen2.5-coder:32b", label: "Qwen2.5 Coder 32B", sizeGb: 20.0, role: "code", tierGb: 24 },
  { name: "qwen2.5:32b", label: "Qwen2.5 32B", sizeGb: 20.0, role: "general", tierGb: 24 },
];

/** Retourne le palier VRAM (Go) conseillé pour une VRAM détectée en Mio. */
export function recommendedVramTier(vramMib: number | null | undefined): number {
  if (!vramMib || vramMib <= 0) return 6;
  const gb = vramMib / 1024;
  if (gb >= 24) return 24;
  if (gb >= 16) return 16;
  if (gb >= 12) return 12;
  return 6;
}

export function localModelPresetsForVram(vramMib: number | null | undefined): {
  tierGb: number;
  presets: LocalModelPreset[];
} {
  const tierGb = recommendedVramTier(vramMib);
  return {
    tierGb,
    presets: LOCAL_MODEL_PRESETS.filter((preset) => preset.tierGb === tierGb),
  };
}
