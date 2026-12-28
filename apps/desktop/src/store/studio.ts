/**
 * État du Studio (M12) : explorateur, éditeur, diffs et Git.
 *
 * Les lectures passent par les commandes `studio_*` bornées au dossier de
 * travail. Les écritures (sauvegarde, application de hunk, stash) ne sont
 * envoyées qu'après confirmation dans l'UI et avec `approved: true` ; le
 * backend refuse tout appel sans cette approbation.
 */
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type {
  GitBlameView,
  GitBranchesView,
  GitCommitResult,
  GitLogView,
  GitStashView,
  GitStatusView,
  StudioEntry,
  StudioFile,
  StudioSaveResult,
  StudioSearchHit,
} from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";
import { extensionForLanguage, suggestedFileName } from "../lib/editorLang";
import type { HunkPayload } from "../lib/diff";

export type StudioTab = "files" | "git" | "diff";
export type DiffSource = "working" | "fleet" | "subagent" | "chat";
export type GitFocusSection = "status" | "log" | "branches";
export type GitPaletteAction = "status" | "diff" | "log" | "branches";

export interface EditorBuffer {
  /** Chemin relatif au dossier de travail, `null` pour un extrait du chat. */
  path: string | null;
  name: string;
  content: string;
  original: string;
  language: string;
  mtime: number;
  fromChat: boolean;
  readOnly: boolean;
  /** Ligne cible à révéler dans l'éditeur (navigation palette). */
  line?: number | null;
  /** Change à chaque ouverture : force la recréation de l'éditeur. */
  revision?: number;
}

export interface StudioDiff {
  title: string;
  text: string;
  readOnly: boolean;
  filePath: string | null;
  source: DiffSource;
  staged: boolean;
}

interface StudioState {
  tab: StudioTab;
  root: string | null;
  loading: boolean;
  fileLoading: boolean;
  error: string | null;

  entries: Record<string, StudioEntry[]>;
  expanded: Record<string, boolean>;
  truncated: Record<string, boolean>;

  query: string;
  searchHits: StudioSearchHit[];
  searchTruncated: boolean;
  searching: boolean;

  file: StudioFile | null;
  editor: EditorBuffer | null;
  saving: boolean;
  savedAt: number | null;

  diff: StudioDiff | null;

  gitAvailable: boolean | null;
  gitLoading: boolean;
  gitStatus: GitStatusView | null;
  gitLog: GitLogView | null;
  gitBranches: GitBranchesView | null;
  gitStash: GitStashView | null;

  blame: GitBlameView | null;
  blameLoading: boolean;

  /** Navigation demandée par la palette (appliquée après chargement du root). */
  pendingFile: { path: string; line: number | null } | null;
  pendingGitAction: GitPaletteAction | null;
  gitFocus: GitFocusSection | null;

  setTab: (tab: StudioTab) => void;
  applyGitAction: (action: GitPaletteAction) => Promise<void>;
  consumePendingNavigation: () => Promise<void>;
  resetForRoot: () => void;
  loadRoot: () => Promise<void>;
  loadDir: (path: string) => Promise<void>;
  toggleDir: (path: string) => Promise<void>;
  selectFile: (path: string, line?: number | null) => Promise<void>;
  search: (query: string) => Promise<void>;
  clearSearch: () => void;
  openFromChat: (code: string, language: string) => void;
  updateContent: (content: string) => void;
  setSavePath: (path: string) => void;
  save: () => Promise<boolean>;
  openDiff: (diff: StudioDiff) => void;
  closeDiff: () => void;
  refreshGit: () => Promise<void>;
  openWorktreeDiff: (staged: boolean, path: string | null) => Promise<void>;
  loadBlame: (path: string) => Promise<void>;
  clearBlame: () => void;
  applyHunk: (payload: HunkPayload) => Promise<boolean>;
  stashPush: (message: string) => Promise<boolean>;
  stashPop: (index: number) => Promise<boolean>;
  stagePaths: (paths: string[]) => Promise<boolean>;
  unstagePaths: (paths: string[]) => Promise<boolean>;
  previewStagedDiff: () => Promise<string>;
  commit: (message: string, amend: boolean) => Promise<GitCommitResult | null>;
  dismissError: () => void;
}

