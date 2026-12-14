import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { ModelPicker } from "./ModelPicker";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
  isTauri: () => true,
}));

const mockedInvoke = vi.mocked(invoke);

beforeEach(() => {
  Element.prototype.scrollIntoView = vi.fn();
  useAppStore.setState({
    locale: "fr",
    runtime: "tauri",
    effort: "medium",
    view: "chat",
  });
  useChatStore.setState({
    modelGroups: [
      {
        providerId: "ollama-local",
        providerName: "Ollama (local)",
        local: true,
        protocol: "ollama",
        error: null,
        models: [
          {
            name: "qwen4:latest",
            size: 0,
            parameterSize: "8B",
            quantization: "Q4",
            contextLength: 32768,
            vision: false,
            tools: true,
          },
        ],
      },
      {
        providerId: "deepseek",
        providerName: "DeepSeek",
        local: false,
        protocol: "openai",
        error: null,
        models: [
          {
            name: "deepseek-flash",
            size: 0,
            parameterSize: "",
            quantization: "",
            contextLength: 128000,
            vision: false,
            tools: true,
          },
        ],
      },
    ] as never,
    providers: [],
    selectedModel: "qwen4:latest",
    selectedProviderId: "ollama-local",
    modelsLoading: false,
    modelsError: null,
    pins: [],
    hardware: null,
    loadAllModels: vi.fn(async () => undefined),
    refreshHardware: vi.fn(async () => undefined),
    togglePin: vi.fn(async () => undefined),
    setModel: vi.fn(),
  });
  mockedInvoke.mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("Effort dans le sélecteur de modèles", () => {
  it("affiche une icône Effort sur chaque ligne et cycle Faible → Moyen → Max", () => {
    const { container } = render(<ModelPicker onClose={() => undefined} />);

    const buttons = container.querySelectorAll(".model-effort-button");
    expect(buttons).toHaveLength(2);
    const first = buttons[0] as HTMLButtonElement;
    expect(first.dataset.effort).toBe("medium");
    expect(first.getAttribute("aria-label")).toBe("Effort : Moyen");

    fireEvent.click(first);
    expect(useAppStore.getState().effort).toBe("max");
    expect(mockedInvoke).toHaveBeenCalledWith("set_setting", {
      key: "agent.effort",
      value: "max",
    });
    expect(first.dataset.effort).toBe("max");

    fireEvent.click(first);
    expect(useAppStore.getState().effort).toBe("low");
    expect(first.dataset.effort).toBe("low");

    fireEvent.click(first);
    expect(useAppStore.getState().effort).toBe("medium");
    expect(screen.getAllByLabelText("Effort : Moyen")).toHaveLength(2);
  });

  it("ne sélectionne pas le modèle quand on clique sur l'icône Effort", () => {
    const setModel = vi.fn();
    useChatStore.setState({ setModel });
    const { container } = render(<ModelPicker onClose={() => undefined} />);
    const effort = container.querySelector(".model-effort-button") as HTMLButtonElement;
    fireEvent.click(effort);
    expect(setModel).not.toHaveBeenCalled();
  });
});
