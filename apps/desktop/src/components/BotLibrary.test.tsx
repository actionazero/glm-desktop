import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import type { Bot, MemoryItem, ProviderView } from "@glm/shared";
import { BotsView } from "./BotsView";
import { BotEditor } from "./BotEditor";
import { MemoryDialog } from "./MemoryDialog";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => "/home/me/bot.glm-bot.json"),
  open: vi.fn(async () => null),
}));

const PROVIDERS: ProviderView[] = [
  {
    provider: {
      id: "deepseek",
      name: "DeepSeek",
      protocol: "openai",
      baseUrl: "https://api.deepseek.com/v1",
      enabled: true,
      isBuiltin: false,
      createdAt: 1,
      updatedAt: 1,
    },
    hasKey: true,
    keyHint: null,
    local: false,
  },
];

function bot(overrides: Partial<Bot> = {}): Bot {
  return {
    id: "coder",
    name: "Coder",
    persona: "Persona dense de test.\nLigne 2.",
    avatarSeed: "coder",
    avatarPalette: null,
    model: null,
    providerId: null,
    tools: [],
    skills: [],
    memoryScope: "session",
    memoryEnabled: true,
    temperature: null,
    maxTokens: null,
    topP: null,
    voiceId: null,
    status: "active",
    isPreset: true,
    createdAt: 1,
    updatedAt: 1,
    ...overrides,
  };
}

const MEMORIES: MemoryItem[] = [
  {
    id: "mem-1",
    content: "Le chat s'appelle Pixel.",
    scope: "bot",
    botId: "coder",
    sessionId: null,
    pinned: false,
    createdAt: 1700000000000,
    updatedAt: 1700000000000,
  },
];

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useChatStore.setState({
    bots: [
      bot(),
      bot({
        id: "redacteur",
        name: "Rédacteur",
        avatarSeed: "redacteur",
        providerId: "deepseek",
        model: "deepseek-chat",
        memoryEnabled: false,
        preset: true,
      } as Partial<Bot>),
    ],
    botStats: {
      coder: {
        botId: "coder",
        messages: 4,
        tokensIn: 120,
        tokensOut: 30,
        costUsd: 0.0042,
        lastUsedAt: 1700000000000,
        providers: ["DeepSeek"],
      },
    },
    providers: PROVIDERS,
    models: [{ name: "deepseek-chat" } as never],
    activeBot: bot(),
    voice: {
      stt: null,
      tts: null,
      recorder: null,
      sttReady: false,
      ttsReady: false,
    },
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    switch (command) {
      case "list_skills":
        return [
          {
            id: "revue-code",
            name: "Revue de code",
            description: "Relit le code",
            content: "",
            path: "",
            keywords: [],
            category: "development",
            version: "1",
            requires: [],
            builtin: true,
          },
          {
            id: "redaction-pro",
            name: "Rédaction pro",
            description: "Rédige",
            content: "",
            path: "",
            keywords: [],
            category: "writing",
            version: "1",
            requires: [],
            builtin: true,
          },
        ];
      case "tools_catalog":
        return [
          { name: "web_search", description: "Cherche", requiresApproval: false },
          { name: "write_file", description: "Écrit", requiresApproval: true },
          { name: "skill__revue-code", description: "Skill", requiresApproval: false },
        ];
      case "list_piper_voices":
        return ["/home/me/.local/share/glm-desktop/tts/voices/fr.onnx"];
      case "list_provider_models":
        return [{ name: "deepseek-chat" }, { name: "deepseek-reasoner" }];
      case "create_bot":
      case "update_bot":
        return bot({ id: "custom-new", name: "Mon agent" });
      case "bot_duplicate":
        return bot({ id: "coder-copy", name: "Coder (copie)" });
      case "bot_export":
        return '{"format":"glm-bot","version":1}';
      case "save_text_file":
        return "/home/me/bot.glm-bot.json";
      case "bot_import_preview":
        return {
          bot: {
            format: "glm-bot",
            version: 1,
            id: "coder",
            name: "Coder importé",
            persona: "Persona importée",
            avatarSeed: "import",
            providerId: "deepseek",
            model: "deepseek-chat",
            tools: ["web_search"],
            skills: ["revue-code"],
            memoryEnabled: true,
            temperature: 0.2,
            maxTokens: 100,
            topP: 0.8,
            voiceId: null,
          },
          conflictId: "coder",
          conflictName: null,
        };
      case "bot_import":
        return bot({ id: "imported", name: "Coder importé" });
      case "bot_memories_list":
        return MEMORIES;
      case "add_memory":
        return {
          ...MEMORIES[0],
          id: "mem-2",
          content: "Nouveau fait",
        };
      case "bot_memory_update":
        return { ...MEMORIES[0], content: "Fait corrigé" };
      case "bot_memory_toggle_pin":
        return true;
      case "delete_memory":
        return undefined;
      case "bot_memory_clear":
        return 1;
      case "bot_stats_list":
        return [];
      default:
        return undefined;
    }
  });
});

