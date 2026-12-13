import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type {
  AutomationInput,
  AutomationRecord,
  AutomationRun,
  PromptInput,
  PromptItem,
  SubagentProfile,
  SubagentProfileInput,
  ToolCatalogEntry,
} from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";

interface AutomationsState {
  automations: AutomationRecord[];
  runs: AutomationRun[];
  prompts: PromptItem[];
  profiles: SubagentProfile[];
  tools: ToolCatalogEntry[];
  loading: boolean;
  error: string | null;
  notice: string | null;
  load: () => Promise<void>;
  loadRuns: (automationId?: string | null) => Promise<void>;
  save: (input: AutomationInput) => Promise<AutomationRecord>;
  remove: (id: string) => Promise<void>;
  toggle: (id: string, enabled: boolean) => Promise<void>;
  runNow: (id: string) => Promise<AutomationRun | null>;
  cancelRun: (runId: string) => Promise<void>;
  savePrompt: (input: PromptInput) => Promise<PromptItem>;
  deletePrompt: (id: string) => Promise<void>;
  duplicatePrompt: (id: string) => Promise<PromptItem>;
  importPrompts: (json: string) => Promise<number>;
  exportPrompts: () => Promise<string>;
  saveProfile: (input: SubagentProfileInput) => Promise<SubagentProfile>;
  deleteProfile: (id: string) => Promise<void>;
  applyRun: (run: AutomationRun) => void;
  applyAutomation: (automation: AutomationRecord) => void;
  setError: (message: string | null) => void;
  setNotice: (message: string | null) => void;
}

export const useAutomationsStore = create<AutomationsState>()((set, get) => ({
  automations: [],
  runs: [],
  prompts: [],
  profiles: [],
  tools: [],
  loading: false,
  error: null,
  notice: null,

  load: async () => {
    if (!inTauri()) return;
    set({ loading: true });
    try {
      const [automations, prompts, profiles, tools] = await Promise.all([
        invoke<AutomationRecord[]>("automations_list"),
        invoke<PromptItem[]>("prompts_list"),
        invoke<SubagentProfile[]>("subagent_profiles_list"),
        invoke<ToolCatalogEntry[]>("tools_catalog"),
      ]);
      set({
        automations,
        prompts,
        profiles,
        tools,
        loading: false,
        error: null,
      });
      await get().loadRuns();
    } catch (error) {
      set({ loading: false, error: errorMessage(error) });
    }
  },

  loadRuns: async (automationId) => {
    if (!inTauri()) return;
    try {
      set({
        runs: await invoke<AutomationRun[]>("automation_runs_list", {
          automationId: automationId ?? null,
          limit: 120,
        }),
      });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  save: async (input) => {
    const saved = await invoke<AutomationRecord>("automation_save", {
      automation: input,
    });
    set((state) => ({
      automations: state.automations.some((item) => item.id === saved.id)
        ? state.automations.map((item) =>
            item.id === saved.id ? saved : item,
          )
        : [saved, ...state.automations],
      error: null,
    }));
    return saved;
  },

  remove: async (id) => {
    try {
      await invoke("automation_delete", { id });
      set((state) => ({
        automations: state.automations.filter((item) => item.id !== id),
        runs: state.runs.filter((run) => run.automationId !== id),
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  toggle: async (id, enabled) => {
    try {
      await invoke("automation_set_enabled", { id, enabled });
      set((state) => ({
        automations: state.automations.map((item) =>
          item.id === id ? { ...item, enabled } : item,
        ),
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  runNow: async (id) => {
    try {
      const run = await invoke<AutomationRun | null>("automation_run_now", {
        id,
      });
      await get().loadRuns();
      return run;
    } catch (error) {
      set({ error: errorMessage(error) });
      return null;
    }
  },

  cancelRun: async (runId) => {
    try {
      await invoke<boolean>("automation_cancel_run", { runId });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  savePrompt: async (input) => {
    const saved = await invoke<PromptItem>("prompt_save", { prompt: input });
    set((state) => ({
      prompts: state.prompts.some((item) => item.id === saved.id)
        ? state.prompts.map((item) => (item.id === saved.id ? saved : item))
        : [saved, ...state.prompts],
      error: null,
    }));
    return saved;
  },

  deletePrompt: async (id) => {
    try {
      await invoke("prompt_delete", { id });
      set((state) => ({
        prompts: state.prompts.filter((item) => item.id !== id),
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  duplicatePrompt: async (id) => {
    const copy = await invoke<PromptItem>("prompt_duplicate", { id });
    set((state) => ({ prompts: [copy, ...state.prompts] }));
    return copy;
  },

  importPrompts: async (json) => {
    const imported = await invoke<PromptItem[]>("prompts_import", { json });
    set((state) => ({ prompts: [...imported, ...state.prompts] }));
    return imported.length;
  },

  exportPrompts: async () => invoke<string>("prompts_export"),

  saveProfile: async (input) => {
    const saved = await invoke<SubagentProfile>("subagent_profile_save", {
      profile: input,
    });
    set((state) => ({
      profiles: state.profiles.some((item) => item.id === saved.id)
        ? state.profiles.map((item) => (item.id === saved.id ? saved : item))
        : [...state.profiles, saved],
      error: null,
    }));
    return saved;
  },

  deleteProfile: async (id) => {
    try {
      await invoke("subagent_profile_delete", { id });
      set((state) => ({
        profiles: state.profiles.filter((item) => item.id !== id),
        automations: state.automations.map((item) =>
          item.profileId === id ? { ...item, profileId: null } : item,
        ),
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  applyRun: (run) => {
    set((state) => ({
      runs: state.runs.some((item) => item.id === run.id)
        ? state.runs.map((item) => (item.id === run.id ? run : item))
        : [run, ...state.runs],
      automations: state.automations.map((item) =>
        item.id === run.automationId
          ? { ...item, lastRunAt: run.endedAt ?? item.lastRunAt }
          : item,
      ),
    }));
  },

  applyAutomation: (automation) => {
    set((state) => ({
      automations: state.automations.some((item) => item.id === automation.id)
        ? state.automations.map((item) =>
            item.id === automation.id ? automation : item,
          )
        : [...state.automations, automation],
    }));
  },

  setError: (message) => set({ error: message }),
  setNotice: (message) => set({ notice: message }),
}));
