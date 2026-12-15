import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { Bot, ChatMessage, Session } from "@glm/shared";
import { useAppStore } from "./app";
import { useChatStore } from "./chat";
import { attachVoiceStreaming, detachVoiceStreaming, useVoiceStore } from "./voice";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

const session: Session = {
  id: "s1",
  title: "Conversation",
  model: "qwen3:8b",
  botId: "glm",
  createdAt: 1,
  updatedAt: 1,
};

function message(role: "user" | "assistant", id: string): ChatMessage {
  return {
    id,
    sessionId: "s1",
    role,
    content: "",
    reasoning: null,
    model: null,
    tokensIn: null,
    tokensOut: null,
    createdAt: 1,
    seq: 1,
  };
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr", autoRead: false });
  useChatStore.setState({
    selectedModel: "qwen3:8b",
    selectedProviderId: "ollama-local",
    activeSessionId: "s1",
    messages: [],
    stream: null,
    status: "idle",
    sessions: [session],
    bots: [] as Bot[],
  });
  useVoiceStore.setState({
    active: true,
    mode: "listening",
    level: 0,
    pending: 0,
    speaking: false,
    transcript: null,
    turns: [],
    error: null,
    bargeInAt: null,
    speechMutedFor: null,
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "send_message") {
      return {
        session,
        userMessage: message("user", "m1"),
        assistantMessage: message("assistant", "m2"),
      };
    }
    return undefined;
  });
});

afterEach(() => {
  detachVoiceStreaming();
  vi.mocked(invoke).mockReset();
});

