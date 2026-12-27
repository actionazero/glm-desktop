import type { DocumentHit } from "@glm/shared";

function location(hit: DocumentHit): string {
  const parts: string[] = [];
  if (hit.page != null) parts.push(`page ${hit.page}`);
  if (hit.section?.trim()) parts.push(hit.section.trim());
  parts.push(`chunk #${hit.seq + 1}`);
  return parts.join(" · ");
}

/** Génère un export Markdown des résultats de recherche, groupés par document. */
export function searchResultsMarkdown(query: string, hits: DocumentHit[]): string {
  const groups = new Map<string, { name: string; path: string; hits: DocumentHit[] }>();
  for (const hit of hits) {
    const key = hit.documentId || hit.path;
    const existing = groups.get(key);
    if (existing) existing.hits.push(hit);
    else groups.set(key, { name: hit.name, path: hit.path, hits: [hit] });
  }
  const lines = [`# Résultats de recherche — ${query.trim()}`, ""];
  lines.push(`${hits.length} résultat(s) dans ${groups.size} document(s).`, "");
  for (const group of groups.values()) {
    lines.push(`## ${group.name} (${group.hits.length})`, "", `Source : \`${group.path}\``, "");
    for (const hit of group.hits) {
      lines.push(
        `- **${location(hit)}** · ${hit.score.toFixed(3)} · ${hit.origin}`,
        "",
        `  ${hit.content.replace(/\n+/g, " ").trim()}`,
        "",
      );
    }
  }
  return (
    lines
      .join("\n")
      .replace(/\n{3,}/g, "\n\n")
      .trimEnd() + "\n"
  );
}
