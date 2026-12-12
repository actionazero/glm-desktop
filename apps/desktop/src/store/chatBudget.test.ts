import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AgentBudget, AgentCheckpoint } from "@glm/shared";
import { invoke } from "@tauri-apps/api/core";
import { useChatStore } from "./chat";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => []),
  isTauri: () => true,
}));

function budget(overrides: Partial<AgentBudget> = {}): AgentBudget {
  return {
    sessionId: "s1",
    messageId: "m1",
    used: 12,
    total: 30,
    mode: "research",
    exhausted: false,
    checkpoint: null,
    ...overrides,
  };
}

beforeEach(() => {
  useChatStore.setState({
    activeSessionId: "s1",
    budget: null,
    status: "streaming",
  });
});

function checkpoint(): AgentCheckpoint {
  return {
    id: "c1",
    sessionId: "s1",
    messageId: "m1",
    repo: "/tmp/repo",
    commit: "abcdef1234567890",
    short: "abcdef1",
    createdAt: 1,
    rolledBack: false,
  };
}

describe("budget d'exécution", () => {
  it("enregistre le budget de la session active", () => {
    useChatStore.getState().onBudget(budget());
    expect(useChatStore.getState().budget?.used).toBe(12);
    expect(useChatStore.getState().budget?.total).toBe(30);
  });

  it("reprend l'exécution depuis le checkpoint", async () => {
    useChatStore.setState({
      budget: budget({ exhausted: true, checkpoint: "Bilan et prochaine étape." }),
      selectedModel: "deepseek-flash",
      selectedProviderId: "deepseek",
      status: "idle",
    });
    vi.mocked(invoke).mockResolvedValueOnce({
      session: {
        id: "s1",
        title: "test",
        model: "deepseek-flash",
        botId: "glm",
        createdAt: 1,
        updatedAt: 1,
      },
      messages: [],
    });
    await useChatStore.getState().resume();
    expect(invoke).toHaveBeenCalledWith(
      "resume_generation",
      expect.objectContaining({ sessionId: "s1", messageId: "m1" }),
    );
    expect(useChatStore.getState().budget?.exhausted).toBe(false);
  });

  it("enregistre un checkpoint et le restaure", async () => {
    useChatStore.getState().onCheckpoint(checkpoint());
    expect(useChatStore.getState().checkpoint?.short).toBe("abcdef1");
    vi.mocked(invoke).mockResolvedValueOnce("Rollback effectué");
    await useChatStore.getState().rollbackCheckpoint();
    expect(invoke).toHaveBeenCalledWith("checkpoint_rollback", {
      sessionId: "s1",
    });
    expect(useChatStore.getState().checkpoint?.rolledBack).toBe(true);
  });

  it("ignore le budget d'une autre session", () => {
    useChatStore.getState().onBudget(budget({ sessionId: "s2" }));
    expect(useChatStore.getState().budget).toBeNull();
  });
});
