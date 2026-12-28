import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { DocumentHit, DocumentProgress, DocumentRecord, DocumentStats } from "@glm/shared";
import { DocumentsView } from "./DocumentsView";
import { useAppStore } from "../store/app";
import { useDocumentsStore } from "../store/documents";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(),
}));

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: vi.fn(async () => () => undefined),
  }),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => null),
  save: vi.fn(async () => null),
}));

function documentRecord(overrides: Partial<DocumentRecord> = {}): DocumentRecord {
  return {
    id: "doc-1",
    name: "guide.pdf",
    path: "/home/azero/Documents/guide.pdf",
    kind: "pdf",
    size: 120_000,
    chars: 42_000,
    pages: 12,
    title: "Guide RAG",
    status: "ready",
    error: null,
    chunkCount: 7,
    embedModel: "nomic-embed-text",
    createdAt: 1_700_000_000_000,
    updatedAt: 1_700_000_100_000,
    indexedAt: 1_700_000_100_000,
    ...overrides,
  };
}

function stats(overrides: Partial<DocumentStats> = {}): DocumentStats {
  return {
    documents: 1,
    chunks: 7,
    embeddedChunks: 7,
    corpusBytes: 120_000,
    quotaBytes: 512_000_000,
    databaseBytes: 900_000,
    ...overrides,
  };
}

function hit(overrides: Partial<DocumentHit> = {}): DocumentHit {
  return {
    chunkId: "chunk-1",
    documentId: "doc-1",
    name: "guide.pdf",
    path: "/home/azero/Documents/guide.pdf",
    seq: 2,
    content: "Le marsupial bondit dans la forêt.",
    section: "Faune",
    page: 3,
    score: 0.42,
    cosine: 0.91,
    origin: "hybride",
    ...overrides,
  };
}

let documents: DocumentRecord[];
let progressHandler: ((event: { payload: DocumentProgress }) => void) | null;

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useDocumentsStore.setState({ citation: null });
  documents = [documentRecord()];
  progressHandler = null;
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "documents_list":
        return documents;
      case "documents_stats":
        return stats({ documents: documents.length });
      case "documents_search":
        return [hit()];
      case "documents_delete": {
        const input = args as { documentId: string };
        documents = documents.filter((entry) => entry.id !== input.documentId);
        return undefined;
      }
      case "documents_ingest":
      case "documents_reindex":
        return { documents, failed: [] };
      case "documents_open_path":
        return undefined;
      case "documents_chunk":
        return "Le marsupial bondit dans la forêt.";
      default:
        return undefined;
    }
  });
  vi.mocked(listen).mockReset();
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    if (name === "documents://progress") {
      progressHandler = handler as unknown as (event: { payload: DocumentProgress }) => void;
    }
    return () => undefined;
  });
});

afterEach(() => cleanup());

