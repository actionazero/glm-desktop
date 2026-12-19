import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useChatStore, flushStreamBuffer } from "./chat";

function streamState() {
  return {
    sessionId: "s1",
    messageId: "m1",
    content: "",
    reasoning: "",
    active: true,
  };
}

beforeEach(() => {
  vi.useFakeTimers();
  flushStreamBuffer();
  useChatStore.setState({
    activeSessionId: "s1",
    messages: [
      {
        id: "m1",
        sessionId: "s1",
        role: "assistant",
        content: "",
        reasoning: null,
        model: "test",
        tokensIn: null,
        tokensOut: null,
        createdAt: 1,
        seq: 1,
      },
    ],
    stream: streamState(),
    status: "streaming",
    error: null,
  });
});

afterEach(() => {
  flushStreamBuffer();
  vi.useRealTimers();
});

describe("buffer de streaming", () => {
  it("coalesce les tokens à 100 ms pour limiter les rendus Markdown", () => {
    const store = useChatStore.getState();
    store.onToken({ sessionId: "s1", messageId: "m1", delta: "Bon" });
    store.onToken({ sessionId: "s1", messageId: "m1", delta: "jour" });
    expect(useChatStore.getState().stream?.content).toBe("");

    vi.advanceTimersByTime(99);
    expect(useChatStore.getState().stream?.content).toBe("");

    vi.advanceTimersByTime(1);
    expect(useChatStore.getState().stream?.content).toBe("Bonjour");
  });

  it("ralentit les mises à jour au-delà de 4 000 caractères", () => {
    useChatStore.setState({
      stream: { ...streamState(), content: "x".repeat(4_001) },
    });
    useChatStore.getState().onToken({ sessionId: "s1", messageId: "m1", delta: "Suite" });
    vi.advanceTimersByTime(100);
    expect(useChatStore.getState().stream?.content.endsWith("Suite")).toBe(false);
    vi.advanceTimersByTime(150);
    expect(useChatStore.getState().stream?.content.endsWith("Suite")).toBe(true);
  });

  it("flush immédiatement le tampon en cas d'erreur ou de fin", () => {
    useChatStore.getState().onToken({ sessionId: "s1", messageId: "m1", delta: "Partiel" });
    useChatStore.getState().onError({
      sessionId: "s1",
      messageId: "m1",
      message: "échec",
    });
    expect(useChatStore.getState().stream).toBeNull();
    expect(useChatStore.getState().messages[0]?.content).toBe("Partiel");
  });
});
