/** Snapshot sérialisable de l'hôte transmis au sandbox iframe. */
export interface SandboxHostSnapshot {
  locale: string;
  messages: Record<string, Record<string, string>>;
  selectedProviderId: string | null;
  selectedModel: string | null;
  slot: "view" | "settings";
  settings?: {
    providers: unknown[];
    imageProviderId: string;
    values: Record<string, string>;
  };
}

export interface SandboxAppearance {
  theme: string;
  bodyClassName: string;
  bodyZoom: string;
}

export function buildHostSnapshot(input: {
  locale: string;
  messages: Record<string, Record<string, string>>;
  selectedProviderId: string | null;
  selectedModel: string | null;
  slot: "view" | "settings";
  settingsProviders?: unknown[];
  imageProviderId?: string;
  settingsValues?: Record<string, string>;
  hasSettings: boolean;
}): SandboxHostSnapshot {
  return {
    locale: input.locale,
    messages: input.messages,
    selectedProviderId: input.selectedProviderId,
    selectedModel: input.selectedModel,
    slot: input.slot,
    settings: input.hasSettings
      ? {
          providers: input.settingsProviders ?? [],
          imageProviderId: input.imageProviderId ?? "",
          values: input.settingsValues ?? {},
        }
      : undefined,
  };
}

/** Commandes en lecture seule autorisées pour toute UI de plugin. */
const READ_COMMANDS = ["app_info", "get_settings", "list_providers"] as const;

/** Commandes Tauri utilisées par la Galerie (plugin `plugin-gallery`). */
export const GALLERY_UI_COMMANDS = [
  "images_list",
  "images_providers",
  "images_jobs_list",
  "images_generate",
  "images_enhance_prompt",
  "images_export",
  "images_export_zip",
  "images_favorite",
  "images_delete",
  "images_job_cancel",
  "images_open",
  "images_decline",
  "images_models",
] as const;

interface PermissionRule {
  commands: readonly string[];
  settingsPrefixes?: readonly string[];
}

const PERMISSION_RULES: Record<string, PermissionRule> = {
  gallery: {
    commands: [
      ...READ_COMMANDS,
      "set_setting",
      // Boîte de dialogue native « Enregistrer sous » : le chemin final est
      // toujours choisi par l'utilisateur.
      "plugin:dialog|save",
      ...GALLERY_UI_COMMANDS,
    ],
    // Seuls les réglages d'images et de vision sont modifiables par la Galerie.
    settingsPrefixes: ["images.", "vision."],
  },
  read: {
    commands: READ_COMMANDS,
  },
  // `storage` ouvre l'API hôte window.glmPlugin.storage (namespacée par plugin).
  storage: {
    commands: [],
  },
};

/** Quota total de stockage namespacé par plugin (toutes clés confondues). */
export const PLUGIN_STORAGE_TOTAL_LIMIT = 50_000;
/** Taille maximale (caractères) d'une valeur de stockage de plugin. */
export const PLUGIN_STORAGE_VALUE_LIMIT = 10_000;

/** Taille totale (caractères) du stockage local namespacé d'un plugin. */
export function pluginStorageTotal(plugin: string): number {
  if (typeof window === "undefined") return 0;
  const prefix = `glm-plugin-storage:${plugin}:`;
  let total = 0;
  try {
    for (let index = 0; index < window.localStorage.length; index += 1) {
      const key = window.localStorage.key(index);
      if (key?.startsWith(prefix)) total += window.localStorage.getItem(key)?.length ?? 0;
    }
  } catch {
    return 0;
  }
  return total;
}

/// Vérifie une permission déclarative `commands:<nom>` du manifeste.
export function declaredCommandFromPermission(permission: string): string | null {
  const trimmed = permission.trim();
  const command = trimmed.startsWith("commands:") ? trimmed.slice("commands:".length) : "";
  if (!command || command.length > 64) return null;
  if (!/^[a-z][a-z0-9_]*$/.test(command)) return null;
  return command;
}

