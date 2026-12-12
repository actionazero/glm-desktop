const CONNECTOR_IDS = [
  "google-calendar",
  "telegram",
  "whatsapp",
  "discord",
  "matrix",
  "gmail",
  "imap",
  "outlook",
  "obsidian",
  "notion",
  "github",
  "slack",
];

/** Retourne l'identifiant de connecteur d'un outil `connection_<id>_<cap>`. */
export function connectionFromToolName(name: string): string | null {
  if (!name.startsWith("connection_")) return null;
  const rest = name.slice("connection_".length);
  return CONNECTOR_IDS.find((id) => rest.startsWith(`${id}_`)) ?? null;
}
