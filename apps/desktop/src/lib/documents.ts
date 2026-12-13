/** Utilitaires de citation des documents RAG. */

export function basename(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

export interface DocumentSource {
  path: string;
  name: string;
}

/** Extrait les sources citées par les résultats de l'outil `rag_search`. */
export function documentSourcesFromToolCalls(
  calls: Array<{ name: string; result: string }>,
): DocumentSource[] {
  const seen = new Set<string>();
  const sources: DocumentSource[] = [];
  for (const call of calls) {
    if (call.name !== "rag_search") continue;
    for (const match of call.result.matchAll(/^Fichier\s*:\s*(.+)$/gm)) {
      const path = match[1].trim();
      if (!path || seen.has(path)) continue;
      seen.add(path);
      sources.push({ path, name: basename(path) });
    }
  }
  return sources;
}
