/** Variables de prompt : `{{nom}}` ou `{{nom|valeur par défaut}}`. */

export interface PromptVariable {
  name: string;
  defaultValue: string;
}

const VARIABLE_PATTERN = /\{\{\s*([^{}|\s][^{}|]*?)\s*(?:\|([^{}]*))?\}\}/gu;
const STORAGE_PREFIX = "glm.promptVariables.v1:";

/** Variables uniques dans l'ordre d'apparition, avec leur valeur par défaut. */
export function parsePromptVariables(template: string): PromptVariable[] {
  const seen = new Set<string>();
  const variables: PromptVariable[] = [];
  for (const match of template.matchAll(VARIABLE_PATTERN)) {
    const name = (match[1] ?? "").trim();
    if (!name || seen.has(name)) continue;
    seen.add(name);
    variables.push({
      name,
      defaultValue: (match[2] ?? "").trim(),
    });
  }
  return variables;
}

/** Remplace les variables par les valeurs saisies, ou le défaut si vide. */
export function renderPromptTemplate(template: string, values: Record<string, string>): string {
  return template.replace(VARIABLE_PATTERN, (_match, rawName: string, rawDefault?: string) => {
    const name = rawName.trim();
    const entered = values[name];
    if (entered !== undefined && entered.trim().length > 0) {
      return entered;
    }
    return (rawDefault ?? "").trim();
  });
}

export function promptVariableNames(template: string): string[] {
  return parsePromptVariables(template).map((variable) => variable.name);
}

function storageAvailable(): boolean {
  return typeof window !== "undefined" && Boolean(window.localStorage);
}

/** Dernières valeurs saisies pour un prompt donné. */
export function loadPromptVariableValues(promptId: string): Record<string, string> {
  if (!storageAvailable()) return {};
  try {
    const raw = window.localStorage.getItem(`${STORAGE_PREFIX}${promptId}`);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const values: Record<string, string> = {};
    for (const [key, value] of Object.entries(parsed as Record<string, unknown>)) {
      if (typeof value === "string") values[key] = value;
    }
    return values;
  } catch {
    return {};
  }
}

export function savePromptVariableValues(promptId: string, values: Record<string, string>): void {
  if (!storageAvailable()) return;
  try {
    window.localStorage.setItem(`${STORAGE_PREFIX}${promptId}`, JSON.stringify(values));
  } catch {
    // Stockage indisponible : l'insertion reste fonctionnelle.
  }
}
