import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import type { Bot, ChatMessage, ToolCallRecord } from "@glm/shared";
import { MessageItem } from "./MessageItem";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
  convertFileSrc: (path: string) => path,
}));

const MESSAGE: ChatMessage = {
  id: "assistant-delegation",
  sessionId: "session-1",
  role: "assistant",
  content: "J'ai mobilisé les bots adaptés.",
  reasoning: null,
  model: "mock",
  tokensIn: null,
  tokensOut: null,
  createdAt: 1_700_000_000_000,
  seq: 2,
};

const CODER: Bot = {
  id: "coder",
  name: "Coder",
  persona: "Tu es Coder.",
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
};

function delegateCall(overrides: Partial<ToolCallRecord> = {}): ToolCallRecord {
  return {
    id: "call-delegate",
    messageId: MESSAGE.id,
    name: "consult_bot",
    arguments: JSON.stringify({
      bot: "coder",
      task: "Quelle structure pour la page d'accueil ?",
    }),
    result:
      "Consultation rapide de « Coder » (cloud-model) :\nPropose une grille responsive en CSS Grid.",
    status: "done",
    durationMs: 12,
    autoApproved: false,
    security: null,
    createdAt: 1,
    ...overrides,
  };
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useChatStore.setState({
    status: "idle",
    voice: null,
    toolCalls: [delegateCall()],
    bots: [CODER],
    ragSources: {},
  });
});

afterEach(() => cleanup());

describe("MessageItem — consultations rapides des rôles Dots", () => {
  it("affiche une carte visible avec l'avatar, le rôle, le statut et la réponse", () => {
    const { container } = render(<MessageItem message={MESSAGE} />);
    expect(screen.getByText("Consultations Dots · 1")).toBeTruthy();
    expect(screen.getByText("Consultation de Coder")).toBeTruthy();
    expect(screen.getByText("Terminé")).toBeTruthy();
    expect(screen.getByText("Quelle structure pour la page d'accueil ?")).toBeTruthy();
    expect(screen.getByText("Réponse du rôle")).toBeTruthy();
    expect(container.querySelector(".message-delegation-report pre")?.textContent).toContain(
      "Propose une grille responsive en CSS Grid",
    );
    expect(container.querySelector('.message-delegation .dot[data-seed="coder"]')).toBeTruthy();
  });

  it("signale une consultation en échec sans réponse", () => {
    useChatStore.setState({
      toolCalls: [
        delegateCall({
          status: "failed",
          result: "Consultation échouée : délai dépassé.",
        }),
      ],
    });
    const { container } = render(<MessageItem message={MESSAGE} />);
    expect(screen.getByText("Échec")).toBeTruthy();
    expect(screen.queryByText("Réponse du rôle")).toBeNull();
    expect(container.querySelector(".message-delegation.is-failed")).toBeTruthy();
  });

  it("n'affiche aucune carte sans appel consult_bot", () => {
    useChatStore.setState({ toolCalls: [] });
    render(<MessageItem message={MESSAGE} />);
    expect(screen.queryByText(/Consultations Dots/)).toBeNull();
  });
});
