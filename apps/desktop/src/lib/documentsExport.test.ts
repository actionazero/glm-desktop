import { describe, expect, it } from "vitest";
import { searchResultsMarkdown } from "./documentsExport";
import type { DocumentHit } from "@glm/shared";

function hit(overrides: Partial<DocumentHit> = {}): DocumentHit {
  return {
    chunkId: "c1",
    documentId: "d1",
    name: "guide.pdf",
    path: "/docs/guide.pdf",
    seq: 2,
    content: "Le marsupial bondit.",
    section: "Faune",
    page: 3,
    score: 0.42,
    cosine: null,
    origin: "hybride",
    ...overrides,
  };
}

describe("documentsExport", () => {
  it("groupe les résultats par document avec références et compteurs", () => {
    const markdown = searchResultsMarkdown("marsupial", [
      hit(),
      hit({ chunkId: "c2", seq: 0, content: "Autre passage", origin: "plein-texte" }),
      hit({
        chunkId: "c3",
        documentId: "d2",
        name: "notes.md",
        path: "/docs/notes.md",
        page: null,
        section: null,
      }),
    ]);
    expect(markdown).toContain("# Résultats de recherche — marsupial");
    expect(markdown).toContain("3 résultat(s) dans 2 document(s).");
    expect(markdown).toContain("## guide.pdf (2)");
    expect(markdown).toContain("page 3 · Faune · chunk #3");
    expect(markdown).toContain("## notes.md (1)");
    expect(markdown).toContain("Source : `/docs/notes.md`");
    expect(markdown).toContain("chunk #1");
  });
});
