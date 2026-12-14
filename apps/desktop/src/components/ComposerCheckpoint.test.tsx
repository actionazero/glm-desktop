import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { AgentCheckpoint } from "@glm/shared";
import { Composer } from "./Composer";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useWorkspaceStore } from "../store/workspace";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

function checkpoint(overrides: Partial<AgentCheckpoint> = {}): AgentCheckpoint {
  return {
    id: "ckp-1",
    sessionId: "sess-1",
    messageId: "msg-1",
    repo: "/home/azero/Work/glm-desktop",
    commit: "c5224700000000000000000000000000000000aa",
    short: "c522470",
    createdAt: 1,
    rolledBack: false,
    ...overrides,
  };
}

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    runtime: "tauri",
    enterToSend: true,
    effort: "medium",
  });
  useChatStore.setState({
    status: "idle",
    selectedModel: "qwen4:latest",
    models: [],
    modelsError: null,
    attachments: [],
    bots: [],
    voice: null,
    budget: null,
    checkpoint: null,
  });
  useWorkspaceStore.setState({ workingDir: "/home/azero/Work" });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("Composer et checkpoint", () => {
  it("affiche le checkpoint en badge compact dans la ligne méta, pas en barre pleine largeur", () => {
    useChatStore.setState({ checkpoint: checkpoint() });
    const { container } = render(<Composer />);

    expect(container.querySelector(".checkpoint-bar")).toBeNull();
    const badge = container.querySelector(".composer-checkpoint");
    expect(badge).not.toBeNull();
    expect(badge?.closest(".composer-meta")).not.toBeNull();
    expect(badge?.textContent).toContain("c522470");
  });

  it("restaure l'état depuis le badge", () => {
    useChatStore.setState({ checkpoint: checkpoint() });
    const { container } = render(<Composer />);
    const restore = container.querySelector(
      ".composer-checkpoint-restore",
    ) as HTMLButtonElement | null;
    expect(restore).not.toBeNull();
    fireEvent.click(restore as HTMLButtonElement);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith(
      "checkpoint_rollback",
      expect.objectContaining({ sessionId: "sess-1" }),
    );
  });

  it("masque le badge une fois l'état restauré", () => {
    useChatStore.setState({ checkpoint: checkpoint({ rolledBack: true }) });
    const { container } = render(<Composer />);
    expect(container.querySelector(".composer-checkpoint")).toBeNull();
    expect(container.querySelector(".checkpoint-bar")).toBeNull();
  });
});
