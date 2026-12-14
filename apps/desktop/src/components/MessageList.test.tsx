import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { createRef } from "react";
import { render } from "@testing-library/react";
import type { ChatMessage } from "@glm/shared";
import { MessageList } from "./MessageList";
import { useChatStore } from "../store/chat";

const MESSAGE_COUNT = 500;

function messages(count: number): ChatMessage[] {
  return Array.from({ length: count }, (_, index) => ({
    id: `message-${index}`,
    sessionId: "session-perf",
    role: index % 2 === 0 ? "user" : "assistant",
    content: `Message ${index} — contenu de test pour la virtualisation.`,
    reasoning: null,
    model: "qwen2.5:1.5b",
    tokensIn: null,
    tokensOut: null,
    providerId: "unsloth-local",
    costUsd: null,
    createdAt: 1_700_000_000_000 + index,
    seq: index,
  }));
}

describe("MessageList (M8)", () => {
  beforeAll(() => {
    Object.defineProperty(globalThis, "ResizeObserver", {
      configurable: true,
      value: class {
        callback: (entries: unknown[]) => void;
        constructor(callback: (entries: unknown[]) => void) {
          this.callback = callback;
        }
        observe(target: Element) {
          this.callback([
            {
              target,
              contentRect: { width: 800, height: 600, top: 0, left: 0 },
              borderBoxSize: [{ inlineSize: 800, blockSize: 600 }],
            },
          ]);
        }
        unobserve() {}
        disconnect() {}
      },
    });
  });

  afterAll(() => {
    useChatStore.setState({ messages: [], stream: null, activeBot: null });
  });

  it("ne monte que les messages proches du viewport sur 500 messages", () => {
    useChatStore.setState({
      messages: messages(MESSAGE_COUNT),
      stream: null,
      activeBot: null,
      status: "idle",
      toolCalls: [],
    });

    const scroll = document.createElement("div");
    scroll.style.height = "600px";
    scroll.style.overflow = "auto";
    document.body.appendChild(scroll);
    Object.defineProperty(scroll, "clientHeight", { value: 600 });
    Object.defineProperty(scroll, "scrollHeight", { value: 120_000 });

    const ref = createRef<HTMLDivElement>();
    (ref as { current: HTMLDivElement | null }).current = scroll;

    const { container } = render(<MessageList scrollRef={ref} />);
    const rows = container.querySelectorAll(".message-row");
    expect(rows.length).toBeGreaterThan(0);
    expect(rows.length).toBeLessThan(40);
    expect(rows.length).toBeLessThan(MESSAGE_COUNT);

    scroll.remove();
    document.body.innerHTML = "";
  });
});
