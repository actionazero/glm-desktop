import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { ModelPicker } from "./ModelPicker";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => []),
  isTauri: () => true,
}));

const loaded = {
  name: "unsloth/LFM2.5-VL-3B-GGUF",
  size: 0,
  parameterSize: "",
  quantization: "UD-Q4_K_XL",
  family: "",
  contextLength: 128000,
  vision: true,
  tools: true,
  loaded: true,
};

const available = {
  name: "unsloth/Qwen3-8B-GGUF",
  size: 0,
  parameterSize: "",
  quantization: "Q4_K_M",
  family: "",
  contextLength: 32768,
  vision: false,
  tools: true,
  loaded: false,
};

beforeEach(() => {
  window.HTMLElement.prototype.scrollIntoView = vi.fn();
  useAppStore.setState({ locale: "fr" });
  useChatStore.setState({
    selectedProviderId: "unsloth-local",
    selectedModel: loaded.name,
    pins: [],
    modelsLoading: false,
    modelsError: null,
    hardware: null,
    modelGroups: [
      {
        providerId: "unsloth-local",
        providerName: "Unsloth Studio (local)",
        protocol: "unsloth",
        local: true,
        error: null,
        models: [loaded, available],
      },
    ],
    loadAllModels: vi.fn(async () => undefined),
    refreshHardware: vi.fn(async () => undefined),
    togglePin: vi.fn(async () => undefined),
    setModel: vi.fn(),
  });
});

afterEach(() => cleanup());

describe("ModelPicker — Unsloth", () => {
  it("affiche le statut chargé/disponible et le badge Unsloth", () => {
    const { container } = render(<ModelPicker onClose={() => undefined} />);
    expect(screen.getByText("Unsloth")).toBeTruthy();
    expect(screen.getByText("chargé")).toBeTruthy();
    expect(screen.getByText("disponible")).toBeTruthy();
    const loadedBadge = container.querySelector(".model-loaded.is-loaded");
    expect(loadedBadge?.getAttribute("title")).toBe("Chargé en mémoire");
    const availableBadge = container.querySelector(".model-loaded.is-available");
    expect(availableBadge?.getAttribute("title")).toBe(
      "Disponible (non chargé)",
    );
  });

  it("sélectionne un modèle disponible du studio", () => {
    render(<ModelPicker onClose={() => undefined} />);
    fireEvent.click(screen.getByText(available.name));
    expect(useChatStore.getState().setModel).toHaveBeenCalledWith(
      available.name,
      "unsloth-local",
      null,
      null,
    );
  });

  it("affiche l'erreur du provider sans la préfixer par le backend local", () => {
    useChatStore.setState({ modelsError: "Unsloth Studio injoignable" });
    render(<ModelPicker onClose={() => undefined} />);
    expect(
      screen.getByText("Provider : Unsloth Studio injoignable"),
    ).toBeTruthy();
  });
});
