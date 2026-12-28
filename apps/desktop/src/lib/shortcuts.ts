import type { MessageKey } from "../i18n";

export interface ShortcutActionDef {
  id: string;
  labelKey: MessageKey;
  defaultCombo: string;
}

/** Actions globales remappables (combinaisons canoniques « Mod+Shift+K »). */
export const SHORTCUT_ACTIONS: ShortcutActionDef[] = [
  { id: "settings", labelKey: "settings.shortcuts.action.settings", defaultCombo: "Mod+," },
  { id: "palette", labelKey: "settings.shortcuts.action.palette", defaultCombo: "Mod+K" },
  { id: "composer", labelKey: "settings.shortcuts.action.composer", defaultCombo: "Mod+L" },
  { id: "resume", labelKey: "settings.shortcuts.action.resume", defaultCombo: "Mod+Shift+Enter" },
  { id: "terminal", labelKey: "settings.shortcuts.action.terminal", defaultCombo: "Mod+Backquote" },
  {
    id: "modelPicker",
    labelKey: "settings.shortcuts.action.modelPicker",
    defaultCombo: "Mod+Shift+P",
  },
  { id: "newChat", labelKey: "settings.shortcuts.action.newChat", defaultCombo: "Mod+Shift+N" },
  { id: "search", labelKey: "settings.shortcuts.action.search", defaultCombo: "Mod+Shift+S" },
  { id: "compare", labelKey: "settings.shortcuts.action.compare", defaultCombo: "Mod+Shift+D" },
  { id: "lock", labelKey: "settings.shortcuts.action.lock", defaultCombo: "Mod+Shift+X" },
  { id: "bots", labelKey: "settings.shortcuts.action.bots", defaultCombo: "Mod+B" },
  { id: "memory", labelKey: "settings.shortcuts.action.memory", defaultCombo: "Mod+M" },
  { id: "mcp", labelKey: "settings.shortcuts.action.mcp", defaultCombo: "Mod+Shift+M" },
  { id: "skills", labelKey: "settings.shortcuts.action.skills", defaultCombo: "Mod+Shift+K" },
  { id: "web", labelKey: "settings.shortcuts.action.web", defaultCombo: "Mod+Shift+W" },
  {
    id: "connections",
    labelKey: "settings.shortcuts.action.connections",
    defaultCombo: "Mod+Shift+C",
  },
  { id: "fleet", labelKey: "settings.shortcuts.action.fleet", defaultCombo: "Mod+Shift+F" },
  {
    id: "tasksPanel",
    labelKey: "settings.shortcuts.action.tasksPanel",
    defaultCombo: "Mod+Shift+T",
  },
  { id: "studio", labelKey: "settings.shortcuts.action.studio", defaultCombo: "Mod+Shift+G" },
  {
    id: "automations",
    labelKey: "settings.shortcuts.action.automations",
    defaultCombo: "Mod+Shift+A",
  },
  {
    id: "previewPanel",
    labelKey: "settings.shortcuts.action.previewPanel",
    defaultCombo: "Mod+Shift+U",
  },
  {
    id: "conversation",
    labelKey: "settings.shortcuts.action.conversation",
    defaultCombo: "Mod+Shift+V",
  },
];

export const DEFAULT_SHORTCUT_BINDINGS: Record<string, string> = Object.fromEntries(
  SHORTCUT_ACTIONS.map((action) => [action.id, action.defaultCombo]),
);

const MODIFIER_KEYS = new Set(["Control", "Meta", "Alt", "Shift", "OS", "AltGraph"]);

function normalizeKey(key: string): string {
  if (key === "`") return "Backquote";
  if (key === " ") return "Space";
  if (key.length === 1) return key.toUpperCase();
  return key;
}

/** Convertit un événement clavier en combinaison canonique (null si invalide). */
export function comboFromEvent(
  event: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey"> & {
    code?: string;
  },
): string | null {
  if (!event.key || MODIFIER_KEYS.has(event.key)) return null;
  const mod = event.ctrlKey || event.metaKey;
  if (!mod && !event.altKey) return null;
  const parts: string[] = [];
  if (mod) parts.push("Mod");
  if (event.altKey) parts.push("Alt");
  if (event.shiftKey) parts.push("Shift");
  // Touche physique « backquote » : sur AZERTY elle produit « ² » (ou « ~ »),
  // mais doit déclencher le raccourci Ctrl + ` par défaut comme sur QWERTY.
  const key =
    event.code === "Backquote" && event.key !== "`" ? "Backquote" : normalizeKey(event.key);
  parts.push(key);
  return parts.join("+");
}

/** Normalise une combinaison stockée en base. */
export function normalizeCombo(raw: string): string | null {
  const parts = raw
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);
  if (parts.length === 0) return null;
  let mod = false;
  let alt = false;
  let shift = false;
  let key: string | null = null;
  for (const part of parts) {
    const lower = part.toLowerCase();
    if (
      lower === "mod" ||
      lower === "ctrl" ||
      lower === "control" ||
      lower === "meta" ||
      lower === "cmd" ||
      lower === "command"
    ) {
      mod = true;
    } else if (lower === "alt" || lower === "option") {
      alt = true;
    } else if (lower === "shift") {
      shift = true;
    } else {
      if (key != null) return null;
      key = normalizeKey(part);
    }
  }
  if (!key || (!mod && !alt)) return null;
  const combo: string[] = [];
  if (mod) combo.push("Mod");
  if (alt) combo.push("Alt");
  if (shift) combo.push("Shift");
  combo.push(key);
  return combo.join("+");
}

export function formatCombo(combo: string): string {
  const parts = combo.split("+");
  const key = parts[parts.length - 1] ?? "";
  const modifiers = parts.slice(0, -1);
  const labels: Record<string, string> = {
    Mod: "Ctrl",
    Alt: "Alt",
    Shift: "Shift",
  };
  const keyLabels: Record<string, string> = {
    Backquote: "`",
    Space: "Espace",
    Enter: "Entrée",
    Escape: "Échap",
    ArrowUp: "↑",
    ArrowDown: "↓",
    ArrowLeft: "←",
    ArrowRight: "→",
    Delete: "Suppr",
    Backspace: "Retour",
  };
  return [...modifiers.map((part) => labels[part] ?? part), keyLabels[key] ?? key].join(" + ");
}

/** Retourne l'identifiant de l'action déjà liée à la combinaison, hors action courante. */
export function findShortcutConflict(
  bindings: Record<string, string>,
  actionId: string,
  combo: string,
): string | null {
  for (const action of SHORTCUT_ACTIONS) {
    if (action.id !== actionId && bindings[action.id] === combo) return action.id;
  }
  return null;
}