/// Clé de stockage locale namespacée par plugin (API hôte v1).
export function pluginStorageKey(plugin: string, key: string): string {
  return `glm-plugin-storage:${plugin}:${key}`;
}

/** Supprime tout le stockage local namespacé d'un plugin (désinstallation). */
export function clearPluginStorage(plugin: string): number {
  if (typeof window === "undefined") return 0;
  const prefix = `glm-plugin-storage:${plugin}:`;
  const keys: string[] = [];
  try {
    for (let index = 0; index < window.localStorage.length; index += 1) {
      const key = window.localStorage.key(index);
      if (key?.startsWith(prefix)) keys.push(key);
    }
    for (const key of keys) window.localStorage.removeItem(key);
  } catch {
    return 0;
  }
  return keys.length;
}

export interface PluginStorageEntry {
  key: string;
  size: number;
}

/** Liste les clés du namespace local d'un plugin avec leur taille (caractères). */
export function pluginStorageKeys(plugin: string): PluginStorageEntry[] {
  if (typeof window === "undefined") return [];
  const prefix = `glm-plugin-storage:${plugin}:`;
  const entries: PluginStorageEntry[] = [];
  try {
    for (let index = 0; index < window.localStorage.length; index += 1) {
      const fullKey = window.localStorage.key(index);
      if (!fullKey?.startsWith(prefix)) continue;
      entries.push({
        key: fullKey.slice(prefix.length),
        size: window.localStorage.getItem(fullKey)?.length ?? 0,
      });
    }
  } catch {
    return [];
  }
  return entries.sort((left, right) => left.key.localeCompare(right.key));
}

/** Supprime une clé du stockage local namespacé d'un plugin. */
export function removePluginStorageKey(plugin: string, key: string): boolean {
  if (typeof window === "undefined" || validateStorageKey(key) !== null) return false;
  try {
    const storageKey = pluginStorageKey(plugin, key);
    const existed = window.localStorage.getItem(storageKey) !== null;
    window.localStorage.removeItem(storageKey);
    return existed;
  } catch {
    return false;
  }
}

export type PluginStorageWriteError = "invalid-key" | "value-too-large" | "quota";

/** Lit la valeur d'une clé namespacée d'un plugin. */
export function getPluginStorageValue(plugin: string, key: string): string | null {
  if (typeof window === "undefined" || validateStorageKey(key) !== null) return null;
  try {
    return window.localStorage.getItem(pluginStorageKey(plugin, key));
  } catch {
    return null;
  }
}

/** Écrit une clé namespacée en respectant la limite par valeur et le quota total. */
export function setPluginStorageValue(
  plugin: string,
  key: string,
  value: string,
): { ok: true } | { ok: false; error: PluginStorageWriteError } {
  if (typeof window === "undefined" || validateStorageKey(key) !== null) {
    return { ok: false, error: "invalid-key" };
  }
  if (typeof value !== "string" || value.length > PLUGIN_STORAGE_VALUE_LIMIT) {
    return { ok: false, error: "value-too-large" };
  }
  try {
    const storageKey = pluginStorageKey(plugin, key);
    const previous = window.localStorage.getItem(storageKey)?.length ?? 0;
    const nextTotal = pluginStorageTotal(plugin) - previous + value.length;
    if (nextTotal > PLUGIN_STORAGE_TOTAL_LIMIT) {
      return { ok: false, error: "quota" };
    }
    window.localStorage.setItem(storageKey, value);
    return { ok: true };
  } catch {
    return { ok: false, error: "quota" };
  }
}

