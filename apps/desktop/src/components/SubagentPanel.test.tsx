import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { SubagentView } from "@glm/shared";
import { SubagentPanel } from "./SubagentPanel";
import { useAppStore } from "../store/app";
import { useSubagentsStore } from "../store/subagents";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => true),
  isTauri: () => true,
}));

function view(overrides: Partial<SubagentView> = {}): SubagentView {
  return {
    id: "a1",
    parentSession: "s1",
    task: "Approche A",
    worktree: "/tmp/wt/approche-a",
    branch: "feature-a",
    profileId: null,
    profileName: null,
    status: "running",
    reasoning: "Je réfléchis à A.",
    output: "Travail en cours",
    logs: [
      {
        name: "read_file",
        status: "done",
        security: "safe",
        result: "README",
      },
    ],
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
  useAppStore.setState({ locale: "fr" });
  useSubagentsStore.setState({ views: [view()], error: null });
  vi.mocked(invoke).mockClear();
});

afterEach(() => cleanup());

describe("SubagentPanel", () => {
  it("affiche les cartes et déplie raisonnement + logs", () => {
    render(<SubagentPanel />);
    expect(screen.getByText("Approche A")).toBeTruthy();
    expect(screen.getByText("En cours")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Approche A/ }));
    expect(screen.getByText("Raisonnement")).toBeTruthy();
    expect(screen.getByText("Logs d'outils")).toBeTruthy();
    expect(screen.getByText("read_file")).toBeTruthy();
    expect(screen.getByText("Je réfléchis à A.")).toBeTruthy();
  });

  it("arrête un sous-agent sans toucher au reste", () => {
    render(<SubagentPanel />);
    fireEvent.click(screen.getByRole("button", { name: "Arrêter" }));
    expect(useSubagentsStore.getState().views).toHaveLength(1);
  });
});