afterEach(() => {
  cleanup();
});

describe("Botothèque complète", () => {
  it("affiche provider/modèle effectif, stats et mémoire sur les cartes", () => {
    render(<BotsView />);
    const coder = screen.getByText("Coder").closest(".bot-card") as HTMLElement;
    expect(within(coder).getByText("Modèle par défaut")).toBeTruthy();
    expect(within(coder).getByText("Mémoire on")).toBeTruthy();
    expect(within(coder).getByText("4")).toBeTruthy();
    expect(within(coder).getByText(/0\.0042/)).toBeTruthy();
    expect(within(coder).getByText("DeepSeek")).toBeTruthy();
    expect(
      within(coder).getByRole("button", { name: "Voir la mémoire" }),
    ).toBeTruthy();
    expect(
      within(coder).getByRole("button", { name: "Effacer la mémoire" }),
    ).toBeTruthy();

    const redacteur = screen.getByText("Rédacteur").closest(
      ".bot-card",
    ) as HTMLElement;
    expect(within(redacteur).getByText(/DeepSeek · deepseek-chat/)).toBeTruthy();
    expect(within(redacteur).getByText("Mémoire off")).toBeTruthy();
  });

  it("duplique et exporte un bot sans secret", async () => {
    render(<BotsView />);
    fireEvent.click(
      within(screen.getByText("Coder").closest(".bot-card") as HTMLElement).getByRole(
        "button",
        { name: "Dupliquer" },
      ),
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("bot_duplicate", { botId: "coder" }),
    );
    fireEvent.click(
      within(screen.getByText("Coder").closest(".bot-card") as HTMLElement).getByRole(
        "button",
        { name: "Exporter" },
      ),
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("bot_export", { botId: "coder" }),
    );
    await waitFor(() => expect(save).toHaveBeenCalled());
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("save_text_file", {
        path: "/home/me/bot.glm-bot.json",
        content: '{"format":"glm-bot","version":1}',
      }),
    );
  });

  it("prévisualise un import en conflit et propose écraser ou dupliquer", async () => {
    render(<BotsView />);
    fireEvent.click(screen.getByRole("button", { name: "Importer" }));
    fireEvent.change(screen.getByLabelText("JSON du bot"), {
      target: { value: '{"format":"glm-bot","version":1}' },
    });
    fireEvent.click(screen.getByRole("button", { name: "Prévisualiser" }));
    expect(await screen.findByText("Coder importé")).toBeTruthy();
    expect(
      screen.getByText(/Un bot existe déjà avec cet identifiant/),
    ).toBeTruthy();
    const dialog = screen.getByRole("dialog", { name: "Importer un bot" });
    expect(within(dialog).getByRole("button", { name: "Écraser" })).toBeTruthy();
    fireEvent.click(within(dialog).getByRole("button", { name: "Dupliquer" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("bot_import", {
        json: '{"format":"glm-bot","version":1}',
        mode: "duplicate",
      }),
    );
  });

  it("restaure les bots prédéfinis manquants", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "restore_builtin_bots") return 2;
      if (command === "list_bots") return [bot()];
      if (command === "bot_stats_list") return [];
      return undefined;
    });
    render(<BotsView />);
    fireEvent.click(screen.getByRole("button", { name: /Restaurer les prédéfinis/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("restore_builtin_bots"),
    );
  });
});

