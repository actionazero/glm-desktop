const NON_CHAT_MARKERS = [
  "mmproj",
  "embed",
  "bge-",
  "bge_",
  "clip",
  "whisper",
  "tts",
  "rerank",
  "classifier",
  "sentence-transformers",
];

export const PREFERRED_CHAT_MODELS = [
  "qwen3.5:4b",
  "qwen3.5:2b",
  "qwen3:8b",
  "qwen3:4b",
  "qwen2.5-coder:7b",
  "qwen2.5:7b",
  "gemma3:4b",
  "llama3.2:3b",
  "qwen2.5:1.5b",
];

/** Les projections multimodales, embeddings et modèles audio ne sont pas
 *  des modèles de chat : ils ne doivent jamais être choisis par un repli. */
export function isChatModelName(name: string): boolean {
  const lower = name.toLowerCase();
  return !NON_CHAT_MARKERS.some((marker) => lower.includes(marker));
}

/** Convertit la taille de paramètres renvoyée par Ollama (`752.39M`, `4.2B`) en milliards. */
export function parameterSizeBillions(value: string | undefined): number | null {
  if (!value) return null;
  const match = value
    .trim()
    .toUpperCase()
    .match(/^([0-9]+(?:\.[0-9]+)?)\s*([BMK])/);
  if (!match) return null;
  const number = Number(match[1]);
  if (!Number.isFinite(number)) return null;
  if (match[2] === "B") return number;
  if (match[2] === "M") return number / 1000;
  return number / 1_000_000;
}

/** Choisit un modèle de repli pour le chat : filtre les non-chat, privilégie
 *  les modèles connus puis les modèles qui supportent les outils. */
export function pickChatModel<T extends { name: string; tools?: boolean; size?: number }>(
  models: T[],
  stored: string | null,
  vramMib: number | null = null,
  preferred: readonly string[] = PREFERRED_CHAT_MODELS,
): string | null {
  const chat = models.filter((model) => isChatModelName(model.name));
  if (stored && chat.some((model) => model.name === stored)) return stored;
  if (vramMib && vramMib > 0) {
    const budget = vramMib * 1024 * 1024 * 0.6;
    const fitting = chat.filter(
      (model) => model.size !== undefined && model.size > 0 && model.size <= budget,
    );
    if (fitting.length > 0) {
      const withTools = fitting.filter((model) => model.tools);
      const pool = withTools.length > 0 ? withTools : fitting;
      return [...pool].sort((left, right) => (right.size ?? 0) - (left.size ?? 0))[0].name;
    }
  }
  const pool = chat.length > 0 ? chat : models;
  if (stored && pool.some((model) => model.name === stored)) return stored;
  for (const preferredName of preferred) {
    const exact = pool.find((model) => model.name === preferredName);
    if (exact) return exact.name;
  }
  return pool.find((model) => model.tools)?.name ?? pool[0]?.name ?? stored;
}
