import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { GitPanel } from "./GitPanel";
import { useAppStore } from "../store/app";
import { useStudioStore } from "../store/studio";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

const status = {
  isRepo: true,
  branch: "main",
  ahead: 0,
  behind: 0,
  clean: false,
  files: [
    {
      path: "src/a.ts",
      index: "M",
      worktree: " ",
      staged: true,
      untracked: false,
      conflicted: false,
    },
    {
      path: "src/b.ts",
      index: " ",
      worktree: "M",
      staged: false,
      untracked: false,
      conflicted: false,
    },
  ],
};

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  window.localStorage.clear();
  useStudioStore.setState({
    root: "/tmp/projet",
    gitAvailable: true,
    gitLoading: false,
    gitStatus: status,
    gitLog: { isRepo: true, graph: "", commits: [] },
    gitBranches: { isRepo: true, current: "main", branches: [] },
    gitStash: { isRepo: true, stashes: [] },
    blame: null,
    blameLoading: false,
    gitFocus: null,
    error: null,
    tab: "git",
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    if (command === "studio_git_stage" || command === "studio_git_unstage") return status;
    if (command === "studio_git_diff") {
      return {
        isRepo: true,
        staged: true,
        path: null,
        text: "diff --git a/src/a.ts b/src/a.ts\n+ok",
        files: ["src/a.ts"],
      };
    }
    if (command === "studio_git_commit") {
      expect((args as { approved: boolean }).approved).toBe(true);
      return {
        hash: "a".repeat(40),
        short: "aaaaaaa",
        subject: "Test commit",
        branch: "main",
        amended: false,
        files: ["src/a.ts"],
      };
    }
    if (command === "studio_git_available") return true;
    if (command === "studio_git_status") return status;
    if (command === "studio_git_log") return { isRepo: true, graph: "", commits: [] };
    if (command === "studio_git_branches") return { isRepo: true, current: "main", branches: [] };
    if (command === "studio_git_stash_list") return { isRepo: true, stashes: [] };
    return null;
  });
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("GitPanel — commit supervisé", () => {
  it("indexe, prévisualise, confirme et committe avec approbation", async () => {
    render(<GitPanel onStashPush={vi.fn()} onStashPop={vi.fn()} />);
    expect(screen.getByTestId("git-commit-panel")).toBeTruthy();
    fireEvent.click(screen.getByTestId("git-toggle-stage-src/b.ts"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("studio_git_stage", {
        paths: ["src/b.ts"],
        approved: true,
      }),
    );
    const commitButton = screen.getByTestId("git-commit-button") as HTMLButtonElement;
    expect(commitButton.disabled).toBe(true);
    fireEvent.change(screen.getByTestId("git-commit-message"), {
      target: { value: "Test commit" },
    });
    expect(commitButton.disabled).toBe(false);
    fireEvent.click(screen.getByTestId("git-commit-preview-button"));
    await waitFor(() =>
      expect(screen.getByTestId("git-commit-preview").textContent).toContain("diff --git"),
    );
    fireEvent.click(commitButton);
    const dialog = await screen.findByRole("alertdialog");
    expect(within(dialog).getByText(/Branche main/)).toBeTruthy();
    fireEvent.click(within(dialog).getByRole("button", { name: "Créer le commit" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("studio_git_commit", {
        message: "Test commit",
        amend: false,
        approved: true,
      }),
    );
    expect(await screen.findByTestId("git-commit-panel")).toHaveProperty(
      "textContent",
      expect.stringContaining("Commit aaaaaaa créé"),
    );
  });
});
