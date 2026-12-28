import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type { LockStatus } from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";

interface LockState {
  status: LockStatus | null;
  locked: boolean;
  ready: boolean;
  busy: boolean;
  error: string | null;
  init: () => Promise<void>;
  refresh: () => Promise<void>;
  lock: () => void;
  verify: (passphrase: string) => Promise<boolean>;
  enable: (passphrase: string, idleMinutes: number) => Promise<boolean>;
  disable: (passphrase: string) => Promise<boolean>;
  clearError: () => void;
}

export const useLockStore = create<LockState>()((set, get) => ({
  status: null,
  locked: false,
  ready: false,
  busy: false,
  error: null,

  init: async () => {
    if (!inTauri()) {
      set({ ready: true, locked: false, status: null });
      return;
    }
    try {
      const status = await invoke<LockStatus>("app_lock_status");
      set({ status, locked: Boolean(status?.enabled), ready: true });
    } catch {
      set({ ready: true });
    }
  },

  refresh: async () => {
    if (!inTauri()) return;
    try {
      const status = await invoke<LockStatus>("app_lock_status");
      set((state) => ({
        status,
        // Si le verrouillage a été désactivé, on ne reste pas bloqué.
        locked: status?.enabled ? state.locked : false,
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  lock: () => {
    const { status } = get();
    if (status?.enabled) set({ locked: true, error: null });
  },

  verify: async (passphrase) => {
    if (!inTauri()) {
      set({ locked: false });
      return true;
    }
    set({ busy: true, error: null });
    try {
      const ok = await invoke<boolean>("app_lock_verify", { passphrase });
      if (ok) set({ locked: false, error: null });
      return ok;
    } catch (error) {
      set({ error: errorMessage(error) });
      return false;
    } finally {
      set({ busy: false });
    }
  },

  enable: async (passphrase, idleMinutes) => {
    set({ busy: true, error: null });
    try {
      const status = await invoke<LockStatus>("app_lock_enable", {
        passphrase,
        idleMinutes,
      });
      set({ status, locked: false, error: null });
      return true;
    } catch (error) {
      set({ error: errorMessage(error) });
      return false;
    } finally {
      set({ busy: false });
    }
  },

  disable: async (passphrase) => {
    set({ busy: true, error: null });
    try {
      const status = await invoke<LockStatus>("app_lock_disable", { passphrase });
      set({ status, locked: false, error: null });
      return true;
    } catch (error) {
      set({ error: errorMessage(error) });
      return false;
    } finally {
      set({ busy: false });
    }
  },

  clearError: () => set({ error: null }),
}));
