import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type { AgentInfo, AgentRun } from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";

interface FleetState {
  agents: AgentInfo[];
  runs: AgentRun[];
  loading: boolean;
  error: string | null;
  missionOpen: boolean;
  missionDraft: string;
  load: () => Promise<void>;
  start: (repo: string, task: string, agents: string[]) => Promise<AgentRun[]>;
  stop: (runId: string) => Promise<void>;
  remove: (runId: string) => Promise<void>;
  setEnabled: (id: string, enabled: boolean) => Promise<void>;
  setEndpoint: (
    id: string,
    providerId: string | null,
    model: string | null,
  ) => Promise<void>;
  apply: (run: AgentRun) => void;
  setError: (message: string | null) => void;
  setMissionOpen: (open: boolean) => void;
  setMissionDraft: (draft: string) => void;
}

export const useFleetStore = create<FleetState>()((set, get) => ({
  agents: [],
  runs: [],
  loading: false,
  error: null,
  missionOpen: false,
  missionDraft: "",

  load: async () => {
    if (!inTauri()) return;
    set({ loading: true });
    try {
      const [agents, runs] = await Promise.all([
        invoke<AgentInfo[]>("detect_agents"),
        invoke<AgentRun[]>("list_agent_runs"),
      ]);
      set({ agents, runs, loading: false, error: null });
    } catch (error) {
      set({ loading: false, error: errorMessage(error) });
    }
  },

  start: async (repo, task, agents) => {
    const runs = await invoke<AgentRun[]>("start_fleet", {
      repo,
      task,
      agents,
    });
    set((state) => ({
      runs: [
        ...runs,
        ...state.runs.filter(
          (run) => !runs.some((started) => started.id === run.id),
        ),
      ],
      error: null,
    }));
    return runs;
  },

  stop: async (runId) => {
    try {
      await invoke("stop_agent_run", { runId });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  remove: async (runId) => {
    try {
      await invoke("delete_agent_run", { runId });
      set((state) => ({
        runs: state.runs.filter((run) => run.id !== runId),
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  setEnabled: async (id, enabled) => {
    const previous = get().agents;
    set((state) => ({
      agents: state.agents.map((agent) =>
        agent.id === id ? { ...agent, enabled } : agent,
      ),
    }));
    try {
      await invoke("set_agent_enabled", { id, enabled });
    } catch (error) {
      set({ agents: previous, error: errorMessage(error) });
    }
  },

  setEndpoint: async (id, providerId, model) => {
    const previous = get().agents;
    set((state) => ({
      agents: state.agents.map((agent) =>
        agent.id === id
          ? {
              ...agent,
              endpointProvider: providerId,
              endpointModel: providerId ? model : null,
            }
          : agent,
      ),
    }));
    try {
      await invoke("set_agent_endpoint", { id, providerId, model });
    } catch (error) {
      set({ agents: previous, error: errorMessage(error) });
    }
  },

  apply: (run) => {
    set((state) => ({
      runs: state.runs.some((item) => item.id === run.id)
        ? state.runs.map((item) => (item.id === run.id ? run : item))
        : [run, ...state.runs],
    }));
    void get();
  },

  setError: (message) => set({ error: message }),

  setMissionOpen: (open) => set({ missionOpen: open }),

  setMissionDraft: (draft) => set({ missionDraft: draft }),
}));
