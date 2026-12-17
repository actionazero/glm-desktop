import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Brain,
  Check,
  Pencil,
  Pin,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import type { UserMemory, UserMemoryCategory } from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage, inTauri } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

const CATEGORIES: UserMemoryCategory[] = [
  "preference",
  "fact",
  "project",
  "correction",
];

const EVENT_UPDATE = "memory://update";

function categoryKey(category: UserMemoryCategory): MessageKey {
  return `memoryPanel.category.${category}` as MessageKey;
}

export function UserMemoryPanel({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  const locale = useAppStore((state) => state.locale);

  const [items, setItems] = useState<UserMemory[]>([]);
  const [query, setQuery] = useState("");
  const [draft, setDraft] = useState("");
  const [category, setCategory] = useState<UserMemoryCategory>("preference");
  const [importance, setImportance] = useState(3);
  const [editing, setEditing] = useState<UserMemory | null>(null);
  const [editContent, setEditContent] = useState("");
  const [editCategory, setEditCategory] =
    useState<UserMemoryCategory>("preference");
  const [editImportance, setEditImportance] = useState(3);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pendingDelete, setPendingDelete] = useState<UserMemory | null>(null);
  const [clearOpen, setClearOpen] = useState(false);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const load = useCallback(async (search: string) => {
    try {
      const result = await invoke<UserMemory[]>("user_memory_list", {
        search: search.trim() || null,
      });
      setItems(result);
      setError(null);
    } catch (loadError) {
      setError(errorMessage(loadError));
    }
  }, []);

  useEffect(() => {
    if (!open) return;
    void load("");
    const listener = inTauri()
      ? listen(EVENT_UPDATE, () => void load(""))
      : null;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !editing) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      void listener?.then((unlisten) => unlisten());
    };
  }, [open, load, onClose, editing]);

  useEffect(() => {
    if (!open) return;
    const timer = window.setTimeout(() => void load(query), 250);
    return () => window.clearTimeout(timer);
  }, [query, open, load]);

  if (!open) return null;

  async function upsert(
    content: string,
    itemCategory: UserMemoryCategory,
    itemImportance: number,
  ) {
    const value = content.trim();
    if (!value || busy) return;
    setBusy(true);
    try {
      await invoke<UserMemory>("user_memory_upsert", {
        content: value,
        category: itemCategory,
        importance: itemImportance,
        source: "manual",
      });
      setError(null);
      await load(query);
    } catch (upsertError) {
      setError(errorMessage(upsertError));
    } finally {
      setBusy(false);
    }
  }

  async function addMemory() {
    await upsert(draft, category, importance);
    setDraft("");
  }

  async function saveEdit() {
    if (!editing) return;
    await upsert(editContent, editCategory, editImportance);
    setEditing(null);
  }

  async function togglePin(item: UserMemory) {
    try {
      const pinned = await invoke<boolean>("user_memory_toggle_pin", {
        memoryId: item.id,
      });
      setItems((current) =>
        current.map((entry) =>
          entry.id === item.id ? { ...entry, pinned } : entry,
        ),
      );
    } catch (pinError) {
      setError(errorMessage(pinError));
    }
  }

  async function removeMemory(item: UserMemory) {
    try {
      await invoke("user_memory_delete", { memoryId: item.id });
      setItems((current) => current.filter((entry) => entry.id !== item.id));
    } catch (removeError) {
      setError(errorMessage(removeError));
    }
  }

  async function clearAll() {
    try {
      await invoke<number>("user_memory_clear");
      setItems([]);
      setError(null);
    } catch (clearError) {
      setError(errorMessage(clearError));
    }
  }

  function startEdit(item: UserMemory) {
    setEditing(item);
    setEditContent(item.content);
    setEditCategory(item.category);
    setEditImportance(item.importance);
  }

  return (
    <>
      <div className="memory-panel-backdrop" role="presentation" onClick={onClose} />
      <aside
        className="memory-panel"
        role="dialog"
        aria-modal="true"
        aria-labelledby="memory-panel-title"
      >
        <header className="memory-panel-head">
          <div className="memory-panel-title">
            <span className="memory-panel-icon">
              <Brain size={18} strokeWidth={1.5} />
            </span>
            <div>
              <h2 id="memory-panel-title">{t("memoryPanel.title")}</h2>
              <p>{t("memoryPanel.subtitle")}</p>
            </div>
          </div>
          <button
            type="button"
            className="icon-button"
            onClick={onClose}
            aria-label={t("common.close")}
          >
            <X size={17} strokeWidth={1.5} />
          </button>
        </header>

        <div className="memory-panel-search">
          <Search size={15} strokeWidth={1.5} />
          <input
            value={query}
            placeholder={t("memoryPanel.search")}
            onChange={(event) => setQuery(event.target.value)}
          />
          {query && (
            <button
              type="button"
              className="icon-button"
              onClick={() => setQuery("")}
              aria-label={t("memoryPanel.clearSearch")}
            >
              <X size={14} strokeWidth={1.5} />
            </button>
          )}
        </div>

        <form
          className="memory-panel-form"
          onSubmit={(event) => {
            event.preventDefault();
            void addMemory();
          }}
        >
          <textarea
            value={draft}
            rows={2}
            maxLength={300}
            placeholder={t("memoryPanel.placeholder")}
            onChange={(event) => setDraft(event.target.value)}
          />
          <div className="memory-panel-form-row">
            <select
              value={category}
              aria-label={t("memoryPanel.category")}
              onChange={(event) =>
                setCategory(event.target.value as UserMemoryCategory)
              }
            >
              {CATEGORIES.map((entry) => (
                <option key={entry} value={entry}>
                  {t(categoryKey(entry))}
                </option>
              ))}
            </select>
            <select
              value={importance}
              aria-label={t("memoryPanel.importance")}
              onChange={(event) => setImportance(Number(event.target.value))}
            >
              {[1, 2, 3, 4, 5].map((value) => (
                <option key={value} value={value}>
                  {t("memoryPanel.importanceValue", { value })}
                </option>
              ))}
            </select>
            <button
              type="submit"
              className="cta-button cta-primary"
              disabled={!draft.trim() || busy}
            >
              <Plus size={15} strokeWidth={1.5} />
              {t("memoryPanel.add")}
            </button>
          </div>
        </form>

        {error && (
          <p className="memory-panel-error" role="alert">
            {error}
          </p>
        )}

        <div className="memory-panel-list">
          {items.map((item) => (
            <article
              key={item.id}
              className={`memory-panel-item ${item.pinned ? "is-pinned" : ""}`}
            >
              {editing?.id === item.id ? (
                <div className="memory-panel-editor">
                  <textarea
                    value={editContent}
                    rows={3}
                    maxLength={300}
                    autoFocus
                    onChange={(event) => setEditContent(event.target.value)}
                  />
                  <div className="memory-panel-form-row">
                    <select
                      value={editCategory}
                      aria-label={t("memoryPanel.category")}
                      onChange={(event) =>
                        setEditCategory(
                          event.target.value as UserMemoryCategory,
                        )
                      }
                    >
                      {CATEGORIES.map((entry) => (
                        <option key={entry} value={entry}>
                          {t(categoryKey(entry))}
                        </option>
                      ))}
                    </select>
                    <select
                      value={editImportance}
                      aria-label={t("memoryPanel.importance")}
                      onChange={(event) =>
                        setEditImportance(Number(event.target.value))
                      }
                    >
                      {[1, 2, 3, 4, 5].map((value) => (
                        <option key={value} value={value}>
                          {t("memoryPanel.importanceValue", { value })}
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      className="cta-button cta-primary"
                      onClick={() => void saveEdit()}
                    >
                      <Check size={14} strokeWidth={2} />
                      {t("common.save")}
                    </button>
                    <button
                      type="button"
                      className="text-button"
                      onClick={() => setEditing(null)}
                    >
                      {t("common.cancel")}
                    </button>
                  </div>
                </div>
              ) : (
                <>
                  <p className="memory-panel-content">{item.content}</p>
                  <div className="memory-panel-meta">
                    <span className={`memory-category is-${item.category}`}>
                      {t(categoryKey(item.category))}
                    </span>
                    <span className="memory-stars" title={t("memoryPanel.importance")}>
                      {"●".repeat(item.importance)}
                      <span className="memory-stars-empty">
                        {"●".repeat(5 - item.importance)}
                      </span>
                    </span>
                    <span>
                      {item.source === "auto"
                        ? t("memoryPanel.sourceAuto")
                        : t("memoryPanel.sourceManual")}
                    </span>
                    {item.lastUsedAt && (
                      <span>
                        {t("memoryPanel.usedAt", {
                          date: new Date(item.lastUsedAt).toLocaleDateString(
                            locale,
                            { day: "2-digit", month: "short" },
                          ),
                        })}
                      </span>
                    )}
                  </div>
                  <div className="memory-panel-actions">
                    <button
                      type="button"
                      className={`icon-button ${item.pinned ? "is-active" : ""}`}
                      onClick={() => void togglePin(item)}
                      title={
                        item.pinned
                          ? t("memoryPanel.unpin")
                          : t("memoryPanel.pin")
                      }
                      aria-label={
                        item.pinned
                          ? t("memoryPanel.unpin")
                          : t("memoryPanel.pin")
                      }
                      aria-pressed={item.pinned}
                    >
                      <Pin size={14} strokeWidth={1.8} />
                    </button>
                    <button
                      type="button"
                      className="icon-button"
                      onClick={() => startEdit(item)}
                      title={t("memoryPanel.edit")}
                      aria-label={t("memoryPanel.edit")}
                    >
                      <Pencil size={14} strokeWidth={1.5} />
                    </button>
                    <button
                      type="button"
                      className="icon-button memory-delete"
                      onClick={() => setPendingDelete(item)}
                      title={t("memoryPanel.delete")}
                      aria-label={t("memoryPanel.delete")}
                    >
                      <Trash2 size={14} strokeWidth={1.5} />
                    </button>
                  </div>
                </>
              )}
            </article>
          ))}
          {items.length === 0 && (
            <p className="memory-panel-empty">{t("memoryPanel.empty")}</p>
          )}
        </div>

        <footer className="memory-panel-foot">
          <span>{t("memoryPanel.count", { count: items.length })}</span>
          <button
            type="button"
            className="text-button memory-panel-clear"
            onClick={() => setClearOpen(true)}
            disabled={items.length === 0}
          >
            <Trash2 size={13} strokeWidth={1.5} />
            {t("memoryPanel.clear")}
          </button>
        </footer>
      </aside>

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("memoryPanel.deleteTitle")}
        message={pendingDelete?.content ?? ""}
        confirmLabel={t("memoryPanel.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => {
          const target = pendingDelete;
          setPendingDelete(null);
          if (target) void removeMemory(target);
        }}
      />
      <ConfirmDialog
        open={clearOpen}
        title={t("memoryPanel.clearTitle")}
        message={t("memoryPanel.clearMessage")}
        confirmLabel={t("memoryPanel.clear")}
        onCancel={() => setClearOpen(false)}
        onConfirm={() => {
          setClearOpen(false);
          void clearAll();
        }}
      />
    </>
  );
}
