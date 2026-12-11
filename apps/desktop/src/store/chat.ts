import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import type {
  ChatErrorPayload,
  ChatMessage,
  DonePayload,
  GenerationOutcome,
  OllamaModel,
  OllamaStatus,
  SendResult,
  Session,
  TokenPayload,
} from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";

export interface StreamState {
  sessionId: string;
  messageId: string;
  content: string;
  reasoning: string;
  active: boolean;
}

export type ChatStatus = "idle" | "loading" | "streaming";

interface ChatState {
  ready: boolean;
  sessions: Session[];
  activeSessionId: string | null;
  messages: ChatMessage[];
  stream: StreamState | null;
  status: ChatStatus;
  error: string | null;
  models: OllamaModel[];
  modelsLoading: boolean;
  modelsError: string | null;
  selectedModel: string | null;

  init: () => Promise<void>;
  refreshSessions: () => Promise<void>;
  refreshModels: () => Promise<void>;
  openSession: (id: string) => Promise<void>;
  newChat: () => Promise<void>;
  deleteSession: (id: string) => Promise<void>;
  renameSession: (id: string, title: string) => Promise<void>;
  send: (content: string) => Promise<void>;
  stop: () => Promise<void>;
  regenerate: (messageId: string) => Promise<void>;
  edit: (messageId: string, content: string) => Promise<void>;
  branch: (messageId: string) => Promise<void>;
  exportSession: (format: "md" | "html") => Promise<string | null>;
  setModel: (name: string) => void;
  setError: (message: string | null) => void;

  onToken: (payload: TokenPayload) => void;
  onThinking: (payload: TokenPayload) => void;
  onDone: (payload: DonePayload) => void;
  onError: (payload: ChatErrorPayload) => void;
}

const MODEL_STORAGE_KEY = "glm-desktop/selected-model";

const PREFERRED_MODELS = [
  "qwen3:8b",
  "qwen2.5-coder:7b",
  "qwen2.5:7b",
  "gemma3:4b",
  "qwen2.5:1.5b",
];

function pickModel(models: OllamaModel[], stored: string | null): string | null {
  if (stored && models.some((model) => model.name === stored)) return stored;
  for (const preferred of PREFERRED_MODELS) {
    const match = models.find(
      (model) => model.name === preferred || model.name.startsWith(`${preferred.split(":")[0]}:`),
    );
    if (match) return match.name;
  }
  return models[0]?.name ?? stored;
}

function readStoredModel(): string | null {
  try {
    return localStorage.getItem(MODEL_STORAGE_KEY);
  } catch {
    return null;
  }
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

// ---- Buffer de tokens (mise à jour au plus une fois par frame) -----------

let pendingContent = "";
let pendingThinking = "";
let pendingMessageId: string | null = null;
let frameId: number | null = null;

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
  if (frameId !== null) return;
  frameId = requestAnimationFrame(() => {
    frameId = null;
    applyPending();
  });
}

export function flushStreamBuffer() {
  if (frameId !== null) {
    cancelAnimationFrame(frameId);
    frameId = null;
  }
  applyPending();
}

// ---- Store ---------------------------------------------------------------

