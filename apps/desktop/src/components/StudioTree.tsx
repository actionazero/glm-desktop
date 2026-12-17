import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  File,
  FileCode2,
  FileImage,
  FileJson,
  FileText,
  Folder,
  FolderOpen,
  Loader2,
  Search,
  X,
} from "lucide-react";
import type { StudioEntry } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useStudioStore } from "../store/studio";
import { translate, type MessageKey } from "../i18n";

interface FlatNode {
  entry: StudioEntry;
  depth: number;
}

const CODE_EXTENSIONS = new Set([
  "rs",
  "ts",
  "tsx",
  "js",
  "jsx",
  "mjs",
  "cjs",
  "py",
  "go",
  "c",
  "h",
  "cpp",
  "hpp",
  "java",
  "sh",
  "bash",
  "toml",
  "yml",
  "yaml",
  "sql",
]);
const TEXT_EXTENSIONS = new Set(["md", "txt", "log", "csv"]);
const IMAGE_EXTENSIONS = new Set([
  "png",
  "jpg",
  "jpeg",
  "gif",
  "webp",
  "svg",
  "bmp",
  "ico",
  "avif",
]);

function extensionOf(name: string): string {
  const index = name.lastIndexOf(".");
  return index > 0 ? name.slice(index + 1).toLowerCase() : "";
}

function EntryIcon({ entry }: { entry: StudioEntry }) {
  if (entry.isDir) {
    return <Folder size={14} strokeWidth={1.6} aria-hidden="true" />;
  }
  const extension = extensionOf(entry.name);
  if (IMAGE_EXTENSIONS.has(extension)) {
    return <FileImage size={14} strokeWidth={1.6} aria-hidden="true" />;
  }
  if (extension === "json") {
    return <FileJson size={14} strokeWidth={1.6} aria-hidden="true" />;
  }
  if (CODE_EXTENSIONS.has(extension)) {
    return <FileCode2 size={14} strokeWidth={1.6} aria-hidden="true" />;
  }
  if (TEXT_EXTENSIONS.has(extension)) {
    return <FileText size={14} strokeWidth={1.6} aria-hidden="true" />;
  }
  return <File size={14} strokeWidth={1.6} aria-hidden="true" />;
}

