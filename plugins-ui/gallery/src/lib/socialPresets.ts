import presetsData from "./socialPresets.json";

/** Plateformes sociales couvertes par le catalogue. */
export type SocialPlatform =
  | "instagram"
  | "tiktok"
  | "youtube"
  | "x"
  | "linkedin"
  | "facebook"
  | "pinterest"
  | "threads"
  | "generic";

export type PresetStrategy = "derive" | "regenerate";

export interface SafeArea {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface SocialPreset {
  id: string;
  platform: SocialPlatform;
  label_key: string;
  width: number;
  height: number;
  ratio: string;
  safe_area?: SafeArea;
  usage_key: string;
  default_strategy: PresetStrategy;
  customizable?: boolean;
  custom_bounds?: { min: number; max: number };
}

/** Source de vérité unique des formats (partagée avec Rust via le JSON). */
export const SOCIAL_PRESETS = presetsData as SocialPreset[];

export const PLATFORM_ORDER: SocialPlatform[] = [
  "instagram",
  "tiktok",
  "youtube",
  "x",
  "linkedin",
  "facebook",
  "pinterest",
  "threads",
  "generic",
];

export const CUSTOM_PRESET_ID = "custom";
export const DEFAULT_PRESET_ID = "square-1024";

function gcd(left: number, right: number): number {
  let a = Math.abs(Math.trunc(left));
  let b = Math.abs(Math.trunc(right));
  while (b !== 0) {
    const remainder = a % b;
    a = b;
    b = remainder;
  }
  return a || 1;
}

export function reduceRatio(width: number, height: number): string {
  if (!Number.isFinite(width) || !Number.isFinite(height) || width <= 0 || height <= 0) {
    return "1:1";
  }
  const divisor = gcd(width, height);
  return `${Math.trunc(width) / divisor}:${Math.trunc(height) / divisor}`;
}

export function socialPresetById(id: string | null | undefined): SocialPreset | undefined {
  return SOCIAL_PRESETS.find((preset) => preset.id === id);
}

export function requireSocialPreset(id: string | null | undefined): SocialPreset {
  return (
    socialPresetById(id) ??
    socialPresetById(DEFAULT_PRESET_ID) ??
    (SOCIAL_PRESETS[0] as SocialPreset)
  );
}

export function customBounds(presetId?: string): { min: number; max: number } {
  const preset = socialPresetById(presetId) ?? socialPresetById(CUSTOM_PRESET_ID);
  return preset?.custom_bounds ?? { min: 128, max: 4096 };
}

export function clampCustomDimension(
  value: number,
  fallback = 1024,
  bounds = customBounds(CUSTOM_PRESET_ID),
): number {
  if (!Number.isFinite(value)) return fallback;
  return Math.min(bounds.max, Math.max(bounds.min, Math.round(value)));
}

export function resolvePresetDimensions(
  presetId: string,
  customWidth = 1024,
  customHeight = 1024,
): { preset: SocialPreset; width: number; height: number } {
  const preset = requireSocialPreset(presetId);
  if (preset.customizable) {
    const bounds = customBounds(preset.id);
    return {
      preset,
      width: clampCustomDimension(customWidth, preset.width, bounds),
      height: clampCustomDimension(customHeight, preset.height, bounds),
    };
  }
  return { preset, width: preset.width, height: preset.height };
}

/** Vérifie qu'une zone sûre est bien contenue dans les dimensions du preset. */
export function safeAreaFits(preset: SocialPreset): boolean {
  if (!preset.safe_area) return true;
  const { x, y, width, height } = preset.safe_area;
  return (
    x >= 0 &&
    y >= 0 &&
    width > 0 &&
    height > 0 &&
    x + width <= preset.width &&
    y + height <= preset.height
  );
}

export interface PresetGroup {
  platform: SocialPlatform;
  presets: SocialPreset[];
}

export function groupedSocialPresets(): PresetGroup[] {
  return PLATFORM_ORDER.map((platform) => ({
    platform,
    presets: SOCIAL_PRESETS.filter((preset) => preset.platform === platform),
  })).filter((group) => group.presets.length > 0);
}

export function presetSearchText(preset: SocialPreset): string {
  return [
    preset.id,
    preset.platform,
    preset.label_key,
    preset.usage_key,
    `${preset.width}x${preset.height}`,
    `${preset.width}×${preset.height}`,
    preset.ratio,
  ]
    .join(" ")
    .toLowerCase();
}
