import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { useStudioStore } from "./studio";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

function resetStore() {
  useStudioStore.setState({
    tab: "files",
    root: "/tmp/projet",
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
    gitAvailable: false,
    gitLoading: false,
    gitStatus: null,
    gitLog: null,
    gitBranches: null,
    gitStash: null,
    blame: null,
    blameLoading: false,
    pendingFile: null,
    pendingGitAction: null,
    gitFocus: null,
  });
}

beforeEach(() => {
  resetStore();
  vi.mocked(invoke).mockReset();
});

afterEach(() => {
  vi.mocked(invoke).mockReset();
});

describe("store Studio", () => {
  it("ouvre un extrait du chat dans l'éditeur", () => {
    useStudioStore.getState().openFromChat("fn main() {}", "rust");
    const editor = useStudioStore.getState().editor;
    expect(editor?.fromChat).toBe(true);
    expect(editor?.path).toBeNull();
    expect(editor?.name).toBe("extrait.rs");
    expect(editor?.language).toBe("rs");
    expect(editor?.content).toBe("fn main() {}");
    expect(useStudioStore.getState().tab).toBe("files");
  });

  it("enregistre avec approbation explicite et met à jour l'état", async () => {
    useStudioStore.setState({
      editor: {
        path: "src/a.ts",
        name: "a.ts",
        content: "const a = 2;\n",
        original: "const a = 1;\n",
        language: "ts",
        mtime: 10,
        fromChat: false,
        readOnly: false,
      },
    });
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      const params = (args ?? {}) as Record<string, unknown>;
      if (command === "studio_save_file") {
        expect(params).toEqual({
          path: "src/a.ts",
          content: "const a = 2;\n",
          expectedMtime: 10,
          approved: true,
        });
        return { path: "src/a.ts", size: 14, mtime: 11 };
      }
      if (command === "studio_list_dir") {
        return {
          root: "/tmp/projet",
          path: params.path,
          entries: [],
          truncated: false,
        };
      }
      if (command === "studio_git_available") return false;
      return null;
    });

    const saved = await useStudioStore.getState().save();
    expect(saved).toBe(true);
    const editor = useStudioStore.getState().editor;
    expect(editor?.original).toBe("const a = 2;\n");
    expect(editor?.content).toBe("const a = 2;\n");
    expect(editor?.mtime).toBe(11);
    expect(useStudioStore.getState().savedAt).not.toBeNull();
    expect(useStudioStore.getState().error).toBeNull();
  });

  it("refuse d'enregistrer un extrait sans chemin", async () => {
    useStudioStore.setState({
      editor: {
        path: null,
        name: "   ",
        content: "x",
        original: "y",
        language: "txt",
        mtime: 0,
        fromChat: true,
        readOnly: false,
      },
    });
    const saved = await useStudioStore.getState().save();
    expect(saved).toBe(false);
    expect(invoke).not.toHaveBeenCalled();
    expect(useStudioStore.getState().error).toContain("chemin");
  });

  it("applique un hunk approuvé puis recharge le diff", async () => {
    useStudioStore.setState({
      diff: {
        title: "src/a.ts",
        text: "diff --git a/src/a.ts b/src/a.ts\n",
        readOnly: false,
        filePath: "src/a.ts",
        source: "working",
        staged: false,
      },
    });
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "studio_apply_hunk") return { applied: true };
      if (command === "studio_git_diff") {
        return {
          isRepo: true,
          staged: false,
          path: "src/a.ts",
          text: "diff --git a/src/a.ts b/src/a.ts\n@@ -1 +1 @@\n-a\n+b\n",
          files: ["src/a.ts"],
        };
      }
      if (command === "studio_git_available") return false;
      return null;
    });

    const ok = await useStudioStore.getState().applyHunk({
      path: "src/a.ts",
      oldStart: 1,
      newStart: 1,
      oldLines: ["a"],
      newLines: ["b"],
      direction: "apply",
      approved: true,
    });
    expect(ok).toBe(true);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("studio_apply_hunk", {
      request: {
        path: "src/a.ts",
        oldStart: 1,
        newStart: 1,
        oldLines: ["a"],
        newLines: ["b"],
        direction: "apply",
        approved: true,
      },
    });
    expect(useStudioStore.getState().diff?.text).toContain("+b");
  });

  it("refuse d'appliquer un hunk sur un fichier édité non enregistré", async () => {
    useStudioStore.setState({
      editor: {
        path: "src/a.ts",
        name: "a.ts",
        content: "modifié",
        original: "origine",
        language: "ts",
        mtime: 10,
        fromChat: false,
        readOnly: false,
      },
    });
    const ok = await useStudioStore.getState().applyHunk({
      path: "src/a.ts",
      oldStart: 1,
      newStart: 1,
      oldLines: ["a"],
      newLines: ["b"],
      direction: "apply",
      approved: true,
    });
    expect(ok).toBe(false);
    expect(invoke).not.toHaveBeenCalled();
    expect(useStudioStore.getState().error).toContain("non enregistrées");
  });

  it("transmet l'approbation au stash et rafraîchit Git", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "studio_git_stash_push") return "stash créé";
      if (command === "studio_git_available") return false;
      return null;
    });
    const ok = await useStudioStore.getState().stashPush("essai");
    expect(ok).toBe(true);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("studio_git_stash_push", {
      message: "essai",
      approved: true,
    });
  });

  it("ouvre un fichier à une ligne cible et se souvient de la navigation en attente", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "studio_read_file") {
        return {
          path: "src/lib.rs",
          name: "lib.rs",
          kind: "text",
          text: "fn a() {}\nfn b() {}\n",
          language: "rs",
          mtime: 5,
          size: 20,
          truncated: false,
        };
      }
      return null;
    });
    await useStudioStore.getState().selectFile("src/lib.rs", 2);
    expect(useStudioStore.getState().editor?.line).toBe(2);
    expect(useStudioStore.getState().file?.path).toBe("src/lib.rs");

    useStudioStore.setState({
      root: null,
      pendingFile: { path: "src/lib.rs", line: 1 },
    });
    await useStudioStore.getState().consumePendingNavigation();
    expect(useStudioStore.getState().pendingFile).toBeNull();
    expect(useStudioStore.getState().editor?.line).toBe(1);
  });

  it("exécute les actions Git de la palette sur l'onglet et la section demandés", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "studio_git_available") return true;
      if (command === "studio_git_status") {
        return { branch: "main", ahead: 0, behind: 0, clean: true, files: [] };
      }
      if (command === "studio_git_log") return { graph: "", commits: [] };
      if (command === "studio_git_branches") return { branches: [] };
      if (command === "studio_git_stash_list") return { entries: [] };
      if (command === "studio_git_diff") {
        return { isRepo: true, staged: false, path: null, text: "", files: [] };
      }
      return null;
    });
    await useStudioStore.getState().applyGitAction("log");
    expect(useStudioStore.getState().tab).toBe("git");
    expect(useStudioStore.getState().gitFocus).toBe("log");
    expect(useStudioStore.getState().gitAvailable).toBe(true);

    await useStudioStore.getState().applyGitAction("diff");
    expect(useStudioStore.getState().tab).toBe("diff");
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("studio_git_diff", {
      staged: false,
      path: null,
    });
  });
});
