import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type { BackgroundTaskView } from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";

export interface TaskToast {
  id: string;
  title: string;
  body: string;
  kind: "done" | "failed" | "stopped";
}

interface TasksState {
  tasks: BackgroundTaskView[];
  toasts: TaskToast[];
  error: string | null;
  load: () => Promise<void>;
  apply: (task: BackgroundTaskView) => void;
  cancel: (id: string) => Promise<void>;
  cancelAll: () => Promise<void>;
  dismissToast: (id: string) => void;
  setError: (message: string | null) => void;
}

const statusLabels: Record<string, string> = {
  done: "Tâche terminée",
  failed: "Tâche en échec",
  stopped: "Tâche arrêtée",
};

export const useTasksStore = create<TasksState>()((set) => ({
  tasks: [],
  toasts: [],
  error: null,

  load: async () => {
    if (!inTauri()) return;
    try {
      set({ tasks: await invoke<BackgroundTaskView[]>("background_list") });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  apply: (task) =>
    set((state) => {
      const previous = state.tasks.find((item) => item.id === task.id);
      const tasks = previous
        ? state.tasks.map((item) => (item.id === task.id ? task : item))
        : [...state.tasks, task];
      const finished =
        previous &&
        previous.status !== task.status &&
        ["done", "failed", "stopped"].includes(task.status);
      if (!finished) return { tasks };
      const toast: TaskToast = {
        id: `${task.id}-${task.status}`,
        title: statusLabels[task.status] ?? "Tâche terminée",
        body: task.name,
        kind: task.status as TaskToast["kind"],
      };
      return { tasks, toasts: [...state.toasts.filter((item) => item.id !== toast.id), toast] };
    }),

  cancel: async (id) => {
    try {
      await invoke<boolean>("background_cancel", { id });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  cancelAll: async () => {
    try {
      await invoke("background_cancel_all");
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  dismissToast: (id) =>
    set((state) => ({ toasts: state.toasts.filter((toast) => toast.id !== id) })),

  setError: (message) => set({ error: message }),
}));
