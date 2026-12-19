import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { AgentRun, SubagentView } from "@glm/shared";
import { FleetView } from "./FleetView";
import { SubagentPanel } from "./SubagentPanel";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useFleetStore } from "../store/fleet";
import { useStudioStore } from "../store/studio";
import { useSubagentsStore } from "../store/subagents";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

const RUN: AgentRun = {
  id: "run-1",
  repo: "/tmp/projet",
  agent: "opencode",
  task: "Ajoute le Studio",
  worktree: "/tmp/projet-wt",
  branch: "glm/studio",
  mode: "worktree",
  status: "done",
  exitCode: 0,
  output: "terminé",
  diff: "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-avant\n+apres\n",
  filesChanged: 1,
  insertions: 1,
  deletions: 1,
  providerId: null,
  providerName: null,
  model: null,
  createdAt: 1,
  updatedAt: 2,
};

const SUBAGENT: SubagentView = {
  id: "sub-1",
  parentSession: "session",
  task: "Refactorise le diff",
  worktree: "/tmp/projet-wt",
  branch: "glm/sub",
  profileId: null,
  profileName: null,
  templateId: "relecteur-code",
  templateName: "Relecteur de code",
  templateIcon: "eye",
  budgetUsed: 3,
  budgetTotal: 12,
  budgetExhausted: false,
  tokensIn: 0,
  tokensOut: 0,
  costUsd: 0,
  activeTool: null,
  status: "done",
  reasoning: "",
  output: "ok",
  logs: [],
  report: "rapport",
  diff: "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -1 +1 @@\n-un\n+deux\n",
  filesChanged: 1,
  insertions: 1,
  deletions: 1,
  error: null,
  createdAt: 1,
  updatedAt: 2,
};

beforeEach(() => {
  useAppStore.setState({ locale: "fr", view: "fleet" });
  useChatStore.setState({ activeSessionId: "session" });
  useFleetStore.setState({ agents: [], runs: [], error: null, loading: false });
  useSubagentsStore.setState({ views: [], error: null });
  useStudioStore.setState({ diff: null, tab: "files" });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "detect_agents") return [];
    if (command === "list_agent_runs") return [RUN];
    if (command === "subagents_list") return [];
    return null;
  });
});

afterEach(() => {
  cleanup();
});

describe("ouverture des diffs de flotte", () => {
  it("ouvre le diff d'un run dans le Studio", async () => {
    render(<FleetView />);
    await screen.findByText("Ajoute le Studio");
    fireEvent.click(screen.getByRole("button", { name: "Diff" }));
    await waitFor(() => expect(useAppStore.getState().view).toBe("studio"));
    const state = useStudioStore.getState();
    expect(state.tab).toBe("diff");
    expect(state.diff?.source).toBe("fleet");
    expect(state.diff?.readOnly).toBe(true);
    expect(state.diff?.text).toContain("+apres");
    expect(state.diff?.title).toContain("opencode");
  });
});

describe("ouverture des diffs de sous-agents", () => {
  it("ouvre le diff d'un sous-agent dans le Studio", async () => {
    useSubagentsStore.setState({ views: [SUBAGENT], error: null });
    render(<SubagentPanel />);
    fireEvent.click(screen.getByRole("button", { name: "Terminés (1)" }));
    fireEvent.click(screen.getByRole("button", { name: /Refactorise le diff/ }));
    fireEvent.click(await screen.findByRole("button", { name: /Ouvrir dans le Studio/ }));
    await waitFor(() => expect(useAppStore.getState().view).toBe("studio"));
    const state = useStudioStore.getState();
    expect(state.tab).toBe("diff");
    expect(state.diff?.source).toBe("subagent");
    expect(state.diff?.readOnly).toBe(true);
    expect(state.diff?.text).toContain("+deux");
  });
});
