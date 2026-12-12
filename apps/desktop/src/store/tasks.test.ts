import { beforeEach, describe, expect, it, vi } from "vitest";
import type { BackgroundTaskView } from "@glm/shared";
import { useTasksStore } from "./tasks";
import { invoke } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
  isTauri: () => true,
}));

function task(overrides: Partial<BackgroundTaskView> = {}): BackgroundTaskView {
  return {
    id: "t1",
    name: "build",
    command: "npm run build",
    status: "running",
    output: "",
    exitCode: null,
    startedAt: 1,
    endedAt: null,
    ...overrides,
  };
}

beforeEach(() => {
  useTasksStore.setState({ tasks: [], toasts: [], error: null });
  vi.mocked(invoke).mockClear();
});

describe("tâches d'arrière-plan", () => {
  it("ajoute une tâche et met à jour son statut", () => {
    useTasksStore.getState().apply(task());
    useTasksStore.getState().apply(task({ status: "done", exitCode: 0, endedAt: 10 }));
    const state = useTasksStore.getState();
    expect(state.tasks).toHaveLength(1);
    expect(state.tasks[0].status).toBe("done");
  });

  it("émet un toast à la fin d'une tâche", () => {
    useTasksStore.getState().apply(task());
    useTasksStore.getState().apply(task({ status: "failed", exitCode: 1, endedAt: 10 }));
    const toasts = useTasksStore.getState().toasts;
    expect(toasts).toHaveLength(1);
    expect(toasts[0].kind).toBe("failed");
    useTasksStore.getState().dismissToast(toasts[0].id);
    expect(useTasksStore.getState().toasts).toHaveLength(0);
  });

  it("annule une tâche via la commande dédiée", async () => {
    await useTasksStore.getState().cancel("t1");
    expect(invoke).toHaveBeenCalledWith("background_cancel", { id: "t1" });
  });
});
