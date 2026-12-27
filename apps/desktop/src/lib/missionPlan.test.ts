import { describe, expect, it } from "vitest";
import {
  diffPlanTasks,
  parseMissionPlanFile,
  serializeMissionPlanFile,
  validatePlanTasks,
} from "./missionPlan";
import type { MissionPlanTaskPreview } from "@glm/shared";

function task(overrides: Partial<MissionPlanTaskPreview> = {}): MissionPlanTaskPreview {
  return {
    id: "t1",
    agentId: "opencode",
    prompt: "Analyser",
    dependsOn: [],
    filesScope: ["src/lib.rs"],
    acceptance: "diagnostic",
    ...overrides,
  };
}

describe("missionPlan — validation et import/export", () => {
  it("valide un DAG correct et signale ids, prompts, dépendances et cycles", () => {
    expect(validatePlanTasks([])).toEqual([{ kind: "empty" }]);
    expect(validatePlanTasks([task(), task({ id: "t2", dependsOn: ["t1"] })])).toEqual([]);
    expect(validatePlanTasks([task({ id: "" })])[0]).toEqual({ kind: "missingId", index: 0 });
    expect(validatePlanTasks([task({ agentId: " " })])[0]).toEqual({
      kind: "missingAgent",
      id: "t1",
    });
    expect(validatePlanTasks([task({ prompt: "" })]).some((i) => i.kind === "missingPrompt")).toBe(
      true,
    );
    expect(validatePlanTasks([task(), task()]).some((i) => i.kind === "duplicateId")).toBe(true);
    expect(
      validatePlanTasks([task({ dependsOn: ["t1"] })]).some((i) => i.kind === "selfDependency"),
    ).toBe(true);
    expect(
      validatePlanTasks([task({ dependsOn: ["inconnue"] })]).some(
        (i) => i.kind === "unknownDependency" && i.dependency === "inconnue",
      ),
    ).toBe(true);
    const cycle = validatePlanTasks([
      task({ id: "t1", dependsOn: ["t2"] }),
      task({ id: "t2", dependsOn: ["t1"] }),
    ]);
    expect(cycle.some((i) => i.kind === "cycle")).toBe(true);
  });

  it("exporte puis réimporte un plan JSON complet", () => {
    const exported = serializeMissionPlanFile({
      goal: "Corriger",
      acceptance: "tests verts",
      requiresVerification: true,
      plan: { tasks: [task()], integrationStrategy: "séquentiel" },
      critique: { verdict: "approve", summary: "OK", issues: [] },
    });
    const parsed = parseMissionPlanFile(exported);
    expect(parsed.ok).toBe(true);
    if (parsed.ok) {
      expect(parsed.data.goal).toBe("Corriger");
      expect(parsed.data.plan.tasks).toHaveLength(1);
      expect(parsed.data.critique?.verdict).toBe("approve");
    }
    expect(parseMissionPlanFile("pas du json").ok).toBe(false);
    expect(parseMissionPlanFile('{"plan":{"tasks":[]}}').ok).toBe(false);
    expect(
      parseMissionPlanFile(
        JSON.stringify({ plan: { tasks: [task(), task()], integrationStrategy: "séquentiel" } }),
      ).ok,
    ).toBe(false);
  });

  it("calcule les différences entre plan original et plan édité", () => {
    const original = [
      task(),
      task({ id: "t2", agentId: "codex", prompt: "Corriger", acceptance: "tests" }),
    ];
    const edited = [
      task({ filesScope: ["src/a.rs"], prompt: "Analyser modifié", dependsOn: [] }),
      task({
        id: "t2",
        agentId: "codex",
        prompt: "Corriger",
        acceptance: "tests",
        dependsOn: ["t1"],
      }),
      task({ id: "t3", prompt: "Vérifier" }),
    ];
    const diff = diffPlanTasks(original, edited);
    expect(diff.added.map((entry) => entry.id)).toEqual(["t3"]);
    expect(diff.removed).toEqual([]);
    expect(diff.changed).toHaveLength(2);
    expect(diff.changed[0].fields).toEqual(["prompt", "files"]);
    expect(diff.changed[1].fields).toEqual(["depends"]);
    const removed = diffPlanTasks(edited, [edited[0]]);
    expect(removed.removed.map((entry) => entry.id)).toEqual(["t2", "t3"]);
    expect(removed.changed).toEqual([]);
  });
});
