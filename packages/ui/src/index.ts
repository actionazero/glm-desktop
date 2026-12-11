/** Utilitaire de composition de classes, sans dépendance. */
export function cx(...parts: Array<string | false | null | undefined>): string {
  return parts.filter(Boolean).join(" ");
}
