import { useCallback, useEffect, useState } from "react";
import { Brain, Plus, Search, Trash2, X } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import type { MemoryItem } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

export function MemoryDialog({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const activeBot = useChatStore((state) => state.activeBot);
  const bots = useChatStore((state) => state.bots);

  const [items, setItems] = useState<MemoryItem[]>([]);
  const [draft, setDraft] = useState("");
  const [scope, setScope] = useState("global");
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pendingDelete, setPendingDelete] = useState<MemoryItem | null>(null);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const load = useCallback(
    async (search: string) => {
      try {
        const result = search.trim()
          ? await invoke<MemoryItem[]>("search_memories", {
              query: search.trim(),
              botId: activeBot?.id ?? null,
              limit: 60,
            })
          : await invoke<MemoryItem[]>("list_memories", { limit: 100 });
        setItems(result);
        setError(null);
      } catch (loadError) {
        setError(errorMessage(loadError));
      }
    },
    [activeBot?.id],
  );

  useEffect(() => {
    if (!open) return;
    void load("");
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, load, onClose]);

  if (!open) return null;

  async function addMemory() {
    const content = draft.trim();
    if (!content || busy) return;
    setBusy(true);
    try {
      const item = await invoke<MemoryItem>("add_memory", {
        content,
        scope,
        botId: scope === "bot" ? activeBot?.id ?? null : null,
      });
      setDraft("");
      setItems((current) => [item, ...current]);
      setError(null);
    } catch (addError) {
      setError(errorMessage(addError));
    } finally {
      setBusy(false);
    }
  }

  async function removeMemory(item: MemoryItem) {
    try {
      await invoke("delete_memory", { memoryId: item.id });
      setItems((current) => current.filter((entry) => entry.id !== item.id));
      setError(null);
    } catch (removeError) {
      setError(errorMessage(removeError));
    }
  }

  return (
    <>
      <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal modal--memory"
        role="dialog"
        aria-modal="true"
        aria-labelledby="memory-title"
        onClick={(event) => event.stopPropagation()}
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Brain size={18} strokeWidth={1.5} />
            </span>
            <h2 id="memory-title">{t("memory.title")}</h2>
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

        <div className="modal-body memory-body">
          <p className="memory-intro">{t("memory.intro")}</p>

          <form
            className="memory-form"
            onSubmit={(event) => {
              event.preventDefault();
              void addMemory();
            }}
          >
            <textarea
              value={draft}
              rows={2}
              maxLength={1000}
              autoFocus
              placeholder={t("memory.placeholder")}
              onChange={(event) => setDraft(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
                  event.preventDefault();
                  void addMemory();
                }
              }}
            />
            <div className="memory-form-actions">
              <select
                value={scope}
                onChange={(event) => setScope(event.target.value)}
                aria-label={t("memory.scope")}
              >
                <option value="global">{t("memory.scopeGlobal")}</option>
                <option value="bot">
                  {t("memory.scopeBot", { name: activeBot?.name ?? "GLM" })}
                </option>
              </select>
              <button
                type="submit"
                className="cta-button cta-primary"
                disabled={!draft.trim() || busy}
              >
                <Plus size={15} strokeWidth={1.5} />
                {t("memory.add")}
              </button>
            </div>
          </form>

          <form
            className="memory-search"
            onSubmit={(event) => {
              event.preventDefault();
              void load(query);
            }}
          >
            <Search size={15} strokeWidth={1.5} aria-hidden="true" />
            <input
              value={query}
              placeholder={t("memory.search")}
              onChange={(event) => setQuery(event.target.value)}
            />
            <button type="submit" className="text-button">
              {t("memory.searchAction")}
            </button>
          </form>

          {error && (
            <p className="memory-error" role="alert">
              {error}
            </p>
          )}

          <ul className="memory-list">
            {items.map((item) => {
              const bot = bots.find((entry) => entry.id === item.botId);
              return (
                <li key={item.id} className="memory-item">
                  <div className="memory-item-content">
                    <p>{item.content}</p>
                    <span className="memory-item-meta">
                      {new Date(item.createdAt).toLocaleDateString(locale, {
                        day: "2-digit",
                        month: "short",
                        year: "numeric",
                      })}
                      {" · "}
                      {item.botId
                        ? translate(locale, "memory.scopeBotShort", {
                            name: bot?.name ?? item.botId,
                          })
                        : t("memory.scopeGlobalShort")}
                    </span>
                  </div>
                  <button
                    type="button"
                    className="icon-button memory-delete"
                    onClick={() => setPendingDelete(item)}
                    title={t("memory.delete")}
                    aria-label={t("memory.delete")}
                  >
                    <Trash2 size={15} strokeWidth={1.5} />
                  </button>
                </li>
              );
            })}
          </ul>

          {items.length === 0 && (
            <p className="memory-empty">{t("memory.empty")}</p>
          )}
        </div>

      </div>

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("memory.deleteTitle")}
        message={t("memory.deleteMessage")}
        confirmLabel={t("memory.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => {
          const target = pendingDelete;
          setPendingDelete(null);
          if (target) void removeMemory(target);
        }}
      />
      </div>
    </>
  );
}
