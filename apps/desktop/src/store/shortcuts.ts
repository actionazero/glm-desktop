import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "../lib/tauri";
import { DEFAULT_SHORTCUT_BINDINGS, SHORTCUT_ACTIONS, normalizeCombo } from "../lib/shortcuts";

interface ShortcutsState {
  bindings: Record<string, string>;
  setFromSettings: (settings: Record<string, string>) => void;
  setShortcut: (actionId: string, combo: string) => Promise<boolean>;
  resetShortcut: (actionId: string) => Promise<void>;
  resetAll: () => Promise<void>;
}

export const useShortcutsStore = create<ShortcutsState>()((set) => ({
  bindings: { ...DEFAULT_SHORTCUT_BINDINGS },

  setFromSettings: (settings) => {
    const bindings: Record<string, string> = { ...DEFAULT_SHORTCUT_BINDINGS };
    for (const action of SHORTCUT_ACTIONS) {
      const raw = settings[`shortcuts.${action.id}`];
      if (typeof raw === "string" && raw.trim()) {
        const combo = normalizeCombo(raw);
        if (combo) bindings[action.id] = combo;
      }
    }
    set({ bindings });
  },

  setShortcut: async (actionId, combo) => {
    const normalized = normalizeCombo(combo);
    if (!normalized) return false;
    if (inTauri()) {
      await invoke("set_setting", { key: `shortcuts.${actionId}`, value: normalized });
    }
    set((state) => ({ bindings: { ...state.bindings, [actionId]: normalized } }));
    return true;
  },

  resetShortcut: async (actionId) => {
    if (inTauri()) {
      await invoke("set_setting", { key: `shortcuts.${actionId}`, value: "" });
    }
    set((state) => ({
      bindings: {
        ...state.bindings,
        [actionId]: DEFAULT_SHORTCUT_BINDINGS[actionId],
      },
    }));
  },

  resetAll: async () => {
    if (inTauri()) {
      await Promise.all(
        SHORTCUT_ACTIONS.map((action) =>
          invoke("set_setting", { key: `shortcuts.${action.id}`, value: "" }).catch(
            () => undefined,
          ),
        ),
      );
    }
    set({ bindings: { ...DEFAULT_SHORTCUT_BINDINGS } });
  },
}));
