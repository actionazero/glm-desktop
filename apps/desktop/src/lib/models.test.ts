import { describe, expect, it } from "vitest";
import { isChatModelName, parameterSizeBillions, pickChatModel } from "./models";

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

  it("choisit le plus grand modèle qui tient dans la VRAM", () => {
    const models = [
      { name: "qwen3.5-0.8b-bf16:latest", size: 1.5 * 1024 ** 3, tools: true },
      { name: "qwen3.5:4b", size: 3.3 * 1024 ** 3, tools: true },
      { name: "qwen3.5-9b-ud-iq3_xxs:latest", size: 4.0 * 1024 ** 3, tools: true },
      { name: "qwen3.5:14b", size: 9.0 * 1024 ** 3, tools: true },
      { name: "qwen3.5:32b", size: 18.0 * 1024 ** 3, tools: true },
    ];
    expect(pickChatModel(models, null, 6144)).toBe("qwen3.5:4b");
    expect(pickChatModel(models, null, 12288)).toBe("qwen3.5-9b-ud-iq3_xxs:latest");
    expect(pickChatModel(models, null, 24576)).toBe("qwen3.5:14b");
    expect(pickChatModel(models, null, 32768)).toBe("qwen3.5:32b");
    // Un choix explicite de l'utilisateur reste respecté.
    expect(pickChatModel(models, "qwen3.5-0.8b-bf16:latest", 6144)).toBe(
      "qwen3.5-0.8b-bf16:latest",
    );
  });

  it("convertit la taille des paramètres Ollama", () => {
    expect(parameterSizeBillions("752.39M")).toBeCloseTo(0.75239);
    expect(parameterSizeBillions("4.2B")).toBe(4.2);
    expect(parameterSizeBillions("9B")).toBe(9);
    expect(parameterSizeBillions("")).toBeNull();
  });
});
