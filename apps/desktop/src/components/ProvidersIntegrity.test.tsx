import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ProviderView } from "@glm/shared";
import { SettingsView } from "./SettingsView";
import { ModelPicker } from "./ModelPicker";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";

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

interface ProviderInputLike {
  id?: string | null;
  name: string;
  protocol: string;
  baseUrl: string;
  enabled?: boolean;
  apiKey?: string | null;
  clearKey?: boolean;
}

function makeView(id: string, input: ProviderInputLike, createdAt: number): ProviderView {
  return {
    provider: {
      id,
      name: input.name,
      protocol: input.protocol,
      baseUrl: input.baseUrl,
      enabled: input.enabled ?? true,
      isBuiltin: false,
      createdAt,
      updatedAt: createdAt,
    },
    hasKey: false,
    keyHint: null,
    local: input.protocol === "ollama" || input.baseUrl.includes("127.0.0.1"),
  };
}

let providers: ProviderView[] = [];

function seedProviders(): void {
  providers = [
    {
      provider: {
        id: "ollama-local",
        name: "Ollama (local)",
        protocol: "ollama",
        baseUrl: "http://127.0.0.1:11434",
        enabled: true,
        isBuiltin: true,
        createdAt: 0,
        updatedAt: 1,
      },
      hasKey: false,
      keyHint: null,
      local: true,
    },
    {
      provider: {
        id: "deepseek",
        name: "DeepSeek",
        protocol: "openai",
        baseUrl: "https://api.deepseek.com/v1",
        enabled: true,
        isBuiltin: false,
        createdAt: 0,
        updatedAt: 0,
      },
      hasKey: false,
      keyHint: null,
      local: false,
    },
    makeView(
      "openrouter",
      {
        name: "OpenRouter",
        protocol: "openai",
        baseUrl: "https://openrouter.ai/api/v1",
      },
      100,
    ),
    makeView(
      "personnalise",
      {
        name: "Nvidia",
        protocol: "openai",
        baseUrl: "https://integrate.api.nvidia.com/v1",
      },
      200,
    ),
  ];
}

beforeEach(() => {
  seedProviders();
  Element.prototype.scrollIntoView = vi.fn();
  useAppStore.setState({ locale: "fr", settingsSection: "providers" });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    const payload = (args ?? {}) as { input?: ProviderInputLike };
    switch (command) {
      case "list_providers":
        return [...providers];
      case "list_provider_catalog":
        return [
          {
            id: "deepseek",
            name: "DeepSeek",
            protocol: "openai",
            baseUrl: "https://api.deepseek.com/v1",
            keyHint: "sk-…",
            local: false,
          },
          {
            id: "openrouter",
            name: "OpenRouter",
            protocol: "openai",
            baseUrl: "https://openrouter.ai/api/v1",
            keyHint: "sk-or-v1-…",
            local: false,
          },
          {
            id: null,
            name: "Personnalisé",
            protocol: "openai",
            baseUrl: "",
            keyHint: "",
            local: true,
          },
        ];
      case "get_settings":
        return { "providers.cloudEnabled": "true" };
      // Ancien comportement (upsert par id) : c'est lui qui écrasait un provider
      // existant quand l'UI envoyait l'id fixe « personnalise ».
      case "save_provider": {
        const input = payload.input;
        if (!input) throw new Error("input manquant");
        const id = input.id ?? "sans-id";
        const saved = makeView(id, input, 1000 + providers.length);
        const index = providers.findIndex((entry) => entry.provider.id === id);
        if (index >= 0) providers[index] = saved;
        else providers.push(saved);
        return saved;
      }
      // Création pure : un id déjà pris ne doit jamais écraser l'existant.
      case "create_provider": {
        const input = payload.input;
        if (!input) throw new Error("input manquant");
        let id = input.id?.trim() || `uuid-${providers.length + 1}`;
        if (providers.some((entry) => entry.provider.id === id)) {
          id = `${id}-${providers.length + 1}`;
        }
        const saved = makeView(id, input, 1000 + providers.length);
        providers.push(saved);
        return saved;
      }
      case "set_setting":
        return undefined;
      default:
        return [];
    }
  });
});

afterEach(() => cleanup());

