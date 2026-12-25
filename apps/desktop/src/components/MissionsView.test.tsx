import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { MissionDetail } from "@glm/shared";
import { DetailView, MissionsView } from "./MissionsView";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useMissionsStore } from "../store/missions";
import { useWorkspaceStore } from "../store/workspace";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (command: string) => (command === "missions_list" ? [] : null)),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    view: "missions",
    pendingComposerDraft: null,
    firstMissionGuideDismissed: false,
  });
  useChatStore.setState({ selectedModel: "gemma4:e2b" });
  useWorkspaceStore.setState({ workingDir: "/home/azero/Work" });
  useMissionsStore.setState({
    missions: [],
    selectedId: null,
    detail: null,
    loading: false,
    detailLoading: false,
    error: null,
  });
});

afterEach(cleanup);

describe("MissionsView", () => {
  it("affiche l'onboarding quand aucune mission n'existe", async () => {
    render(<MissionsView />);
    await waitFor(() => expect(screen.getByText("Lance ta première mission interne")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: /Corriger un bug/ }));
    expect(useAppStore.getState().view).toBe("chat");
    expect(useAppStore.getState().pendingComposerDraft).toContain("run_mission");
  });

  it("masque le guide et retombe sur le message vide", async () => {
    render(<MissionsView />);
    await waitFor(() => expect(screen.getByText("Lance ta première mission interne")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: /Masquer/ }));
    expect(screen.queryByText("Lance ta première mission interne")).toBeNull();
    expect(
      screen.getByText(
        "Aucune mission interne pour l'instant. Demande une mission complexe à l'agent ou utilise `run_mission`.",
      ),
    ).toBeTruthy();
  });
});

function lessonDetail(): MissionDetail {
  return {
    id: "mission-1",
    parentSession: "session-1",
    repo: "/repo/lessons",
    providerId: "provider",
    model: "model",
    goal: "Corriger le bug",
    acceptance: "tests verts",
    verifyCommand: "cargo test",
    status: "done",
    createdAt: 1,
    updatedAt: 2,
    finishedAt: 2,
    durationMs: 1000,
    baseCommit: "abc",
    integrationWorktree: "/worktree",
    integrationBranch: "glm/mission",
    integrationCommit: "def",
    integrationDiff: null,
    tasks: [],
    testReport: null,
    verification: null,
    report: null,
    error: null,
    replans: 0,
    cost: {
      totalUsd: 0,
      workerUsd: 0,
      plannerUsd: 0,
      verifierUsd: 0,
      replanUsd: 0,
      otherUsd: 0,
      promptTokens: 0,
      evalTokens: 0,
      subagentRuns: 0,
      orchestrationCalls: 0,
    },
  };
}

describe("DetailView — leçons de mission", () => {
  it("modifie et supprime une leçon avec confirmation", async () => {
    const calls: Array<{ command: string; args: unknown }> = [];
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      calls.push({ command, args });
      if (command === "mission_lessons_list") {
        return [
          {
            id: 7,
            repo: "/repo/lessons",
            signature: "cargo test|echec",
            lesson: "Leçon initiale sur les migrations SQL.",
            sourceMission: "mission-1",
            createdAt: 1,
          },
        ];
      }
      return true;
    });
    render(<DetailView detail={lessonDetail()} />);
    await waitFor(() =>
      expect(screen.getByText("Leçon initiale sur les migrations SQL.")).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole("button", { name: "Modifier la leçon" }));
    const editor = screen.getByRole("textbox", { name: "Texte de la leçon" });
    fireEvent.change(editor, { target: { value: "Leçon corrigée à la main." } });
    fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
    await waitFor(() => expect(screen.getByText("Leçon corrigée à la main.")).toBeTruthy());
    expect(calls).toContainEqual({
      command: "mission_lesson_update",
      args: { id: 7, lesson: "Leçon corrigée à la main." },
    });

    fireEvent.click(screen.getByRole("button", { name: "Supprimer la leçon" }));
    const confirmButtons = screen.getAllByRole("button", { name: "Supprimer la leçon" });
    fireEvent.click(confirmButtons[confirmButtons.length - 1]);
    await waitFor(() => expect(screen.queryByText("Leçon corrigée à la main.")).toBeNull());
    expect(calls).toContainEqual({
      command: "mission_lesson_delete",
      args: { id: 7 },
    });
  });
});
