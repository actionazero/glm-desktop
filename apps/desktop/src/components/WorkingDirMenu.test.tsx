import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { WorkingDirMenu } from "./WorkingDirMenu";
import { useAppStore } from "../store/app";
import { useWorkspaceStore } from "../store/workspace";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
}));

const RECENTS = ["/home/azero/Work/projet", "/home/azero/Documents"];

function mockBackend() {
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "set_working_dir":
        return (args as { path: string }).path;
      case "list_recent_dirs":
        return RECENTS;
      case "clear_working_dir":
        return undefined;
      case "project_instructions_get":
        return null;
      case "project_instructions_save":
        return {
          directory: (args as { directory: string }).directory,
          relativePath: ".glm/AGENTS.md",
          exists: true,
          content: (args as { content: string }).content,
          bytes: (args as { content: string }).content.length,
          updatedAt: null,
          truncated: false,
        };
      default:
        throw new Error(`commande inattendue : ${command}`);
    }
  });
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useWorkspaceStore.setState({
    workingDir: null,
    recentDirs: [],
    loading: false,
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(open).mockReset();
  mockBackend();
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("WorkingDirMenu", () => {
  it("affiche « Aucun dossier » et un menu sans récents quand rien n'est choisi", () => {
    render(<WorkingDirMenu onNotice={() => undefined} />);
    expect(screen.getByText("Aucun dossier")).toBeTruthy();

    fireEvent.click(screen.getByLabelText(/^Dossier de travail/));
    expect(screen.getByText("Parcourir…")).toBeTruthy();
    expect(screen.queryByText("Récents")).toBeNull();
    expect(screen.queryByText("Retirer le dossier")).toBeNull();
  });

  it("liste les récents et sélectionne un dossier avec un toast", async () => {
    const onNotice = vi.fn();
    useWorkspaceStore.setState({
      workingDir: "/home/azero/Work",
      recentDirs: RECENTS,
    });
    render(<WorkingDirMenu onNotice={onNotice} />);

    fireEvent.click(screen.getByLabelText(/^Dossier de travail/));
    expect(screen.getByText("Récents")).toBeTruthy();

    fireEvent.click(screen.getByText("projet"));
    await waitFor(() =>
      expect(onNotice).toHaveBeenCalledWith("Dossier de travail : /home/azero/Work/projet"),
    );
    expect(useWorkspaceStore.getState().workingDir).toBe("/home/azero/Work/projet");
    expect(useWorkspaceStore.getState().recentDirs).toEqual(RECENTS);
  });

  it("ouvre la boîte de dialogue native dans le dossier courant", async () => {
    const onNotice = vi.fn();
    useWorkspaceStore.setState({ workingDir: "/home/azero/Work" });
    vi.mocked(open).mockResolvedValue("/home/azero/Work/nouveau");
    render(<WorkingDirMenu onNotice={onNotice} />);

    fireEvent.click(screen.getByLabelText(/^Dossier de travail/));
    fireEvent.click(screen.getByText("Parcourir…"));

    await waitFor(() =>
      expect(vi.mocked(open)).toHaveBeenCalledWith(
        expect.objectContaining({
          directory: true,
          defaultPath: "/home/azero/Work",
        }),
      ),
    );
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("set_working_dir", {
        path: "/home/azero/Work/nouveau",
      }),
    );
    expect(onNotice).toHaveBeenCalledWith("Dossier de travail : /home/azero/Work/nouveau");
  });

  it("affiche et enregistre les instructions de projet AGENTS.md", async () => {
    const onNotice = vi.fn();
    useWorkspaceStore.setState({ workingDir: "/home/azero/Work", recentDirs: RECENTS });
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "project_instructions_get") {
        return {
          directory: "/home/azero/Work",
          relativePath: ".glm/AGENTS.md",
          exists: false,
          content: "",
          bytes: 0,
          updatedAt: null,
          truncated: false,
        };
      }
      if (command === "project_instructions_save") {
        const content = (args as { content: string }).content;
        return {
          directory: "/home/azero/Work",
          relativePath: ".glm/AGENTS.md",
          exists: true,
          content,
          bytes: content.length,
          updatedAt: null,
          truncated: false,
        };
      }
      return null;
    });
    render(<WorkingDirMenu onNotice={onNotice} />);
    fireEvent.click(screen.getByLabelText(/^Dossier de travail/));
    fireEvent.click(screen.getByRole("menuitem", { name: /Instructions du projet/ }));
    const editor = await screen.findByRole("textbox");
    fireEvent.change(editor, { target: { value: "Utiliser pnpm test." } });
    fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("project_instructions_save", {
        directory: "/home/azero/Work",
        content: "Utiliser pnpm test.",
      }),
    );
    expect(onNotice).toHaveBeenCalledWith("Instructions du projet enregistrées.");
  });

  it("retire le dossier de travail", async () => {
    useWorkspaceStore.setState({
      workingDir: "/home/azero/Work",
      recentDirs: RECENTS,
    });
    render(<WorkingDirMenu onNotice={() => undefined} />);

    fireEvent.click(screen.getByLabelText(/^Dossier de travail/));
    fireEvent.click(screen.getByText("Retirer le dossier"));

    await waitFor(() => expect(useWorkspaceStore.getState().workingDir).toBeNull());
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("clear_working_dir");
    expect(screen.getByText("Aucun dossier")).toBeTruthy();
  });
});
