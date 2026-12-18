import type { GalleryImage } from "@glm/shared";

/** Providers de génération d'images supportés. */
export type ImageProvider = "comfyui" | "a1111" | "openai" | "gemini" | "openrouter";

export interface ImageProviderInfo {
  id: ImageProvider;
  cloud: boolean;
  baseUrl: string;
  model: string;
}

export interface ImageModelOption {
  id: string;
  name: string;
}

export interface ImageModelsResult {
  provider: string;
  models: ImageModelOption[];
  error: string | null;
  defaultModel: string;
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
  {
    id: "openrouter",
    cloud: true,
    baseUrl: "https://openrouter.ai/api/v1",
    model: "google/gemini-nano-banana-3",
  },
];

export interface ImageProviderMatchInput {
  provider: { id: string; name: string; protocol: string; baseUrl: string; enabled: boolean };
  hasKey?: boolean;
}

/** Filtre les providers configurés pertinents pour un provider d'images. */
export function providersForImageProvider(
  imageProviderId: string,
  providers: ImageProviderMatchInput[],
): ImageProviderMatchInput[] {
  return providers.filter((entry) => {
    const base = entry.provider.baseUrl.toLowerCase();
    const isOpenRouter =
      entry.provider.id.toLowerCase() === "openrouter" || base.includes("openrouter.ai");
    if (imageProviderId === "openrouter")
      return entry.provider.protocol === "openai" && isOpenRouter;
    if (imageProviderId === "openai") return entry.provider.protocol === "openai" && !isOpenRouter;
    if (imageProviderId === "gemini") return entry.provider.protocol === "google";
    return false;
  });
}

export const IMAGE_SIZE_MIN = 256;
export const IMAGE_SIZE_MAX = 2048;
export const IMAGE_SIZE_STEP = 64;
export const IMAGE_SIZE_PRESETS = [512, 768, 1024, 1280, 1536];

export function imageProvider(id: string | null | undefined): ImageProviderInfo {
  return IMAGE_PROVIDERS.find((provider) => provider.id === id) ?? IMAGE_PROVIDERS[0];
}

export function isKnownImageProvider(id: string | null | undefined): id is ImageProvider {
  return IMAGE_PROVIDERS.some((provider) => provider.id === id);
}

export function isCloudProvider(id: string | null | undefined): boolean {
  return imageProvider(id).cloud;
}

/** Borne une taille et l'arrondit au pas de 64, comme le backend. */
export function clampImageSize(value: number): number {
  if (!Number.isFinite(value)) return 1024;
  const clamped = Math.min(IMAGE_SIZE_MAX, Math.max(IMAGE_SIZE_MIN, Math.round(value)));
  const rounded = Math.round((clamped + IMAGE_SIZE_STEP / 2) / IMAGE_SIZE_STEP) * IMAGE_SIZE_STEP;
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
export function filterGallery(images: GalleryImage[], provider: string): GalleryImage[] {
  if (!provider || provider === "all") return images;
  return images.filter((image) => image.provider === provider);
}

export type ImageExportFormat = "png" | "jpeg";

function slugComponent(value: string, fallback: string): string {
  let out = "";
  let previousDash = false;
  const normalized = value.normalize("NFD").replace(/[\u0300-\u036f]/g, "");
  for (const character of normalized) {
    if (/^[A-Za-z0-9]$/.test(character)) {
      out += character.toLowerCase();
      previousDash = false;
    } else if (!previousDash && out.length > 0) {
      out += "-";
      previousDash = true;
    }
  }
  const trimmed = out
    .replace(/^-+|-+$/g, "")
    .slice(0, 48)
    .replace(/-+$/g, "");
  return trimmed || fallback;
}

/** Slug ASCII lisible dérivé d'un prompt, aligné sur le backend Rust. */
export function exportSlug(prompt: string): string {
  return slugComponent(prompt, "image");
}

/** Nom de fichier exporté `<plateforme>-<preset>-<slug>.<ext>`. */
export function exportFileName(
  image: Pick<GalleryImage, "platform" | "presetId" | "prompt" | "promptUsed">,
  format: ImageExportFormat,
  guides = false,
): string {
  const extension = format === "jpeg" ? "jpg" : "png";
  const platform = slugComponent(image.platform ?? "generic", "generic");
  const preset = slugComponent(image.presetId ?? "generic", "generic");
  const source = image.prompt.trim() ? image.prompt : (image.promptUsed ?? "");
  const slug = exportSlug(source);
  return `${platform}-${preset}-${slug}${guides ? "-guides" : ""}.${extension}`;
}
