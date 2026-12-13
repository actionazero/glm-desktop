import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { VoiceSessionStatus } from "@glm/shared";
import { ConversationView } from "./ConversationView";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useVoiceStore } from "../store/voice";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

function status(overrides: Partial<VoiceSessionStatus> = {}): VoiceSessionStatus {
  return {
    active: false,
    state: "idle",
    level: 0,
    speaking: false,
    pending: 0,
    transcript: null,
    error: null,
    ...overrides,
  };
}

let backendStatus = status();

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    view: "conversation",
    settingsSection: "general",
  });
  useChatStore.setState({
    messages: [],
    stream: null,
    selectedModel: "qwen3:8b",
    voice: {
      stt: "/usr/bin/superwhisper",
      tts: "/home/me/.local/bin/piper",
      recorder: "/usr/bin/pw-record",
      sttReady: true,
      ttsReady: true,
    },
  });
  useVoiceStore.setState({
    active: false,
    mode: "idle",
    level: 0,
    pending: 0,
    speaking: false,
    transcript: null,
    turns: [],
    error: null,
    bargeInAt: null,
    speechMutedFor: null,
  });
  backendStatus = status();
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    switch (command) {
      case "voice_conversation_status":
        return backendStatus;
      case "voice_conversation_stop":
        return status();
      case "voice_conversation_start":
        backendStatus = status({ active: true, state: "listening" });
        return backendStatus;
      case "voice_interrupt":
        return status({ active: true, state: "listening" });
      default:
        return undefined;
    }
  });
});

afterEach(() => cleanup());

describe("Vue Conversation", () => {
  it("affiche l'état d'écoute et la transcription en direct", async () => {
    backendStatus = status({ active: true, state: "listening", level: 0.4 });
    useVoiceStore.setState({
      active: true,
      mode: "listening",
      level: 0.4,
      transcript: "Bonjour GLM, tu m'entends ?",
      turns: [
        {
          id: "turn-1",
          role: "user",
          text: "Bonjour GLM, tu m'entends ?",
          at: Date.now(),
        },
      ],
    });
    render(<ConversationView />);
    expect(await screen.findByText("Écoute")).toBeTruthy();
    expect(screen.getByText("Bonjour GLM, tu m'entends ?")).toBeTruthy();
    expect(screen.getByText("Arrêter la conversation")).toBeTruthy();
    expect(screen.getByText("40%")).toBeTruthy();
  });

  it("arrête la conversation depuis le bouton principal", async () => {
    backendStatus = status({ active: true, state: "listening" });
    useVoiceStore.setState({ active: true, mode: "listening" });
    render(<ConversationView />);
    fireEvent.click(
      screen.getByRole("button", { name: "Arrêter la conversation" }),
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("voice_conversation_stop"),
    );
    expect(useVoiceStore.getState().active).toBe(false);
  });

  it("démarre le mode depuis l'état inactif", async () => {
    render(<ConversationView />);
    fireEvent.click(
      screen.getByRole("button", { name: "Démarrer la conversation" }),
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("voice_conversation_start"),
    );
    expect(useVoiceStore.getState().active).toBe(true);
  });

  it("coupe la lecture Piper et coupe le message courant", async () => {
    backendStatus = status({ active: true, state: "speaking", speaking: true, pending: 2 });
    useChatStore.setState({
      stream: {
        sessionId: "s1",
        messageId: "m1",
        content: "Une réponse en cours de lecture.",
        reasoning: "",
        active: true,
      },
    });
    useVoiceStore.setState({
      active: true,
      mode: "speaking",
      speaking: true,
      pending: 2,
      transcript: "Raconte-moi une histoire.",
    });
    render(<ConversationView />);
    expect(await screen.findByText("Parole")).toBeTruthy();
    expect(screen.getByText("Lecture en cours · 2 phrase(s) en attente")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Couper la lecture" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("voice_interrupt"));
    expect(useVoiceStore.getState().speechMutedFor).toBe("m1");
    expect(useVoiceStore.getState().bargeInAt).not.toBeNull();
  });

  it("ouvre les réglages Voix", async () => {
    backendStatus = status({ active: true, state: "listening" });
    useVoiceStore.setState({ active: true, mode: "listening" });
    render(<ConversationView />);
    fireEvent.click(screen.getByRole("button", { name: "Réglages Voix" }));
    expect(useAppStore.getState().view).toBe("settings");
    expect(useAppStore.getState().settingsSection).toBe("voice");
  });

  it("affiche une erreur de démarrage sans casser la vue", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "voice_conversation_status") return status();
      if (command === "voice_conversation_start") {
        throw new Error("Aucun moteur de dictée prêt.");
      }
      return undefined;
    });
    render(<ConversationView />);
    fireEvent.click(
      screen.getByRole("button", { name: "Démarrer la conversation" }),
    );
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Aucun moteur de dictée prêt.");
    expect(useVoiceStore.getState().active).toBe(false);
  });
});
