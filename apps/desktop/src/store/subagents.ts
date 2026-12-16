import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type {
  SubagentTemplate,
  SubagentTemplateInput,
  SubagentView,
} from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";

interface SubagentsState {
  views: SubagentView[];
  templates: SubagentTemplate[];
  maxParallel: number;
  load: () => Promise<void>;
  loadTemplates: () => Promise<void>;
  start: (
    repo: string,
    task: string,
    templateId: string | null,
    profileId?: string | null,
  ) => Promise<SubagentView>;
  apply: (view: SubagentView) => void;
  cancel: (id: string) => Promise<void>;
  resume: (id: string) => Promise<SubagentView>;
  saveTemplate: (input: SubagentTemplateInput) => Promise<SubagentTemplate>;
  deleteTemplate: (id: string) => Promise<void>;
  restoreBuiltinTemplates: () => Promise<number>;
  setMaxParallel: (value: number) => Promise<number>;
  setError: (message: string | null) => void;
  error: string | null;
}

export const useSubagentsStore = create<SubagentsState>()((set) => ({
  views: [],
  templates: [],
  maxParallel: 4,
  error: null,

  load: async () => {
    if (!inTauri()) return;
    const [views, templates, maxParallel] = await Promise.allSettled([
      invoke<SubagentView[]>("subagents_list"),
      invoke<SubagentTemplate[]>("subagent_templates_list"),
      invoke<number>("subagent_max_parallel_get"),
    ]);
    const next: Partial<SubagentsState> = {};
    if (views.status === "fulfilled") next.views = views.value;
    else next.error = errorMessage(views.reason);
    if (templates.status === "fulfilled" && Array.isArray(templates.value)) {
      next.templates = templates.value;
    }
    if (
      maxParallel.status === "fulfilled" &&
      typeof maxParallel.value === "number"
    ) {
      next.maxParallel = Math.min(8, Math.max(1, Math.round(maxParallel.value)));
    }
    set(next);
  },

  loadTemplates: async () => {
    if (!inTauri()) return;
    try {
      const templates = await invoke<SubagentTemplate[]>(
        "subagent_templates_list",
      );
      if (Array.isArray(templates)) set({ templates });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  start: async (repo, task, templateId, profileId = null) => {
    const view = await invoke<SubagentView>("subagent_start", {
      repo,
      task,
      templateId,
      profileId,
    });
    set((state) => ({
      views: [...state.views.filter((item) => item.id !== view.id), view],
      error: null,
    }));
    return view;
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

  resume: async (id) => {
    try {
      const view = await invoke<SubagentView>("subagent_resume", { id });
      set((state) => ({
        views: [
          ...state.views.filter((item) => item.id !== view.id),
          view,
        ],
        error: null,
      }));
      return view;
    } catch (error) {
      set({ error: errorMessage(error) });
      throw error;
    }
  },

  saveTemplate: async (input) => {
    const saved = await invoke<SubagentTemplate>("subagent_template_save", {
      template: input,
    });
    set((state) => ({
      templates: state.templates.some((item) => item.id === saved.id)
        ? state.templates.map((item) =>
            item.id === saved.id ? saved : item,
          )
        : [...state.templates, saved],
      error: null,
    }));
    return saved;
  },

  deleteTemplate: async (id) => {
    try {
      await invoke("subagent_template_delete", { id });
      set((state) => ({
        templates: state.templates.filter((item) => item.id !== id),
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  restoreBuiltinTemplates: async () => {
    const restored = await invoke<number>("subagent_templates_restore");
    const templates = await invoke<SubagentTemplate[]>(
      "subagent_templates_list",
    );
    set({ templates: Array.isArray(templates) ? templates : [] });
    return restored;
  },

  setMaxParallel: async (value) => {
    const saved = await invoke<number>("subagent_max_parallel_set", { value });
    const bounded = Math.min(8, Math.max(1, Math.round(saved)));
    set({ maxParallel: bounded });
    return bounded;
  },

  setError: (message) => set({ error: message }),
}));
