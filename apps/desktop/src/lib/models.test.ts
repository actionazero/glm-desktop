import { describe, expect, it } from "vitest";
import { isChatModelName, parameterSizeBillions, pickChatModel } from "./models";

describe("sélection des modèles de chat", () => {
  it("filtre les projections, embeddings et modèles audio", () => {
    expect(isChatModelName("gemma4:e2b")).toBe(true);
    expect(isChatModelName("lfm3:1.7b")).toBe(true);
    expect(isChatModelName("mmproj-bf16:latest")).toBe(false);
    expect(isChatModelName("nomic-embed-text:latest")).toBe(false);
    expect(isChatModelName("whisper-large:latest")).toBe(false);
  });

  it("préfère un modèle de chat quand le modèle stocké est absent", () => {
    const models = [
      { name: "nomic-embed-text:latest", tools: false },
      { name: "mmproj-bf16:latest", tools: false },
      { name: "lfm3:1.7b", tools: true },
      { name: "gemma4:e2b", tools: true },
    ];
    expect(pickChatModel(models, null)).toBe("gemma4:e2b");
    expect(pickChatModel(models, "nomic-embed-text:latest")).toBe("gemma4:e2b");
  });

  it("choisit le plus grand modèle qui tient dans la VRAM", () => {
    const models = [
      { name: "lfm3:1.7b", size: 1.1 * 1024 ** 3, tools: true },
      { name: "gemma4:e2b", size: 4.6 * 1024 ** 3, tools: true },
      { name: "grand-modele:32b", size: 18.0 * 1024 ** 3, tools: true },
    ];
    expect(pickChatModel(models, null, 6144)).toBe("lfm3:1.7b");
    expect(pickChatModel(models, null, 12288)).toBe("gemma4:e2b");
    // Un choix explicite de l'utilisateur reste respecté.
    expect(pickChatModel(models, "lfm3:1.7b", 6144)).toBe("lfm3:1.7b");
  });

  it("convertit la taille des paramètres Ollama", () => {
    expect(parameterSizeBillions("752.39M")).toBeCloseTo(0.75239);
    expect(parameterSizeBillions("4.2B")).toBe(4.2);
    expect(parameterSizeBillions("9B")).toBe(9);
    expect(parameterSizeBillions("")).toBeNull();
  });
});
