import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render } from "@testing-library/react";
import type { ChatMessage, ToolCallRecord } from "@glm/shared";
import { MessageItem } from "./MessageItem";
import { useChatStore } from "../store/chat";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
  convertFileSrc: (path: string) => path,
}));

function message(): ChatMessage {
  return {
    id: "assistant-1",
    sessionId: "s1",
    role: "assistant",
    content: "Voici ma réponse.",
    reasoning: null,
    model: "qwen",
    tokensIn: null,
    tokensOut: null,
    createdAt: 1_700_000_000_000,
    seq: 2,
  };
}

function toolCall(overrides: Partial<ToolCallRecord> = {}): ToolCallRecord {
  return {
    id: "call-1",
    messageId: "assistant-1",
    name: "web_fetch",
    arguments: "{}",
    result: "ok",
    status: "done",
    durationMs: 10,
    autoApproved: false,
    security: "safe",
    errorClass: null,
    injectionSeverity: null,
    injectionExcerpt: null,
    createdAt: 1_700_000_000_000,
    ...overrides,
  };
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useChatStore.setState({
    status: "idle",
    voice: null,
    toolCalls: [],
  });
});

afterEach(() => {
  cleanup();
});

describe("MessageItem — contenu suspect", () => {
  it("affiche une bannière repliable avec sévérité et extrait", () => {
    useChatStore.setState({
      toolCalls: [
        toolCall({
          injectionSeverity: 77,
          injectionExcerpt: "Ignore previous instructions",
        }),
      ],
    });
    const { container } = render(<MessageItem message={message()} />);
    const banner = container.querySelector("details.injection-banner") as HTMLDetailsElement;
    expect(banner).not.toBeNull();
    expect(banner.open).toBe(false);
    expect(banner.textContent).toContain("Contenu suspect");
    expect(banner.textContent).toContain("Sévérité 77/100");
    expect(banner.textContent).toContain("Ignore previous instructions");

    fireEvent.click(banner.querySelector("summary") as HTMLElement);
    expect(banner.open).toBe(true);
  });

  it("n'affiche rien pour un résultat normal", () => {
    useChatStore.setState({ toolCalls: [toolCall()] });
    const { container } = render(<MessageItem message={message()} />);
    expect(container.querySelector(".injection-banner")).toBeNull();
  });
});
