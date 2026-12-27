import type {
  MissionPlanTaskPreview,
  MissionTemplate,
  MissionTemplatePlan,
  PlanCritique,
} from "@glm/shared";

export type PlanIssue =
  | { kind: "empty" }
  | { kind: "tooMany" }
  | { kind: "missingId"; index: number }
  | { kind: "missingAgent"; id: string }
  | { kind: "missingPrompt"; id: string }
  | { kind: "duplicateId"; id: string }
  | { kind: "selfDependency"; id: string }
  | { kind: "unknownDependency"; id: string; dependency: string }
  | { kind: "cycle" };

export const MAX_MISSION_PLAN_TASKS = 64;

/** Valide localement le DAG édité (ids, agents, prompts, dépendances, cycles). */
export function validatePlanTasks(tasks: MissionPlanTaskPreview[]): PlanIssue[] {
  const issues: PlanIssue[] = [];
  if (tasks.length === 0) {
    issues.push({ kind: "empty" });
    return issues;
  }
  if (tasks.length > MAX_MISSION_PLAN_TASKS) {
    issues.push({ kind: "tooMany" });
  }
  const trimmedIds = tasks.map((task) => task.id.trim());
  const seen = new Set<string>();
  const duplicates = new Set<string>();
  for (const id of trimmedIds) {
    if (!id) continue;
    if (seen.has(id)) duplicates.add(id);
    seen.add(id);
  }
  tasks.forEach((task, index) => {
    const id = trimmedIds[index];
    if (!id) {
      issues.push({ kind: "missingId", index });
      return;
    }
    if (
      duplicates.has(id) &&
      issues.filter((issue) => issue.kind === "duplicateId" && issue.id === id).length === 0
    ) {
      issues.push({ kind: "duplicateId", id });
    }
    if (!task.agentId.trim()) issues.push({ kind: "missingAgent", id });
    if (!task.prompt.trim()) issues.push({ kind: "missingPrompt", id });
    const deps = task.dependsOn.map((dep) => dep.trim()).filter(Boolean);
    const reported = new Set<string>();
    for (const dep of deps) {
      if (dep === id) {
        issues.push({ kind: "selfDependency", id });
      } else if (!seen.has(dep) && !reported.has(dep)) {
        reported.add(dep);
        issues.push({ kind: "unknownDependency", id, dependency: dep });
      }
    }
  });
  // Détection de cycle sur les identifiants uniques valides.
  const byId = new Map<string, MissionPlanTaskPreview>();
  for (const task of tasks) {
    const id = task.id.trim();
    if (id && !byId.has(id)) byId.set(id, task);
  }
  const state = new Map<string, 0 | 1 | 2>();
  let cycle = false;
  const visit = (id: string) => {
    if (cycle) return;
    const current = state.get(id) ?? 0;
    if (current === 1) {
      cycle = true;
      return;
    }
    if (current === 2) return;
    state.set(id, 1);
    const task = byId.get(id);
    for (const raw of task?.dependsOn ?? []) {
      const dep = raw.trim();
      if (dep !== id && byId.has(dep)) visit(dep);
    }
    state.set(id, 2);
  };
  for (const id of byId.keys()) visit(id);
  if (cycle) issues.push({ kind: "cycle" });
  return issues;
}

export interface MissionPlanFile {
  goal: string;
  acceptance: string;
  requiresVerification: boolean;
  plan: MissionTemplatePlan;
  critique: PlanCritique | null;
}

/** Sérialise un plan édité pour l'export JSON. */
export function serializeMissionPlanFile(input: MissionPlanFile): string {
  return JSON.stringify(
    {
      format: "glm-mission-plan",
      version: 1,
      goal: input.goal.trim(),
      acceptance: input.acceptance.trim(),
      requiresVerification: input.requiresVerification,
      plan: {
        tasks: input.plan.tasks,
        integrationStrategy: input.plan.integrationStrategy || "séquentiel",
      },
      critique: input.critique,
    },
    null,
    2,
  );
}

