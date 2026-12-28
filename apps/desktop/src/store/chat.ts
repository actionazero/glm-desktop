import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import type {
  AgentBudget,
  AgentCheckpoint,
  Attachment,
  Bot,
  BotImportPreview,
  BotInput,
  BotStats,
  ChatErrorPayload,
  ChatMessage,
  DonePayload,
  GenerationOutcome,
  HardwareInfo,
  OllamaModel,
  OllamaStatus,
  MessageRagSource,
  ProviderModels,
  ProviderView,
  RagSource,
  SendResult,
  Session,
  TokenPayload,
  ToolApproval,
  ToolCallRecord,
  UserMemory,
  VoiceStatus,
} from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";
import { extractArtifacts } from "../lib/artifacts";
import { useAppStore } from "./app";
import { isChatModelName, pickChatModel } from "../lib/models";

export interface StreamState {
  sessionId: string;
  messageId: string;
  content: string;
  reasoning: string;
  active: boolean;
}

export type ChatStatus = "idle" | "loading" | "streaming";

export type { BotInput };

interface ChatState {
  ready: boolean;
  sessions: Session[];
  activeSessionId: string | null;
  messages: ChatMessage[];
  /** Message à révéler après navigation depuis la recherche (id + jeton). */
  pendingMessage: { sessionId: string; messageId: string; token: number } | null;
  stream: StreamState | null;
  status: ChatStatus;
  error: string | null;
  /** Échec du chargement des conversations, affiché dans la sidebar. */
  sessionsError: string | null;
  models: OllamaModel[];
  modelsLoading: boolean;
  modelsError: string | null;
  selectedModel: string | null;
  selectedProviderId: string | null;
  selectedPriceIn: number | null;
  selectedPriceOut: number | null;
  providers: ProviderView[];
  modelGroups: ProviderModels[] | null;
  pins: Array<[string, string]>;
  bots: Bot[];
  activeBot: Bot | null;
  botStats: Record<string, BotStats>;
  hardware: HardwareInfo | null;
  attachments: Attachment[];
  voice: VoiceStatus | null;
  toolCalls: ToolCallRecord[];
  approval: ToolApproval | null;
  budget: AgentBudget | null;
  checkpoint: AgentCheckpoint | null;
  injectedMemories: UserMemory[];
  ragSources: Record<string, RagSource[]>;

  init: () => Promise<void>;
  refreshSessions: () => Promise<void>;
  refreshModels: () => Promise<void>;
  loadAllModels: () => Promise<void>;
  ensureSelectionValid: () => Promise<string | null>;
  refreshProviders: () => Promise<void>;
  togglePin: (providerId: string, model: string) => Promise<void>;
  openSession: (id: string) => Promise<void>;
  jumpToMessage: (sessionId: string, messageId: string) => Promise<void>;
  clearPendingMessage: () => void;
  newChat: (botId?: string) => Promise<void>;
  startChatWithBot: (botId: string) => Promise<void>;
  deleteSession: (id: string) => Promise<void>;
  renameSession: (id: string, title: string) => Promise<void>;
  setSessionPinned: (id: string, pinned: boolean) => Promise<void>;
  setSessionArchived: (id: string, archived: boolean) => Promise<void>;
  send: (content: string, skillIds?: string[]) => Promise<void>;
  stop: () => Promise<void>;
  regenerate: (messageId: string) => Promise<void>;
  replayLastTurn: () => Promise<void>;
  edit: (messageId: string, content: string) => Promise<void>;
  branch: (messageId: string) => Promise<void>;
  resume: () => Promise<void>;
  rollbackCheckpoint: () => Promise<void>;
  loadCheckpoint: (sessionId: string) => Promise<void>;
  exportSession: (format: "md" | "html" | "zip") => Promise<string | null>;

  setModel: (
    name: string,
    providerId?: string,
    priceIn?: number | null,
    priceOut?: number | null,
  ) => void;
  setError: (message: string | null) => void;
  setSessionsError: (message: string | null) => void;
  refreshHardware: () => Promise<void>;
  createBot: (input: BotInput) => Promise<Bot | null>;
  updateBot: (input: BotInput) => Promise<Bot | null>;
  deleteBot: (botId: string) => Promise<void>;
  duplicateBot: (botId: string) => Promise<Bot | null>;
  restoreBuiltinBots: () => Promise<number>;
  exportBot: (botId: string) => Promise<string | null>;
  previewBotImport: (json: string) => Promise<BotImportPreview | null>;
  importBot: (json: string, mode: "overwrite" | "duplicate") => Promise<Bot | null>;
  refreshBotStats: () => Promise<void>;
  setSessionBot: (botId: string) => Promise<void>;
  loadAttachments: () => Promise<void>;
  loadRagSources: (sessionId: string) => Promise<void>;
  attachFile: (path: string) => Promise<Attachment | null>;
  removeAttachment: (attachmentId: string) => Promise<void>;
  pasteImage: () => Promise<void>;
  loadToolCalls: (sessionId: string) => Promise<void>;
  resolveApproval: (
    approved: boolean,
    scope?: "once" | "session" | "persistent" | "workspace",
  ) => Promise<void>;

  onToken: (payload: TokenPayload) => void;
  onThinking: (payload: TokenPayload) => void;
  onDone: (payload: DonePayload) => void;
  onError: (payload: ChatErrorPayload) => void;
  onTool: (record: ToolCallRecord) => void;
  onApproval: (approval: ToolApproval) => void;
  onBudget: (budget: AgentBudget) => void;
  onCheckpoint: (checkpoint: AgentCheckpoint) => void;
}

const MODEL_STORAGE_KEY = "glm-desktop/selected-model";
const SELECTION_KEY = "glm-desktop/selection";

function pickModel(
  models: OllamaModel[],
  stored: string | null,
  vramMib: number | null = null,
): string | null {
  return pickChatModel(models, stored, vramMib);
}

function visionModel(models: OllamaModel[]): string | null {
  return models.find((model) => /(vl|vision)/i.test(model.name))?.name ?? null;
}

function defaultBot(bots: Bot[]): Bot | null {
  return bots.find((bot) => bot.id === "glm") ?? bots[0] ?? null;
}