async function addCustomProvider(name: string, baseUrl: string): Promise<void> {
  fireEvent.click(await screen.findByRole("button", { name: "Ajouter un provider" }));
  const dialog = await screen.findByRole("dialog", { name: "Ajouter un provider" });
  const [catalogSelect] = within(dialog).getAllByRole("combobox");
  const option = within(catalogSelect).getByRole("option", {
    name: /Personnalisé/,
  }) as HTMLOptionElement;
  fireEvent.change(catalogSelect, { target: { value: option.value } });
  const nameInput = within(dialog).getByDisplayValue("Personnalisé");
  fireEvent.change(nameInput, { target: { value: name } });
  const urlInput = within(dialog).getByPlaceholderText("https://api.example.com/v1");
  fireEvent.change(urlInput, { target: { value: baseUrl } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Enregistrer" }));
  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Ajouter un provider" })).toBeNull(),
  );
  await screen.findByText(name);
}

describe("Réglages — intégrité des providers", () => {
  it("ajoute un 5ᵉ puis un 6ᵉ provider sans écraser ni désactiver les existants", async () => {
    render(<SettingsView />);
    expect(await screen.findByText("Nvidia")).toBeTruthy();

    await addCustomProvider("Cinquieme", "http://127.0.0.1:8765/v1");
    // Sur l'ancien code, le 5ᵉ écrasait « personnalise » (Nvidia) : la liste
    // restait à 4 et Nvidia disparaissait silencieusement.
    await waitFor(() => expect(providers).toHaveLength(5));
    expect(screen.getByText("Nvidia")).toBeTruthy();
    await addCustomProvider("Sixieme", "http://127.0.0.1:8766/v1");

    await waitFor(() => expect(providers).toHaveLength(6));
    expect(screen.getByText("6 providers")).toBeTruthy();
    for (const name of [
      "Ollama (local)",
      "DeepSeek",
      "OpenRouter",
      "Nvidia",
      "Cinquieme",
      "Sixieme",
    ]) {
      expect(screen.getByText(name)).toBeTruthy();
    }

    const nvidia = providers.find((entry) => entry.provider.id === "personnalise");
    expect(nvidia?.provider.name).toBe("Nvidia");
    expect(nvidia?.provider.baseUrl).toBe("https://integrate.api.nvidia.com/v1");
    expect(nvidia?.provider.enabled).toBe(true);

    expect(new Set(providers.map((entry) => entry.provider.id)).size).toBe(6);
    expect(
      providers
        .filter((entry) => entry.provider.id !== "ollama-local")
        .every((entry) => entry.provider.enabled),
    ).toBe(true);
    const addButton = screen.getByRole("button", {
      name: "Ajouter un provider",
    }) as HTMLButtonElement;
    expect(addButton.disabled).toBe(false);
  });

  it("liste dans le ModelPicker les modèles des 6 providers activés", () => {
    const groups = Array.from({ length: 6 }, (_, index) => {
      const id = `provider-${index}`;
      const view = makeView(
        id,
        {
          name: `Provider ${index}`,
          protocol: "openai",
          baseUrl: `http://127.0.0.1:${8900 + index}/v1`,
        },
        index + 1,
      );
      return {
        view,
        group: {
          providerId: id,
          providerName: `Provider ${index}`,
          protocol: "openai",
          local: true,
          models: [
            {
              name: `modele-${index}`,
              size: 0,
              parameterSize: "",
              quantization: "",
              family: "",
              contextLength: 8192,
              vision: false,
              tools: true,
            },
          ],
          error: null,
        },
      };
    });
    useChatStore.setState({
      modelGroups: groups.map((entry) => entry.group),
      providers: groups.map((entry) => entry.view),
      pins: [],
      modelsLoading: false,
      modelsError: null,
      selectedModel: null,
      selectedProviderId: "provider-0",
      loadAllModels: vi.fn(async () => undefined),
      refreshHardware: vi.fn(async () => undefined),
    });
    render(<ModelPicker onClose={() => undefined} />);
    for (let index = 0; index < 6; index += 1) {
      expect(screen.getByText(`Provider ${index}`)).toBeTruthy();
      expect(screen.getByText(`modele-${index}`)).toBeTruthy();
    }
  });
});
