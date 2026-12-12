import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "../lib/tauri";

/**
 * Dossier de travail courant, persisté côté Rust (SQLite `settings`).
 * Les chemins reçus sont déjà canoniques et validés par le backend.
 */
interface WorkspaceState {
  workingDir: string | null;
  recentDirs: string[];
  loading: boolean;
  load: () => Promise<void>;
  setWorkingDir: (path: string) => Promise<string>;
  clearWorkingDir: () => Promise<void>;
}

export const useWorkspaceStore = create<WorkspaceState>()((set) => ({
  workingDir: null,
  recentDirs: [],
  loading: false,

  load: async () => {
    if (!inTauri()) return;
    set({ loading: true });
    try {
      const [workingDir, recentDirs] = await Promise.all([
        invoke<string | null>("get_working_dir"),
        invoke<string[]>("list_recent_dirs"),
      ]);
      set({
        workingDir: workingDir && workingDir.trim() ? workingDir : null,
        recentDirs,
        loading: false,
      });
    } catch {
      set({ loading: false });
    }
  },

  setWorkingDir: async (path) => {
    const workingDir = await invoke<string>("set_working_dir", { path });
    const recentDirs = await invoke<string[]>("list_recent_dirs");
    set({ workingDir, recentDirs });
    return workingDir;
  },

  clearWorkingDir: async () => {
    await invoke("clear_working_dir");
    set({ workingDir: null });
  },
}));