export function StudioTree() {
  const locale = useAppStore((state) => state.locale);
  const entries = useStudioStore((state) => state.entries);
  const expanded = useStudioStore((state) => state.expanded);
  const truncated = useStudioStore((state) => state.truncated);
  const toggleDir = useStudioStore((state) => state.toggleDir);
  const selectFile = useStudioStore((state) => state.selectFile);
  const currentFile = useStudioStore((state) => state.file);
  const editor = useStudioStore((state) => state.editor);
  const query = useStudioStore((state) => state.query);
  const searchHits = useStudioStore((state) => state.searchHits);
  const searching = useStudioStore((state) => state.searching);
  const searchTruncated = useStudioStore((state) => state.searchTruncated);
  const search = useStudioStore((state) => state.search);
  const clearSearch = useStudioStore((state) => state.clearSearch);

  const [draft, setDraft] = useState("");
  const [focusPath, setFocusPath] = useState<string | null>(null);
  const treeRef = useRef<HTMLDivElement>(null);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  // Recherche différée : évite un appel par frappe sur l'arbre complet.
  useEffect(() => {
    if (!draft.trim()) {
      clearSearch();
      return;
    }
    const timer = window.setTimeout(() => void search(draft), 220);
    return () => window.clearTimeout(timer);
  }, [draft, search, clearSearch]);

  const flattened = useMemo(() => {
    const list: FlatNode[] = [];
    function walk(directory: string, depth: number) {
      for (const entry of entries[directory] ?? []) {
        list.push({ entry, depth });
        if (entry.isDir && expanded[entry.path]) {
          walk(entry.path, depth + 1);
        }
      }
    }
    walk("", 0);
    return list;
  }, [entries, expanded]);

  const activePath = editor?.path ?? currentFile?.path ?? null;

  useEffect(() => {
    if (!focusPath) return;
    const nodes =
      treeRef.current?.querySelectorAll<HTMLElement>("[data-node]") ?? [];
    for (const node of nodes) {
      if (node.dataset.node === focusPath) {
        node.focus();
        break;
      }
    }
  }, [focusPath]);

  const moveFocus = useCallback(
    (delta: number) => {
      if (flattened.length === 0) return;
      const index = flattened.findIndex(
        (node) => node.entry.path === focusPath,
      );
      const next = Math.min(
        flattened.length - 1,
        Math.max(0, (index < 0 ? 0 : index) + delta),
      );
      setFocusPath(flattened[next].entry.path);
    },
    [flattened, focusPath],
  );

  const activate = useCallback(
    (entry: StudioEntry) => {
      if (entry.isDir) void toggleDir(entry.path);
      else void selectFile(entry.path);
    },
    [selectFile, toggleDir],
  );

  function onKeyDown(event: React.KeyboardEvent<HTMLDivElement>) {
    if (flattened.length === 0) return;
    const node = flattened.find((item) => item.entry.path === focusPath);
    if (event.key === "ArrowDown") {
      event.preventDefault();
      moveFocus(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      moveFocus(-1);
    } else if (event.key === "Home") {
      event.preventDefault();
      setFocusPath(flattened[0].entry.path);
    } else if (event.key === "End") {
      event.preventDefault();
      setFocusPath(flattened[flattened.length - 1].entry.path);
    } else if (event.key === "ArrowRight" && node) {
      event.preventDefault();
      if (node.entry.isDir) {
        if (!expanded[node.entry.path]) void toggleDir(node.entry.path);
        else {
          const child = flattened.find(
            (item, index) =>
              index > 0 &&
              flattened[index - 1].entry.path === node.entry.path &&
              item.depth === node.depth + 1,
          );
          if (child) setFocusPath(child.entry.path);
        }
      }
    } else if (event.key === "ArrowLeft" && node) {
      event.preventDefault();
      if (node.entry.isDir && expanded[node.entry.path]) {
        void toggleDir(node.entry.path);
      } else {
        const parent = node.entry.path.includes("/")
          ? node.entry.path.slice(0, node.entry.path.lastIndexOf("/"))
          : null;
        if (parent !== null) setFocusPath(parent);
      }
    } else if ((event.key === "Enter" || event.key === " ") && node) {
      event.preventDefault();
      activate(node.entry);
    }
  }

  if (query.trim()) {
    return (
      <div className="studio-tree">
        <div className="studio-search">
          <Search size={14} strokeWidth={1.6} aria-hidden="true" />
          <input
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            placeholder={t("studio.searchPlaceholder")}
            aria-label={t("studio.searchPlaceholder")}
            autoFocus
          />
          <button
            type="button"
            className="icon-button"
            onClick={() => setDraft("")}
            aria-label={t("studio.clearSearch")}
          >
            <X size={13} />
          </button>
        </div>
        <div className="studio-search-results">
          {searching && (
            <p className="studio-tree-note">
              <Loader2 size={13} className="studio-spin" /> {t("studio.searching")}
            </p>
          )}
          {!searching && searchHits.length === 0 && (
            <p className="studio-tree-note">{t("studio.noResults")}</p>
          )}
          {searchHits.map((hit) => (
            <button
              key={hit.path}
              type="button"
              className={`studio-search-hit ${
                hit.path === activePath ? "is-active" : ""
              }`}
              onClick={() => void selectFile(hit.path)}
              title={hit.path}
            >
              <FileCode2 size={13} strokeWidth={1.6} aria-hidden="true" />
              <span className="studio-search-name">{hit.name}</span>
              <span className="studio-search-dir">
                {hit.path.includes("/")
                  ? hit.path.slice(0, hit.path.lastIndexOf("/"))
                  : "."}
              </span>
            </button>
          ))}
          {searchTruncated && (
            <p className="studio-tree-note">{t("studio.truncated")}</p>
          )}
        </div>
      </div>
    );
  }

  return (
    <div className="studio-tree">
      <div className="studio-search">
        <Search size={14} strokeWidth={1.6} aria-hidden="true" />
        <input
          value={draft}
          onChange={(event) => setDraft(event.target.value)}
          placeholder={t("studio.searchPlaceholder")}
          aria-label={t("studio.searchPlaceholder")}
        />
        {draft && (
          <button
            type="button"
            className="icon-button"
            onClick={() => setDraft("")}
            aria-label={t("studio.clearSearch")}
          >
            <X size={13} />
          </button>
        )}
      </div>

      <div
        className="studio-tree-scroll"
        role="tree"
        aria-label={t("studio.tree")}
        ref={treeRef}
        tabIndex={0}
        onKeyDown={onKeyDown}
      >
        {flattened.length === 0 && (
          <p className="studio-tree-note">{t("studio.emptyDir")}</p>
        )}
        {flattened.map(({ entry, depth }) => {
          const open = entry.isDir && expanded[entry.path];
          return (
            <div
              key={entry.path}
              className={`studio-tree-row ${
                entry.path === activePath ? "is-active" : ""
              } ${entry.hidden ? "is-hidden" : ""}`}
              style={{ paddingLeft: 6 + depth * 14 }}
              role="treeitem"
              aria-expanded={entry.isDir ? Boolean(open) : undefined}
              aria-selected={entry.path === activePath}
            >
              <button
                type="button"
                className="studio-tree-button"
                data-node={entry.path}
                tabIndex={focusPath === entry.path ? 0 : -1}
                onClick={() => {
                  setFocusPath(entry.path);
                  activate(entry);
                }}
                onFocus={() => setFocusPath(entry.path)}
                onDoubleClick={() => {
                  if (!entry.isDir) void selectFile(entry.path);
                }}
                title={entry.path}
              >
                <span className="studio-tree-caret" aria-hidden="true">
                  {entry.isDir ? (
                    open ? (
                      <ChevronDown size={12} />
                    ) : (
                      <ChevronRight size={12} />
                    )
                  ) : null}
                </span>
                <span className="studio-tree-icon">
                  {entry.isDir && open ? (
                    <FolderOpen size={14} strokeWidth={1.6} />
                  ) : (
                    <EntryIcon entry={entry} />
                  )}
                </span>
                <span className="studio-tree-name">{entry.name}</span>
                {!entry.isDir && (
                  <span className="studio-tree-size">
                    {formatSize(entry.size)}
                  </span>
                )}
              </button>
            </div>
          );
        })}
        {truncated[""] && (
          <p className="studio-tree-note">{t("studio.truncated")}</p>
        )}
      </div>
    </div>
  );
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
