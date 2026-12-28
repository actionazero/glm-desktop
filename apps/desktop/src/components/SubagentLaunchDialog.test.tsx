import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { SubagentView } from "@glm/shared";
import { SubagentLaunchDialog } from "./SubagentLaunchDialog";
import { useAppStore } from "../store/app";
import { useSubagentsStore } from "../store/subagents";
import { useWorkspaceStore } from "../store/workspace";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

const VIEW: SubagentView = {
  id: "sub-1",
  parentSession: "s1",
  task: "Audite le dépôt",
  worktree: "/tmp/wt/sub",
  branch: "glm/sub",
  profileId: null,
  profileName: null,
  templateId: "relecteur-code",
  templateName: "Relecteur de code",
  templateIcon: "eye",
  budgetUsed: 0,
  budgetTotal: 12,
  budgetExhausted: false,
  tokensIn: 0,
  tokensOut: 0,
  costUsd: 0,
  activeTool: null,
  status: "queued",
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
};

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useWorkspaceStore.setState({ workingDir: "/tmp/projet" });
  useSubagentsStore.setState({
    views: [],
    templates: [
      {
        id: "relecteur-code",
        name: "Relecteur de code",
        description: "Relit le code",
        systemPrompt: "Relis.",
        tools: ["read_file", "grep_search"],
        maxIterations: 12,
        defaultModel: null,
        icon: "eye",
        isPreset: true,
        sortOrder: 20,
        createdAt: 1,
        updatedAt: 1,
      },
      {
        id: "qa-tests",
        name: "Ingénieur QA",
        description: "Écrit des tests",
        systemPrompt: "Teste.",
        tools: ["read_file", "write_file"],
        maxIterations: 18,
        defaultModel: "deepseek-chat",
        icon: "flask",
        isPreset: true,
        sortOrder: 30,
        createdAt: 1,
        updatedAt: 1,
      },
    ],
    maxParallel: 4,
    error: null,
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    if (command === "subagent_start") return VIEW;
    if (command === "subagent_templates_list") {
      return useSubagentsStore.getState().templates;
    }
    if (command === "subagent_max_parallel_set") {
      return (args as { value: number }).value;
    }
    if (command === "tools_catalog") return [];
    if (command === "subagent_templates_list") return [];
    throw new Error(`commande inattendue : ${command}`);
  });
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("SubagentLaunchDialog", () => {
  it("pré-remplit le dossier, liste les rôles et filtre par recherche", async () => {
    render(<SubagentLaunchDialog open onClose={() => undefined} />);
    expect((screen.getByLabelText("Dépôt Git") as HTMLInputElement).value).toBe("/tmp/projet");
    expect(await screen.findByText("Relecteur de code")).toBeTruthy();
    expect(screen.getByText("Ingénieur QA")).toBeTruthy();
    fireEvent.change(screen.getByLabelText(/Rechercher un rôle/), {
      target: { value: "QA" },
    });
    expect(screen.queryByText("Relecteur de code")).toBeNull();
    expect(screen.getByText("Ingénieur QA")).toBeTruthy();
  });

  it("lance un sous-agent avec le rôle choisi", async () => {
    render(<SubagentLaunchDialog open onClose={() => undefined} />);
    fireEvent.click(await screen.findByRole("radio", { name: /Relecteur de code/ }));
    fireEvent.change(screen.getByLabelText("Mission"), {
      target: { value: "Audite le dépôt" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Lancer une tâche de code" }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("subagent_start", {
        repo: "/tmp/projet",
        task: "Audite le dépôt",
        templateId: "relecteur-code",
        profileId: null,
      }),
    );
  });

  it("rend la modale dans un portail cliquable et permet de la fermer", async () => {
    const onClose = vi.fn();
    const { container } = render(
      <div className="subagent-rail">
        <SubagentLaunchDialog open onClose={onClose} />
      </div>,
    );
    const backdrop = document.querySelector(".modal-backdrop") as HTMLElement;
    expect(backdrop).toBeTruthy();
    expect(backdrop.parentElement).toBe(document.body);
    expect(container.querySelector(".modal-backdrop")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Fermer" }));
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Annuler" }));
    expect(onClose).toHaveBeenCalledTimes(2);
    fireEvent.click(backdrop);
    expect(onClose).toHaveBeenCalledTimes(3);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(4);
  });

  it("règle le parallélisme de 1 à 8", async () => {
    render(<SubagentLaunchDialog open onClose={() => undefined} />);
    fireEvent.change(screen.getByLabelText("Parallélisme maximal (1–8)"), {
      target: { value: "8" },
    });
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("subagent_max_parallel_set", { value: 8 }),
    );
    expect(useSubagentsStore.getState().maxParallel).toBe(8);
  });
});
