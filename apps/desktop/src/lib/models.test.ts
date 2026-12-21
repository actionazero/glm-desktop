import { describe, expect, it } from "vitest";
import { isChatModelName, pickChatModel } from "./models";

describe("sélection des modèles de chat", () => {
  it("filtre les projections, embeddings et modèles audio", () => {
    expect(isChatModelName("qwen3.5:4b")).toBe(true);
    expect(isChatModelName("mmproj-bf16:latest")).toBe(false);
    expect(isChatModelName("nomic-embed-text:latest")).toBe(false);
    expect(isChatModelName("whisper-large:latest")).toBe(false);
  });

  it("préfère un petit modèle de chat quand le modèle stocké est absent", () => {
    const models = [
      { name: "nomic-embed-text:latest", tools: false },
      { name: "mmproj-bf16:latest", tools: false },
      { name: "qwen3.5:4b", tools: true },
    ];
    expect(pickChatModel(models, null)).toBe("qwen3.5:4b");
    expect(pickChatModel(models, "nomic-embed-text:latest")).toBe("qwen3.5:4b");
  });
});