describe("Documents — bibliothèque RAG", () => {
  it("liste les documents avec statut, chunks et quota", async () => {
    render(<DocumentsView />);
    expect(await screen.findByText("guide.pdf")).toBeTruthy();
    expect(screen.getByText("Indexé", { selector: ".document-status" })).toBeTruthy();
    expect(screen.getByText("7 extrait(s)")).toBeTruthy();
    expect(screen.getByText("12 page(s)")).toBeTruthy();
    expect(screen.getByText(/Corpus :/)).toBeTruthy();
  });

  it("recherche un passage, surligne les termes, copie et ouvre la source", async () => {
    const writeText = vi.fn(async () => undefined);
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText },
      configurable: true,
    });
    render(<DocumentsView />);
    await screen.findByText("guide.pdf");
    fireEvent.change(screen.getByPlaceholderText("Rechercher dans les documents…"), {
      target: { value: "marsupial" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Rechercher/ }));
    const result = await screen.findByTestId("documents-result-chunk-1");
    expect(result.textContent).toContain("Le marsupial bondit dans la forêt.");
    expect(result.querySelector("mark")?.textContent).toBe("marsupial");
    expect(screen.getByText("page 3 · Faune")).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("documents_search", {
      query: "marsupial",
      topK: 8,
      documentId: null,
      kind: null,
      tag: null,
    });
    fireEvent.click(screen.getByTestId("documents-result-copy-chunk-1"));
    await waitFor(() =>
      expect(writeText).toHaveBeenCalledWith("Le marsupial bondit dans la forêt."),
    );
    await waitFor(() =>
      expect(screen.getByTestId("documents-result-copy-chunk-1").textContent).toContain(
        "Extrait copié",
      ),
    );
    // Un clic sur l'article (et non seulement le titre) sélectionne la citation.
    fireEvent.click(result);
    await waitFor(() => expect(screen.getByTestId("document-citation")).toBeTruthy());
    expect(useDocumentsStore.getState().citation?.chunkId).toBe("chunk-1");
    await waitFor(() =>
      expect(screen.getByTestId("document-citation-excerpt").textContent).toContain(
        "Le marsupial bondit dans la forêt.",
      ),
    );
    fireEvent.click(screen.getAllByRole("button", { name: "Ouvrir le fichier" })[0]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("documents_open_path", {
        path: "/home/azero/Documents/guide.pdf",
      }),
    );
  });

  it("supprime un document après confirmation", async () => {
    render(<DocumentsView />);
    await screen.findByText("guide.pdf");
    fireEvent.click(screen.getByLabelText("Supprimer"));
    const confirmButtons = screen.getAllByRole("button", { name: "Supprimer" });
    fireEvent.click(confirmButtons[confirmButtons.length - 1]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("documents_delete", {
        documentId: "doc-1",
      }),
    );
  });

  it("met à jour le statut sur l'événement de progression", async () => {
    documents = [documentRecord({ status: "indexing", chunkCount: 0 })];
    render(<DocumentsView />);
    await waitFor(() => expect(screen.getByText("Indexation…")).toBeTruthy());
    await act(async () => {
      documents = [documentRecord({ status: "ready", chunkCount: 4 })];
      progressHandler?.({
        payload: {
          documentId: "doc-1",
          name: "guide.pdf",
          status: "ready",
          chunks: 4,
          done: 1,
          total: 1,
          error: null,
          warning: null,
        },
      });
    });
    await waitFor(() =>
      expect(screen.getByText("Indexé", { selector: ".document-status" })).toBeTruthy(),
    );
    expect(screen.getByText("4 extrait(s)")).toBeTruthy();
  });

  function installVirtualResizeObserver(): () => void {
    const original = globalThis.ResizeObserver;
    const widthDescriptor = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "clientWidth");
    const heightDescriptor = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "clientHeight");
    const offsetHeightDescriptor = Object.getOwnPropertyDescriptor(
      HTMLElement.prototype,
      "offsetHeight",
    );
    class VirtualResizeObserver {
      observe() {}
      unobserve() {}
      disconnect() {}
    }
    Object.defineProperty(globalThis, "ResizeObserver", {
      configurable: true,
      value: VirtualResizeObserver,
    });
    Object.defineProperty(HTMLElement.prototype, "clientWidth", {
      configurable: true,
      get: () => 1000,
    });
    Object.defineProperty(HTMLElement.prototype, "clientHeight", {
      configurable: true,
      get: () => 720,
    });
    Object.defineProperty(HTMLElement.prototype, "offsetHeight", {
      configurable: true,
      get(this: HTMLElement) {
        if (this.classList.contains("document-row")) return 70;
        if (this.classList.contains("gallery-row")) return 330;
        if (this.classList.contains("connection-feed-row")) return 96;
        return 0;
      },
    });
    return () => {
      if (original) {
        Object.defineProperty(globalThis, "ResizeObserver", {
          configurable: true,
          value: original,
        });
      } else {
        delete (globalThis as { ResizeObserver?: unknown }).ResizeObserver;
      }
      if (widthDescriptor) {
        Object.defineProperty(HTMLElement.prototype, "clientWidth", widthDescriptor);
      } else {
        delete (HTMLElement.prototype as { clientWidth?: unknown }).clientWidth;
      }
      if (heightDescriptor) {
        Object.defineProperty(HTMLElement.prototype, "clientHeight", heightDescriptor);
      } else {
        delete (HTMLElement.prototype as { clientHeight?: unknown }).clientHeight;
      }
      if (offsetHeightDescriptor) {
        Object.defineProperty(HTMLElement.prototype, "offsetHeight", offsetHeightDescriptor);
      } else {
        delete (HTMLElement.prototype as { offsetHeight?: unknown }).offsetHeight;
      }
    };
  }

  it("virtualise une bibliothèque de plus de 100 documents", async () => {
    const restore = installVirtualResizeObserver();
    try {
      documents = Array.from({ length: 150 }, (_, index) =>
        documentRecord({
          id: `doc-${index}`,
          name: `guide-${index}.pdf`,
          path: `/tmp/guide-${index}.pdf`,
          title: `Guide ${index}`,
        }),
      );
      const { container } = render(<DocumentsView />);
      expect(await screen.findByText("guide-0.pdf")).toBeTruthy();
      const rows = container.querySelectorAll(".document-row");
      expect(rows.length).toBeGreaterThan(0);
      expect(rows.length).toBeLessThan(150);
    } finally {
      restore();
    }
  });

  it("limite la recherche au document cité, choisit topK et garde l'historique", async () => {
    window.localStorage.clear();
    useDocumentsStore.setState({
      citation: {
        documentId: "doc-1",
        path: "/home/azero/Documents/guide.pdf",
        name: "guide.pdf",
        chunkId: "chunk-1",
        seq: 2,
        page: 3,
        section: "Faune",
      },
    });
    render(<DocumentsView />);
    await screen.findByText("guide.pdf");
    fireEvent.change(screen.getByTestId("documents-topk"), { target: { value: "20" } });
    const toggle = screen.getByTestId("documents-scope-toggle") as HTMLInputElement;
    expect(toggle.disabled).toBe(false);
    fireEvent.click(toggle);
    fireEvent.change(screen.getByPlaceholderText("Rechercher dans les documents…"), {
      target: { value: "marsupial" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Rechercher/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("documents_search", {
        query: "marsupial",
        topK: 20,
        documentId: "doc-1",
        kind: null,
        tag: null,
      }),
    );
    const history = await screen.findByTestId("documents-search-history");
    expect(history.textContent).toContain("marsupial");
    expect(window.localStorage.getItem("glm-documents-search-history")).toContain("marsupial");
    fireEvent.click(screen.getByTestId("documents-history-marsupial"));
    await waitFor(() =>
      expect(
        vi.mocked(invoke).mock.calls.filter(([command]) => command === "documents_search"),
      ).toHaveLength(2),
    );
  });

  it("surligne l'extrait cité et copie sa référence", async () => {
    const writeText = vi.fn(async () => undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    render(<DocumentsView />);
    await screen.findByText("guide.pdf");
    fireEvent.change(screen.getByPlaceholderText("Rechercher dans les documents…"), {
      target: { value: "marsupial" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Rechercher/ }));
    const result = await screen.findByTestId("documents-result-chunk-1");
    fireEvent.click(result);
    await waitFor(() => expect(screen.getByTestId("document-citation")).toBeTruthy());
    await waitFor(() =>
      expect(
        screen.getByTestId("document-citation-excerpt").querySelector("mark")?.textContent,
      ).toBe("marsupial"),
    );
    fireEvent.click(screen.getByTestId("document-citation-copy-ref"));
    await waitFor(() =>
      expect(writeText).toHaveBeenCalledWith("guide.pdf · page 3 · Faune · chunk #3"),
    );
    expect(screen.getByTestId("document-citation-copy-ref").textContent).toContain(
      "Référence copiée",
    );
  });

  it("filtre par type, regroupe par document, exporte en Markdown et efface l'historique", async () => {
    window.localStorage.clear();
    documents = [
      documentRecord(),
      documentRecord({
        id: "doc-2",
        name: "notes.md",
        path: "/home/azero/Documents/notes.md",
        kind: "md",
      }),
    ];
    const writeText = vi.fn(async (_text: string) => undefined);
    Object.defineProperty(URL, "createObjectURL", { value: undefined, configurable: true });
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "documents_list") return documents;
      if (command === "documents_stats") return stats({ documents: documents.length });
      if (command === "documents_search")
        return [
          hit(),
          hit({
            chunkId: "chunk-2",
            documentId: "doc-2",
            name: "notes.md",
            path: "/home/azero/Documents/notes.md",
            seq: 0,
            page: null,
            section: null,
          }),
        ];
      if (command === "documents_chunk") return "Le marsupial bondit dans la forêt.";
      if (command === "documents_open_path" || command === "documents_reindex") return undefined;
      if (command === "documents_search_args") return args;
      return undefined;
    });
    render(<DocumentsView />);
    await screen.findByText("notes.md");
    fireEvent.change(screen.getByTestId("documents-kind-filter"), { target: { value: "md" } });
    fireEvent.change(screen.getByPlaceholderText("Rechercher dans les documents…"), {
      target: { value: "marsupial" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Rechercher/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("documents_search", {
        query: "marsupial",
        topK: 8,
        documentId: null,
        kind: "md",
        tag: null,
      }),
    );
    expect(await screen.findByTestId("documents-result-group-doc-1")).toBeTruthy();
    expect(screen.getByTestId("documents-result-group-doc-2").textContent).toContain("notes.md");
    expect(screen.getByTestId("documents-result-group-doc-2").textContent).toContain(
      "1 résultat(s)",
    );
    fireEvent.click(screen.getByTestId("documents-export-markdown"));
    await waitFor(() =>
      expect(writeText).toHaveBeenCalledWith(
        expect.stringContaining("# Résultats de recherche — marsupial"),
      ),
    );
    expect(writeText.mock.calls[0]?.[0]).toContain("## notes.md (1)");
    await waitFor(() => expect(screen.getByText("Résultats exportés en Markdown.")).toBeTruthy());
    fireEvent.click(screen.getByTestId("documents-history-clear"));
    expect(screen.queryByTestId("documents-search-history")).toBeNull();
    expect(window.localStorage.getItem("glm-documents-search-history")).toBeNull();
  });

  it("trie, filtre par statut et applique les actions groupées", async () => {
    documents = [
      documentRecord({ id: "doc-1", name: "a.pdf", kind: "pdf", status: "ready", size: 120_000 }),
      documentRecord({
        id: "doc-2",
        name: "b.md",
        kind: "md",
        status: "failed",
        size: 2_000,
        error: "OCR impossible",
      }),
    ];
    const calls: Array<{ command: string; args: unknown }> = [];
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      calls.push({ command, args });
      switch (command) {
        case "documents_list":
          return documents;
        case "documents_stats":
          return stats({ documents: documents.length });
        case "documents_reindex":
          return { documents, failed: [] };
        case "documents_delete_many": {
          const input = args as { documentIds: string[] };
          documents = documents.filter((doc) => !input.documentIds.includes(doc.id));
          return input.documentIds.length;
        }
        default:
          return undefined;
      }
    });
    render(<DocumentsView />);
    await screen.findByText("b.md");
    fireEvent.change(screen.getByTestId("documents-sort"), { target: { value: "size" } });
    const rows = document.querySelectorAll(".document-row .document-name");
    expect(rows[0]?.textContent).toBe("a.pdf");
    fireEvent.change(screen.getByTestId("documents-sort"), { target: { value: "name" } });
    fireEvent.change(screen.getByTestId("documents-status-filter"), {
      target: { value: "failed" },
    });
    await waitFor(() => expect(screen.queryByText("a.pdf")).toBeNull());
    expect(screen.getByText("b.md")).toBeTruthy();
    // Sélection groupée sur le document filtré, puis réindexation.
    fireEvent.click(screen.getByTestId("documents-select-all"));
    expect(screen.getByText("1 sélectionné(s)")).toBeTruthy();
    fireEvent.click(screen.getByTestId("documents-reindex-selected"));
    await waitFor(() =>
      expect(calls).toContainEqual({
        command: "documents_reindex",
        args: { documentId: null, documentIds: ["doc-2"] },
      }),
    );
    // Retour à tous les statuts et suppression groupée confirmée.
    fireEvent.change(screen.getByTestId("documents-status-filter"), {
      target: { value: "all" },
    });
    fireEvent.click(screen.getByTestId("documents-select-doc-1"));
    fireEvent.click(screen.getByTestId("documents-delete-selected"));
    const confirmButtons = screen.getAllByRole("button", { name: "Supprimer la sélection" });
    fireEvent.click(confirmButtons[confirmButtons.length - 1]);
    await waitFor(() =>
      expect(calls).toContainEqual({
        command: "documents_delete_many",
        args: { documentIds: ["doc-1"] },
      }),
    );
    await waitFor(() => expect(screen.queryByText("a.pdf")).toBeNull());
    expect(screen.getByText("1 document(s) supprimé(s).")).toBeTruthy();
  });

  describe("DocumentsView — citation", () => {
    it("affiche le bandeau de citation, surligne le document et permet de fermer", async () => {
      useDocumentsStore.setState({
        citation: {
          documentId: "doc-1",
          path: "/home/azero/Documents/guide.pdf",
          name: "guide.pdf",
          chunkId: "chunk-2",
          seq: 2,
          page: 4,
          section: "Installation",
        },
      });
      const writeText = vi.fn(async () => undefined);
      Object.defineProperty(navigator, "clipboard", {
        value: { writeText },
        configurable: true,
      });
      render(<DocumentsView />);
      const banner = await screen.findByTestId("document-citation");
      expect(banner.textContent).toContain("guide.pdf · page 4 · Installation · chunk #3");
      await waitFor(() =>
        expect(document.querySelector(".document-row.is-cited")?.textContent).toContain(
          "guide.pdf",
        ),
      );
      const excerpt = await screen.findByTestId("document-citation-excerpt");
      expect(excerpt.textContent).toContain("Le marsupial bondit dans la forêt.");
      fireEvent.click(screen.getByTestId("document-citation-copy"));
      await waitFor(() =>
        expect(writeText).toHaveBeenCalledWith("Le marsupial bondit dans la forêt."),
      );
      expect(screen.getByTestId("document-citation-copy").textContent).toContain("Extrait copié");
      fireEvent.click(banner.querySelector('button[aria-label="Fermer"]') as HTMLButtonElement);
      expect(screen.queryByTestId("document-citation")).toBeNull();
      expect(useDocumentsStore.getState().citation).toBeNull();
    });
  });
});