/** Aligne la sélection UI (provider/modèle/prix) sur le bot ciblé. */
function applyBotSelection(
  state: Pick<ChatState, "selectedModel" | "selectedProviderId" | "modelGroups" | "setModel">,
  bot: Bot | null,
): void {
  if (!bot) return;
  if (bot.providerId) {
    if (!bot.model) {
      state.setModel("", bot.providerId, null, null);
      return;
    }
    const group = state.modelGroups?.find((entry) => entry.providerId === bot.providerId);
    const model = group?.models.find((entry) => entry.name === bot.model);
    state.setModel(bot.model, bot.providerId, model?.priceIn ?? null, model?.priceOut ?? null);
  } else if (bot.model) {
    state.setModel(bot.model);
  }
}

/** Fenêtre du modèle réellement ciblé, pour dimensionner l'historique côté backend. */
function targetContextLength(
  state: Pick<ChatState, "selectedModel" | "selectedProviderId" | "modelGroups" | "activeBot">,
): number | null {
  const providerId = state.activeBot?.providerId ?? state.selectedProviderId ?? "ollama-local";
  const model = state.activeBot?.model ?? state.selectedModel;
  if (!model) return null;
  const group = state.modelGroups?.find((entry) => entry.providerId === providerId);
  return group?.models.find((entry) => entry.name === model)?.contextLength ?? null;
}

function readStoredModel(): string | null {
  try {
    return localStorage.getItem(MODEL_STORAGE_KEY);
  } catch {
    return null;
  }
}

interface StoredSelection {
  provider?: string;
  model?: string;
  priceIn?: number | null;
  priceOut?: number | null;
}

function readSelection(): StoredSelection | null {
  try {
    const raw = localStorage.getItem(SELECTION_KEY);
    return raw ? (JSON.parse(raw) as StoredSelection) : null;
  } catch {
    return null;
  }
}

function writeSelection(selection: StoredSelection) {
  try {
    localStorage.setItem(SELECTION_KEY, JSON.stringify(selection));
    if (selection.model) localStorage.setItem(MODEL_STORAGE_KEY, selection.model);
  } catch {
    // stockage indisponible
  }
}

function withOutcomeRagSources(
  current: Record<string, RagSource[]>,
  outcome: GenerationOutcome,
): Record<string, RagSource[]> {
  const lastAssistant = [...outcome.messages]
    .reverse()
    .find((message) => message.role === "assistant");
  if (!lastAssistant) return current;
  return { ...current, [lastAssistant.id]: outcome.ragSources ?? [] };
}

function streamFromMessages(messages: ChatMessage[]): StreamState | null {
  const last = messages[messages.length - 1];
  if (!last || last.role !== "assistant" || last.content !== "") return null;
  return {
    sessionId: last.sessionId,
    messageId: last.id,
    content: "",
    reasoning: "",
    active: true,
  };
}

// ---- Buffer de tokens (coalescé, adaptatif selon la longueur) ------------
//
// Re-rendre tout le Markdown (remark-gfm/math + KaTeX) à chaque frame saturait
// WebKitGTK (~100-135 % CPU en plein écran) et figeait l'interface pendant les
// longues réponses. On coalesce les deltas à ~10 mises à jour/s, et à ~4/s
// au-delà de 4 000 caractères (tableaux/rapports longs) ; la fin de génération
// force un flush immédiat pour ne rien perdre.

const STREAM_FLUSH_MS = 100;
const STREAM_FLUSH_LONG_MS = 250;
const STREAM_LONG_CHARS = 4_000;

let pendingContent = "";
let pendingThinking = "";
let pendingMessageId: string | null = null;
let flushTimer: number | null = null;

function applyPending() {
  if (!pendingContent && !pendingThinking) return;
  const content = pendingContent;
  const reasoning = pendingThinking;
  const messageId = pendingMessageId;
  pendingContent = "";
  pendingThinking = "";
  pendingMessageId = null;

  const state = useChatStore.getState();
  if (!state.stream || state.stream.messageId !== messageId) return;
  useChatStore.setState({
    stream: {
      ...state.stream,
      content: state.stream.content + content,
      reasoning: state.stream.reasoning + reasoning,
    },
  });
}

function scheduleFlush() {
  if (flushTimer !== null) return;
  const stream = useChatStore.getState().stream;
  const length =
    (stream?.content.length ?? 0) +
    (stream?.reasoning.length ?? 0) +
    pendingContent.length +
    pendingThinking.length;
  const delay = length > STREAM_LONG_CHARS ? STREAM_FLUSH_LONG_MS : STREAM_FLUSH_MS;
  flushTimer = globalThis.setTimeout(() => {
    flushTimer = null;
    applyPending();
  }, delay);
}

export function flushStreamBuffer() {
  if (flushTimer !== null) {
    globalThis.clearTimeout(flushTimer);
    flushTimer = null;
  }
  applyPending();
}

// ---- Store ---------------------------------------------------------------

let modelsInFlight: Promise<void> | null = null;

