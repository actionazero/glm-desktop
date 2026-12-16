import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SubagentView } from "@glm/shared";
import { useSubagentsStore } from "./subagents";
import { invoke } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => true),
  isTauri: () => true,
}));

function view(overrides: Partial<SubagentView> = {}): SubagentView {
  return {
    id: "a1",
    parentSession: "s1",
    task: "Approche A",
    worktree: "/tmp/wt/a",
    branch: "glm/a",
    profileId: null,
    profileName: null,
    templateId: null,
    templateName: null,
    templateIcon: null,
    budgetUsed: 0,
    budgetTotal: 12,
    budgetExhausted: false,
    tokensIn: 0,
    tokensOut: 0,
    costUsd: 0,
    activeTool: null,
    status: "running",
    reasoning: "",
    output: "",
    logs: [],
    report: "",
    diff: "",
    filesChanged: 0,
    insertions: 0,
    deletions: 0,
    error: null,
    createdAt: 1,
    updatedAt: 1,
    ...overrides,
  };
}

beforeEach(() => {
  useSubagentsStore.setState({
    views: [],
    templates: [],
    maxParallel: 4,
    error: null,
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async () => true);
});

describe("sous-agents", () => {
  it("ajoute puis met à jour un sous-agent", () => {
    useSubagentsStore.getState().apply(view());
    useSubagentsStore.getState().apply(view({ status: "done", report: "ok" }));
    expect(useSubagentsStore.getState().views).toHaveLength(1);
    expect(useSubagentsStore.getState().views[0].status).toBe("done");
  });

  it("arrête un sous-agent via la commande dédiée", async () => {
    useSubagentsStore.getState().apply(view());
    await useSubagentsStore.getState().cancel("a1");
    expect(invoke).toHaveBeenCalledWith("subagent_cancel", { id: "a1" });
  });

  it("reprend un sous-agent interrompu et propage l'erreur éventuelle", async () => {
    useSubagentsStore.getState().apply(view({ status: "interrupted" }));
    vi.mocked(invoke).mockResolvedValueOnce(
      view({ id: "a2", status: "running", task: "mission reprise" }),
    );
    const resumed = await useSubagentsStore.getState().resume("a1");
    expect(invoke).toHaveBeenCalledWith("subagent_resume", { id: "a1" });
    expect(resumed.id).toBe("a2");
    expect(
      useSubagentsStore.getState().views.some((item) => item.id === "a2"),
    ).toBe(true);
    vi.mocked(invoke).mockRejectedValueOnce(new Error("worktree introuvable"));
    await expect(useSubagentsStore.getState().resume("a1")).rejects.toThrow(
      "worktree introuvable",
    );
    expect(useSubagentsStore.getState().error).toContain("worktree introuvable");
  });

  it("charge vues, rôles et parallélisme sans échouer si un appel manque", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "subagents_list") return [view()];
      if (command === "subagent_templates_list") {
        return [
          {
            id: "dev-senior",
            name: "Développeur senior",
            description: "",
            systemPrompt: "x",
            tools: ["read_file"],
            maxIterations: 20,
            defaultModel: null,
            icon: "code",
            isPreset: true,
            sortOrder: 10,
            createdAt: 1,
            updatedAt: 1,
          },
        ];
      }
      if (command === "subagent_max_parallel_get") return 9;
      throw new Error("indisponible");
    });
    await useSubagentsStore.getState().load();
    const state = useSubagentsStore.getState();
    expect(state.views).toHaveLength(1);
    expect(state.templates).toHaveLength(1);
    expect(state.maxParallel).toBe(8);
  });

  it("enregistre, supprime, restaure les rôles et borne le parallélisme", async () => {
    const template = {
      id: "role-new",
      name: "Mon rôle",
      description: "",
      systemPrompt: "x",
      tools: ["read_file"],
      maxIterations: 6,
      defaultModel: null,
      icon: "bot",
      isPreset: false,
      sortOrder: 0,
      createdAt: 1,
      updatedAt: 1,
    };
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "subagent_template_save") return template;
      if (command === "subagent_template_delete") return undefined;
      if (command === "subagent_templates_restore") return 1;
      if (command === "subagent_templates_list") return [template];
      if (command === "subagent_max_parallel_set") {
        return (args as { value: number }).value;
      }
      return true;
    });
    await useSubagentsStore.getState().saveTemplate({
      id: null,
      name: "Mon rôle",
      description: "",
      systemPrompt: "x",
      tools: ["read_file"],
      maxIterations: 6,
      defaultModel: null,
      icon: "bot",
      sortOrder: 0,
    });
    expect(useSubagentsStore.getState().templates).toHaveLength(1);
    await useSubagentsStore.getState().deleteTemplate("role-new");
    expect(useSubagentsStore.getState().templates).toHaveLength(0);
    const restored = await useSubagentsStore.getState().restoreBuiltinTemplates();
    expect(restored).toBe(1);
    expect(useSubagentsStore.getState().templates).toHaveLength(1);
    const parallel = await useSubagentsStore.getState().setMaxParallel(8);
    expect(parallel).toBe(8);
    expect(useSubagentsStore.getState().maxParallel).toBe(8);
  });
});
