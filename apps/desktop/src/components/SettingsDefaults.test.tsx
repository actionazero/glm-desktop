import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { OllamaModel, ProviderModels, ProviderView } from "@glm/shared";
import { SettingsView } from "./SettingsView";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useCostStore } from "../store/costs";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

function provider(id: string, name: string, protocol: string, enabled = true): ProviderView {
  return {
    provider: {
      id,
      name,
      protocol,
      baseUrl: "https://api.example.test/v1",
      enabled,
      isBuiltin: false,
      createdAt: 0,
      updatedAt: 0,
    },
    hasKey: true,
    keyHint: "sk-…",
    local: protocol === "ollama",
  };
}

function model(name: string, overrides: Partial<OllamaModel> = {}): OllamaModel {
  return {
    name,
    size: 0,
    parameterSize: "",
    quantization: "",
    family: "",
    contextLength: null,
    vision: false,
    tools: true,
    ...overrides,
  };
}

let settings: Record<string, string>;
let providerModels: ProviderModels[];

beforeEach(() => {
  settings = {
    "providers.cloudEnabled": "true",
    "models.default.chat": JSON.stringify({
      providerId: "openrouter",
      model: "deepseek/deepseek-chat",
    }),
  };
  providerModels = [
    {
      providerId: "ollama-local",
      providerName: "Ollama local",
      protocol: "ollama",
      local: true,
      models: [model("qwen3:8b"), model("qwen2.5vl:7b", { vision: true })],
      error: null,
    },
    {
      providerId: "openrouter",
      providerName: "OpenRouter",
      protocol: "openai",
      local: false,
      models: [model("deepseek/deepseek-chat"), model("google/gemini-2.5-flash", { vision: true })],
      error: null,
    },
    {
      providerId: "provider-desactive",
      providerName: "Provider désactivé",
      protocol: "openai",
      local: false,
      models: [model("hidden-model")],
      error: null,
    },
  ];
  useAppStore.setState({
    locale: "fr",
    settingsSection: "providers",
    interfaceMode: "advanced",
  });
  useChatStore.setState({
    modelGroups: null,
    modelsLoading: false,
    modelsError: null,
    pins: [],
    selectedModel: "deepseek/deepseek-chat",
    selectedProviderId: "openrouter",
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "get_settings":
        return { ...settings };
      case "set_setting": {
        const input = args as { key: string; value: string };
        settings = { ...settings, [input.key]: input.value };
        return undefined;
      }
      case "list_providers":
        return [
          provider("ollama-local", "Ollama local", "ollama"),
          provider("openrouter", "OpenRouter", "openai"),
          provider("provider-desactive", "Provider désactivé", "openai", false),
        ];
      case "list_provider_catalog":
        return [];
      case "list_all_models":
        return providerModels;
      case "list_model_pins":
        return [];
      case "voice_status":
        return { stt: null, tts: null, recorder: null, sttReady: false, ttsReady: false };
      case "db_stats":
        return {
          databaseBytes: 0,
          sessions: 0,
          messages: 0,
          attachments: 0,
          memories: 0,
          dataDir: "",
        };
      case "documents_stats":
        return {
          documents: 0,
          chunks: 0,
          embeddedChunks: 0,
          corpusBytes: 0,
          quotaBytes: 0,
          databaseBytes: 0,
        };
      default:
        return [];
    }
  });
});

afterEach(() => cleanup());

