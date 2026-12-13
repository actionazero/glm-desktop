import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SubagentView } from "@glm/shared";
import { useSubagentsStore } from "./subagents";
import { invoke } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => true),
  isTauri: () => true,
}));

function view(overrides: Partial<SubagentView> = {}): SubagentView {
  return {
    id: "a1",
    parentSession: "s1",
    task: "Approche A",
    worktree: "/tmp/wt/a",
    branch: "glm/a",
    profileId: null,
    profileName: null,
    status: "running",
    reasoning: "",
    output: "",
    logs: [],
    report: "",
    diff: "",
    filesChanged: 0,
    insertions: 0,
    deletions: 0,
    error: null,
    createdAt: 1,
    updatedAt: 1,
    ...overrides,
  };
}

beforeEach(() => {
  useSubagentsStore.setState({ views: [], error: null });
  vi.mocked(invoke).mockClear();
});

describe("sous-agents", () => {
  it("ajoute puis met à jour un sous-agent", () => {
    useSubagentsStore.getState().apply(view());
    useSubagentsStore.getState().apply(view({ status: "done", report: "ok" }));
    expect(useSubagentsStore.getState().views).toHaveLength(1);
    expect(useSubagentsStore.getState().views[0].status).toBe("done");
  });

  it("arrête un sous-agent via la commande dédiée", async () => {
    useSubagentsStore.getState().apply(view());
    await useSubagentsStore.getState().cancel("a1");
    expect(invoke).toHaveBeenCalledWith("subagent_cancel", { id: "a1" });
  });
});
