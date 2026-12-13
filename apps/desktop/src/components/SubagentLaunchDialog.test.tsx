import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { SubagentView } from "@glm/shared";
import { SubagentLaunchDialog } from "./SubagentLaunchDialog";
import { useAppStore } from "../store/app";
import { useAutomationsStore } from "../store/automations";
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
  profileId: "profil-1",
  profileName: "Relecteur",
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
  useSubagentsStore.setState({ views: [], error: null });
  useAutomationsStore.setState({
    profiles: [
      {
        id: "profil-1",
        name: "Relecteur",
        description: "Relit le code",
        avatarSeed: "reviewer",
        providerId: null,
        model: null,
        systemPrompt: "Relis.",
        tools: ["read_file"],
        maxIterations: 6,
        temperature: null,
        active: true,
        sortOrder: 0,
        createdAt: 1,
        updatedAt: 1,
      },
      {
        id: "profil-off",
        name: "Inactif",
        description: "",
        avatarSeed: "off",
        providerId: null,
        model: null,
        systemPrompt: "",
        tools: [],
        maxIterations: 3,
        temperature: null,
        active: false,
        sortOrder: 1,
        createdAt: 1,
        updatedAt: 1,
      },
    ],
    tools: [],
    automations: [],
    prompts: [],
    runs: [],
    error: null,
    notice: null,
    loading: false,
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "subagent_start") return VIEW;
    throw new Error(`commande inattendue : ${command}`);
  });
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("SubagentLaunchDialog", () => {
  it("pré-remplit le dossier et ne propose que les profils actifs", async () => {
    render(<SubagentLaunchDialog open onClose={() => undefined} />);
    expect(
      (screen.getByLabelText("Dépôt Git") as HTMLInputElement).value,
    ).toBe("/tmp/projet");
    expect(screen.getByText("Relecteur")).toBeTruthy();
    expect(screen.queryByText("Inactif")).toBeNull();
  });

  it("lance un sous-agent avec le profil choisi", async () => {
    render(<SubagentLaunchDialog open onClose={() => undefined} />);
    fireEvent.change(screen.getByLabelText("Profil"), {
      target: { value: "profil-1" },
    });
    fireEvent.change(screen.getByLabelText("Mission"), {
      target: { value: "Audite le dépôt" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: "Lancer un sous-agent" }),
    );
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("subagent_start", {
        repo: "/tmp/projet",
        task: "Audite le dépôt",
        profileId: "profil-1",
      }),
    );
  });
});
