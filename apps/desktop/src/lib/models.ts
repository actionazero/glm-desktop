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
  "minicpm5-2b-q4_k_m:latest",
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

/** Choisit un modèle de repli pour le chat : filtre les non-chat, privilégie
 *  les modèles connus puis les modèles qui supportent les outils. */
export function pickChatModel<T extends { name: string; tools?: boolean }>(
  models: T[],
  stored: string | null,
  preferred: readonly string[] = PREFERRED_CHAT_MODELS,
): string | null {
  const chat = models.filter((model) => isChatModelName(model.name));
  const pool = chat.length > 0 ? chat : models;
  if (stored && pool.some((model) => model.name === stored)) return stored;
  for (const preferredName of preferred) {
    const exact = pool.find((model) => model.name === preferredName);
    if (exact) return exact.name;
  }
  return pool.find((model) => model.tools)?.name ?? pool[0]?.name ?? stored;
}
