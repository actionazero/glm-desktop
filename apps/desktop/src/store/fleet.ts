import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type { AgentInfo, AgentReliability, AgentRun, FleetReplan, FleetTask } from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";

export interface FleetPlannerSelection {
  providerId: string | null;
  model: string | null;
}

interface FleetState {
  agents: AgentInfo[];
  runs: AgentRun[];
  tasks: FleetTask[];
  replans: FleetReplan[];
  reliability: Record<string, AgentReliability>;
  loading: boolean;
  error: string | null;
  missionOpen: boolean;
  missionDraft: string;
  load: () => Promise<void>;
  start: (
    repo: string,
    task: string,
    agents: string[],
    planner?: FleetPlannerSelection,
  ) => Promise<AgentRun[]>;
  stop: (runId: string) => Promise<void>;
  remove: (runId: string) => Promise<void>;
  retryTask: (runId: string, taskId: string) => Promise<void>;
  setEnabled: (id: string, enabled: boolean) => Promise<void>;
  setEndpoint: (id: string, providerId: string | null, model: string | null) => Promise<void>;
  apply: (run: AgentRun) => void;
  applyTask: (task: FleetTask) => void;
  applyReplan: (replan: FleetReplan) => void;
  setError: (message: string | null) => void;
  setMissionOpen: (open: boolean) => void;
  setMissionDraft: (draft: string) => void;
}

export const useFleetStore = create<FleetState>()((set, get) => ({
  agents: [],
  runs: [],
  tasks: [],
  replans: [],
  reliability: {},
  loading: false,
  error: null,
  missionOpen: false,
  missionDraft: "",

  load: async () => {
    if (!inTauri()) return;
    set({ loading: true });
    try {
      const [agents, runs, tasks, replans, reliabilityList] = await Promise.all([
        invoke<AgentInfo[]>("detect_agents"),
        invoke<AgentRun[]>("list_agent_runs"),
        invoke<FleetTask[]>("list_fleet_tasks", { runId: null }),
        invoke<FleetReplan[]>("list_fleet_replans", { runId: null }).catch(() => []),
        invoke<AgentReliability[]>("agent_reliability").catch(() => []),
      ]);
      const reliability: Record<string, AgentReliability> = {};
      for (const entry of Array.isArray(reliabilityList) ? reliabilityList : []) {
        reliability[entry.agentId] = entry;
      }
      set({
        agents,
        runs,
        tasks: tasks ?? [],
        replans: Array.isArray(replans) ? replans : [],
        reliability,
        loading: false,
        error: null,
      });
    } catch (error) {
      set({ loading: false, error: errorMessage(error) });
    }
  },

  start: async (repo, task, agents, planner) => {
    const runs = await invoke<AgentRun[]>("start_fleet", {
      repo,
      task,
      agents,
      providerId: planner?.providerId ?? null,
      model: planner?.model ?? null,
    });
    set((state) => ({
      runs: [
        ...runs,
        ...state.runs.filter((run) => !runs.some((started) => started.id === run.id)),
      ],
      error: null,
    }));
    // Un plan DAG crée ses exécutions de façon asynchrone : on recharge pour
    // afficher immédiatement le graphe et les runs déjà lancés.
    void get().load();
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

  retryTask: async (runId, taskId) => {
    try {
      const task = await invoke<FleetTask>("retry_fleet_task", {
        runId,
        taskId,
      });
      set((state) => ({
        tasks: state.tasks.some((item) => item.runId === task.runId && item.taskId === task.taskId)
          ? state.tasks.map((item) =>
              item.runId === task.runId && item.taskId === task.taskId ? task : item,
            )
          : [...state.tasks, task],
        error: null,
      }));
    } catch (error) {
      set({ error: errorMessage(error) });
      throw error;
    }
  },

  setEnabled: async (id, enabled) => {
    const previous = get().agents;
    set((state) => ({
      agents: state.agents.map((agent) => (agent.id === id ? { ...agent, enabled } : agent)),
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

  applyTask: (task) => {
    set((state) => ({
      tasks: state.tasks.some((item) => item.runId === task.runId && item.taskId === task.taskId)
        ? state.tasks.map((item) =>
            item.runId === task.runId && item.taskId === task.taskId ? task : item,
          )
        : [...state.tasks, task],
    }));
  },

  applyReplan: (replan) => {
    set((state) => ({
      replans: state.replans.some((item) => item.id === replan.id)
        ? state.replans.map((item) => (item.id === replan.id ? replan : item))
        : [...state.replans, replan],
    }));
  },

  setError: (message) => set({ error: message }),

  setMissionOpen: (open) => set({ missionOpen: open }),

  setMissionDraft: (draft) => set({ missionDraft: draft }),
}));