export const useChatStore = create<ChatState>()((set, get) => ({
  ready: false,
  sessions: [],
  activeSessionId: null,
  messages: [],
  pendingMessage: null,
  stream: null,
  status: "idle",
  error: null,
  sessionsError: null,
  models: [],
  modelsLoading: false,
  modelsError: null,
  selectedModel: readSelection()?.model ?? readStoredModel(),
  selectedProviderId: readSelection()?.provider ?? "ollama-local",
  selectedPriceIn: readSelection()?.priceIn ?? null,
  selectedPriceOut: readSelection()?.priceOut ?? null,
  providers: [],
  modelGroups: null,
  pins: [],
  bots: [],
  activeBot: null,
  botStats: {},
  hardware: null,
  attachments: [],
  voice: null,
  toolCalls: [],
  approval: null,
  budget: null,
  checkpoint: null,
  injectedMemories: [],
  ragSources: {},

  init: async () => {
    if (!inTauri()) {
      set({ ready: true, modelsError: "Backend Tauri non connecté (aperçu navigateur)." });
      return;
    }

    const [
      sessionsResult,
      modelsResult,
      botsResult,
      voiceResult,
      providersResult,
      statsResult,
      hardwareResult,
    ] = await Promise.allSettled([
      invoke<Session[]>("list_sessions"),
      invoke<OllamaStatus>("ollama_models"),
      invoke<Bot[]>("list_bots"),
      invoke<VoiceStatus>("voice_status"),
      invoke<ProviderView[]>("list_providers"),
      invoke<BotStats[]>("bot_stats_list"),
      invoke<HardwareInfo>("hardware_info"),
    ]);

    const sessions = sessionsResult.status === "fulfilled" ? sessionsResult.value : [];
    const bots = botsResult.status === "fulfilled" ? botsResult.value : [];
    let models: OllamaModel[] = [];
    let modelsError: string | null = null;
    if (modelsResult.status === "fulfilled") {
      models = modelsResult.value.models;
      modelsError = modelsResult.value.error;
    } else {
      modelsError = errorMessage(modelsResult.reason);
    }

    const providers = providersResult.status === "fulfilled" ? providersResult.value : [];
    const statsList = statsResult.status === "fulfilled" ? statsResult.value : [];
    const botStats: Record<string, BotStats> = {};
    for (const stats of Array.isArray(statsList) ? statsList : []) {
      botStats[stats.botId] = stats;
    }
    const storedProvider = get().selectedProviderId ?? "ollama-local";
    const hardware = hardwareResult.status === "fulfilled" ? hardwareResult.value : get().hardware;
    const selected =
      storedProvider === "ollama-local"
        ? pickModel(models, get().selectedModel, hardware?.gpu?.totalMib ?? null)
        : (get().selectedModel ?? models[0]?.name ?? null);
    set({
      sessions,
      models,
      modelsError,
      selectedModel: selected,
      selectedProviderId: storedProvider,
      providers,
      bots,
      botStats,
      hardware,
      voice: voiceResult.status === "fulfilled" ? voiceResult.value : null,
      activeBot: defaultBot(bots),
      ready: true,
      error: sessionsResult.status === "rejected" ? errorMessage(sessionsResult.reason) : null,
      sessionsError:
        sessionsResult.status === "rejected" ? errorMessage(sessionsResult.reason) : null,
    });

    const first = sessions[0];
    if (first) await get().openSession(first.id);
    void get().loadAllModels();
  },

  refreshSessions: async () => {
    if (!inTauri()) return;
    try {
      const sessions = await invoke<Session[]>("list_sessions");
      set({ sessions, sessionsError: null });
    } catch (error) {
      const message = errorMessage(error);
      set({ error: message, sessionsError: message });
    }
  },

  refreshModels: async () => {
    await get().loadAllModels();
    void get().refreshHardware();
  },

  loadAllModels: async () => {
    if (!inTauri()) return;
    if (modelsInFlight) return modelsInFlight;
    set({ modelsLoading: true });
    const run = (async () => {
      try {
        const [groups, pins] = await Promise.all([
          invoke<ProviderModels[]>("list_all_models"),
          invoke<Array<[string, string]>>("list_model_pins"),
        ]);
        const flat = groups.flatMap((group) => group.models);
        const ollama = groups.find((group) => group.providerId === "ollama-local");
        let selectedModel = get().selectedModel;
        let selectedProvider = get().selectedProviderId;
        if (!selectedModel && flat.length > 0) {
          const firstGroup =
            groups.find((group) => group.models.some((model) => isChatModelName(model.name))) ??
            groups.find((group) => group.models.length > 0);
          selectedModel =
            (firstGroup &&
              pickModel(firstGroup.models, null, get().hardware?.gpu?.totalMib ?? null)) ??
            flat[0]?.name ??
            null;
          selectedProvider = firstGroup?.providerId ?? selectedProvider;
        } else if (selectedModel && selectedProvider) {
          // Le modèle restauré doit appartenir au provider courant. S'il
          // appartient à un autre provider, on répare le couple
          // modèle/provider au lieu d'envoyer un modèle inconnu.
          const group = groups.find((entry) => entry.providerId === selectedProvider);
          const valid = group?.models.some(
            (model) => model.name === selectedModel && isChatModelName(model.name),
          );
          if (group && group.models.length > 0 && !valid) {
            const owner = groups.find(
              (entry) =>
                entry.providerId !== selectedProvider &&
                entry.models.some(
                  (model) => model.name === selectedModel && isChatModelName(model.name),
                ),
            );
            if (owner) {
              selectedProvider = owner.providerId;
            } else {
              selectedModel =
                pickModel(group.models, null, get().hardware?.gpu?.totalMib ?? null) ??
                group.models[0].name;
            }
          }
        }
        set({
          modelGroups: groups,
          models: flat,
          pins,
          modelsLoading: false,
          modelsError: ollama?.error ?? null,
          selectedModel,
          selectedProviderId: selectedProvider,
        });
        if (selectedModel && selectedProvider) {
          const model = flat.find((entry) => entry.name === selectedModel);
          writeSelection({
            provider: selectedProvider,
            model: selectedModel,
            priceIn: model?.priceIn ?? null,
            priceOut: model?.priceOut ?? null,
          });
        }
      } catch (error) {
        set({ modelsLoading: false, modelsError: errorMessage(error) });
      } finally {
        modelsInFlight = null;
      }
    })();
    modelsInFlight = run;
    return run;
  },

  ensureSelectionValid: async () => {
    if (!inTauri()) return null;
    let state = get();
    let model = state.selectedModel;
    if (!model) {
      return "Aucun modèle disponible. Démarrez Ollama puis rafraîchissez.";
    }
    let providerId = state.selectedProviderId ?? "ollama-local";
    let groups = state.modelGroups;
    if (!groups) {
      await get().loadAllModels();
      state = get();
      groups = state.modelGroups;
    }
    let group = groups?.find((entry) => entry.providerId === providerId);
    // Si la liste du provider courant n'est pas encore chargée, la demander
    // directement (plus rapide que d'attendre tous les providers).
    if (!group || group.models.length === 0) {
      try {
        const list = await invoke<OllamaModel[]>("list_provider_models", {
          providerId,
        });
        if (Array.isArray(list) && list.length > 0) {
          const provider = state.providers.find((entry) => entry.provider.id === providerId);
          const fresh: ProviderModels = {
            providerId,
            providerName: provider?.provider.name ?? providerId,
            protocol: provider?.provider.protocol ?? "openai",
            local: provider?.local ?? false,
            models: list,
            error: null,
          };
          groups = [...(groups ?? []).filter((entry) => entry.providerId !== providerId), fresh];
          set({ modelGroups: groups });
          group = fresh;
          state = get();
        }
      } catch {
        // Provider en erreur : laisser le backend renvoyer l'erreur réelle.
        return null;
      }
    }
    if (!group || group.models.length === 0) return null;
    if (!group.models.some((entry) => entry.name === model && isChatModelName(entry.name))) {
      const owner = groups?.find(
        (entry) =>
          entry.providerId !== providerId &&
          entry.models.some(
            (candidate) => candidate.name === model && isChatModelName(candidate.name),
          ),
      );
      if (owner) {
        const target = owner.models.find((candidate) => candidate.name === model);
        get().setModel(model, owner.providerId, target?.priceIn ?? null, target?.priceOut ?? null);
        providerId = owner.providerId;
      } else {
        const replacementName = pickModel(
          group.models,
          null,
          get().hardware?.gpu?.totalMib ?? null,
        );
        const replacement =
          group.models.find((candidate) => candidate.name === replacementName) ?? group.models[0];
        get().setModel(
          replacement.name,
          providerId,
          replacement.priceIn ?? null,
          replacement.priceOut ?? null,
        );
        model = replacement.name;
      }
    }
    const final = get();
    const finalGroup = final.modelGroups?.find(
      (entry) => entry.providerId === final.selectedProviderId,
    );
    if (
      finalGroup &&
      finalGroup.models.length > 0 &&
      !finalGroup.models.some(
        (entry) => entry.name === final.selectedModel && isChatModelName(entry.name),
      )
    ) {
      return `Modèle « ${final.selectedModel ?? model} » indisponible sur ${finalGroup.providerName}. Choisissez un modèle dans son menu.`;
    }
    return null;
  },

  refreshProviders: async () => {
    if (!inTauri()) return;
    try {
      const providers = await invoke<ProviderView[]>("list_providers");
      set({ providers });
      if (!providers.some((entry) => entry.provider.id === get().selectedProviderId)) {
        const fallback = providers[0]?.provider.id ?? "ollama-local";
        set({ selectedProviderId: fallback });
      }
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  togglePin: async (providerId, model) => {
    try {
      await invoke<boolean>("toggle_model_pin", { providerId, model });
      const pins = await invoke<Array<[string, string]>>("list_model_pins");
      set({ pins });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  openSession: async (id) => {
    if (!inTauri()) {
      set({
        activeSessionId: id,
        status: "idle",
        error: null,
        injectedMemories: [],
        ragSources: {},
      });
      return;
    }
    set({ activeSessionId: id, status: "loading", error: null });
    try {
      const [messages, injectedMemories, ragList] = await Promise.all([
        invoke<ChatMessage[]>("list_messages", { sessionId: id }),
        invoke<UserMemory[]>("session_injected_memories", { sessionId: id }).catch(() => []),
        invoke<MessageRagSource[]>("message_rag_sources", { sessionId: id }).catch(() => []),
      ]);
      if (get().activeSessionId !== id) return;
      const session = get().sessions.find((item) => item.id === id);
      const bot = get().bots.find((item) => item.id === session?.botId) ?? defaultBot(get().bots);
      const ragSources: Record<string, RagSource[]> = {};
      for (const entry of Array.isArray(ragList) ? ragList : []) {
        const { messageId, ...source } = entry;
        ragSources[messageId] = [...(ragSources[messageId] ?? []), source];
      }
      set({
        messages,
        stream: null,
        status: "idle",
        activeBot: bot,
        injectedMemories,
        ragSources,
      });
      const lastAssistant = [...messages]
        .reverse()
        .find((message) => message.role === "assistant" && message.providerId && message.model);
      if (lastAssistant?.providerId && lastAssistant.model) {
        get().setModel(lastAssistant.model, lastAssistant.providerId);
      } else if (bot?.providerId || bot?.model) {
        applyBotSelection(get(), bot ?? null);
      } else if (session?.model && !get().selectedModel) {
        // Ne pas écraser une sélection valide avec un ancien session.model :
        // le provider n'est pas stocké sur la session et pourrait devenir
        // incompatible (HTTP 400 Invalid Model Name).
        get().setModel(session.model);
      }
      void get().loadAttachments();
      void get().loadToolCalls(id);
      void get().loadCheckpoint(id);
    } catch (error) {
      set({ status: "idle", error: errorMessage(error) });
    }
  },

  jumpToMessage: async (sessionId, messageId) => {
    set({
      pendingMessage: { sessionId, messageId, token: Date.now() + Math.random() },
    });
    if (get().activeSessionId !== sessionId) {
      await get().openSession(sessionId);
    }
  },

  clearPendingMessage: () => set({ pendingMessage: null }),

  newChat: async (botId) => {
    if (!inTauri()) return;
    try {
      const bot =
        get().bots.find((item) => item.id === botId) ?? get().activeBot ?? defaultBot(get().bots);
      const model = bot?.model ?? get().selectedModel;
      applyBotSelection(get(), bot ?? null);
      const session = await invoke<Session>("create_session", {
        model,
        botId: bot?.id,
      });
      set((state) => ({
        sessions: [session, ...state.sessions],
        activeSessionId: session.id,
        messages: [],
        stream: null,
        status: "idle",
        error: null,
        sessionsError: null,
        activeBot: bot ?? null,
        attachments: [],
        toolCalls: [],
        approval: null,
        injectedMemories: [],
        ragSources: {},
      }));
      useAppStore.getState().setView("chat");
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  startChatWithBot: async (botId) => {
    await get().newChat(botId);
  },

  deleteSession: async (id) => {
    if (!inTauri()) return;
    try {
      await invoke("delete_session", { sessionId: id });
      const remaining = get().sessions.filter((session) => session.id !== id);
      set({ sessions: remaining });
      if (get().activeSessionId === id) {
        const next = remaining[0];
        if (next) {
          await get().openSession(next.id);
        } else {
          set({
            activeSessionId: null,
            messages: [],
            stream: null,
            status: "idle",
            activeBot: defaultBot(get().bots),
          });
        }
      }
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  renameSession: async (id, title) => {
    if (!inTauri()) return;
    const trimmed = title.trim();
    if (!trimmed) return;
    try {
      const session = await invoke<Session>("rename_session", {
        sessionId: id,
        title: trimmed,
      });
      set((state) => ({
        sessions: state.sessions.map((item) => (item.id === id ? session : item)),
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  setSessionPinned: async (id, pinned) => {
    if (!inTauri()) return;
    try {
      const session = await invoke<Session>("session_set_pinned", { sessionId: id, pinned });
      set((state) => ({
        sessions: state.sessions.map((item) => (item.id === id ? session : item)),
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  setSessionArchived: async (id, archived) => {
    if (!inTauri()) return;
    try {
      const session = await invoke<Session>("session_set_archived", { sessionId: id, archived });
      set((state) => ({
        sessions: state.sessions.map((item) => (item.id === id ? session : item)),
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  send: async (content, skillIds) => {
    const text = content.trim();
    if (!text || get().status === "streaming") return;
    if (!inTauri()) {
      const e2e = (window as unknown as { __glmE2E?: { chatBackendUrl?: string } }).__glmE2E;
      if (e2e?.chatBackendUrl) {
        const now = Date.now();
        let sessionId = get().activeSessionId;
        if (!sessionId) {
          sessionId = `e2e-session-local-${now}`;
          const session: Session = {
            id: sessionId,
            title: text.slice(0, 60),
            model: get().selectedModel ?? "mock-model",
            botId: get().activeBot?.id ?? "glm",
            createdAt: now,
            updatedAt: now,
          };
          set((state) => ({
            sessions: [session, ...state.sessions],
            activeSessionId: sessionId,
            messages: [],
          }));
        }
        const model = get().selectedModel ?? "mock-model";
        const seq =
          get().messages.length > 0
            ? Math.max(...get().messages.map((message) => message.seq)) + 1
            : 1;
        const userId = `e2e-user-${now}`;
        const assistantId = `e2e-assistant-${now}`;
        const userMessage: ChatMessage = {
          id: userId,
          sessionId,
          role: "user",
          content: text,
          reasoning: null,
          model: null,
          tokensIn: null,
          tokensOut: null,
          createdAt: now,
          seq,
        };
        const priorMessages = get().messages.map((message) => ({
          role: message.role,
          content: message.content,
        }));
        set((state) => ({
          status: "streaming",
          error: null,
          budget: null,
          checkpoint: null,
          messages: [...state.messages, userMessage],
          stream: {
            sessionId,
            messageId: assistantId,
            content: "",
            reasoning: "",
            active: true,
          },
        }));
        try {
          const response = await fetch(`${e2e.chatBackendUrl}/v1/chat/completions`, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
              model,
              stream: true,
              messages: [...priorMessages, { role: "user", content: text }],
            }),
          });
          if (!response.ok || !response.body) {
            throw new Error(`Mock OpenAI HTTP ${response.status}`);
          }
          const reader = response.body.getReader();
          const decoder = new TextDecoder();
          let buffer = "";
          let streamed = "";
          let tokensIn: number | null = null;
          let tokensOut: number | null = null;
          for (;;) {
            const { value, done } = await reader.read();
            if (done) break;
            buffer += decoder.decode(value, { stream: true });
            let newline = buffer.indexOf("\n");
            while (newline >= 0) {
              const line = buffer.slice(0, newline).trim();
              buffer = buffer.slice(newline + 1);
              newline = buffer.indexOf("\n");
              if (!line.startsWith("data:")) continue;
              const payload = line.slice(5).trim();
              if (payload === "[DONE]" || !payload) continue;
              try {
                const event = JSON.parse(payload) as {
                  choices?: Array<{ delta?: { content?: string } }>;
                  usage?: { prompt_tokens?: number; completion_tokens?: number };
                };
                const delta = event.choices?.[0]?.delta?.content ?? "";
                if (delta) {
                  streamed += delta;
                  set((state) =>
                    state.stream ? { stream: { ...state.stream, content: streamed } } : {},
                  );
                }
                if (event.usage) {
                  tokensIn = event.usage.prompt_tokens ?? null;
                  tokensOut = event.usage.completion_tokens ?? null;
                }
              } catch {
                // Ligne SSE non JSON ignorée.
              }
            }
          }
          const assistantMessage: ChatMessage = {
            id: assistantId,
            sessionId,
            role: "assistant",
            content: streamed,
            reasoning: null,
            model,
            tokensIn,
            tokensOut,
            createdAt: Date.now(),
            seq: seq + 1,
          };
          set((state) => ({
            status: "idle",
            error: null,
            stream: null,
            messages: [...state.messages, assistantMessage],
            sessions: state.sessions.map((session) =>
              session.id === sessionId ? { ...session, updatedAt: Date.now() } : session,
            ),
          }));
        } catch (error) {
          set({ status: "idle", stream: null, error: errorMessage(error) });
        }
        return;
      }
    }
    const validationError = await get().ensureSelectionValid();
    if (validationError) {
      set({ error: validationError });
      return;
    }
    const model = get().selectedModel;
    if (!model) {
      set({ error: "Aucun modèle disponible. Démarrez Ollama puis rafraîchissez." });
      return;
    }

    let sessionId = get().activeSessionId;
    if (!sessionId) {
      await get().newChat();
      sessionId = get().activeSessionId;
    }
    if (!sessionId) return;

    set({ status: "streaming", error: null, budget: null, checkpoint: null });
    try {
      const result = await invoke<SendResult>("send_message", {
        sessionId,
        content: text,
        model,
        providerId: get().selectedProviderId ?? "ollama-local",
        priceIn: get().selectedPriceIn,
        priceOut: get().selectedPriceOut,
        contextLength: targetContextLength(get()),
        force: false,
        skillIds: skillIds ?? [],
      });
      set((state) => ({
        activeSessionId: result.session.id,
        sessions: [
          result.session,
          ...state.sessions.filter((item) => item.id !== result.session.id),
        ],
        messages: [...state.messages, result.userMessage, result.assistantMessage],
        stream: {
          sessionId: result.session.id,
          messageId: result.assistantMessage.id,
          content: "",
          reasoning: "",
          active: true,
        },
        injectedMemories: result.injectedMemories ?? [],
        ragSources: {
          ...state.ragSources,
          [result.assistantMessage.id]: result.ragSources ?? [],
        },
      }));
    } catch (error) {
      set({ status: "idle", error: errorMessage(error) });
    }
  },

  stop: async () => {
    const stream = get().stream;
    if (!stream) return;
    try {
      await invoke("stop_generation", { sessionId: stream.sessionId });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  replayLastTurn: async () => {
    const state = get();
    if (state.status === "streaming") return;
    const lastUser = [...state.messages].reverse().find((message) => message.role === "user");
    if (!lastUser) return;
    await get().send(lastUser.content);
  },

  regenerate: async (messageId) => {
    const message = get().messages.find((item) => item.id === messageId);
    if (!message) return;
    const validationError = await get().ensureSelectionValid();
    if (validationError) {
      set({ error: validationError });
      return;
    }
    const model = get().selectedModel;
    if (!model) return;
    set({ status: "streaming", error: null });
    try {
      const outcome = await invoke<GenerationOutcome>("regenerate", {
        sessionId: message.sessionId,
        messageId,
        model,
        providerId: get().selectedProviderId ?? "ollama-local",
        priceIn: get().selectedPriceIn,
        priceOut: get().selectedPriceOut,
        contextLength: targetContextLength(get()),
      });
      set((state) => ({
        sessions: [
          outcome.session,
          ...state.sessions.filter((item) => item.id !== outcome.session.id),
        ],
        messages: outcome.messages,
        stream: streamFromMessages(outcome.messages),
        injectedMemories: outcome.injectedMemories ?? [],
        ragSources: withOutcomeRagSources(state.ragSources, outcome),
      }));
    } catch (error) {
      set({ status: "idle", error: errorMessage(error) });
    }
  },

  edit: async (messageId, content) => {
    const message = get().messages.find((item) => item.id === messageId);
    const text = content.trim();
    if (!message || !text) return;
    const validationError = await get().ensureSelectionValid();
    if (validationError) {
      set({ error: validationError });
      return;
    }
    const model = get().selectedModel;
    if (!model) return;
    set({ status: "streaming", error: null });
    try {
      const outcome = await invoke<GenerationOutcome>("edit_message", {
        sessionId: message.sessionId,
        messageId,
        content: text,
        model,
        providerId: get().selectedProviderId ?? "ollama-local",
        priceIn: get().selectedPriceIn,
        priceOut: get().selectedPriceOut,
        contextLength: targetContextLength(get()),
      });
      set((state) => ({
        sessions: [
          outcome.session,
          ...state.sessions.filter((item) => item.id !== outcome.session.id),
        ],
        messages: outcome.messages,
        stream: streamFromMessages(outcome.messages),
        injectedMemories: outcome.injectedMemories ?? [],
        ragSources: withOutcomeRagSources(state.ragSources, outcome),
      }));
    } catch (error) {
      set({ status: "idle", error: errorMessage(error) });
    }
  },

  branch: async (messageId) => {
    const message = get().messages.find((item) => item.id === messageId);
    if (!message) return;
    try {
      const session = await invoke<Session>("branch_session", {
        sessionId: message.sessionId,
        messageId,
      });
      set((state) => ({ sessions: [session, ...state.sessions] }));
      await get().openSession(session.id);
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  exportSession: async (format) => {
    const sessionId = get().activeSessionId;
    const session = get().sessions.find((item) => item.id === sessionId);
    if (!sessionId || !session) return null;
    try {
      const slug = session.title
        .toLowerCase()
        .replace(/[^a-z0-9àâçéèêëîïôûùüÿñæœ]+/gi, "-")
        .replace(/^-+|-+$/g, "")
        .slice(0, 60);
      const stamp = new Date().toISOString().slice(0, 10);
      const path = await save({
        title: "Exporter la conversation",
        defaultPath: `${slug || "conversation"}-${stamp}.${format}`,
        filters: [
          {
            name: format === "md" ? "Markdown" : format === "html" ? "HTML" : "Archive ZIP",
            extensions: [format],
          },
        ],
      });
      if (!path) return null;
      return await invoke<string>("export_session", { sessionId, format, path });
    } catch (error) {
      set({ error: errorMessage(error) });
      return null;
    }
  },

  refreshHardware: async () => {
    if (!inTauri()) return;
    try {
      const hardware = await invoke<HardwareInfo>("hardware_info");
      set({ hardware });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  createBot: async (input) => {
    if (!inTauri()) return null;
    try {
      const bot = await invoke<Bot>("create_bot", { input });
      set((state) => ({ bots: [...state.bots, bot] }));
      return bot;
    } catch (error) {
      set({ error: errorMessage(error) });
      return null;
    }
  },

  updateBot: async (input) => {
    if (!inTauri() || !input.id) return null;
    try {
      const bot = await invoke<Bot>("update_bot", { input });
      set((state) => ({
        bots: state.bots.map((item) => (item.id === bot.id ? bot : item)),
        activeBot: state.activeBot?.id === bot.id ? bot : state.activeBot,
      }));
      return bot;
    } catch (error) {
      set({ error: errorMessage(error) });
      return null;
    }
  },

  deleteBot: async (botId) => {
    if (!inTauri()) return;
    try {
      await invoke("delete_bot", { botId });
      const bots = get().bots.filter((bot) => bot.id !== botId);
      set({
        bots,
        activeBot: get().activeBot?.id === botId ? defaultBot(bots) : get().activeBot,
      });
      await get().refreshSessions();
      void get().refreshBotStats();
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  duplicateBot: async (botId) => {
    if (!inTauri()) return null;
    try {
      const bot = await invoke<Bot>("bot_duplicate", { botId });
      set((state) => ({ bots: [...state.bots, bot] }));
      return bot;
    } catch (error) {
      set({ error: errorMessage(error) });
      return null;
    }
  },

  restoreBuiltinBots: async () => {
    if (!inTauri()) return 0;
    try {
      const restored = await invoke<number>("restore_builtin_bots");
      const [bots, stats] = await Promise.all([
        invoke<Bot[]>("list_bots"),
        invoke<BotStats[]>("bot_stats_list").catch(() => []),
      ]);
      const botStats: Record<string, BotStats> = {};
      for (const entry of Array.isArray(stats) ? stats : []) {
        botStats[entry.botId] = entry;
      }
      set((state) => ({
        bots,
        botStats,
        activeBot: state.activeBot ?? defaultBot(bots),
      }));
      return restored;
    } catch (error) {
      set({ error: errorMessage(error) });
      return 0;
    }
  },

  exportBot: async (botId) => {
    if (!inTauri()) return null;
    try {
      return await invoke<string>("bot_export", { botId });
    } catch (error) {
      set({ error: errorMessage(error) });
      return null;
    }
  },

  previewBotImport: async (json) => {
    if (!inTauri()) return null;
    try {
      return await invoke<BotImportPreview>("bot_import_preview", { json });
    } catch (error) {
      set({ error: errorMessage(error) });
      return null;
    }
  },

  importBot: async (json, mode) => {
    if (!inTauri()) return null;
    try {
      const bot = await invoke<Bot>("bot_import", { json, mode });
      set((state) => ({
        bots: state.bots.some((item) => item.id === bot.id)
          ? state.bots.map((item) => (item.id === bot.id ? bot : item))
          : [...state.bots, bot],
      }));
      return bot;
    } catch (error) {
      set({ error: errorMessage(error) });
      return null;
    }
  },

  refreshBotStats: async () => {
    if (!inTauri()) return;
    try {
      const list = await invoke<BotStats[]>("bot_stats_list");
      const botStats: Record<string, BotStats> = {};
      for (const entry of Array.isArray(list) ? list : []) {
        botStats[entry.botId] = entry;
      }
      set({ botStats });
    } catch {
      // statistiques optionnelles : ne pas polluer l'erreur du chat
    }
  },

  setSessionBot: async (botId) => {
    const bot = get().bots.find((item) => item.id === botId) ?? null;
    const sessionId = get().activeSessionId;
    if (!bot) return;
    if (!sessionId) {
      set({ activeBot: bot });
      return;
    }
    try {
      const session = await invoke<Session>("set_session_bot", {
        sessionId,
        botId,
      });
      set((state) => ({
        sessions: state.sessions.map((item) => (item.id === sessionId ? session : item)),
        activeBot: bot,
      }));
      applyBotSelection(get(), bot);
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  loadRagSources: async (sessionId) => {
    if (!inTauri()) return;
    try {
      const list = await invoke<MessageRagSource[]>("message_rag_sources", { sessionId });
      const ragSources: Record<string, RagSource[]> = {};
      for (const entry of Array.isArray(list) ? list : []) {
        const { messageId, ...source } = entry;
        ragSources[messageId] = [...(ragSources[messageId] ?? []), source];
      }
      set({ ragSources });
    } catch {
      // silencieux : les sources sont un enrichissement d'affichage
    }
  },

  loadAttachments: async () => {
    const sessionId = get().activeSessionId;
    if (!inTauri() || !sessionId) {
      set({ attachments: [] });
      return;
    }
    try {
      const attachments = await invoke<Attachment[]>("list_attachments", {
        sessionId,
      });
      set({ attachments });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  attachFile: async (path) => {
    if (!inTauri()) return null;
    let sessionId = get().activeSessionId;
    if (!sessionId) {
      await get().newChat();
      sessionId = get().activeSessionId;
    }
    if (!sessionId) return null;
    try {
      const attachment = await invoke<Attachment>("ingest_attachment", {
        sessionId,
        path,
      });
      set((state) => ({ attachments: [...state.attachments, attachment] }));
      if (attachment.kind === "image") {
        const vision = visionModel(get().models);
        if (vision) get().setModel(vision);
      }
      return attachment;
    } catch (error) {
      set({ error: errorMessage(error) });
      return null;
    }
  },

  removeAttachment: async (attachmentId) => {
    if (!inTauri()) return;
    try {
      await invoke("delete_attachment", { attachmentId });
      set((state) => ({
        attachments: state.attachments.filter((attachment) => attachment.id !== attachmentId),
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  pasteImage: async () => {
    if (!inTauri()) return;
    let sessionId = get().activeSessionId;
    if (!sessionId) {
      await get().newChat();
      sessionId = get().activeSessionId;
    }
    if (!sessionId) return;
    try {
      const attachment = await invoke<Attachment | null>("paste_clipboard_image", { sessionId });
      if (!attachment) {
        set({ error: "Aucune image dans le presse-papiers." });
        return;
      }
      set((state) => ({ attachments: [...state.attachments, attachment] }));
      if (attachment.kind === "image") {
        const vision = visionModel(get().models);
        if (vision) get().setModel(vision);
      }
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  loadToolCalls: async (sessionId) => {
    if (!inTauri()) return;
    try {
      const records = await invoke<ToolCallRecord[]>("list_tool_calls", {
        sessionId,
      });
      set({ toolCalls: records });
    } catch {
      // l'historique d'outils est secondaire
    }
  },

  resolveApproval: async (approved, scope = "once") => {
    const approval = get().approval;
    set({ approval: null });
    if (!approval) return;
    try {
      await invoke("resolve_tool_approval", {
        callId: approval.callId,
        approved,
        scope: approved && scope !== "once" ? scope : null,
      });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  setModel: (name, providerId, priceIn, priceOut) => {
    let provider = providerId ?? get().selectedProviderId ?? "ollama-local";
    let resolvedPriceIn = priceIn ?? null;
    let resolvedPriceOut = priceOut ?? null;
    // Sans provider explicite (modèle de bot/session), retrouver le provider
    // qui expose réellement ce modèle pour ne jamais former un couple invalide.
    if (!providerId && name) {
      const groups = get().modelGroups;
      if (groups && groups.length > 0) {
        const current = groups.find((entry) => entry.providerId === provider);
        const currentModel = current?.models.find((entry) => entry.name === name);
        if (currentModel) {
          resolvedPriceIn = priceIn ?? currentModel.priceIn ?? null;
          resolvedPriceOut = priceOut ?? currentModel.priceOut ?? null;
        } else {
          const owner = groups.find((entry) => entry.models.some((model) => model.name === name));
          const ownerModel = owner?.models.find((entry) => entry.name === name);
          if (owner && ownerModel) {
            provider = owner.providerId;
            resolvedPriceIn = priceIn ?? ownerModel.priceIn ?? null;
            resolvedPriceOut = priceOut ?? ownerModel.priceOut ?? null;
          }
        }
      }
    }
    set({
      selectedModel: name,
      selectedProviderId: provider,
      selectedPriceIn: resolvedPriceIn,
      selectedPriceOut: resolvedPriceOut,
    });
    writeSelection({
      provider,
      model: name,
      priceIn: resolvedPriceIn,
      priceOut: resolvedPriceOut,
    });
    if (inTauri() && provider) {
      // Préchauffage non bloquant (TLS/HTTP/2 + pool) du provider sélectionné.
      void Promise.resolve(invoke("prewarm_provider", { providerId: provider })).catch(
        () => undefined,
      );
    }
  },

  setError: (message) => set({ error: message }),

  setSessionsError: (message) => set({ sessionsError: message }),

  resume: async () => {
    const budget = get().budget;
    const model = get().selectedModel;
    if (!budget?.exhausted || !budget.checkpoint || !model) return;
    if (get().status === "streaming") return;
    set({ status: "streaming", error: null });
    try {
      const result = await invoke<GenerationOutcome>("resume_generation", {
        sessionId: budget.sessionId,
        messageId: budget.messageId,
        model,
        providerId: get().selectedProviderId ?? "ollama-local",
        priceIn: get().selectedPriceIn,
        priceOut: get().selectedPriceOut,
        contextLength: targetContextLength(get()),
      });
      const lastAssistant = [...result.messages]
        .reverse()
        .find((message) => message.role === "assistant");
      set({
        messages: result.messages,
        injectedMemories: result.injectedMemories ?? [],
        ragSources: withOutcomeRagSources(get().ragSources, result),
        budget: { ...budget, exhausted: false, checkpoint: null },
        stream: lastAssistant
          ? {
              sessionId: result.session.id,
              messageId: lastAssistant.id,
              content: "",
              reasoning: "",
              active: true,
            }
          : null,
      });
    } catch (error) {
      set({ status: "idle", error: errorMessage(error) });
    }
  },

  rollbackCheckpoint: async () => {
    const checkpoint = get().checkpoint;
    const sessionId = checkpoint?.sessionId ?? get().activeSessionId;
    if (!sessionId) return;
    try {
      await invoke<string>("checkpoint_rollback", { sessionId });
      set((state) => ({
        checkpoint: state.checkpoint ? { ...state.checkpoint, rolledBack: true } : null,
        error: null,
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  loadCheckpoint: async (sessionId) => {
    if (!inTauri()) return;
    try {
      const checkpoint = await invoke<AgentCheckpoint | null>("checkpoint_latest", { sessionId });
      set({ checkpoint: checkpoint && !checkpoint.rolledBack ? checkpoint : null });
    } catch {
      set({ checkpoint: null });
    }
  },

  onToken: (payload) => {
    const stream = get().stream;
    if (!stream || stream.messageId !== payload.messageId) return;
    pendingContent += payload.delta;
    pendingMessageId = payload.messageId;
    scheduleFlush();
  },

  onThinking: (payload) => {
    const stream = get().stream;
    if (!stream || stream.messageId !== payload.messageId) return;
    pendingThinking += payload.delta;
    pendingMessageId = payload.messageId;
    scheduleFlush();
  },

  onDone: (payload) => {
    flushStreamBuffer();
    const state = get();
    if (state.activeSessionId !== payload.sessionId) {
      void get().refreshSessions();
      return;
    }
    set({
      messages: state.messages.map((message) =>
        message.id === payload.messageId
          ? {
              ...message,
              content: payload.content,
              reasoning: payload.reasoning || null,
              tokensIn: payload.usage.promptTokens,
              tokensOut: payload.usage.evalTokens,
              providerId: payload.providerId,
              costUsd: payload.costUsd,
            }
          : message,
      ),
      stream: null,
      status: "idle",
      budget: get().budget && !get().budget?.exhausted ? null : get().budget,
    });
    const artifacts = extractArtifacts(payload.content);
    if (artifacts.length > 0) {
      const app = useAppStore.getState();
      app.setArtifact(artifacts[artifacts.length - 1]);
      app.setPanelTab("artifacts");
    }
    // La lecture automatique est désormais streamée phrase par phrase par
    // `store/voice.ts` (voice_speak_push / voice_speak_flush), pendant la
    // génération et non à la fin.
    void get().refreshSessions();
  },

  onTool: (record) => {
    set((state) => ({
      toolCalls: state.toolCalls.some((item) => item.id === record.id)
        ? state.toolCalls.map((item) => (item.id === record.id ? record : item))
        : [...state.toolCalls, record],
      checkpoint:
        record.name === "rollback_to_checkpoint" && record.status === "done" && state.checkpoint
          ? { ...state.checkpoint, rolledBack: true }
          : state.checkpoint,
    }));
  },

  onApproval: (approval) => set({ approval }),

  onCheckpoint: (checkpoint) => {
    if (checkpoint.sessionId !== get().activeSessionId) return;
    set({ checkpoint });
  },

  onBudget: (budget) => {
    if (budget.sessionId !== get().activeSessionId) return;
    set({ budget });
  },

  onError: (payload) => {
    flushStreamBuffer();
    const state = get();
    if (state.activeSessionId === payload.sessionId) {
      const partial = state.stream?.content ?? "";
      const reasoning = state.stream?.reasoning ?? "";
      set({
        messages: state.messages.map((message) =>
          message.id === payload.messageId
            ? { ...message, content: partial, reasoning: reasoning || null }
            : message,
        ),
        stream: null,
        status: "idle",
        error: payload.message,
      });
    }
    void get().refreshSessions();
  },
}));