function normalizeTasks(raw: unknown): MissionPlanTaskPreview[] {
  if (!Array.isArray(raw)) return [];
  return raw
    .filter(
      (entry): entry is Record<string, unknown> => Boolean(entry) && typeof entry === "object",
    )
    .map((entry) => ({
      id: typeof entry.id === "string" ? entry.id : "",
      agentId: typeof entry.agentId === "string" ? entry.agentId : "",
      prompt: typeof entry.prompt === "string" ? entry.prompt : "",
      dependsOn: Array.isArray(entry.dependsOn)
        ? entry.dependsOn.filter((value): value is string => typeof value === "string")
        : [],
      filesScope: Array.isArray(entry.filesScope)
        ? entry.filesScope.filter((value): value is string => typeof value === "string")
        : [],
      acceptance: typeof entry.acceptance === "string" ? entry.acceptance : "",
    }));
}

function normalizeCritique(raw: unknown): PlanCritique | null {
  if (!raw || typeof raw !== "object") return null;
  const record = raw as Record<string, unknown>;
  if (typeof record.verdict !== "string" || typeof record.summary !== "string") return null;
  return {
    verdict: record.verdict,
    summary: record.summary,
    issues: Array.isArray(record.issues)
      ? record.issues.filter((value): value is string => typeof value === "string")
      : [],
  };
}

/** Analyse un fichier JSON de plan de mission (format exporté ou plan brut). */
export function parseMissionPlanFile(
  text: string,
): { ok: true; data: MissionPlanFile } | { ok: false; error: string } {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return { ok: false, error: "JSON invalide." };
  }
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) {
    return { ok: false, error: "Objet JSON attendu." };
  }
  const record = raw as Record<string, unknown>;
  const planRecord =
    record.plan && typeof record.plan === "object" && !Array.isArray(record.plan)
      ? (record.plan as Record<string, unknown>)
      : record;
  const tasks = normalizeTasks(planRecord.tasks);
  if (tasks.length === 0) {
    return { ok: false, error: "Le plan importé ne contient aucune tâche." };
  }
  const issues = validatePlanTasks(tasks);
  if (issues.length > 0) {
    return {
      ok: false,
      error: "Plan importé invalide (identifiants, agents, prompts, dépendances ou cycle).",
    };
  }
  return {
    ok: true,
    data: {
      goal: typeof record.goal === "string" ? record.goal : "",
      acceptance: typeof record.acceptance === "string" ? record.acceptance : "",
      requiresVerification:
        typeof record.requiresVerification === "boolean"
          ? record.requiresVerification
          : tasks.some((task) => task.filesScope.length > 0),
      plan: {
        tasks,
        integrationStrategy:
          typeof planRecord.integrationStrategy === "string" &&
          planRecord.integrationStrategy.trim()
            ? planRecord.integrationStrategy
            : "séquentiel",
      },
      critique: normalizeCritique(record.critique),
    },
  };
}

export type PlanTaskField = "agent" | "prompt" | "acceptance" | "depends" | "files";

export interface PlanTaskChange {
  id: string;
  fields: PlanTaskField[];
  before: MissionPlanTaskPreview;
  after: MissionPlanTaskPreview;
}

export interface PlanDiff {
  added: MissionPlanTaskPreview[];
  removed: MissionPlanTaskPreview[];
  changed: PlanTaskChange[];
}

/** Compare le plan original et le plan édité (tâches ajoutées, supprimées, modifiées). */
export function diffPlanTasks(
  original: MissionPlanTaskPreview[],
  edited: MissionPlanTaskPreview[],
): PlanDiff {
  const originalById = new Map(original.map((task) => [task.id.trim(), task]));
  const editedById = new Map(edited.map((task) => [task.id.trim(), task]));
  const added = edited.filter((task) => !originalById.has(task.id.trim()));
  const removed = original.filter((task) => !editedById.has(task.id.trim()));
  const changed: PlanTaskChange[] = [];
  for (const task of edited) {
    const id = task.id.trim();
    const before = originalById.get(id);
    if (!before) continue;
    const fields: PlanTaskField[] = [];
    if (before.agentId.trim() !== task.agentId.trim()) fields.push("agent");
    if (before.prompt.trim() !== task.prompt.trim()) fields.push("prompt");
    if (before.acceptance.trim() !== task.acceptance.trim()) fields.push("acceptance");
    if (before.dependsOn.join("\u0000") !== task.dependsOn.join("\u0000")) fields.push("depends");
    if (before.filesScope.join("\u0000") !== task.filesScope.join("\u0000")) fields.push("files");
    if (fields.length > 0) changed.push({ id, fields, before, after: task });
  }
  return { added, removed, changed };
}

