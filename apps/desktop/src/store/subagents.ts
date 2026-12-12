import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type { SubagentView } from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";

interface SubagentsState {
  views: SubagentView[];
  load: () => Promise<void>;
  apply: (view: SubagentView) => void;
  cancel: (id: string) => Promise<void>;
  setError: (message: string | null) => void;
  error: string | null;
}

export const useSubagentsStore = create<SubagentsState>()((set) => ({
  views: [],
  error: null,

  load: async () => {
    if (!inTauri()) return;
    try {
      set({ views: await invoke<SubagentView[]>("subagents_list") });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  apply: (view) =>
    set((state) => ({
      views: state.views.some((item) => item.id === view.id)
        ? state.views.map((item) => (item.id === view.id ? view : item))
        : [...state.views, view],
    })),

  cancel: async (id) => {
    try {
      await invoke<boolean>("subagent_cancel", { id });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  setError: (message) => set({ error: message }),
}));
