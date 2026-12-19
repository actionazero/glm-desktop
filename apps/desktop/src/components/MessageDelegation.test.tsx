import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import type { Bot, ChatMessage, SubagentView, ToolCallRecord } from "@glm/shared";
import { MessageItem } from "./MessageItem";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useSubagentsStore } from "../store/subagents";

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
    name: "delegate_to_bot",
    arguments: JSON.stringify({
      bot: "coder",
      task: "Implémente la page d'accueil responsive.",
    }),
    result: "Bot compagnon « Coder » (coder) lancé comme sous-agent sub-123 (statut queued).",
    status: "done",
    durationMs: 12,
    autoApproved: false,
    security: null,
    createdAt: 1,
    ...overrides,
  };
}

function subagent(overrides: Partial<SubagentView> = {}): SubagentView {
  return {
    id: "sub-123",
    parentSession: "session-1",
    task: "Implémente la page d'accueil responsive.",
    worktree: "/tmp",
    branch: "espace de travail",
    profileId: null,
    profileName: null,
    templateId: "bot:coder",
    templateName: "Coder",
    templateIcon: "coder",
    status: "done",
    reasoning: "",
    output: "",
    logs: [],
    report: "Page d'accueil implémentée et testée.",
    diff: "",
    filesChanged: 0,
    insertions: 0,
    deletions: 0,
    budgetUsed: 2,
    budgetTotal: 20,
    budgetExhausted: false,
    tokensIn: 100,
    tokensOut: 50,
    costUsd: 0.01,
    activeTool: null,
    error: null,
    createdAt: 1,
    updatedAt: 2,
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
  useSubagentsStore.setState({ views: [subagent()], error: null });
});

afterEach(() => cleanup());

describe("MessageItem — témoin de délégation aux bots Dots", () => {
  it("affiche une carte visible avec l'avatar, le bot, le statut et le rapport", () => {
    const { container } = render(<MessageItem message={MESSAGE} />);
    expect(screen.getByText("Bots Dots mobilisés · 1")).toBeTruthy();
    expect(screen.getByText("Délégation à Coder")).toBeTruthy();
    expect(screen.getByText("Terminé")).toBeTruthy();
    expect(screen.getByText("Implémente la page d'accueil responsive.")).toBeTruthy();
    expect(screen.getByText("Rapport final du bot")).toBeTruthy();
    expect(screen.getByText("Page d'accueil implémentée et testée.")).toBeTruthy();
    expect(container.querySelector('.message-delegation .dot[data-seed="coder"]')).toBeTruthy();
  });

  it("suit le statut en direct du sous-agent (en cours)", () => {
    useSubagentsStore.setState({
      views: [subagent({ status: "running", report: "" })],
      error: null,
    });
    const { container } = render(<MessageItem message={MESSAGE} />);
    expect(screen.getByText("En cours")).toBeTruthy();
    expect(screen.queryByText("Rapport final du bot")).toBeNull();
    expect(container.querySelector(".message-delegation.is-running")).toBeTruthy();
  });

  it("n'affiche aucune carte sans appel delegate_to_bot", () => {
    useChatStore.setState({ toolCalls: [] });
    render(<MessageItem message={MESSAGE} />);
    expect(screen.queryByText(/Bots Dots mobilisés/)).toBeNull();
  });
});