describe("store voix — mode conversation", () => {
  it("applique les événements d'état et de niveau", () => {
    useVoiceStore.getState().onState({
      state: "thinking",
      active: true,
      bargeIn: false,
      error: null,
    });
    useVoiceStore.getState().onLevel({ level: 0.42 });
    const state = useVoiceStore.getState();
    expect(state.mode).toBe("thinking");
    expect(state.active).toBe(true);
    expect(state.level).toBe(0.42);
  });

  it("ajoute la transcription au fil et l'envoie au chat", async () => {
    useVoiceStore.getState().onTranscript({
      text: "  Bonjour GLM  ",
      final: true,
      at: 1_700_000_000_000,
    });
    const state = useVoiceStore.getState();
    expect(state.transcript).toBe("Bonjour GLM");
    expect(state.turns).toHaveLength(1);
    expect(state.turns[0].text).toBe("Bonjour GLM");
    await vi.waitFor(() =>
      expect(invoke).toHaveBeenCalledWith(
        "send_message",
        expect.objectContaining({ content: "Bonjour GLM" }),
      ),
    );
  });

  it("ignore un segment vide", () => {
    useVoiceStore.getState().onTranscript({ text: "   ", final: true, at: 1 });
    expect(useVoiceStore.getState().turns).toHaveLength(0);
    expect(invoke).not.toHaveBeenCalled();
  });

  it("n'envoie rien au chat quand le mode est arrêté", () => {
    useVoiceStore.setState({ active: false });
    useVoiceStore.getState().onTranscript({
      text: "Segment manuel",
      final: true,
      at: 2,
    });
    expect(useVoiceStore.getState().transcript).toBe("Segment manuel");
    expect(invoke).not.toHaveBeenCalledWith(
      "send_message",
      expect.anything(),
    );
  });

  it("marque le message courant comme muet après un barge-in", () => {
    useChatStore.setState({
      stream: {
        sessionId: "s1",
        messageId: "m2",
        content: "Début de réponse",
        reasoning: "",
        active: true,
      },
    });
    useVoiceStore.getState().onState({
      state: "listening",
      active: true,
      bargeIn: true,
      error: null,
    });
    expect(useVoiceStore.getState().speechMutedFor).toBe("m2");
    expect(useVoiceStore.getState().bargeInAt).not.toBeNull();
  });

  it("arrête la génération en cours lors d'un barge-in", () => {
    useChatStore.setState({
      status: "streaming",
      stream: {
        sessionId: "s1",
        messageId: "m2",
        content: "Réponse en cours",
        reasoning: "",
        active: true,
      },
    });
    useVoiceStore.getState().onState({
      state: "listening",
      active: true,
      bargeIn: true,
      error: null,
    });
    expect(invoke).toHaveBeenCalledWith("stop_generation", { sessionId: "s1" });
    expect(useVoiceStore.getState().speechMutedFor).toBe("m2");
  });

  it("signale une réponse déjà en cours sans perdre la transcription", () => {
    useChatStore.setState({ status: "streaming" });
    useVoiceStore.getState().onTranscript({
      text: "Deuxième question",
      final: true,
      at: 3,
    });
    expect(useVoiceStore.getState().transcript).toBe("Deuxième question");
    expect(useVoiceStore.getState().error).toContain("déjà en cours");
    expect(invoke).not.toHaveBeenCalledWith(
      "send_message",
      expect.anything(),
    );
  });

  it("pousse les deltas de génération phrase par phrase en lecture auto", async () => {
    useAppStore.setState({ autoRead: true });
    useChatStore.setState({
      voice: {
        stt: "/usr/bin/superwhisper",
        tts: "/usr/local/bin/piper",
        recorder: "/usr/bin/pw-record",
        sttReady: true,
        ttsReady: true,
      },
      status: "streaming",
      stream: {
        sessionId: "s1",
        messageId: "m2",
        content: "",
        reasoning: "",
        active: true,
      },
    });
    attachVoiceStreaming();
    useChatStore.setState({
      stream: {
        sessionId: "s1",
        messageId: "m2",
        content: "Bonjour.",
        reasoning: "",
        active: true,
      },
    });
    await vi.waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("voice_speak_push", {
        delta: "Bonjour.",
        voiceId: null,
      }),
    );
    useChatStore.setState({
      stream: {
        sessionId: "s1",
        messageId: "m2",
        content: "Bonjour. Comment vas-tu ?",
        reasoning: "",
        active: true,
      },
    });
    await vi.waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("voice_speak_push", {
        delta: " Comment vas-tu ?",
        voiceId: null,
      }),
    );
  });

  it("ne pousse rien après un barge-in sur le message courant", async () => {
    useAppStore.setState({ autoRead: true });
    useChatStore.setState({
      voice: {
        stt: null,
        tts: "/usr/local/bin/piper",
        recorder: null,
        sttReady: false,
        ttsReady: true,
      },
      status: "streaming",
      stream: {
        sessionId: "s1",
        messageId: "m2",
        content: "Début.",
        reasoning: "",
        active: true,
      },
    });
    attachVoiceStreaming();
    useVoiceStore.setState({ speechMutedFor: "m2" });
    useChatStore.setState({
      stream: {
        sessionId: "s1",
        messageId: "m2",
        content: "Début. Suite de la réponse.",
        reasoning: "",
        active: true,
      },
    });
    // Laisse une frame au subscriber avant de vérifier l'absence d'appel.
    await new Promise((resolve) => setTimeout(resolve, 40));
    expect(invoke).not.toHaveBeenCalledWith("voice_speak_push", {
      delta: " Suite de la réponse.",
    });
  });

  it("démarre et arrête via les commandes Tauri", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "voice_conversation_start") {
        return {
          active: true,
          state: "listening",
          level: 0,
          speaking: false,
          pending: 0,
          transcript: null,
          error: null,
        };
      }
      if (command === "voice_conversation_stop") {
        return {
          active: false,
          state: "idle",
          level: 0,
          speaking: false,
          pending: 0,
          transcript: null,
          error: null,
        };
      }
      return undefined;
    });
    useVoiceStore.setState({ active: false, mode: "idle" });
    await useVoiceStore.getState().start();
    expect(useVoiceStore.getState().active).toBe(true);
    expect(useVoiceStore.getState().mode).toBe("listening");
    await useVoiceStore.getState().stop();
    expect(useVoiceStore.getState().active).toBe(false);
    expect(useVoiceStore.getState().mode).toBe("idle");
  });
});