/** Liste les namespaces de plugins présents dans le localStorage. */
export function pluginStorageNamespaces(): string[] {
  if (typeof window === "undefined") return [];
  const prefix = "glm-plugin-storage:";
  const namespaces = new Set<string>();
  try {
    for (let index = 0; index < window.localStorage.length; index += 1) {
      const fullKey = window.localStorage.key(index);
      if (!fullKey?.startsWith(prefix)) continue;
      const rest = fullKey.slice(prefix.length);
      const separator = rest.indexOf(":");
      if (separator > 0) namespaces.add(rest.slice(0, separator));
    }
  } catch {
    return [];
  }
  return [...namespaces].sort();
}

/** Supprime les stockages namespacés des plugins qui ne sont plus installés. */
export function purgeOrphanPluginStorage(installed: string[]): {
  namespaces: number;
  keys: number;
} {
  const known = new Set(installed);
  const orphans = pluginStorageNamespaces().filter((namespace) => !known.has(namespace));
  let keys = 0;
  for (const namespace of orphans) keys += clearPluginStorage(namespace);
  return { namespaces: orphans.length, keys };
}

export type PluginStorageFileError =
  "invalid-json" | "invalid-format" | "invalid-key" | "value-too-large";

export interface PluginStorageFile {
  plugin: string | null;
  entries: Record<string, string>;
}

/** Sérialise le stockage namespacé d'un plugin en JSON portable. */
export function serializePluginStorage(plugin: string): string {
  const entries: Record<string, string> = {};
  for (const entry of pluginStorageKeys(plugin)) {
    entries[entry.key] = getPluginStorageValue(plugin, entry.key) ?? "";
  }
  return JSON.stringify(
    {
      format: "glm-plugin-storage",
      version: 1,
      plugin,
      entries,
    },
    null,
    2,
  );
}

/** Valide et analyse un fichier JSON de stockage plugin. */
export function parsePluginStorageFile(
  text: string,
): { ok: true; data: PluginStorageFile } | { ok: false; error: PluginStorageFileError } {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return { ok: false, error: "invalid-json" };
  }
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) {
    return { ok: false, error: "invalid-format" };
  }
  const record = raw as Record<string, unknown>;
  if (record.format !== undefined && record.format !== "glm-plugin-storage") {
    return { ok: false, error: "invalid-format" };
  }
  const rawEntries = record.entries;
  if (!rawEntries || typeof rawEntries !== "object" || Array.isArray(rawEntries)) {
    return { ok: false, error: "invalid-format" };
  }
  const entries: Record<string, string> = {};
  for (const [key, value] of Object.entries(rawEntries as Record<string, unknown>)) {
    if (validateStorageKey(key) !== null) return { ok: false, error: "invalid-key" };
    if (typeof value !== "string" || value.length > PLUGIN_STORAGE_VALUE_LIMIT) {
      return { ok: false, error: "value-too-large" };
    }
    entries[key] = value;
  }
  return {
    ok: true,
    data: {
      plugin: typeof record.plugin === "string" ? record.plugin : null,
      entries,
    },
  };
}

/** Importe un stockage dans un namespace plugin (`merge` ou `replace`), atomique. */
export function importPluginStorage(
  plugin: string,
  entries: Record<string, string>,
  mode: "merge" | "replace",
):
  | { ok: true; imported: number }
  | { ok: false; error: "invalid-key" | "value-too-large" | "quota" } {
  if (typeof window === "undefined") return { ok: false, error: "quota" };
  const target: Record<string, string> = {};
  if (mode === "merge") {
    for (const entry of pluginStorageKeys(plugin)) {
      target[entry.key] = getPluginStorageValue(plugin, entry.key) ?? "";
    }
  }
  let imported = 0;
  for (const [key, value] of Object.entries(entries)) {
    if (validateStorageKey(key) !== null) return { ok: false, error: "invalid-key" };
    if (typeof value !== "string" || value.length > PLUGIN_STORAGE_VALUE_LIMIT) {
      return { ok: false, error: "value-too-large" };
    }
    target[key] = value;
    imported += 1;
  }
  const total = Object.values(target).reduce((sum, value) => sum + value.length, 0);
  if (total > PLUGIN_STORAGE_TOTAL_LIMIT) return { ok: false, error: "quota" };
  try {
    if (mode === "replace") clearPluginStorage(plugin);
    for (const [key, value] of Object.entries(target)) {
      window.localStorage.setItem(pluginStorageKey(plugin, key), value);
    }
    return { ok: true, imported };
  } catch {
    return { ok: false, error: "quota" };
  }
}