describe("Éditeur de bot complet", () => {
  it("enregistre provider, modèle, outils, skills, mémoire, paramètres et voix", async () => {
    render(<BotEditor bot={null} onClose={() => undefined} />);
    fireEvent.change(screen.getByPlaceholderText("Ex. Coder"), {
      target: { value: "Mon agent" },
    });
    fireEvent.change(screen.getByPlaceholderText(/Tu es…/), {
      target: { value: "Tu es un bot complet." },
    });
    fireEvent.change(screen.getByLabelText("Provider"), {
      target: { value: "deepseek" },
    });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("list_provider_models", { providerId: "deepseek" }));
    fireEvent.change(screen.getByLabelText("Modèle"), {
      target: { value: "deepseek-reasoner" },
    });
    // Outils : tout -> on retire write_file (il reste web_search).
    const writeTool = await screen.findByLabelText("write_file");
    fireEvent.click(writeTool);
    const skillCheck = await screen.findByLabelText("Revue de code");
    fireEvent.click(screen.getAllByLabelText("Toutes les compétences")[0]);
    fireEvent.click(skillCheck);
    fireEvent.click(screen.getByLabelText("Mémoire activée pour ce bot"));
    fireEvent.change(screen.getByLabelText("Température (0–2)"), {
      target: { value: "0.3" },
    });
    fireEvent.change(screen.getByLabelText("Max tokens"), {
      target: { value: "512" },
    });
    fireEvent.change(screen.getByLabelText("Top-p (0–1)"), {
      target: { value: "0.8" },
    });
    fireEvent.change(screen.getByLabelText("Voix Piper"), {
      target: { value: "/home/me/.local/share/glm-desktop/tts/voices/fr.onnx" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Créer le bot" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("create_bot", {
        input: expect.objectContaining({
          name: "Mon agent",
          persona: "Tu es un bot complet.",
          providerId: "deepseek",
          model: "deepseek-reasoner",
          memoryEnabled: false,
          temperature: 0.3,
          maxTokens: 512,
          topP: 0.8,
          voiceId: "/home/me/.local/share/glm-desktop/tts/voices/fr.onnx",
          skills: ["revue-code"],
        }),
      }),
    );
  });

  it("modifie un bot existant et transmet son id", async () => {
    render(<BotEditor bot={bot()} onClose={() => undefined} />);
    fireEvent.change(screen.getByPlaceholderText("Ex. Coder"), {
      target: { value: "Coder modifié" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("update_bot", {
        input: expect.objectContaining({ id: "coder", name: "Coder modifié" }),
      }),
    );
  });
});

describe("Mémoire par bot", () => {
  it("liste, recherche, épingle, édite et ajoute dans le périmètre du bot", async () => {
    render(
      <MemoryDialog open={true} botId="coder" botName="Coder" onClose={() => undefined} />,
    );
    expect(screen.getByText("Mémoire de Coder")).toBeTruthy();
    expect(await screen.findByText("Le chat s'appelle Pixel.")).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("bot_memories_list", {
      botId: "coder",
      query: null,
      limit: 100,
    });

    fireEvent.click(screen.getByLabelText("Épingler"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("bot_memory_toggle_pin", {
        memoryId: "mem-1",
      }),
    );

    fireEvent.click(screen.getByLabelText("Modifier"));
    fireEvent.change(screen.getByLabelText("Contenu du fait"), {
      target: { value: "Fait corrigé" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Enregistrer/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("bot_memory_update", {
        memoryId: "mem-1",
        content: "Fait corrigé",
      }),
    );

    fireEvent.change(screen.getByPlaceholderText(/Je préfère/), {
      target: { value: "Nouveau fait" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Mémoriser" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("add_memory", {
        content: "Nouveau fait",
        scope: "bot",
        botId: "coder",
      }),
    );
  });
});
