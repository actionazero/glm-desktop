import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import type { ChatMessage } from "@glm/shared";
import { MessageItem } from "./MessageItem";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";

const message: ChatMessage = {
  id: "msg-1",
  sessionId: "session-1",
  role: "user",
  content: "Fais une revue de sécurité de ce fichier.",
  reasoning: null,
  model: "qwen3:8b",
  tokensIn: null,
  tokensOut: null,
  providerId: "unsloth-local",
  costUsd: null,
  createdAt: 1_700_000_000_000,
  seq: 1,
  skills: [
    {
      id: "revue-securite",
      name: "Revue de sécurité",
      description: "Audite un extrait contre OWASP",
      content: "# Revue de sécurité\n\n1. Cartographier les entrées.",
      score: 0.86,
    },
  ],
};

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useChatStore.setState({ status: "idle", toolCalls: [], voice: null });
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("MessageItem — compétences", () => {
  it("affiche la barre de source d'un connecteur utilisé", () => {
    useChatStore.setState({
      status: "idle",
      voice: null,
      toolCalls: [
        {
          id: "call-1",
          messageId: "assistant-1",
          name: "connection_github_read_issues",
          arguments: "{}",
          result: "[]",
          status: "done",
          durationMs: 12,
          autoApproved: false,
          security: null,
          createdAt: 1_700_000_000_000,
        },
      ],
    });
    render(
      <MessageItem
        message={{
          ...message,
          id: "assistant-1",
          role: "assistant",
          content: "Voici les issues.",
          skills: [],
        }}
      />,
    );
    expect(screen.getByText(/Source : GitHub/)).toBeTruthy();
  });

  it("affiche le badge de sécurité d'une commande terminal", () => {
    useChatStore.setState({
      status: "idle",
      voice: null,
      toolCalls: [
        {
          id: "call-sec",
          messageId: "assistant-sec",
          name: "run_command",
          arguments: "{}",
          result: "ok",
          status: "done",
          durationMs: 3,
          autoApproved: false,
          security: "destructive",
          createdAt: 1_700_000_000_000,
        },
      ],
    });
    render(
      <MessageItem
        message={{
          ...message,
          id: "assistant-sec",
          role: "assistant",
          content: "Commande exécutée.",
          skills: [],
        }}
      />,
    );
    expect(screen.getByText("DESTRUCTIVE")).toBeTruthy();
  });

  it("affiche le badge auto d'un outil auto-approuvé", () => {
    useChatStore.setState({
      status: "idle",
      voice: null,
      toolCalls: [
        {
          id: "call-2",
          messageId: "assistant-2",
          name: "web_search",
          arguments: "{}",
          result: "[]",
          status: "done",
          durationMs: 8,
          autoApproved: true,
          security: null,
          createdAt: 1_700_000_000_000,
        },
      ],
    });
    render(
      <MessageItem
        message={{
          ...message,
          id: "assistant-2",
          role: "assistant",
          content: "Résultats de recherche.",
          skills: [],
        }}
      />,
    );
    expect(screen.getByText("auto")).toBeTruthy();
  });

  it("affiche la pill, le score et le corps injecté", () => {
    render(<MessageItem message={message} />);
    expect(screen.getByText(/Compétence : Revue de sécurité/)).toBeTruthy();
    expect(screen.getByText(/pertinence 86 %/)).toBeTruthy();
    expect(screen.getByText("Méthodologie injectée")).toBeTruthy();
    expect(screen.getByText(/Cartographier les entrées/)).toBeTruthy();
  });
});
