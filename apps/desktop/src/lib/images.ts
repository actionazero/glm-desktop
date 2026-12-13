import type { GalleryImage } from "@glm/shared";

/** Providers de génération d'images supportés. */
export type ImageProvider = "comfyui" | "a1111" | "openai" | "gemini";

export interface ImageProviderInfo {
  id: ImageProvider;
  cloud: boolean;
  baseUrl: string;
  model: string;
}

/** Valeurs par défaut alignées sur `images.rs` (source de vérité backend). */
export const IMAGE_PROVIDERS: ImageProviderInfo[] = [
  {
    id: "comfyui",
    cloud: false,
    baseUrl: "http://127.0.0.1:8188",
    model: "sd_xl_base_1.0.safetensors",
  },
  { id: "a1111", cloud: false, baseUrl: "http://127.0.0.1:7860", model: "" },
  {
    id: "openai",
    cloud: true,
    baseUrl: "https://api.openai.com",
    model: "gpt-image-1",
  },
  {
    id: "gemini",
    cloud: true,
    baseUrl: "https://generativelanguage.googleapis.com",
    model: "imagen-3.0-generate-002",
  },
];

export const IMAGE_SIZE_MIN = 256;
export const IMAGE_SIZE_MAX = 2048;
export const IMAGE_SIZE_STEP = 64;
export const IMAGE_SIZE_PRESETS = [512, 768, 1024, 1280, 1536];

export function imageProvider(id: string | null | undefined): ImageProviderInfo {
  return (
    IMAGE_PROVIDERS.find((provider) => provider.id === id) ?? IMAGE_PROVIDERS[0]
  );
}

export function isCloudProvider(id: string | null | undefined): boolean {
  return imageProvider(id).cloud;
}

/** Borne une taille et l'arrondit au pas de 64, comme le backend. */
export function clampImageSize(value: number): number {
  if (!Number.isFinite(value)) return 1024;
  const clamped = Math.min(IMAGE_SIZE_MAX, Math.max(IMAGE_SIZE_MIN, Math.round(value)));
  const rounded =
    Math.round((clamped + IMAGE_SIZE_STEP / 2) / IMAGE_SIZE_STEP) * IMAGE_SIZE_STEP;
  return Math.min(IMAGE_SIZE_MAX, Math.max(IMAGE_SIZE_MIN, rounded));
}

export function formatImageBytes(value: number): string {
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1)} Mo`;
  if (value >= 1_000) return `${Math.round(value / 1_000)} Ko`;
  return `${value} o`;
}

export function formatImageDate(value: number, locale: string): string {
  try {
    return new Date(value).toLocaleString(locale === "fr" ? "fr-FR" : "en-US", {
      day: "2-digit",
      month: "short",
      hour: "2-digit",
      minute: "2-digit",
    });
  } catch {
    return new Date(value).toLocaleDateString();
  }
}

/** Filtre la galerie par provider, en conservant l'ordre reçu du backend. */
export function filterGallery(
  images: GalleryImage[],
  provider: string,
): GalleryImage[] {
  if (!provider || provider === "all") return images;
  return images.filter((image) => image.provider === provider);
}
