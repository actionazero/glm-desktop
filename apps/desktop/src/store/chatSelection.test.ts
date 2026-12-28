import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ProviderModels } from "@glm/shared";
import { invoke } from "@tauri-apps/api/core";
import { useChatStore } from "./chat";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

const DEPLOY = "b66f0747-f682-4be8-9ba9-99ceb2087987";
const DEEPSEEK = "deepseek";

function groups(): ProviderModels[] {
  return [
    {
      providerId: DEPLOY,
      providerName: "Deploy Portal",
      protocol: "openai",
      local: false,
      error: null,
      models: [
        {
          name: "deepseek-ai/deepseek-v4.1-flash-1214",
          size: 0,
          parameterSize: "",
          quantization: "",
          family: "",
          priceIn: null,
          priceOut: null,
          contextLength: 64_000,
        },
      ],
    },
    {
      providerId: DEEPSEEK,
      providerName: "DeepSeek",
      protocol: "openai",
      local: false,
      error: null,
      models: [
        {
          name: "deepseek-flash",
          size: 0,
          parameterSize: "",
          quantization: "",
          family: "",
          priceIn: 0.27,
          priceOut: 1.1,
          contextLength: 128_000,
        },
        {
          name: "deepseek-v4-pro",
          size: 0,
          parameterSize: "",
          quantization: "",
          family: "",
          contextLength: 128_000,
        },
      ],
    },
  ];
}

beforeEach(() => {
  localStorage.clear();
  vi.mocked(invoke).mockReset();
  useChatStore.setState({
    selectedModel: null,
    selectedProviderId: "ollama-local",
    selectedPriceIn: null,
    selectedPriceOut: null,
    modelGroups: null,
    providers: [],
    models: [],
    modelsLoading: false,
    sessions: [],
    messages: [],
    activeSessionId: null,
    status: "idle",
    error: null,
  });
});