export interface MissionLibraryTemplateInput {
  name: string;
  goal: string;
  acceptance: string;
  requiresVerification: boolean;
  plan: MissionTemplatePlan;
  critique: PlanCritique | null;
  tags: string[];
}

/** Sérialise toute la bibliothèque de modèles de plans en JSON portable. */
export function serializeMissionLibrary(templates: MissionTemplate[]): string {
  return JSON.stringify(
    {
      format: "glm-mission-templates",
      version: 1,
      templates: templates.map((template) => ({
        name: template.name,
        goal: template.goal,
        acceptance: template.acceptance,
        requiresVerification: template.requiresVerification,
        plan: {
          tasks: template.plan.tasks,
          integrationStrategy: template.plan.integrationStrategy || "séquentiel",
        },
        critique: template.critique,
        tags: template.tags ?? [],
      })),
    },
    null,
    2,
  );
}

/** Analyse et valide un fichier JSON de bibliothèque de modèles. */
export function parseMissionLibrary(
  text: string,
): { ok: true; templates: MissionLibraryTemplateInput[] } | { ok: false; error: string } {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return { ok: false, error: "JSON invalide." };
  }
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) {
    return { ok: false, error: "Objet JSON attendu." };
  }
  const record = raw as Record<string, unknown>;
  if (record.format !== undefined && record.format !== "glm-mission-templates") {
    return { ok: false, error: "Format de bibliothèque de modèles invalide." };
  }
  if (!Array.isArray(record.templates)) {
    return { ok: false, error: "Liste `templates` requise." };
  }
  if (record.templates.length > 100) {
    return { ok: false, error: "Bibliothèque limitée à 100 modèles." };
  }
  const templates: MissionLibraryTemplateInput[] = [];
  for (const entry of record.templates) {
    if (!entry || typeof entry !== "object" || Array.isArray(entry)) {
      return { ok: false, error: "Modèle invalide dans la bibliothèque." };
    }
    const item = entry as Record<string, unknown>;
    const name = typeof item.name === "string" ? item.name.trim() : "";
    if (!name) return { ok: false, error: "Modèle sans nom." };
    const goal = typeof item.goal === "string" ? item.goal : "";
    const acceptance = typeof item.acceptance === "string" ? item.acceptance : "";
    const planRecord =
      item.plan && typeof item.plan === "object" && !Array.isArray(item.plan)
        ? (item.plan as Record<string, unknown>)
        : {};
    const tasks = normalizeTasks(planRecord.tasks);
    if (tasks.length === 0 || validatePlanTasks(tasks).length > 0) {
      return { ok: false, error: `Plan invalide pour le modèle « ${name} ».` };
    }
    const tags = Array.isArray(item.tags)
      ? item.tags
          .filter((tag): tag is string => typeof tag === "string")
          .map((tag) => tag.trim())
          .filter(Boolean)
          .slice(0, 8)
      : [];
    templates.push({
      name,
      goal,
      acceptance,
      requiresVerification:
        typeof item.requiresVerification === "boolean"
          ? item.requiresVerification
          : tasks.some((task) => task.filesScope.length > 0),
      plan: {
        tasks,
        integrationStrategy:
          typeof planRecord.integrationStrategy === "string" &&
          planRecord.integrationStrategy.trim()
            ? planRecord.integrationStrategy
            : "séquentiel",
      },
      critique: normalizeCritique(item.critique),
      tags,
    });
  }
  return { ok: true, templates };
}