export const useChatStore = create<ChatState>()((set, get) => ({
  ready: false,
  sessions: [],
  activeSessionId: null,
  messages: [],
  stream: null,
  status: "idle",
  error: null,
  models: [],
  modelsLoading: false,
  modelsError: null,
  selectedModel: readStoredModel(),

  init: async () => {
    if (!inTauri()) {
      set({ ready: true, modelsError: "Backend Tauri non connecté (aperçu navigateur)." });
      return;
    }

    const [sessionsResult, modelsResult] = await Promise.allSettled([
      invoke<Session[]>("list_sessions"),
      invoke<OllamaStatus>("ollama_models"),
    ]);

    const sessions =
      sessionsResult.status === "fulfilled" ? sessionsResult.value : [];
    let models: OllamaModel[] = [];
    let modelsError: string | null = null;
    if (modelsResult.status === "fulfilled") {
      models = modelsResult.value.models;
      modelsError = modelsResult.value.error;
    } else {
      modelsError = errorMessage(modelsResult.reason);
    }

    const selected = pickModel(models, get().selectedModel);
    set({
      sessions,
      models,
      modelsError,
      selectedModel: selected,
      ready: true,
      error:
        sessionsResult.status === "rejected"
          ? errorMessage(sessionsResult.reason)
          : null,
    });

    const first = sessions[0];
    if (first) await get().openSession(first.id);
  },

  refreshSessions: async () => {
    if (!inTauri()) return;
    try {
      const sessions = await invoke<Session[]>("list_sessions");
      set({ sessions });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  refreshModels: async () => {
    if (!inTauri()) return;
    set({ modelsLoading: true, modelsError: null });
    try {
      const status = await invoke<OllamaStatus>("ollama_models");
      const selected = pickModel(status.models, get().selectedModel);
      set({
        models: status.models,
        modelsError: status.error,
        selectedModel: selected,
        modelsLoading: false,
      });
      if (selected) get().setModel(selected);
    } catch (error) {
      set({ modelsLoading: false, modelsError: errorMessage(error) });
    }
  },

  openSession: async (id) => {
    if (!inTauri()) return;
    set({ activeSessionId: id, status: "loading", error: null });
    try {
      const messages = await invoke<ChatMessage[]>("list_messages", { sessionId: id });
      if (get().activeSessionId !== id) return;
      set({ messages, stream: null, status: "idle" });
      const session = get().sessions.find((item) => item.id === id);
      if (session?.model) get().setModel(session.model);
    } catch (error) {
      set({ status: "idle", error: errorMessage(error) });
    }
  },

  newChat: async () => {
    if (!inTauri()) return;
    try {
      const model = get().selectedModel;
      const session = await invoke<Session>("create_session", { model });
      set((state) => ({
        sessions: [session, ...state.sessions],
        activeSessionId: session.id,
        messages: [],
        stream: null,
        status: "idle",
        error: null,
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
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
          set({ activeSessionId: null, messages: [], stream: null, status: "idle" });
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

  send: async (content) => {
    const text = content.trim();
    if (!text || get().status === "streaming") return;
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

    set({ status: "streaming", error: null });
    try {
      const result = await invoke<SendResult>("send_message", {
        sessionId,
        content: text,
        model,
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

  regenerate: async (messageId) => {
    const message = get().messages.find((item) => item.id === messageId);
    const model = get().selectedModel;
    if (!message || !model) return;
    set({ status: "streaming", error: null });
    try {
      const outcome = await invoke<GenerationOutcome>("regenerate", {
        sessionId: message.sessionId,
        messageId,
        model,
      });
      set((state) => ({
        sessions: [
          outcome.session,
          ...state.sessions.filter((item) => item.id !== outcome.session.id),
        ],
        messages: outcome.messages,
        stream: streamFromMessages(outcome.messages),
      }));
    } catch (error) {
      set({ status: "idle", error: errorMessage(error) });
    }
  },

  edit: async (messageId, content) => {
    const message = get().messages.find((item) => item.id === messageId);
    const model = get().selectedModel;
    const text = content.trim();
    if (!message || !model || !text) return;
    set({ status: "streaming", error: null });
    try {
      const outcome = await invoke<GenerationOutcome>("edit_message", {
        sessionId: message.sessionId,
        messageId,
        content: text,
        model,
      });
      set((state) => ({
        sessions: [
          outcome.session,
          ...state.sessions.filter((item) => item.id !== outcome.session.id),
        ],
        messages: outcome.messages,
        stream: streamFromMessages(outcome.messages),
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
            name: format === "md" ? "Markdown" : "HTML",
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

  setModel: (name) => {
    set({ selectedModel: name });
    try {
      localStorage.setItem(MODEL_STORAGE_KEY, name);
    } catch {
      // stockage indisponible : le modèle reste en mémoire
    }
  },

  setError: (message) => set({ error: message }),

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
            }
          : message,
      ),
      stream: null,
      status: "idle",
    });
    void get().refreshSessions();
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