export const useStudioStore = create<StudioState>()((set, get) => ({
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

  pendingFile: null,
  pendingGitAction: null,
  gitFocus: null,

  setTab: (tab) => set({ tab }),

  applyGitAction: async (action) => {
    if (action === "diff") {
      if (!get().root) await get().loadRoot();
      set({ error: null });
      await get().openWorktreeDiff(false, null);
      return;
    }
    set({
      tab: "git",
      gitFocus: action,
      error: null,
    });
    await get().refreshGit();
  },

  consumePendingNavigation: async () => {
    const pendingFile = get().pendingFile;
    if (pendingFile) {
      set({ pendingFile: null });
      await get().selectFile(pendingFile.path, pendingFile.line);
    }
    const pendingGit = get().pendingGitAction;
    if (pendingGit) {
      set({ pendingGitAction: null });
      await get().applyGitAction(pendingGit);
    }
  },

  resetForRoot: () =>
    set({
      root: null,
      entries: {},
      expanded: {},
      truncated: {},
      query: "",
      searchHits: [],
      searchTruncated: false,
      file: null,
      editor: null,
      diff: null,
      gitAvailable: null,
      gitStatus: null,
      gitLog: null,
      gitBranches: null,
      gitStash: null,
      blame: null,
      savedAt: null,
      error: null,
    }),

  loadRoot: async () => {
    if (!inTauri()) return;
    set({ loading: true, error: null });
    try {
      const root = await invoke<string | null>("get_working_dir");
      set({ root: root && root.trim() ? root : null, loading: false });
      await get().loadDir("");
    } catch (error) {
      set({ loading: false, error: errorMessage(error) });
    }
  },

  loadDir: async (path) => {
    if (!inTauri()) return;
    try {
      const list = await invoke<{
        root: string;
        path: string;
        entries: StudioEntry[];
        truncated: boolean;
      }>("studio_list_dir", { path });
      set((state) => ({
        root: list.root,
        entries: { ...state.entries, [list.path]: list.entries },
        truncated: { ...state.truncated, [list.path]: list.truncated },
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  toggleDir: async (path) => {
    const state = get();
    const open = Boolean(state.expanded[path]);
    if (open) {
      set({ expanded: { ...state.expanded, [path]: false } });
      return;
    }
    set({ expanded: { ...state.expanded, [path]: true } });
    if (!state.entries[path]) {
      await get().loadDir(path);
    }
  },

  selectFile: async (path, line) => {
    if (!inTauri()) return;
    set({ fileLoading: true, error: null });
    try {
      const file = await invoke<StudioFile>("studio_read_file", { path });
      const editor: EditorBuffer | null =
        file.kind === "text" && file.text !== null
          ? {
              path: file.path,
              name: file.name,
              content: file.text,
              original: file.text,
              language: file.language,
              mtime: file.mtime,
              fromChat: false,
              readOnly: file.truncated,
              line: line ?? null,
              revision: Date.now(),
            }
          : null;
      set({ file, editor, fileLoading: false, savedAt: null, tab: "files" });
    } catch (error) {
      set({ fileLoading: false, error: errorMessage(error) });
    }
  },

  search: async (query) => {
    set({ query });
    if (!inTauri() || !query.trim()) {
      set({ searchHits: [], searchTruncated: false, searching: false });
      return;
    }
    set({ searching: true });
    try {
      const result = await invoke<{
        query: string;
        hits: StudioSearchHit[];
        truncated: boolean;
      }>("studio_search_files", { query });
      set({
        searchHits: result.hits,
        searchTruncated: result.truncated,
        searching: false,
      });
    } catch (error) {
      set({ searching: false, error: errorMessage(error) });
    }
  },

  clearSearch: () => set({ query: "", searchHits: [], searchTruncated: false }),

  openFromChat: (code, language) => {
    const extension = extensionForLanguage(language);
    const name = suggestedFileName(language);
    set({
      tab: "files",
      file: null,
      savedAt: null,
      editor: {
        path: null,
        name,
        content: code,
        original: code,
        language: extension,
        mtime: 0,
        fromChat: true,
        readOnly: false,
        revision: Date.now(),
      },
    });
  },

  updateContent: (content) =>
    set((state) => (state.editor ? { editor: { ...state.editor, content } } : {})),

  setSavePath: (path) =>
    set((state) =>
      state.editor ? { editor: { ...state.editor, name: path, path: path || null } } : {},
    ),

  save: async () => {
    const editor = get().editor;
    if (!editor) return false;
    const target = (editor.path ?? editor.name).trim();
    if (!target) {
      set({ error: "Indiquez un chemin relatif pour enregistrer l'extrait." });
      return false;
    }
    if (!inTauri()) return false;
    set({ saving: true, error: null });
    try {
      const result = await invoke<StudioSaveResult>("studio_save_file", {
        path: target,
        content: editor.content,
        expectedMtime: editor.mtime,
        approved: true,
      });
      set((state) => ({
        saving: false,
        savedAt: Date.now(),
        editor: state.editor
          ? {
              ...state.editor,
              path: result.path,
              name: result.path.split("/").pop() ?? result.path,
              original: state.editor.content,
              mtime: result.mtime,
              fromChat: false,
            }
          : null,
      }));
      // Rafraîchit le dossier parent pour faire apparaître un nouveau fichier.
      const parent = result.path.includes("/")
        ? result.path.slice(0, result.path.lastIndexOf("/"))
        : "";
      await get().loadDir(parent);
      if (get().gitAvailable) await get().refreshGit();
      return true;
    } catch (error) {
      set({ saving: false, error: errorMessage(error) });
      return false;
    }
  },

  openDiff: (diff) => set({ diff, tab: "diff" }),

  closeDiff: () => set({ diff: null, tab: "files" }),

  refreshGit: async () => {
    const root = get().root;
    if (!inTauri()) return;
    if (!root) {
      set({ gitAvailable: false });
      return;
    }
    set({ gitLoading: true, error: null });
    try {
      const available = await invoke<boolean>("studio_git_available");
      if (!available) {
        set({
          gitAvailable: false,
          gitLoading: false,
          gitStatus: null,
          gitLog: null,
          gitBranches: null,
          gitStash: null,
        });
        return;
      }
      const [status, log, branches, stash] = await Promise.all([
        invoke<GitStatusView>("studio_git_status"),
        invoke<GitLogView>("studio_git_log"),
        invoke<GitBranchesView>("studio_git_branches"),
        invoke<GitStashView>("studio_git_stash_list"),
      ]);
      set({
        gitAvailable: true,
        gitLoading: false,
        gitStatus: status,
        gitLog: log,
        gitBranches: branches,
        gitStash: stash,
      });
    } catch (error) {
      set({ gitLoading: false, error: errorMessage(error) });
    }
  },

  openWorktreeDiff: async (staged, path) => {
    if (!inTauri()) return;
    set({ error: null });
    try {
      const result = await invoke<{
        isRepo: boolean;
        staged: boolean;
        path: string | null;
        text: string;
        files: string[];
      }>("studio_git_diff", { staged, path });
      get().openDiff({
        title: path ?? (staged ? "Modifications indexées" : "Modifications locales"),
        text: result.text,
        readOnly: false,
        filePath: path,
        source: "working",
        staged,
      });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  loadBlame: async (path) => {
    if (!inTauri()) return;
    set({ blameLoading: true, error: null });
    try {
      const blame = await invoke<GitBlameView>("studio_git_blame", { path });
      set({ blame, blameLoading: false });
    } catch (error) {
      set({ blameLoading: false, error: errorMessage(error) });
    }
  },

  clearBlame: () => set({ blame: null }),

  applyHunk: async (payload) => {
    if (!inTauri()) return false;
    const editor = get().editor;
    if (editor?.path === payload.path && editor.content !== editor.original) {
      set({
        error:
          "Ce fichier a des modifications non enregistrées : enregistrez-le ou rechargez-le avant d'appliquer un hunk.",
      });
      return false;
    }
    try {
      await invoke("studio_apply_hunk", { request: payload });
      // Recharge l'éditeur si le hunk concerne le fichier ouvert.
      if (editor?.path === payload.path) {
        const file = await invoke<StudioFile>("studio_read_file", {
          path: payload.path,
        });
        if (file.kind === "text" && file.text !== null) {
          set({
            file,
            editor: {
              path: file.path,
              name: file.name,
              content: file.text,
              original: file.text,
              language: file.language,
              mtime: file.mtime,
              fromChat: false,
              readOnly: file.truncated,
              revision: Date.now(),
            },
          });
        }
      }
      const diff = get().diff;
      if (diff?.source === "working") {
        await get().openWorktreeDiff(diff.staged, diff.filePath);
      }
      await get().refreshGit();
      return true;
    } catch (error) {
      set({ error: errorMessage(error) });
      return false;
    }
  },

  stashPush: async (message) => {
    if (!inTauri()) return false;
    try {
      await invoke<string>("studio_git_stash_push", {
        message: message.trim() || null,
        approved: true,
      });
      await get().refreshGit();
      return true;
    } catch (error) {
      set({ error: errorMessage(error) });
      return false;
    }
  },

  stashPop: async (index) => {
    if (!inTauri()) return false;
    try {
      await invoke<string>("studio_git_stash_pop", {
        index,
        approved: true,
      });
      await get().refreshGit();
      return true;
    } catch (error) {
      set({ error: errorMessage(error) });
      return false;
    }
  },

  stagePaths: async (paths) => {
    if (!inTauri() || paths.length === 0) return false;
    set({ error: null });
    try {
      const status = await invoke<GitStatusView>("studio_git_stage", {
        paths,
        approved: true,
      });
      set({ gitStatus: status });
      return true;
    } catch (error) {
      set({ error: errorMessage(error) });
      return false;
    }
  },

  unstagePaths: async (paths) => {
    if (!inTauri() || paths.length === 0) return false;
    set({ error: null });
    try {
      const status = await invoke<GitStatusView>("studio_git_unstage", {
        paths,
        approved: true,
      });
      set({ gitStatus: status });
      return true;
    } catch (error) {
      set({ error: errorMessage(error) });
      return false;
    }
  },

  previewStagedDiff: async () => {
    if (!inTauri()) return "";
    set({ error: null });
    try {
      const result = await invoke<{
        isRepo: boolean;
        staged: boolean;
        path: string | null;
        text: string;
        files: string[];
      }>("studio_git_diff", { staged: true, path: null });
      return result.text;
    } catch (error) {
      set({ error: errorMessage(error) });
      return "";
    }
  },

  commit: async (message, amend) => {
    if (!inTauri()) return null;
    set({ error: null });
    try {
      const result = await invoke<GitCommitResult>("studio_git_commit", {
        message,
        amend,
        approved: true,
      });
      await get().refreshGit();
      return result;
    } catch (error) {
      set({ error: errorMessage(error) });
      return null;
    }
  },

  dismissError: () => set({ error: null }),
}));