describe("Réglages — Interface", () => {
  it("bascule entre le mode Essentiel et le mode Avancé", async () => {
    useAppStore.setState({ settingsSection: "appearance", interfaceMode: "advanced" });
    render(<SettingsView />);
    expect(await screen.findByText("Interface")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Essentiel" }));
    expect(useAppStore.getState().interfaceMode).toBe("essential");
    fireEvent.click(screen.getByRole("button", { name: "Avancé" }));
    expect(useAppStore.getState().interfaceMode).toBe("advanced");
  });
});

describe("Réglages — Modèles par défaut", () => {
  it("propose les modèles détectés des providers actifs et le choix Non défini", async () => {
    render(<SettingsView />);
    const chatSelect = (await screen.findByLabelText(
      "Modèles par défaut — Chat",
    )) as HTMLSelectElement;
    await waitFor(() =>
      expect(
        Array.from(chatSelect.options).some(
          (option) => option.value === JSON.stringify(["openrouter", "google/gemini-2.5-flash"]),
        ),
      ).toBe(true),
    );
    expect(chatSelect.value).toBe(JSON.stringify(["openrouter", "deepseek/deepseek-chat"]));
    const options = Array.from(chatSelect.options);
    expect(options.some((option) => option.textContent === "qwen3:8b")).toBe(true);
    expect(
      options.some((option) => option.textContent === "google/gemini-2.5-flash · vision"),
    ).toBe(true);
    expect(options.some((option) => option.textContent?.includes("hidden-model"))).toBe(false);
    const optgroups = Array.from(chatSelect.querySelectorAll("optgroup")).map((group) =>
      group.getAttribute("label"),
    );
    expect(optgroups).toEqual(["Ollama local", "OpenRouter"]);
    expect(Array.from(chatSelect.options)[0].textContent).toBe("Non défini");
    expect(screen.getByText("OpenRouter / deepseek/deepseek-chat")).toBeTruthy();
    const codeSelect = screen.getByLabelText("Modèles par défaut — Code") as HTMLSelectElement;
    expect(codeSelect.value).toBe("");
  });

  it("enregistre un modèle par défaut choisi puis permet de l'effacer", async () => {
    render(<SettingsView />);
    const chatSelect = (await screen.findByLabelText(
      "Modèles par défaut — Chat",
    )) as HTMLSelectElement;
    const target = JSON.stringify(["ollama-local", "qwen3:8b"]);
    await waitFor(() =>
      expect(Array.from(chatSelect.options).some((option) => option.value === target)).toBe(true),
    );
    fireEvent.change(chatSelect, { target: { value: target } });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "models.default.chat",
        value: JSON.stringify({ providerId: "ollama-local", model: "qwen3:8b" }),
      }),
    );
    expect(await screen.findByText("Ollama local / qwen3:8b")).toBeTruthy();

    const row = screen
      .getByText("Chat", { selector: "strong" })
      .closest(".settings-default-row") as HTMLElement;
    const clear = within(row).getByRole("button", { name: "Effacer Chat" });
    fireEvent.click(clear);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "models.default.chat",
        value: "",
      }),
    );
    await waitFor(() => expect((clear as HTMLButtonElement).disabled).toBe(true));
    expect(within(row).getByText("Non défini", { selector: "p" })).toBeTruthy();
    expect(chatSelect.value).toBe("");
  });

  it("affiche un défaut enregistré même si son modèle n'est plus détecté", async () => {
    settings["models.default.code"] = JSON.stringify({
      providerId: "openrouter",
      model: "modele-absent",
    });
    render(<SettingsView />);
    const codeSelect = (await screen.findByLabelText(
      "Modèles par défaut — Code",
    )) as HTMLSelectElement;
    await waitFor(() =>
      expect(codeSelect.value).toBe(JSON.stringify(["openrouter", "modele-absent"])),
    );
    expect(screen.getByText("OpenRouter / modele-absent", { selector: "p" })).toBeTruthy();
  });
});

describe("Réglages — Budget quotidien", () => {
  it("affiche le statut du plafond, bloque à 0 $ et permet de désactiver le plafond", async () => {
    settings["providers.budgetDaily"] = "0";
    useCostStore.setState({
      dailyBudget: {
        enabled: true,
        budgetUsd: 0,
        spentTodayUsd: 0,
        ratio: 1,
        level: "exceeded",
      },
    });
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "get_settings") return { ...settings };
      if (command === "set_setting") {
        const input = args as { key: string; value: string };
        settings = { ...settings, [input.key]: input.value };
        return undefined;
      }
      if (command === "list_providers" || command === "list_provider_catalog") return [];
      if (command === "list_all_models") return [];
      if (
        command === "list_model_pins" ||
        command === "list_skills" ||
        command === "list_mcp_servers" ||
        command === "connections_list"
      ) {
        return [];
      }
      if (command === "voice_status") {
        return { stt: null, tts: null, recorder: null, sttReady: false, ttsReady: false };
      }
      if (command === "db_stats") {
        return {
          databaseBytes: 0,
          sessions: 0,
          messages: 0,
          attachments: 0,
          memories: 0,
          dataDir: "",
        };
      }
      if (command === "documents_stats") {
        return {
          documents: 0,
          chunks: 0,
          embeddedChunks: 0,
          corpusBytes: 0,
          quotaBytes: 0,
          databaseBytes: 0,
        };
      }
      return undefined;
    });

    render(<SettingsView />);
    const budgetInput = (await screen.findByLabelText(
      "Budget quotidien (USD)",
    )) as HTMLInputElement;
    expect(budgetInput.value).toBe("0");
    expect(screen.getByText(/Budget à 0 \$ — aucun envoi autorisé/)).toBeTruthy();

    fireEvent.change(budgetInput, { target: { value: "5" } });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "providers.budgetDaily",
        value: "5",
      }),
    );

    fireEvent.click(screen.getByRole("switch", { name: /Plafond quotidien actif/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "providers.budgetDailyEnabled",
        value: "false",
      }),
    );
    expect(await screen.findByText(/Plafond désactivé/)).toBeTruthy();
    expect(budgetInput.disabled).toBe(true);
  });
});
