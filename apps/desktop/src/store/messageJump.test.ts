import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { useChatStore } from "./chat";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

const MESSAGE = {
  id: "m2",
  sessionId: "s2",
  role: "assistant",
  content: "message ciblé",
  reasoning: null,
  model: null,
  tokensIn: null,
  tokensOut: null,
  providerId: null,
  costUsd: null,
  createdAt: 2,
  seq: 2,
  skills: [],
};

beforeEach(() => {
  vi.mocked(invoke).mockReset();
  useChatStore.setState({
    sessions: [
      {
        id: "s1",
        title: "Session 1",
        model: "m",
        botId: "glm",
        createdAt: 1,
        updatedAt: 1,
      },
      {
        id: "s2",
        title: "Session 2",
        model: "m",
        botId: "glm",
        createdAt: 2,
        updatedAt: 2,
      },
    ],
    activeSessionId: "s1",
    messages: [],
    pendingMessage: null,
    bots: [],
    providers: [],
    models: [],
    status: "idle",
    error: null,
    stream: null,
  });
});

describe("useChatStore — navigation vers un message", () => {
  it("ouvre la session cible et mémorise le message à révéler", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "list_messages") return [MESSAGE];
      if (command === "session_injected_memories") return [];
      if (command === "message_rag_sources") return [];
      return [];
    });
    await useChatStore.getState().jumpToMessage("s2", "m2");
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("list_messages", { sessionId: "s2" });
    expect(useChatStore.getState().activeSessionId).toBe("s2");
    expect(useChatStore.getState().messages[0].id).toBe("m2");
    expect(useChatStore.getState().pendingMessage).toMatchObject({
      sessionId: "s2",
      messageId: "m2",
    });
    useChatStore.getState().clearPendingMessage();
    expect(useChatStore.getState().pendingMessage).toBeNull();
  });
});