export function validateStorageKey(key: unknown): string | null {
  if (typeof key !== "string" || !/^[A-Za-z0-9._-]{1,80}$/.test(key)) {
    return "Clé de stockage invalide (1–80 caractères alphanumériques, . _ -).";
  }
  return null;
}

export function allowedCommandsFor(permissions: string[]): string[] {
  const commands = new Set<string>();
  for (const permission of permissions) {
    const rule = PERMISSION_RULES[permission];
    if (!rule) continue;
    for (const command of rule.commands) commands.add(command);
  }
  return [...commands].sort();
}

/**
 * Vérifie qu'une commande Tauri demandée par un plugin sandboxé est couverte
 * par ses permissions déclarées. Retourne `null` si autorisée, un message
 * d'erreur sinon.
 */
export function checkPluginInvoke(
  command: string,
  args: unknown,
  permissions: string[],
): string | null {
  if (typeof command !== "string" || !command.trim()) {
    return "Commande Tauri invalide.";
  }
  const allowed = new Set<string>();
  const settingsPrefixes = new Set<string>();
  for (const permission of permissions) {
    const rule = PERMISSION_RULES[permission];
    if (rule) {
      for (const entry of rule.commands) allowed.add(entry);
      for (const prefix of rule.settingsPrefixes ?? []) settingsPrefixes.add(prefix);
    }
    const declared = declaredCommandFromPermission(permission);
    if (declared && !declared.startsWith("plugin_")) {
      allowed.add(declared);
    }
  }
  if (!allowed.has(command)) {
    return `Commande Tauri non autorisée pour le plugin : ${command}`;
  }
  if (command === "set_setting") {
    const input =
      args && typeof args === "object" && !Array.isArray(args)
        ? (args as Record<string, unknown>)
        : {};
    const key = typeof input.key === "string" ? input.key : "";
    if (
      settingsPrefixes.size === 0 ||
      ![...settingsPrefixes].some((prefix) => key.startsWith(prefix))
    ) {
      return `Réglage non autorisé pour le plugin : ${key || "(vide)"}`;
    }
    if (typeof input.value !== "string") {
      return "Valeur de réglage invalide.";
    }
  }
  return null;
}

/** Concatène les feuilles de style de l'hôte pour les réinjecter dans l'iframe. */
export function collectAppCss(): string {
  if (typeof document === "undefined") return "";
  const chunks: string[] = [];
  for (const sheet of Array.from(document.styleSheets)) {
    try {
      for (const rule of Array.from(sheet.cssRules)) {
        chunks.push(rule.cssText);
      }
    } catch {
      // Feuille de style cross-origin : ignorée.
    }
  }
  return chunks.join("\n");
}

export function collectAppearance(): SandboxAppearance {
  if (typeof document === "undefined") {
    return { theme: "", bodyClassName: "", bodyZoom: "" };
  }
  return {
    theme: document.documentElement.dataset.theme ?? "",
    bodyClassName: document.body.className,
    bodyZoom: document.body.style.zoom ?? "",
  };
}

export interface PluginRpcRequest {
  id: number;
  method: "invoke" | "hostCall";
  params: unknown;
}

export function isSandboxMessage(value: unknown): value is Record<string, unknown> {
  return (
    Boolean(value) &&
    typeof value === "object" &&
    typeof (value as { type?: unknown }).type === "string" &&
    (value as { type: string }).type.startsWith("glm-")
  );
}
