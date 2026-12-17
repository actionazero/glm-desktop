import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { AgentRun, MergeProposal } from "@glm/shared";
import { MergeDialog } from "./MergeDialog";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

const RUN: AgentRun = {
  id: "run-1",
  repo: "/tmp/projet",
  agent: "opencode",
  task: "Ajoute le module",
  worktree: "/tmp/projet-wt",
  branch: "glm/run-1",
  mode: "worktree",
  status: "done",
  exitCode: 0,
  output: "ok",
  diff: "diff --git a/src/lib.rs b/src/lib.rs",
  filesChanged: 1,
  insertions: 2,
  deletions: 0,
  providerId: null,
  providerName: null,
  model: null,
  createdAt: 1,
  updatedAt: 2,
};

function proposal(overrides: Partial<MergeProposal> = {}): MergeProposal {
  return {
    base: "abc",
    branch: "glm/integration-1",
    worktree: "/tmp/integration",
    files: ["src/lib.rs"],
    conflicts: [],
    diff: "diff --git a/src/lib.rs b/src/lib.rs",
    tests: null,
    review: {
      summary: "Revue",
      model: "fake-model",
      error: null,
      findings: [
        {
          severity: "blocking",
          file: "src/lib.rs",
          line: 42,
          justification: "Risque de panique",
        },
      ],
    },
    ...overrides,
  };
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  vi.mocked(invoke).mockReset();
});

afterEach(() => {
  cleanup();
});

describe("MergeDialog — revue LLM", () => {
  it("affiche les constats structurés sans bloquer l'application", async () => {
    vi.mocked(invoke).mockResolvedValue(proposal());
    render(<MergeDialog runs={[RUN]} onClose={() => undefined} />);
    fireEvent.click(screen.getByRole("button", { name: "Proposer le merge" }));
    await waitFor(() => expect(screen.getByText("Bloquant")).toBeTruthy());
    expect(screen.getByText(/Revue LLM/)).toBeTruthy();
    expect(screen.getByText("src/lib.rs:42")).toBeTruthy();
    expect(screen.getByText("Risque de panique")).toBeTruthy();
    const apply = screen.getByRole("button", { name: "Appliquer le merge" }) as HTMLButtonElement;
    expect(apply.disabled).toBe(false);
  });

  it("affiche l'erreur de revue en mode fail-open", async () => {
    vi.mocked(invoke).mockResolvedValue(
      proposal({
        review: {
          findings: [],
          summary: null,
          model: "fake-model",
          error: "provider indisponible",
        },
      }),
    );
    render(<MergeDialog runs={[RUN]} onClose={() => undefined} />);
    fireEvent.click(screen.getByRole("button", { name: "Proposer le merge" }));
    await waitFor(() =>
      expect(screen.getByText(/Revue indisponible : provider indisponible/)).toBeTruthy(),
    );
    const apply = screen.getByRole("button", { name: "Appliquer le merge" }) as HTMLButtonElement;
    expect(apply.disabled).toBe(false);
  });
});
