import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { StudioView } from "./StudioView";
import { useAppStore } from "../store/app";
import { useStudioStore } from "../store/studio";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("../lib/codemirror", () => ({
  createEditor: vi.fn(() => ({
    getContent: () => "",
    focus: () => undefined,
    destroy: () => undefined,
  })),
}));

function entry(path: string, isDir = false, size = 0) {
  const name = path.split("/").pop() ?? path;
  return { path, name, isDir, size, hidden: name.startsWith(".") };
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr", view: "chat" });
  useStudioStore.setState({
    tab: "files",
    root: null,
    loading: false,
    fileLoading: false,
    error: null,
    entries: {},
    expanded: {},
    truncated: {},
    query: "",
    searchHits: [],
    searchTruncated: false,
    searching: false,
    file: null,
    editor: null,
    saving: false,
    savedAt: null,
    diff: null,
    gitAvailable: null,
    gitLoading: false,
    gitStatus: null,
    gitLog: null,
    gitBranches: null,
    gitStash: null,
    blame: null,
    blameLoading: false,
  });

  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(
    async (command: string, args?: unknown) => {
      const params = (args ?? {}) as Record<string, unknown>;
      switch (command) {
        case "get_working_dir":
          return "/tmp/projet";
        case "studio_git_available":
          return false;
        case "studio_list_dir": {
          const path = String(params.path ?? "");
          if (path === "") {
            return {
              root: "/tmp/projet",
              path: "",
              entries: [
                entry("src", true),
                entry("README.md", false, 120),
                entry(".gitignore", false, 12),
              ],
              truncated: false,
            };
          }
          if (path === "src") {
            return {
              root: "/tmp/projet",
              path: "src",
              entries: [entry("src/lib.rs", false, 42)],
              truncated: false,
            };
          }
          return { root: "/tmp/projet", path, entries: [], truncated: false };
        }
        case "studio_read_file":
          return {
            path: params.path,
            name: String(params.path).split("/").pop(),
            size: 13,
            kind: "text",
            text: "fn main() {}\n",
            dataUrl: null,
            truncated: false,
            language: "rs",
            mtime: 1,
            isSecret: false,
          };
        case "studio_search_files":
          return {
            query: params.query,
            hits: [
              { path: "src/lib.rs", name: "lib.rs", isDir: false, size: 42 },
            ],
            truncated: false,
          };
        default:
          return null;
      }
    },
  );
});

afterEach(() => {
  cleanup();
});

async function renderStudio() {
  render(<StudioView />);
  await screen.findByText("README.md");
}

describe("Studio — explorateur", () => {
  it("affiche l'arborescence du dossier de travail", async () => {
    await renderStudio();
    expect(screen.getByText("src")).toBeTruthy();
    expect(screen.getByText(".gitignore")).toBeTruthy();
    expect(screen.getByText("/tmp/projet")).toBeTruthy();
    // Les dossiers de build et les secrets ne sont jamais demandés à l'UI.
    expect(screen.queryByText("node_modules")).toBeNull();
    expect(screen.queryByText(".env")).toBeNull();
  });

  it("ouvre un dossier puis un fichier dans l'éditeur", async () => {
    await renderStudio();
    fireEvent.click(screen.getByText("src"));
    await screen.findByText("lib.rs");
    fireEvent.click(screen.getByText("lib.rs"));
    await waitFor(() =>
      expect(useStudioStore.getState().editor?.path).toBe("src/lib.rs"),
    );
    expect(screen.getAllByText("src/lib.rs").length).toBeGreaterThan(0);
    expect(screen.getByText("Rust")).toBeTruthy();
  });

  it("recherche un fichier et l'ouvre depuis les résultats", async () => {
    await renderStudio();
    const input = screen.getByPlaceholderText("Rechercher un fichier…");
    fireEvent.change(input, { target: { value: "lib" } });
    const hit = await screen.findByText("lib.rs");
    fireEvent.click(hit);
    await waitFor(() =>
      expect(useStudioStore.getState().editor?.path).toBe("src/lib.rs"),
    );
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("studio_search_files", {
      query: "lib",
    });
  });

  it("navigue au clavier dans l'arbre", async () => {
    await renderStudio();
    const tree = screen.getByRole("tree");
    const first = screen.getByText("src").closest("button");
    expect(first).toBeTruthy();
    fireEvent.focus(first as HTMLElement);
    fireEvent.keyDown(tree, { key: "ArrowDown" });
    await waitFor(() =>
      expect(document.activeElement?.textContent).toContain("README.md"),
    );
    fireEvent.keyDown(tree, { key: "ArrowDown" });
    await waitFor(() =>
      expect(document.activeElement?.textContent).toContain(".gitignore"),
    );
  });
});
