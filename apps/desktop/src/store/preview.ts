import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { errorMessage, inTauri } from "../lib/tauri";

interface PreviewState {
  url: string;
  error: string | null;
  setUrl: (url: string) => void;
  load: () => Promise<void>;
  open: (url: string) => Promise<void>;
  setError: (message: string | null) => void;
}

export const usePreviewStore = create<PreviewState>()((set) => ({
  url: "",
  error: null,

  setUrl: (url) => set({ url }),

  load: async () => {
    if (!inTauri()) return;
    try {
      set({ url: await invoke<string>("browser_current_url") });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  open: async (url) => {
    set({ url });
    if (!inTauri()) return;
    try {
      await invoke("open_browser_preview", { url });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  setError: (message) => set({ error: message }),
}));
