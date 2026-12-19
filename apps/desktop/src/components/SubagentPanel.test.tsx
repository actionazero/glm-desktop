import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { SubagentView } from "@glm/shared";
import { SubagentPanel } from "./SubagentPanel";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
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
    templateId: "relecteur-code",
    templateName: "Relecteur de code",
    templateIcon: "eye",
    budgetUsed: 3,
    budgetTotal: 12,
    budgetExhausted: false,
    tokensIn: 120,
    tokensOut: 30,
    costUsd: 0.0123,
    activeTool: null,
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
  useChatStore.setState({ activeSessionId: "s1" });
  useSubagentsStore.setState({ views: [view()], error: null });
  vi.mocked(invoke).mockClear();
});

afterEach(() => cleanup());

describe("SubagentPanel", () => {
  it("ne rend rien quand aucun sous-agent n'existe", () => {
    useSubagentsStore.setState({ views: [], error: null });
    const { container } = render(<SubagentPanel />);
    expect(container.firstChild).toBeNull();
  });

  it("résume chaque mission dans une pastille et ouvre le détail au clic", () => {
    render(<SubagentPanel />);
    const chip = screen.getByRole("button", { name: /Approche A/ });
    expect(chip.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByRole("dialog")).toBeNull();

    fireEvent.click(chip);
    expect(chip.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByRole("dialog", { name: "Approche A" })).toBeTruthy();
    expect(screen.getByText("En cours")).toBeTruthy();
    expect(screen.getByText("Raisonnement")).toBeTruthy();
    expect(screen.getByText("Logs d'outils")).toBeTruthy();
    expect(screen.getByText("read_file")).toBeTruthy();
    expect(screen.getByText("Je réfléchis à A.")).toBeTruthy();
    expect(screen.getByText("Relecteur de code")).toBeTruthy();
    expect(screen.getByText("Budget")).toBeTruthy();
    expect(screen.getByText("3/12")).toBeTruthy();
    expect(screen.getByText("$0.0123")).toBeTruthy();
    expect(screen.getByText("1 outil(s)")).toBeTruthy();

    // Un second clic sur la pastille referme le détail.
    fireEvent.click(chip);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("affiche l'outil en cours et le budget atteint en direct", () => {
    useSubagentsStore.setState({
      views: [
        view({
          activeTool: "write_file",
          budgetUsed: 12,
          budgetTotal: 12,
          budgetExhausted: true,
        }),
      ],
      error: null,
    });
    render(<SubagentPanel />);
    fireEvent.click(screen.getByRole("button", { name: /Approche A/ }));
    expect(screen.getByText(/Outil en cours/)).toBeTruthy();
    expect(screen.getByText("Budget atteint")).toBeTruthy();
  });

  it("ferme le détail avec Échap", () => {
    render(<SubagentPanel />);
    fireEvent.click(screen.getByRole("button", { name: /Approche A/ }));
    expect(screen.getByRole("dialog")).toBeTruthy();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("affiche un avatar Dot pour un bot compagnon délégué", () => {
    useSubagentsStore.setState({
      views: [
        view({
          templateId: "bot:sql",
          templateName: "SQL",
          templateIcon: "sql",
          task: "Optimiser la requête",
        }),
      ],
      error: null,
    });
    const { container } = render(<SubagentPanel />);
    expect(container.querySelector('.subagent-chip-bot .dot[data-seed="sql"]')).toBeTruthy();
    const chip = screen.getByRole("button", { name: /Optimiser la requête/ });
    expect(chip.textContent).toContain("SQL");
    fireEvent.click(chip);
    expect(screen.getByRole("dialog").textContent).toContain("SQL");
    expect(
      container.querySelector('.subagent-role-badge .subagent-chip-bot .dot[data-seed="sql"]'),
    ).toBeTruthy();
  });

  it("n'affiche que les sous-agents actifs et masque les missions terminées", () => {
    useSubagentsStore.setState({
      views: [
        view(),
        view({ id: "a2", task: "Approche B", status: "done" }),
        view({ id: "a3", task: "Approche C", status: "failed" }),
        view({ id: "a4", task: "Approche D", status: "queued" }),
      ],
      error: null,
    });
    render(<SubagentPanel />);
    expect(screen.getByText("2")).toBeTruthy();
    expect(screen.getByText("2 en cours")).toBeTruthy();
    expect(screen.getByRole("button", { name: /Approche A/ })).toBeTruthy();
    expect(screen.getByRole("button", { name: /Approche D/ })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Approche B/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Approche C/ })).toBeNull();

    const history = screen.getByRole("button", { name: "Terminés (2)" });
    expect(history.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(history);
    expect(history.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByRole("button", { name: /Approche B/ })).toBeTruthy();
    expect(screen.getByRole("button", { name: /Approche C/ })).toBeTruthy();
    fireEvent.click(history);
    expect(screen.queryByRole("button", { name: /Approche B/ })).toBeNull();
  });

  it("n'affiche aucune pastille quand toutes les missions sont terminées", () => {
    useSubagentsStore.setState({
      views: [
        view({ status: "done" }),
        view({ id: "a2", task: "Approche B", status: "failed" }),
        view({ id: "a3", task: "Approche C", status: "stopped" }),
      ],
      error: null,
    });
    const { container } = render(<SubagentPanel />);
    expect(container.querySelectorAll(".subagent-chip")).toHaveLength(0);
    expect(screen.queryByText(/en cours/)).toBeNull();
    expect(screen.getByRole("button", { name: "Terminés (3)" })).toBeTruthy();
  });

  it("retire une pastille dès que sa mission passe à terminé", () => {
    render(<SubagentPanel />);
    expect(screen.getByRole("button", { name: /Approche A/ })).toBeTruthy();
    act(() => {
      useSubagentsStore.setState({ views: [view({ status: "done" })], error: null });
    });
    expect(screen.queryByRole("button", { name: /Approche A/ })).toBeNull();
    expect(screen.getByRole("button", { name: "Terminés (1)" })).toBeTruthy();
  });

  it("limite le bandeau à la session active et repart à zéro sur un nouveau chat", () => {
    useSubagentsStore.setState({
      views: [
        view({ id: "a1", parentSession: "s1", task: "Mission session 1" }),
        view({
          id: "a2",
          parentSession: "s2",
          task: "Mission session 2",
          status: "done",
        }),
      ],
      error: null,
    });
    render(<SubagentPanel />);
    expect(screen.getByRole("button", { name: /Mission session 1/ })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Mission session 2/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Terminés/ })).toBeNull();

    act(() => {
      useChatStore.setState({ activeSessionId: "s2" });
    });
    expect(screen.queryByRole("button", { name: /Mission session 1/ })).toBeNull();
    expect(screen.getByRole("button", { name: "Terminés (1)" })).toBeTruthy();

    act(() => {
      useChatStore.setState({ activeSessionId: "s3" });
    });
    expect(screen.queryByRole("button", { name: /Mission session/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Terminés/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Lancer/ })).toBeNull();
  });

  it("replie l'historique et ferme le détail au changement de chat", () => {
    useSubagentsStore.setState({
      views: [
        view({ id: "done-1", parentSession: "s1", task: "Terminée S1", status: "done" }),
        view({ id: "done-2", parentSession: "s2", task: "Terminée S2", status: "done" }),
      ],
      error: null,
    });
    useChatStore.setState({ activeSessionId: "s1" });
    render(<SubagentPanel />);
    const history = screen.getByRole("button", { name: "Terminés (1)" });
    fireEvent.click(history);
    fireEvent.click(screen.getByRole("button", { name: /Terminée S1/ }));
    expect(screen.getByRole("dialog", { name: "Terminée S1" })).toBeTruthy();
    expect(history.getAttribute("aria-expanded")).toBe("true");

    act(() => {
      useChatStore.setState({ activeSessionId: "s2" });
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    const nextHistory = screen.getByRole("button", { name: "Terminés (1)" });
    expect(nextHistory.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByRole("button", { name: /Terminée S1/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Terminée S2/ })).toBeNull();
  });

  it("arrête un sous-agent depuis le détail sans toucher au reste", async () => {
    render(<SubagentPanel />);
    fireEvent.click(screen.getByRole("button", { name: /Approche A/ }));
    fireEvent.click(screen.getByRole("button", { name: "Arrêter" }));
    expect(invoke).toHaveBeenCalledWith("subagent_cancel", { id: "a1" });
    expect(useSubagentsStore.getState().views).toHaveLength(1);
  });
});
