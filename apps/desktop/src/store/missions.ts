import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type { MissionDetail, MissionSummary } from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";

interface MissionsState {
  missions: MissionSummary[];
  selectedId: string | null;
  detail: MissionDetail | null;
  loading: boolean;
  detailLoading: boolean;
  error: string | null;
  load: () => Promise<void>;
  select: (id: string) => Promise<void>;
  refresh: () => Promise<void>;
  cancel: (id: string) => Promise<void>;
  setError: (message: string | null) => void;
}

export const useMissionsStore = create<MissionsState>()((set, get) => ({
  missions: [],
  selectedId: null,
  detail: null,
  loading: false,
  detailLoading: false,
  error: null,

  load: async () => {
    if (!inTauri()) return;
    set({ loading: true });
    try {
      const missions = await invoke<MissionSummary[]>("missions_list");
      const current = get().selectedId;
      const selectedId =
        current && missions.some((mission) => mission.id === current)
          ? current
          : (missions[0]?.id ?? null);
      set({ missions, selectedId, loading: false, error: null });
      if (selectedId) {
        await get().select(selectedId);
      } else {
        set({ detail: null, detailLoading: false });
      }
    } catch (error) {
      set({ loading: false, error: errorMessage(error) });
    }
  },

  select: async (id) => {
    if (!inTauri()) return;
    set({ selectedId: id, detailLoading: true });
    try {
      const detail = await invoke<MissionDetail | null>("mission_detail", { id });
      if (get().selectedId !== id) return;
      set({ detail, detailLoading: false, error: null });
    } catch (error) {
      set({ detailLoading: false, error: errorMessage(error) });
    }
  },

  refresh: async () => {
    await get().load();
  },

  cancel: async (id) => {
    if (!inTauri()) return;
    try {
      await invoke("mission_cancel", { id });
      await get().load();
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  setError: (message) => set({ error: message }),
}));