describe("sélection modèle/provider cohérente", () => {
  it("setModel sans provider bascule vers le provider qui expose le modèle", () => {
    useChatStore.setState({
      selectedProviderId: DEPLOY,
      modelGroups: groups(),
    });
    useChatStore.getState().setModel("deepseek-flash");
    const state = useChatStore.getState();
    expect(state.selectedProviderId).toBe(DEEPSEEK);
    expect(state.selectedModel).toBe("deepseek-flash");
    expect(state.selectedPriceIn).toBe(0.27);
  });

  it("loadAllModels répare un couple provider/modèle invalide", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "list_all_models") return groups();
      if (command === "list_model_pins") return [];
      return undefined;
    });
    useChatStore.setState({
      selectedProviderId: DEPLOY,
      selectedModel: "deepseek-flash",
    });
    await useChatStore.getState().loadAllModels();
    const state = useChatStore.getState();
    expect(state.selectedProviderId).toBe(DEEPSEEK);
    expect(state.selectedModel).toBe("deepseek-flash");
  });

  it("loadAllModels remplace un modèle inconnu de tous les providers", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "list_all_models") return groups();
      if (command === "list_model_pins") return [];
      return undefined;
    });
    useChatStore.setState({
      selectedProviderId: DEPLOY,
      selectedModel: "modele-inexistant",
    });
    await useChatStore.getState().loadAllModels();
    const state = useChatStore.getState();
    expect(state.selectedProviderId).toBe(DEPLOY);
    expect(state.selectedModel).toBe("deepseek-ai/deepseek-v4.1-flash-1214");
  });

  it("ensureSelectionValid charge le provider courant et remplace un modèle invalide", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "list_provider_models") {
        return [{ name: "deepseek-ai/deepseek-v4.1-flash-1214" }];
      }
      return undefined;
    });
    useChatStore.setState({
      selectedProviderId: DEPLOY,
      selectedModel: "deepseek-flash",
      modelGroups: null,
    });
    const error = await useChatStore.getState().ensureSelectionValid();
    expect(error).toBeNull();
    expect(useChatStore.getState().selectedModel).toBe("deepseek-ai/deepseek-v4.1-flash-1214");
    expect(invoke).toHaveBeenCalledWith("list_provider_models", {
      providerId: DEPLOY,
    });
  });

  it("send répare la sélection avant d'appeler send_message", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "list_all_models") return groups();
      if (command === "send_message") {
        return {
          session: {
            id: "s1",
            title: "salut",
            model: "deepseek-flash",
            botId: "glm",
            createdAt: 1,
            updatedAt: 1,
          },
          userMessage: {
            id: "m1",
            sessionId: "s1",
            role: "user",
            content: "salut",
            reasoning: null,
            model: "deepseek-flash",
            providerId: null,
            costUsd: null,
            createdAt: 1,
            seq: 1,
            skills: [],
          },
          assistantMessage: {
            id: "m2",
            sessionId: "s1",
            role: "assistant",
            content: "",
            reasoning: null,
            model: "deepseek-flash",
            providerId: null,
            costUsd: null,
            createdAt: 2,
            seq: 2,
            skills: [],
          },
        };
      }
      return undefined;
    });
    useChatStore.setState({
      selectedProviderId: DEPLOY,
      selectedModel: "deepseek-flash",
      modelGroups: null,
      activeSessionId: "s1",
      status: "idle",
    });
    await useChatStore.getState().send("salut");
    expect(invoke).toHaveBeenCalledWith(
      "send_message",
      expect.objectContaining({
        sessionId: "s1",
        model: "deepseek-flash",
        providerId: DEEPSEEK,
      }),
    );
  });

  it("send transmet la fenêtre de contexte du modèle ciblé", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "send_message") {
        return {
          session: {
            id: "s1",
            title: "salut",
            model: "deepseek-flash",
            botId: "glm",
            createdAt: 1,
            updatedAt: 1,
          },
          userMessage: {
            id: "m1",
            sessionId: "s1",
            role: "user",
            content: "salut",
            reasoning: null,
            model: "deepseek-flash",
            providerId: null,
            costUsd: null,
            createdAt: 1,
            seq: 1,
            skills: [],
          },
          assistantMessage: {
            id: "m2",
            sessionId: "s1",
            role: "assistant",
            content: "",
            reasoning: null,
            model: "deepseek-flash",
            providerId: null,
            costUsd: null,
            createdAt: 2,
            seq: 2,
            skills: [],
          },
        };
      }
      return undefined;
    });
    useChatStore.setState({
      selectedProviderId: DEEPSEEK,
      selectedModel: "deepseek-flash",
      modelGroups: groups(),
      activeSessionId: "s1",
      activeBot: null,
      status: "idle",
    });

    await useChatStore.getState().send("salut");
    expect(invoke).toHaveBeenCalledWith(
      "send_message",
      expect.objectContaining({ contextLength: 128_000 }),
    );
  });

  it("openSession ne remplace pas une sélection valide avec un session.model périmé", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "list_messages") return [];
      if (command === "list_attachments") return [];
      if (command === "list_tool_calls") return [];
      if (command === "checkpoint_latest") return null;
      return undefined;
    });
    useChatStore.setState({
      selectedProviderId: DEPLOY,
      selectedModel: "deepseek-ai/deepseek-v4.1-flash-1214",
      sessions: [
        {
          id: "s1",
          title: "salut",
          model: "deepseek-flash",
          botId: "glm",
          createdAt: 1,
          updatedAt: 1,
        },
      ],
      bots: [],
      activeBot: null,
    });
    await useChatStore.getState().openSession("s1");
    expect(useChatStore.getState().selectedProviderId).toBe(DEPLOY);
    expect(useChatStore.getState().selectedModel).toBe("deepseek-ai/deepseek-v4.1-flash-1214");
  });

  it("rejoue le dernier message utilisateur pour une comparaison A/B", async () => {
    const send = vi.fn(async () => undefined);
    const originalSend = useChatStore.getState().send;
    useChatStore.setState({
      send,
      status: "idle",
      messages: [
        { role: "assistant", content: "réponse précédente" } as never,
        { role: "user", content: "même tâche" } as never,
      ],
    });
    await useChatStore.getState().replayLastTurn();
    expect(send).toHaveBeenCalledWith("même tâche");
    useChatStore.setState({ send: originalSend, messages: [] });
  });
});
