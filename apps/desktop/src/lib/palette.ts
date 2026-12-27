import { invoke } from "@tauri-apps/api/core";
import type { PaletteGroup, PaletteGroupKind, PaletteItem, PaletteResponse } from "@glm/shared";
import { inTauri } from "./tauri";

export const PALETTE_GROUPS: PaletteGroupKind[] = [
  "actions",
  "sessions",
  "messages",
  "documents",
  "bots",
  "skills",
  "connections",
  "automations",
  "prompts",
  "symbols",
  "git",
  "settings",
];

const SETTINGS_LABELS: Record<"fr" | "en", Array<[string, string]>> = {
  fr: [
    ["general", "Général"],
    ["appearance", "Apparence"],
    ["providers", "Modèles & Providers"],
    ["voice", "Voix"],
    ["memory", "Mémoire & données"],
    ["documents", "Documents & RAG"],
    ["images", "Images"],
    ["server", "Serveur local"],
    ["import", "Importer des conversations"],
    ["privacy", "Confidentialité"],
    ["audit", "Audit"],
    ["integrations", "Intégrations"],
    ["plugins", "Plugins"],
    ["fleet", "Flotte"],
    ["connections", "Connexions"],
    ["shortcuts", "Raccourcis"],
    ["updates", "Mises à jour"],
    ["about", "À propos"],
    ["data", "Données"],
  ],
  en: [
    ["general", "General"],
    ["appearance", "Appearance"],
    ["providers", "Models & Providers"],
    ["voice", "Voice"],
    ["memory", "Memory & data"],
    ["documents", "Documents & RAG"],
    ["images", "Images"],
    ["server", "Local server"],
    ["import", "Import conversations"],
    ["privacy", "Privacy"],
    ["audit", "Audit log"],
    ["integrations", "Integrations"],
    ["plugins", "Plugins"],
    ["fleet", "Fleet"],
    ["connections", "Connections"],
    ["shortcuts", "Shortcuts"],
    ["updates", "Updates"],
    ["about", "About"],
    ["data", "Data"],
  ],
};

function normalize(value: string): string {
  return value
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "");
}

function browserGroups(locale: string): PaletteGroup[] {
  const mock = (window as unknown as { __glmE2E?: { paletteGroups?: PaletteGroup[] } }).__glmE2E
    ?.paletteGroups;
  if (mock && mock.length > 0) return mock;
  const settings = SETTINGS_LABELS[locale === "en" ? "en" : "fr"].map(
    ([id, label]) =>
      ({
        id: `settings:${id}`,
        title: label,
        subtitle: "settings",
        group: "settings",
        sessionId: null,
        messageId: null,
        target: `settings:${id}`,
      }) satisfies PaletteItem,
  );
  return PALETTE_GROUPS.map((kind) => ({
    kind,
    items: kind === "settings" ? settings : [],
  }));
}

/** Recherche unifiée : backend SQLite en Tauri, données locales en E2E/navigateur. */
export async function searchPalette(query: string, locale: string): Promise<PaletteResponse> {
  if (inTauri()) {
    return invoke<PaletteResponse>("palette_search", { query, locale });
  }
  const started = performance.now();
  const needle = normalize(query.trim());
  const groups = browserGroups(locale).map((group) => ({
    kind: group.kind,
    items: group.items
      .filter(
        (item) =>
          !needle ||
          normalize(item.title).includes(needle) ||
          normalize(item.subtitle).includes(needle),
      )
      .slice(0, group.kind === "actions" ? 20 : 8),
  }));
  return {
    query: query.trim(),
    groups,
    total: groups.reduce((sum, group) => sum + group.items.length, 0),
    tookMs: Math.round(performance.now() - started),
  };
}
