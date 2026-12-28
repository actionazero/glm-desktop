import "../styles/documents.css";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, DragEvent, FormEvent } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Database,
  ExternalLink,
  FileSearch,
  FileText,
  FolderOpen,
  History,
  Link2,
  Plus,
  RefreshCw,
  Search,
  Tag,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import type {
  DocumentHit,
  DocumentIngestReport,
  DocumentProgress,
  DocumentRecord,
  DocumentStats,
} from "@glm/shared";
import { IPC_EVENTS } from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage, inTauri } from "../lib/tauri";
import { useDocumentsStore } from "../store/documents";
import { VIRTUALIZE_THRESHOLD, useScrollMargin } from "../lib/virtualList";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";
import { searchResultsMarkdown } from "../lib/documentsExport";

const FILE_FILTERS = [
  {
    name: "Documents",
    extensions: [
      "pdf",
      "docx",
      "pptx",
      "xlsx",
      "xls",
      "ods",
      "epub",
      "html",
      "htm",
      "txt",
      "md",
      "markdown",
      "csv",
      "tsv",
      "json",
      "yaml",
      "yml",
      "rs",
      "ts",
      "tsx",
      "py",
    ],
  },
];

function formatBytes(value: number): string {
  if (value >= 1_000_000_000) return `${(value / 1_000_000_000).toFixed(1)} Go`;
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1)} Mo`;
  if (value >= 1_000) return `${(value / 1_000).toFixed(0)} Ko`;
  return `${value} o`;
}

const SEARCH_HISTORY_KEY = "glm-documents-search-history";

function loadSearchHistory(): string[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(SEARCH_HISTORY_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter((entry): entry is string => typeof entry === "string" && entry.trim().length > 0)
      .slice(0, 5);
  } catch {
    return [];
  }
}

function persistSearchHistory(history: string[]) {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(SEARCH_HISTORY_KEY, JSON.stringify(history));
  } catch {
    // Stockage indisponible : l'historique reste en mémoire.
  }
}

function locationLabel(page: number | null, section: string | null): string | null {
  const parts: string[] = [];
  if (page != null) parts.push(`page ${page}`);
  if (section && section.trim()) parts.push(section.trim());
  return parts.length > 0 ? parts.join(" · ") : null;
}

export function DocumentsView() {
  const locale = useAppStore((state) => state.locale);
  const t = useCallback(
    (key: MessageKey, vars?: Record<string, string | number>) => translate(locale, key, vars),
    [locale],
  );

  const [documents, setDocuments] = useState<DocumentRecord[]>([]);
  const [stats, setStats] = useState<DocumentStats | null>(null);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<DocumentHit[]>([]);
  const [searched, setSearched] = useState(false);
  const [searchedQuery, setSearchedQuery] = useState("");
  const [topK, setTopK] = useState(8);
  const [kindFilter, setKindFilter] = useState("all");
  const [scopeToCitation, setScopeToCitation] = useState(false);
  const [history, setHistory] = useState<string[]>(() => loadSearchHistory());
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [dragActive, setDragActive] = useState(false);
  const [pendingDelete, setPendingDelete] = useState<DocumentRecord | null>(null);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(() => new Set());
  const [sortBy, setSortBy] = useState<"name" | "date" | "size" | "type">("name");
  const [statusFilter, setStatusFilter] = useState("all");
  const [pendingBulkDelete, setPendingBulkDelete] = useState(false);
  const [tagFilter, setTagFilter] = useState("all");
  const [tagDialogOpen, setTagDialogOpen] = useState(false);
  const [tagDraft, setTagDraft] = useState("");
  const [tagBusy, setTagBusy] = useState(false);
  const [urlDialogOpen, setUrlDialogOpen] = useState(false);
  const [urlInput, setUrlInput] = useState("");
  const [urlBusy, setUrlBusy] = useState(false);
  const [progress, setProgress] = useState<Record<string, DocumentProgress>>({});
  const citation = useDocumentsStore((state) => state.citation);
  const setCitation = useDocumentsStore((state) => state.setCitation);
  const clearCitation = useDocumentsStore((state) => state.clearCitation);
  const [citationContent, setCitationContent] = useState<string | null>(null);
  const [citationCopied, setCitationCopied] = useState(false);
  const [referenceCopied, setReferenceCopied] = useState(false);
  const [copiedHit, setCopiedHit] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [list, corpus] = await Promise.all([
        invoke<DocumentRecord[]>("documents_list"),
        invoke<DocumentStats>("documents_stats"),
      ]);
      setDocuments(list);
      setStats(corpus);
      setError(null);
    } catch (loadError) {
      setError(errorMessage(loadError));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const allTags = useMemo(
    () =>
      Array.from(new Set(documents.flatMap((document) => document.tags ?? []))).sort((a, b) =>
        a.localeCompare(b),
      ),
    [documents],
  );

  useEffect(() => {
    if (tagFilter !== "all" && !allTags.includes(tagFilter)) setTagFilter("all");
  }, [allTags, tagFilter]);

  const displayedDocuments = useMemo(() => {
    const filtered = documents.filter(
      (document) =>
        (statusFilter === "all" || document.status === statusFilter) &&
        (tagFilter === "all" || (document.tags ?? []).includes(tagFilter)),
    );
    return [...filtered].sort((left, right) => {
      switch (sortBy) {
        case "date":
          return (right.updatedAt ?? right.createdAt) - (left.updatedAt ?? left.createdAt);
        case "size":
          return right.size - left.size;
        case "type":
          return left.kind.localeCompare(right.kind) || left.name.localeCompare(right.name);
        default:
          return left.name.localeCompare(right.name);
      }
    });
  }, [documents, sortBy, statusFilter, tagFilter]);

  useEffect(() => {
    setSelectedIds((current) => {
      const next = new Set([...current].filter((id) => documents.some((doc) => doc.id === id)));
      return next.size === current.size ? current : next;
    });
  }, [documents]);

  useEffect(() => {
    function onHistoryCleared() {
      setHistory([]);
    }
    window.addEventListener("glm:documents-history-cleared", onHistoryCleared);
    return () => window.removeEventListener("glm:documents-history-cleared", onHistoryCleared);
  }, []);

  const virtualizeList = displayedDocuments.length > VIRTUALIZE_THRESHOLD;
  const scrollRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<HTMLUListElement>(null);
  const scrollMargin = useScrollMargin(
    scrollRef,
    listRef,
    virtualizeList,
    `${displayedDocuments.length}:${loading}:${results.length}`,
  );
  const virtualizer = useVirtualizer({
    enabled: virtualizeList,
    count: displayedDocuments.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 70,
    overscan: 6,
    scrollMargin,
    getItemKey: (index) => displayedDocuments[index]?.id ?? index,
    initialRect: { width: 1000, height: 720 },
  });

  useEffect(() => {
    if (!citation) return;
    const index = displayedDocuments.findIndex(
      (document) =>
        (citation.documentId && document.id === citation.documentId) ||
        document.path === citation.path,
    );
    if (index < 0) return;
    const timer = window.setTimeout(() => {
      if (virtualizeList) {
        virtualizer.scrollToIndex(index, { align: "center", behavior: "smooth" });
      } else {
        const row = listRef.current?.querySelector(
          `[data-document-index="${index}"]`,
        ) as HTMLElement | null;
        row?.scrollIntoView?.({ behavior: "smooth", block: "center" });
      }
    }, 60);
    return () => window.clearTimeout(timer);
  }, [citation, displayedDocuments, virtualizeList, virtualizer]);

  useEffect(() => {
    if (!citation || !citation.documentId) {
      setCitationContent(null);
      return;
    }
    let cancelled = false;
    void invoke<string | null>("documents_chunk", {
      documentId: citation.documentId,
      seq: citation.seq,
    })
      .then((content) => {
        if (!cancelled) setCitationContent(typeof content === "string" ? content : null);
      })
      .catch(() => {
        if (!cancelled) setCitationContent(null);
      });
    return () => {
      cancelled = true;
    };
  }, [citation]);

  async function copyCitation() {
    if (!citationContent) return;
    try {
      await navigator.clipboard.writeText(citationContent);
      setCitationCopied(true);
      window.setTimeout(() => setCitationCopied(false), 1600);
    } catch {
      setCitationCopied(false);
    }
  }

  async function copyCitationReference() {
    if (!citation) return;
    const location = locationLabel(citation.page, citation.section);
    const reference = [citation.name, location, `chunk #${citation.seq + 1}`]
      .filter(Boolean)
      .join(" · ");
    try {
      await navigator.clipboard.writeText(reference);
      setReferenceCopied(true);
      window.setTimeout(() => setReferenceCopied(false), 1600);
    } catch {
      setReferenceCopied(false);
    }
  }

  function citeHit(hit: DocumentHit) {
    setCitation({
      documentId: hit.documentId,
      path: hit.path,
      name: hit.name,
      chunkId: hit.chunkId,
      seq: hit.seq,
      page: hit.page ?? null,
      section: hit.section ?? null,
    });
  }

  function highlightContent(content: string) {
    const terms = searchedQuery.trim().toLowerCase().split(/\s+/).filter(Boolean);
    if (terms.length === 0) return content;
    const escaped = terms.map((term) => term.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
    const pattern = new RegExp(`(${escaped.join("|")})`, "gi");
    const parts = content.split(pattern);
    return parts.map((part, index) => (index % 2 === 1 ? <mark key={index}>{part}</mark> : part));
  }

  async function copyHit(hit: DocumentHit) {
    try {
      await navigator.clipboard.writeText(hit.content);
      setCopiedHit(hit.chunkId);
      window.setTimeout(
        () => setCopiedHit((current) => (current === hit.chunkId ? null : current)),
        1600,
      );
    } catch {
      setCopiedHit(null);
    }
  }

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 4500);
    return () => window.clearTimeout(timer);
  }, [notice]);

  useEffect(() => {
    if (!inTauri()) return;
    const listener = listen<DocumentProgress>(IPC_EVENTS.documentsProgress, (event) => {
      const payload = event.payload;
      const key = payload.documentId || payload.name;
      setProgress((current) => ({ ...current, [key]: payload }));
      if (payload.status === "failed") {
        setError(`${payload.name} : ${payload.error ?? t("documents.status.failed")}`);
      }
      if (payload.warning) {
        setNotice(t("documents.warning", { message: payload.warning }));
      }
      if (payload.status === "ready" || payload.status === "failed") {
        void refresh();
      }
    });
    return () => {
      void listener.then((unlisten) => unlisten());
    };
  }, [refresh, t]);

  const ingest = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return;
      setBusy(true);
      setError(null);
      setNotice(t("documents.busy"));
      try {
        const report = await invoke<DocumentIngestReport>("documents_ingest", {
          paths,
        });
        if (report.failed.length > 0) {
          setError(t("documents.failedList", { list: report.failed.join(" ; ") }));
        }
        if (report.documents.length > 0) {
          setNotice(t("documents.filesAdded", { count: report.documents.length }));
        }
        await refresh();
      } catch (ingestError) {
        setError(errorMessage(ingestError));
      } finally {
        setBusy(false);
      }
    },
    [refresh, t],
  );

  // Glisser-déposer natif Tauri (chemins absolus) + repli HTML5 navigateur.
  useEffect(() => {
    if (!inTauri()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter" || event.payload.type === "over") {
          setDragActive(true);
        } else if (event.payload.type === "leave") {
          setDragActive(false);
        } else if (event.payload.type === "drop") {
          setDragActive(false);
          if (event.payload.paths.length > 0) {
            void ingest(event.payload.paths);
          }
        }
      })
      .then((cleanup) => {
        if (disposed) cleanup();
        else unlisten = cleanup;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [ingest]);

  function dropFiles(event: DragEvent<HTMLDivElement>) {
    event.preventDefault();
    setDragActive(false);
    const paths = Array.from(event.dataTransfer.files)
      .map((file) => (file as File & { path?: string }).path)
      .filter((path): path is string => Boolean(path));
    if (paths.length > 0) {
      void ingest(paths);
    }
  }

  async function ingestUrl() {
    const url = urlInput.trim();
    if (!url || urlBusy) return;
    setUrlBusy(true);
    setError(null);
    try {
      const document = await invoke<DocumentRecord>("documents_ingest_url", { url });
      setNotice(t("documents.urlIngested", { name: document.name }));
      setUrlDialogOpen(false);
      setUrlInput("");
      await refresh();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setUrlBusy(false);
    }
  }

  async function addFiles() {
    try {
      const selected = await open({
        multiple: true,
        directory: false,
        filters: FILE_FILTERS,
      });
      if (!selected) return;
      const paths = Array.isArray(selected) ? selected : [selected];
      await ingest(paths);
    } catch (openError) {
      setError(errorMessage(openError));
    }
  }

  async function executeSearch(rawTerm: string) {
    const term = rawTerm.trim();
    if (!term || searching) return;
    setSearching(true);
    setError(null);
    setSearched(true);
    setSearchedQuery(term);
    const documentId = scopeToCitation && citation?.documentId ? citation.documentId : null;
    try {
      const hits = await invoke<DocumentHit[]>("documents_search", {
        query: term,
        topK,
        documentId,
        kind: kindFilter === "all" ? null : kindFilter,
        tag: tagFilter === "all" ? null : tagFilter,
      });
      setResults(hits);
      setHistory((current) => {
        const next = [term, ...current.filter((entry) => entry !== term)].slice(0, 5);
        persistSearchHistory(next);
        return next;
      });
    } catch (searchError) {
      setError(errorMessage(searchError));
    } finally {
      setSearching(false);
    }
  }

  function runSearch(event?: FormEvent) {
    event?.preventDefault();
    void executeSearch(query);
  }

  function clearHistory() {
    setHistory([]);
    if (typeof window !== "undefined") {
      try {
        window.localStorage.removeItem(SEARCH_HISTORY_KEY);
      } catch {
        // Stockage indisponible.
      }
    }
  }

  async function exportResultsMarkdown() {
    if (results.length === 0) return;
    const content = searchResultsMarkdown(searchedQuery || query, results);
    try {
      if (typeof URL !== "undefined" && typeof URL.createObjectURL === "function") {
        const url = URL.createObjectURL(new Blob([content], { type: "text/markdown" }));
        const link = document.createElement("a");
        link.href = url;
        link.download = "glm-documents-recherche.md";
        document.body.appendChild(link);
        link.click();
        link.remove();
        URL.revokeObjectURL(url);
      } else {
        await navigator.clipboard.writeText(content);
      }
      setNotice(t("documents.exported"));
      setError(null);
    } catch (exportError) {
      setError(errorMessage(exportError));
    }
  }

  async function applyBulkTag(action: "add" | "remove" | "replace") {
    if (selectedIds.size === 0 || tagBusy) return;
    const tags = tagDraft
      .split(",")
      .map((value) => value.trim())
      .filter(Boolean);
    if (tags.length === 0 && action !== "replace") {
      setError(t("documents.tagsRequired"));
      return;
    }
    setTagBusy(true);
    setError(null);
    try {
      const count = await invoke<number>("documents_bulk_tag", {
        documentIds: [...selectedIds],
        tags,
        action,
      });
      setNotice(
        t(
          action === "add"
            ? "documents.tagsAdded"
            : action === "remove"
              ? "documents.tagsRemoved"
              : "documents.tagsReplaced",
          { count },
        ),
      );
      setTagDialogOpen(false);
      setTagDraft("");
      await refresh();
    } catch (tagError) {
      setError(errorMessage(tagError));
    } finally {
      setTagBusy(false);
    }
  }

  const kinds = useMemo(
    () => Array.from(new Set(documents.map((document) => document.kind))).sort(),
    [documents],
  );
  const groupedResults = useMemo(() => {
    const groups = new Map<
      string,
      { documentId: string; name: string; path: string; hits: DocumentHit[] }
    >();
    for (const hit of results) {
      const key = hit.documentId || hit.path;
      const existing = groups.get(key);
      if (existing) existing.hits.push(hit);
      else {
        groups.set(key, {
          documentId: hit.documentId,
          name: hit.name,
          path: hit.path,
          hits: [hit],
        });
      }
    }
    return [...groups.values()];
  }, [results]);

  async function reindex(documentId?: string, documentIds?: string[]) {
    setBusy(true);
    setError(null);
    setNotice(t("documents.busy"));
    try {
      const report = await invoke<DocumentIngestReport>("documents_reindex", {
        documentId: documentId ?? null,
        documentIds: documentIds ?? null,
      });
      if (report.failed.length > 0) {
        setError(t("documents.failedList", { list: report.failed.join(" ; ") }));
      } else {
        setNotice(t("documents.reindexed"));
      }
      if (documentIds && documentIds.length > 0) setSelectedIds(new Set());
      await refresh();
    } catch (reindexError) {
      setError(errorMessage(reindexError));
    } finally {
      setBusy(false);
    }
  }

  function toggleSelect(id: string) {
    setSelectedIds((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function toggleSelectAll() {
    const visibleIds = displayedDocuments.map((document) => document.id);
    const allSelected = visibleIds.length > 0 && visibleIds.every((id) => selectedIds.has(id));
    setSelectedIds(allSelected ? new Set() : new Set(visibleIds));
  }

  async function removeSelected() {
    setPendingBulkDelete(false);
    if (selectedIds.size === 0) return;
    const ids = [...selectedIds];
    setBusy(true);
    setError(null);
    try {
      const deleted = await invoke<number>("documents_delete_many", { documentIds: ids });
      setSelectedIds(new Set());
      setResults((current) => current.filter((hit) => !ids.includes(hit.documentId)));
      setNotice(t("documents.bulkDeleted", { count: deleted ?? ids.length }));
      await refresh();
    } catch (deleteError) {
      setError(errorMessage(deleteError));
    } finally {
      setBusy(false);
    }
  }

  async function remove(document: DocumentRecord) {
    try {
      await invoke("documents_delete", { documentId: document.id });
      setNotice(t("documents.deleted"));
      setResults((current) => current.filter((hit) => hit.documentId !== document.id));
      await refresh();
    } catch (deleteError) {
      setError(errorMessage(deleteError));
    }
  }

  async function openDocument(path: string) {
    try {
      await invoke("documents_open_path", { path });
    } catch (openError) {
      setError(errorMessage(openError));
    }
  }

  const quotaRatio = useMemo(() => {
    if (!stats || stats.quotaBytes <= 0) return 0;
    return Math.min(100, Math.round((stats.corpusBytes / stats.quotaBytes) * 100));
  }, [stats]);

  const embeddedModel = useMemo(
    () => documents.find((document) => document.embedModel)?.embedModel ?? null,
    [documents],
  );

  function renderDocumentRow(
    document: DocumentRecord,
    index: number,
    virtual?: { style: CSSProperties },
  ) {
    const live = progress[document.id];
    const status = live?.status ?? document.status;
    const cited =
      Boolean(citation) &&
      ((citation?.documentId && citation.documentId === document.id) ||
        citation?.path === document.path);
    return (
      <li
        className={`document-row ${cited ? "is-cited" : ""}`}
        key={document.id}
        data-index={virtual ? index : undefined}
        data-document-index={index}
        ref={virtual ? virtualizer.measureElement : undefined}
        style={virtual?.style}
      >
        <input
          type="checkbox"
          className="document-select"
          checked={selectedIds.has(document.id)}
          onChange={() => toggleSelect(document.id)}
          aria-label={t("documents.selectDocument", { name: document.name })}
          data-testid={`documents-select-${document.id}`}
        />
        <span className="document-icon" aria-hidden="true">
          <FileText size={17} strokeWidth={1.5} />
        </span>
        <div className="document-main">
          <button
            type="button"
            className="document-name"
            onClick={() => void openDocument(document.path)}
            title={document.path}
          >
            {document.name}
          </button>
          <span className="document-meta">
            <span className={`document-status is-${status}`}>
              {t(`documents.status.${status}` as MessageKey)}
            </span>
            <span>
              {t("documents.chunks", {
                count: live?.chunks ?? document.chunkCount,
              })}
            </span>
            {document.pages != null && (
              <span>{t("documents.pages", { count: document.pages })}</span>
            )}
            <span>{formatBytes(document.size)}</span>
            {document.title && <span className="document-title">{document.title}</span>}
          </span>
          {document.sourceUrl && (
            <button
              type="button"
              className="document-source"
              title={document.sourceUrl}
              onClick={(event) => {
                event.stopPropagation();
                void invoke("open_external_url", { url: document.sourceUrl });
              }}
              data-testid={`document-source-${document.id}`}
            >
              <ExternalLink size={11} strokeWidth={1.6} />
              {document.sourceUrl}
            </button>
          )}
          {document.error && <span className="document-error">{document.error}</span>}
          {live?.warning && <span className="document-warning">{live.warning}</span>}
          {(document.tags ?? []).length > 0 && (
            <div className="document-tags">
              {(document.tags ?? []).map((tag) => (
                <button
                  key={tag}
                  type="button"
                  className={`document-tag ${tagFilter === tag ? "is-active" : ""}`}
                  onClick={() => setTagFilter(tag)}
                  title={t("documents.filterByTag", { tag })}
                >
                  <Tag size={10} strokeWidth={1.8} />
                  {tag}
                </button>
              ))}
            </div>
          )}
        </div>
        <div className="document-actions">
          <button
            type="button"
            className="icon-button"
            onClick={() => void openDocument(document.path)}
            title={t("documents.open")}
            aria-label={t("documents.open")}
          >
            <FolderOpen size={15} strokeWidth={1.5} />
          </button>
          <button
            type="button"
            className="icon-button"
            onClick={() => void reindex(document.id)}
            title={t("documents.reindex")}
            aria-label={t("documents.reindex")}
            disabled={busy}
          >
            <RefreshCw size={15} strokeWidth={1.5} />
          </button>
          <button
            type="button"
            className="icon-button documents-delete"
            onClick={() => setPendingDelete(document)}
            title={t("documents.delete")}
            aria-label={t("documents.delete")}
          >
            <Trash2 size={15} strokeWidth={1.5} />
          </button>
        </div>
      </li>
    );
  }

  return (
    <div
      className="documents-view"
      ref={scrollRef}
      onDragOver={(event) => {
        event.preventDefault();
        setDragActive(true);
      }}
      onDragLeave={() => setDragActive(false)}
      onDrop={dropFiles}
    >
      <div className="documents-column">
        <header className="documents-header">
          <div>
            <h2 className="documents-title">
              <FileText size={20} strokeWidth={1.5} />
              {t("documents.title")}
              <span className="documents-count-badge">{documents.length}</span>
            </h2>
            <p className="documents-subtitle">{t("documents.subtitle")}</p>
          </div>
          <div className="documents-header-actions">
            <button
              type="button"
              className="cta-button cta-ghost"
              onClick={() => void reindex()}
              disabled={busy || documents.length === 0}
            >
              <RefreshCw size={15} strokeWidth={1.5} />
              {t("documents.reindexAll")}
            </button>
            <button
              type="button"
              className="cta-button cta-ghost"
              onClick={() => {
                setError(null);
                setUrlDialogOpen(true);
              }}
              disabled={busy}
              data-testid="documents-add-url"
            >
              <Link2 size={15} strokeWidth={1.6} />
              {t("documents.addUrl")}
            </button>
            <button
              type="button"
              className="cta-button"
              onClick={() => void addFiles()}
              disabled={busy}
            >
              <Plus size={15} strokeWidth={1.6} />
              {t("documents.add")}
            </button>
          </div>
        </header>

        {error && (
          <p className="documents-error" role="alert">
            <AlertTriangle size={15} strokeWidth={1.7} />
            {error}
          </p>
        )}
        {notice && (
          <p className="documents-notice" role="status">
            {notice}
          </p>
        )}
        {citation && (
          <div className="documents-citation" data-testid="document-citation" role="status">
            <FileText size={15} strokeWidth={1.7} />
            <div className="documents-citation-text">
              <strong>{t("documents.citationTitle")}</strong>
              <span>
                {citation.name}
                {locationLabel(citation.page, citation.section)
                  ? ` · ${locationLabel(citation.page, citation.section)}`
                  : ""}
                {citation.chunkId || citation.seq > 0 ? ` · chunk #${citation.seq + 1}` : ""}
              </span>
            </div>
            <button
              type="button"
              className="cta-button"
              onClick={() => void openDocument(citation.path)}
            >
              {t("documents.open")}
            </button>
            <button
              type="button"
              className="icon-button"
              aria-label={t("common.close")}
              onClick={clearCitation}
            >
              <X size={15} strokeWidth={1.6} />
            </button>
            <button
              type="button"
              className="cta-button"
              onClick={() => void copyCitationReference()}
              data-testid="document-citation-copy-ref"
              disabled={!citation.name}
            >
              {referenceCopied ? t("documents.referenceCopied") : t("documents.copyReference")}
            </button>
            {citationContent && (
              <div className="documents-citation-excerpt" data-testid="document-citation-excerpt">
                <pre>
                  {highlightContent(
                    citationContent.length > 900
                      ? `${citationContent.slice(0, 900)}…`
                      : citationContent,
                  )}
                </pre>
                <button
                  type="button"
                  className="cta-button"
                  onClick={() => void copyCitation()}
                  data-testid="document-citation-copy"
                >
                  {citationCopied ? t("documents.excerptCopied") : t("documents.copyExcerpt")}
                </button>
              </div>
            )}
          </div>
        )}

        <section className="documents-stats" aria-label={t("documents.title")}>
          <div className="documents-stat">
            <span>{t("documents.count", { count: documents.length })}</span>
            <strong>{stats?.documents ?? documents.length}</strong>
          </div>
          <div className="documents-stat">
            <span>{t("documents.embedded", { count: stats?.embeddedChunks ?? 0 })}</span>
            <strong>{stats?.chunks ?? 0}</strong>
          </div>
          <div className="documents-stat documents-stat--wide">
            <span>
              {t("documents.corpus", {
                used: formatBytes(stats?.corpusBytes ?? 0),
                quota: formatBytes(stats?.quotaBytes ?? 0),
              })}
            </span>
            <div className="documents-quota" aria-hidden="true">
              <span style={{ width: `${quotaRatio}%` }} />
            </div>
          </div>
          {embeddedModel && (
            <div className="documents-stat">
              <span>{t("documents.embeddingModel", { model: embeddedModel })}</span>
              <Database size={14} strokeWidth={1.6} />
            </div>
          )}
        </section>

        <form className="documents-search" onSubmit={(event) => void runSearch(event)}>
          <div className="documents-search-field">
            <Search size={15} strokeWidth={1.6} aria-hidden="true" />
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={t("documents.search")}
              aria-label={t("documents.search")}
            />
          </div>
          <label className="documents-topk">
            <span>{t("documents.topK")}</span>
            <select
              value={topK}
              onChange={(event) => setTopK(Number(event.target.value))}
              data-testid="documents-topk"
            >
              {[5, 8, 20].map((value) => (
                <option key={value} value={value}>
                  {value}
                </option>
              ))}
            </select>
          </label>
          <label className="documents-topk">
            <span>{t("documents.kindFilter")}</span>
            <select
              value={kindFilter}
              onChange={(event) => setKindFilter(event.target.value)}
              data-testid="documents-kind-filter"
            >
              <option value="all">{t("documents.allKinds")}</option>
              {kinds.map((kind) => (
                <option key={kind} value={kind}>
                  {kind}
                </option>
              ))}
            </select>
          </label>
          <label className="documents-scope">
            <input
              type="checkbox"
              checked={scopeToCitation && Boolean(citation?.documentId)}
              disabled={!citation?.documentId}
              onChange={(event) => setScopeToCitation(event.target.checked)}
              data-testid="documents-scope-toggle"
            />
            <span>{t("documents.scopeCitation")}</span>
          </label>
          <button type="submit" className="cta-button" disabled={searching || !query.trim()}>
            <FileSearch size={15} strokeWidth={1.6} />
            {t("documents.searchAction")}
          </button>
        </form>
        <p className="documents-hint">{t("documents.searchHint")}</p>
        {history.length > 0 && (
          <div className="documents-search-history" data-testid="documents-search-history">
            <History size={13} strokeWidth={1.6} aria-hidden="true" />
            <span>{t("documents.recentSearches")}</span>
            {history.map((term) => (
              <button
                key={term}
                type="button"
                className="text-button"
                onClick={() => {
                  setQuery(term);
                  void executeSearch(term);
                }}
                data-testid={`documents-history-${term}`}
              >
                {term}
              </button>
            ))}
            <button
              type="button"
              className="text-button documents-history-clear"
              onClick={clearHistory}
              data-testid="documents-history-clear"
            >
              {t("documents.clearHistory")}
            </button>
          </div>
        )}

        {results.length > 0 && (
          <section className="documents-results">
            <header>
              <h3>{t("documents.results")}</h3>
              <div className="documents-results-actions">
                <button
                  type="button"
                  className="text-button"
                  onClick={() => void exportResultsMarkdown()}
                  data-testid="documents-export-markdown"
                >
                  {t("documents.exportMarkdown")}
                </button>
                <button
                  type="button"
                  className="icon-button"
                  onClick={() => {
                    setResults([]);
                    setSearched(false);
                  }}
                  title={t("common.close")}
                  aria-label={t("common.close")}
                >
                  <X size={15} strokeWidth={1.6} />
                </button>
              </div>
            </header>
            <div className="documents-result-groups">
              {groupedResults.map((group) => (
                <section
                  className="documents-result-group"
                  key={group.documentId || group.path}
                  data-testid={`documents-result-group-${group.documentId}`}
                >
                  <header className="documents-result-group-head">
                    <strong>{group.name}</strong>
                    <span>{t("documents.groupCount", { count: group.hits.length })}</span>
                  </header>
                  <div className="documents-result-list">
                    {group.hits.map((hit) => {
                      const location = locationLabel(hit.page, hit.section);
                      return (
                        <article className="documents-result" key={hit.chunkId}>
                          <header>
                            <button
                              type="button"
                              className="documents-source"
                              onClick={(event) => {
                                event.stopPropagation();
                                citeHit(hit);
                              }}
                              title={t("documents.citeResult")}
                            >
                              <FileText size={14} strokeWidth={1.6} />
                              {hit.name}
                            </button>
                            <button
                              type="button"
                              className="icon-button"
                              onClick={(event) => {
                                event.stopPropagation();
                                void openDocument(hit.path);
                              }}
                              title={t("documents.open")}
                              aria-label={t("documents.open")}
                            >
                              <FolderOpen size={14} strokeWidth={1.6} />
                            </button>
                            {location && <span className="documents-location">{location}</span>}
                            <span className={`documents-origin is-${hit.origin}`}>
                              {t(`documents.origin.${hit.origin}` as MessageKey)}
                            </span>
                            <span className="documents-score">
                              {t("documents.score", { score: hit.score.toFixed(3) })}
                            </span>
                            <button
                              type="button"
                              className="text-button documents-copy-hit"
                              onClick={(event) => {
                                event.stopPropagation();
                                void copyHit(hit);
                              }}
                              data-testid={`documents-result-copy-${hit.chunkId}`}
                            >
                              {copiedHit === hit.chunkId
                                ? t("documents.excerptCopied")
                                : t("documents.copyExcerpt")}
                            </button>
                          </header>
                          <button
                            type="button"
                            className="documents-result-body"
                            aria-label={t("documents.citeResult")}
                            onClick={() => citeHit(hit)}
                            data-testid={`documents-result-${hit.chunkId}`}
                          >
                            <p>{highlightContent(hit.content)}</p>
                          </button>
                        </article>
                      );
                    })}
                  </div>
                </section>
              ))}
            </div>
          </section>
        )}

        {results.length === 0 && searched && !searching && (
          <p className="documents-empty">{t("documents.noResults")}</p>
        )}

        <section className="documents-list">
          <header className="documents-list-head">
            <h3>{t("documents.addHint")}</h3>
            <div className="documents-list-tools">
              <label className="documents-inline-filter">
                <span>{t("documents.statusFilter")}</span>
                <select
                  value={statusFilter}
                  onChange={(event) => setStatusFilter(event.target.value)}
                  data-testid="documents-status-filter"
                >
                  <option value="all">{t("documents.allStatuses")}</option>
                  <option value="ready">{t("documents.status.ready")}</option>
                  <option value="indexing">{t("documents.status.indexing")}</option>
                  <option value="failed">{t("documents.status.failed")}</option>
                </select>
              </label>
              <label className="documents-inline-filter">
                <span>{t("documents.collectionFilter")}</span>
                <select
                  value={tagFilter}
                  onChange={(event) => setTagFilter(event.target.value)}
                  data-testid="documents-tag-filter"
                >
                  <option value="all">{t("documents.allCollections")}</option>
                  {allTags.map((tag) => (
                    <option key={tag} value={tag}>
                      {tag}
                    </option>
                  ))}
                </select>
              </label>
              <label className="documents-inline-filter">
                <span>{t("documents.sortLabel")}</span>
                <select
                  value={sortBy}
                  onChange={(event) =>
                    setSortBy(event.target.value as "name" | "date" | "size" | "type")
                  }
                  data-testid="documents-sort"
                >
                  <option value="name">{t("documents.sort.name")}</option>
                  <option value="date">{t("documents.sort.date")}</option>
                  <option value="size">{t("documents.sort.size")}</option>
                  <option value="type">{t("documents.sort.type")}</option>
                </select>
              </label>
              <button
                type="button"
                className="icon-button"
                onClick={() => void refresh()}
                title={t("common.retry")}
                aria-label={t("common.retry")}
              >
                <RefreshCw size={15} strokeWidth={1.6} />
              </button>
            </div>
          </header>

          {displayedDocuments.length > 0 && (
            <div className="documents-bulk-bar">
              <label>
                <input
                  type="checkbox"
                  checked={
                    displayedDocuments.length > 0 &&
                    displayedDocuments.every((document) => selectedIds.has(document.id))
                  }
                  onChange={toggleSelectAll}
                  data-testid="documents-select-all"
                />
                <span>{t("documents.selectAll")}</span>
              </label>
              {selectedIds.size > 0 && (
                <span className="documents-selected-count">
                  {t("documents.selectedCount", { count: selectedIds.size })}
                </span>
              )}
              <button
                type="button"
                className="cta-button"
                disabled={busy || selectedIds.size === 0}
                onClick={() => void reindex(undefined, [...selectedIds])}
                data-testid="documents-reindex-selected"
              >
                <RefreshCw size={13} strokeWidth={1.5} />
                {t("documents.reindexSelected")}
              </button>
              <button
                type="button"
                className="cta-button"
                disabled={busy || selectedIds.size === 0}
                onClick={() => setTagDialogOpen(true)}
                data-testid="documents-bulk-tag"
              >
                <Tag size={13} strokeWidth={1.5} />
                {t("documents.tagSelected")}
              </button>
              <button
                type="button"
                className="cta-button"
                disabled={busy || selectedIds.size === 0}
                onClick={() => setPendingBulkDelete(true)}
                data-testid="documents-delete-selected"
              >
                <Trash2 size={13} strokeWidth={1.5} />
                {t("documents.deleteSelected")}
              </button>
            </div>
          )}

          {loading ? (
            <p className="documents-empty">{t("documents.loading")}</p>
          ) : documents.length === 0 ? (
            <div className="documents-empty-state">
              <Upload size={26} strokeWidth={1.3} />
              <p>{t("documents.empty")}</p>
              <button type="button" className="cta-button" onClick={() => void addFiles()}>
                <Plus size={15} strokeWidth={1.6} />
                {t("documents.add")}
              </button>
            </div>
          ) : displayedDocuments.length === 0 ? (
            <p className="documents-empty">{t("documents.noFilterMatch")}</p>
          ) : virtualizeList ? (
            <ul
              ref={listRef}
              className="document-rows document-rows--virtual"
              style={{ height: virtualizer.getTotalSize() }}
            >
              {virtualizer.getVirtualItems().map((item) => {
                const document = displayedDocuments[item.index];
                if (!document) return null;
                return renderDocumentRow(document, item.index, {
                  style: {
                    position: "absolute",
                    top: 0,
                    left: 0,
                    width: "100%",
                    transform: `translateY(${item.start - scrollMargin}px)`,
                  },
                });
              })}
            </ul>
          ) : (
            <ul ref={listRef} className="document-rows">
              {displayedDocuments.map((document, index) => renderDocumentRow(document, index))}
            </ul>
          )}
        </section>
      </div>

      {dragActive && (
        <div className="documents-dropzone" aria-hidden="true">
          <Upload size={34} strokeWidth={1.4} />
          <span>{t("documents.drop")}</span>
        </div>
      )}

      {urlDialogOpen && (
        <div
          className="modal-backdrop"
          role="presentation"
          onClick={(event) => {
            if (event.target === event.currentTarget && !urlBusy) setUrlDialogOpen(false);
          }}
        >
          <div
            className="modal modal--small"
            role="dialog"
            aria-modal="true"
            aria-labelledby="documents-url-title"
            data-testid="documents-url-dialog"
          >
            <header className="modal-header">
              <div className="modal-title">
                <span className="modal-icon">
                  <Link2 size={18} strokeWidth={1.5} />
                </span>
                <h2 id="documents-url-title">{t("documents.addUrl")}</h2>
              </div>
              <button
                type="button"
                className="icon-button"
                onClick={() => setUrlDialogOpen(false)}
                aria-label={t("common.close")}
              >
                <X size={17} strokeWidth={1.5} />
              </button>
            </header>
            <div className="modal-body">
              <p className="settings-footnote">{t("documents.urlHint")}</p>
              <label className="field">
                <span>{t("documents.urlLabel")}</span>
                <input
                  autoFocus
                  type="url"
                  value={urlInput}
                  placeholder="https://example.org/article"
                  onChange={(event) => setUrlInput(event.target.value)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") {
                      event.preventDefault();
                      void ingestUrl();
                    }
                  }}
                  data-testid="documents-url-input"
                />
              </label>
              {error && (
                <p className="settings-warning" role="alert">
                  {error}
                </p>
              )}
              <div className="modal-actions">
                <button
                  type="button"
                  className="button button--ghost"
                  onClick={() => setUrlDialogOpen(false)}
                  disabled={urlBusy}
                >
                  {t("common.cancel")}
                </button>
                <button
                  type="button"
                  className="button button--primary"
                  onClick={() => void ingestUrl()}
                  disabled={urlBusy || !urlInput.trim()}
                  data-testid="documents-url-submit"
                >
                  {urlBusy ? t("documents.urlIngesting") : t("documents.urlCapture")}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
      {tagDialogOpen && (
        <div
          className="modal-backdrop"
          role="presentation"
          onClick={(event) => {
            if (event.target === event.currentTarget && !tagBusy) setTagDialogOpen(false);
          }}
        >
          <div
            className="modal modal--small"
            role="dialog"
            aria-modal="true"
            aria-labelledby="documents-tag-title"
            data-testid="documents-tag-dialog"
          >
            <header className="modal-header">
              <h2 id="documents-tag-title">{t("documents.tagSelected")}</h2>
            </header>
            <div className="modal-body">
              <p className="modal-text">
                {t("documents.tagDialogHint", { count: selectedIds.size })}
              </p>
              <label className="field">
                <span>{t("documents.tagsLabel")}</span>
                <input
                  value={tagDraft}
                  placeholder={t("documents.tagsPlaceholder")}
                  onChange={(event) => setTagDraft(event.target.value)}
                  data-testid="documents-tag-input"
                />
              </label>
              {error && (
                <p className="settings-warning" role="alert">
                  {error}
                </p>
              )}
              <div className="modal-actions documents-tag-actions">
                <button
                  type="button"
                  className="button button--ghost"
                  disabled={tagBusy}
                  onClick={() => void applyBulkTag("remove")}
                  data-testid="documents-tag-remove"
                >
                  {t("documents.tagsRemove")}
                </button>
                <button
                  type="button"
                  className="button button--ghost"
                  disabled={tagBusy}
                  onClick={() => void applyBulkTag("replace")}
                  data-testid="documents-tag-replace"
                >
                  {t("documents.tagsReplace")}
                </button>
                <button
                  type="button"
                  className="button button--primary"
                  disabled={tagBusy}
                  onClick={() => void applyBulkTag("add")}
                  data-testid="documents-tag-add"
                >
                  {t("documents.tagsAdd")}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("documents.deleteTitle")}
        message={t("documents.deleteMessage", {
          name: pendingDelete?.name ?? "",
          chunks: pendingDelete?.chunkCount ?? 0,
        })}
        confirmLabel={t("documents.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => {
          const target = pendingDelete;
          setPendingDelete(null);
          if (target) void remove(target);
        }}
      />
      <ConfirmDialog
        open={pendingBulkDelete}
        title={t("documents.bulkDeleteTitle")}
        message={t("documents.bulkDeleteMessage", { count: selectedIds.size })}
        confirmLabel={t("documents.deleteSelected")}
        onCancel={() => setPendingBulkDelete(false)}
        onConfirm={() => void removeSelected()}
      />
    </div>
  );
}
