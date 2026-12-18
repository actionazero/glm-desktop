import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ChatMessage, VoiceSessionStatus } from "@glm/shared";
import { MessageItem } from "./MessageItem";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useVoiceStore } from "../store/voice";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
  isTauri: () => true,
  convertFileSrc: (path: string) => path,
}));

const MESSAGE: ChatMessage = {
  id: "assistant-speak",
  sessionId: "s1",
  role: "assistant",
  content: "Voici une réponse à lire.",
  reasoning: null,
  model: "qwen",
  tokensIn: null,
  tokensOut: null,
  createdAt: 1_700_000_000_000,
  seq: 2,
};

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

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useChatStore.setState({
    status: "idle",
    voice: {
      stt: null,
      tts: "/usr/bin/piper",
      recorder: null,
      sttReady: false,
      ttsReady: true,
    },
    toolCalls: [],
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
    speakingMessageId: null,
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "voice_speak_stop") return status();
    return undefined;
  });
});

afterEach(() => cleanup());

describe("MessageItem — lecture vocale à bascule", () => {
  it("active puis arrête la lecture du message avec le même bouton", async () => {
    render(<MessageItem message={MESSAGE} />);
    const start = screen.getByRole("button", { name: "Lire à voix haute" });
    expect(start.getAttribute("aria-pressed")).toBe("false");

    fireEvent.click(start);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("voice_speak_text", {
        text: MESSAGE.content,
        voiceId: null,
      }),
    );
    const stop = await screen.findByRole("button", { name: "Arrêter la lecture" });
    expect(stop.getAttribute("aria-pressed")).toBe("true");
    expect(stop.classList.contains("is-active")).toBe(true);

    fireEvent.click(stop);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("voice_speak_stop"));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Lire à voix haute" })).toBeTruthy(),
    );
    expect(useVoiceStore.getState().speakingMessageId).toBeNull();
  });

  it("suit l'état backend : la fin de lecture réinitialise le bouton", async () => {
    render(<MessageItem message={MESSAGE} />);
    fireEvent.click(screen.getByRole("button", { name: "Lire à voix haute" }));
    await screen.findByRole("button", { name: "Arrêter la lecture" });
    useVoiceStore.getState().onState({
      state: "speaking",
      active: false,
      bargeIn: false,
      error: null,
    });
    expect(screen.getByRole("button", { name: "Arrêter la lecture" })).toBeTruthy();
    useVoiceStore.getState().onState({
      state: "idle",
      active: false,
      bargeIn: false,
      error: null,
    });
    expect(await screen.findByRole("button", { name: "Lire à voix haute" })).toBeTruthy();
  });
});
