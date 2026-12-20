import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { MissionDetail, MissionSummary } from "@glm/shared";
import { useMissionsStore } from "./missions";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

const cost = {
  totalUsd: 0.12,
  workerUsd: 0.08,
  plannerUsd: 0.02,
  verifierUsd: 0.02,
  replanUsd: 0,
  otherUsd: 0,
  promptTokens: 1200,
  evalTokens: 300,
  subagentRuns: 1,
  orchestrationCalls: 2,
};

function summary(overrides: Partial<MissionSummary> = {}): MissionSummary {
  return {
    id: "mission-1",
    goal: "Corriger le bug",
    status: "done",
    createdAt: 1,
    updatedAt: 2,
    finishedAt: 2,
    tasksDone: 1,
    tasksTotal: 1,
    tasksFailed: 0,
    tasksReplaced: 0,
    verificationPassed: true,
    cost,
    error: null,
    ...overrides,
  };
}

function detail(overrides: Partial<MissionDetail> = {}): MissionDetail {
  return {
    id: "mission-1",
    parentSession: "session-1",
    repo: "/repo",
    providerId: "provider",
    model: "model",
    goal: "Corriger le bug",
    acceptance: "tests verts",
    verifyCommand: "pnpm test",
    status: "done",
    createdAt: 1,
    updatedAt: 2,
    finishedAt: 2,
    durationMs: 1000,
    baseCommit: "abc",
    integrationWorktree: "/worktree",
    integrationBranch: "glm/mission",
    integrationCommit: "def",
    integrationDiff: "diff",
    tasks: [],
    testReport: {
      command: "pnpm test",
      success: true,
      exitCode: 0,
      output: "ok",
      durationMs: 100,
    },
    verification: {
      passed: true,
      summary: "ok",
      findings: [],
      missing: [],
    },
    report: "rapport",
    error: null,
    replans: 0,
    cost,
    ...overrides,
  };
}

beforeEach(() => {
  useMissionsStore.setState({
    missions: [],
    selectedId: null,
    detail: null,
    loading: false,
    detailLoading: false,
    error: null,
  });
  vi.mocked(invoke).mockReset();
});

afterEach(() => {
  vi.clearAllMocks();
});

describe("useMissionsStore", () => {
  it("charge les missions et le détail de la première", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "missions_list") return [summary()];
      if (command === "mission_detail") return detail();
      return null;
    });
    await useMissionsStore.getState().load();
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("missions_list");
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("mission_detail", {
      id: "mission-1",
    });
    expect(useMissionsStore.getState().selectedId).toBe("mission-1");
    expect(useMissionsStore.getState().detail?.report).toBe("rapport");
  });

  it("gère une liste vide et les erreurs", async () => {
    vi.mocked(invoke).mockResolvedValueOnce([]);
    await useMissionsStore.getState().load();
    expect(useMissionsStore.getState().missions).toEqual([]);
    expect(useMissionsStore.getState().detail).toBeNull();
    vi.mocked(invoke).mockRejectedValueOnce("backend indisponible");
    await useMissionsStore.getState().load();
    expect(useMissionsStore.getState().error).toBe("backend indisponible");
  });
});
