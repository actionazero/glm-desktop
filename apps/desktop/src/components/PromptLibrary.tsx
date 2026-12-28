import { useEffect, useMemo, useRef, useState } from "react";
import { Copy, Download, Pencil, Plus, Search, Star, Trash2, Upload, X } from "lucide-react";
import type { PromptInput, PromptItem } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useAutomationsStore } from "../store/automations";
import { errorMessage } from "../lib/tauri";
import {
  loadPromptVariableValues,
  parsePromptVariables,
  renderPromptTemplate,
  savePromptVariableValues,
} from "../lib/promptVariables";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

function emptyPrompt(): PromptInput {
  return {
    id: null,
    title: "",
    content: "",
    tags: [],
    category: "general",
    favorite: false,
  };
}

export function PromptLibrary() {
  const locale = useAppStore((state) => state.locale);
  const setView = useAppStore((state) => state.setView);
  const prompts = useAutomationsStore((state) => state.prompts);
  const load = useAutomationsStore((state) => state.load);
  const savePrompt = useAutomationsStore((state) => state.savePrompt);
  const deletePrompt = useAutomationsStore((state) => state.deletePrompt);
  const duplicatePrompt = useAutomationsStore((state) => state.duplicatePrompt);
  const importPrompts = useAutomationsStore((state) => state.importPrompts);
  const exportPrompts = useAutomationsStore((state) => state.exportPrompts);

  const [query, setQuery] = useState("");
  const [editing, setEditing] = useState<PromptInput | null>(null);
  const [pendingDelete, setPendingDelete] = useState<PromptItem | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [variablePrompt, setVariablePrompt] = useState<PromptItem | null>(null);
  const [variableValues, setVariableValues] = useState<Record<string, string>>({});
  const fileInput = useRef<HTMLInputElement>(null);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 3200);
    return () => window.clearTimeout(timer);
  }, [notice]);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return prompts;
    return prompts.filter(
      (prompt) =>
        prompt.title.toLowerCase().includes(needle) ||
        prompt.content.toLowerCase().includes(needle) ||
        prompt.tags.some((tag) => tag.toLowerCase().includes(needle)) ||
        prompt.category.toLowerCase().includes(needle),
    );
  }, [prompts, query]);

  function doInsert(content: string) {
    // Passe par le store : le composer peut être monté après le changement de vue.
    useAppStore.getState().queueComposerDraft(content);
    setNotice(t("prompts.inserted"));
    setView("chat");
    window.setTimeout(() => {
      document.getElementById("composer-input")?.focus();
    }, 80);
  }

  function openVariables(prompt: PromptItem, variables: ReturnType<typeof parsePromptVariables>) {
    const saved = loadPromptVariableValues(prompt.id);
    const initial: Record<string, string> = {};
    for (const variable of variables) {
      initial[variable.name] = saved[variable.name] ?? variable.defaultValue;
    }
    setVariableValues(initial);
    setVariablePrompt(prompt);
  }

  function insert(prompt: PromptItem) {
    const variables = parsePromptVariables(prompt.content);
    if (variables.length === 0) {
      doInsert(prompt.content);
      return;
    }
    openVariables(prompt, variables);
  }

  function confirmVariables() {
    if (!variablePrompt) return;
    const rendered = renderPromptTemplate(variablePrompt.content, variableValues);
    savePromptVariableValues(variablePrompt.id, variableValues);
    setVariablePrompt(null);
    doInsert(rendered);
  }

  function edit(prompt: PromptItem) {
    setEditing({
      id: prompt.id,
      title: prompt.title,
      content: prompt.content,
      tags: [...prompt.tags],
      category: prompt.category,
      favorite: prompt.favorite,
    });
  }

  async function save() {
    if (!editing || !editing.title.trim() || !editing.content.trim() || saving) return;
    setSaving(true);
    setError(null);
    try {
      await savePrompt(editing);
      setEditing(null);
    } catch (saveError) {
      setError(errorMessage(saveError));
    } finally {
      setSaving(false);
    }
  }

  async function toggleFavorite(prompt: PromptItem) {
    try {
      await savePrompt({
        id: prompt.id,
        title: prompt.title,
        content: prompt.content,
        tags: prompt.tags,
        category: prompt.category,
        favorite: !prompt.favorite,
      });
    } catch (favoriteError) {
      setError(errorMessage(favoriteError));
    }
  }

  async function duplicate(prompt: PromptItem) {
    try {
      const copy = await duplicatePrompt(prompt.id);
      setNotice(t("prompts.duplicated", { title: copy.title }));
    } catch (duplicateError) {
      setError(errorMessage(duplicateError));
    }
  }

  async function remove() {
    if (!pendingDelete) return;
    await deletePrompt(pendingDelete.id);
    setPendingDelete(null);
  }

  async function exportAll() {
    try {
      const json = await exportPrompts();
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = "glm-prompts.json";
      link.click();
      URL.revokeObjectURL(url);
      setNotice(t("automations.exported"));
    } catch (exportError) {
      setError(errorMessage(exportError));
    }
  }

  async function importFile(file: File | undefined) {
    if (!file) return;
    try {
      const json = await file.text();
      const count = await importPrompts(json);
      setNotice(t("automations.imported", { count }));
    } catch (importError) {
      setError(errorMessage(importError));
    } finally {
      if (fileInput.current) fileInput.current.value = "";
    }
  }

  function updateField<K extends keyof PromptInput>(key: K, value: PromptInput[K]) {
    setEditing((current) => (current ? { ...current, [key]: value } : current));
  }

  return (
    <section className="prompt-library" aria-label={t("prompts.title")}>
      <header className="prompt-library-head">
        <div>
          <h3 className="prompt-library-title">{t("prompts.title")}</h3>
          <p className="field-hint">{t("prompts.subtitle")}</p>
        </div>
        <div className="prompt-library-actions">
          <input
            ref={fileInput}
            className="visually-hidden"
            type="file"
            accept="application/json,.json"
            aria-label={t("prompts.import")}
            onChange={(event) => void importFile(event.target.files?.[0])}
          />
          <button type="button" className="cta-button" onClick={() => fileInput.current?.click()}>
            <Upload size={14} strokeWidth={1.5} />
            {t("prompts.import")}
          </button>
          <button type="button" className="cta-button" onClick={() => void exportAll()}>
            <Download size={14} strokeWidth={1.5} />
            {t("prompts.export")}
          </button>
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={() => setEditing(emptyPrompt())}
          >
            <Plus size={15} strokeWidth={1.8} />
            {t("prompts.new")}
          </button>
        </div>
      </header>

      <div className="prompt-library-toolbar">
        <div className="skills-search">
          <Search size={15} strokeWidth={1.5} />
          <input
            value={query}
            placeholder={t("prompts.search")}
            aria-label={t("prompts.search")}
            onChange={(event) => setQuery(event.target.value)}
          />
          {query && (
            <button
              type="button"
              className="icon-button"
              onClick={() => setQuery("")}
              aria-label={t("common.close")}
            >
              <X size={14} strokeWidth={1.5} />
            </button>
          )}
        </div>
        <span className="field-hint">{t("prompts.count", { count: filtered.length })}</span>
      </div>

      {error && (
        <p className="mcp-error" role="alert">
          {error}
        </p>
      )}

      {filtered.length === 0 ? (
        <p className="skills-empty">{t("prompts.empty")}</p>
      ) : (
        <ul className="prompt-list">
          {filtered.map((prompt) => (
            <li className="prompt-card" key={prompt.id}>
              <header className="prompt-card-head">
                <button
                  type="button"
                  className={`icon-button prompt-favorite ${prompt.favorite ? "is-favorite" : ""}`}
                  onClick={() => void toggleFavorite(prompt)}
                  title={prompt.favorite ? t("prompts.unfavorite") : t("prompts.favorite")}
                  aria-label={prompt.favorite ? t("prompts.unfavorite") : t("prompts.favorite")}
                >
                  <Star
                    size={14}
                    strokeWidth={1.5}
                    fill={prompt.favorite ? "currentColor" : "none"}
                  />
                </button>
                <strong className="prompt-card-title">{prompt.title}</strong>
                <span className="prompt-category">{prompt.category}</span>
              </header>
              <p className="prompt-card-content">{prompt.content}</p>
              {prompt.tags.length > 0 && (
                <div className="skill-keywords">
                  {prompt.tags.map((tag) => (
                    <span key={tag}>{tag}</span>
                  ))}
                </div>
              )}
              <footer className="prompt-card-actions">
                <button
                  type="button"
                  className="cta-button cta-primary"
                  onClick={() => insert(prompt)}
                >
                  {t("prompts.insert")}
                </button>
                <span className="skill-card-spacer" />
                <button
                  type="button"
                  className="icon-button"
                  onClick={() => edit(prompt)}
                  title={t("prompts.edit")}
                  aria-label={t("prompts.edit")}
                >
                  <Pencil size={14} strokeWidth={1.5} />
                </button>
                <button
                  type="button"
                  className="icon-button"
                  onClick={() => void duplicate(prompt)}
                  title={t("prompts.duplicate")}
                  aria-label={t("prompts.duplicate")}
                >
                  <Copy size={14} strokeWidth={1.5} />
                </button>
                <button
                  type="button"
                  className="icon-button memory-delete"
                  onClick={() => setPendingDelete(prompt)}
                  title={t("prompts.delete")}
                  aria-label={t("prompts.delete")}
                >
                  <Trash2 size={14} strokeWidth={1.5} />
                </button>
              </footer>
            </li>
          ))}
        </ul>
      )}

      {editing && (
        <div
          className="modal-backdrop"
          role="presentation"
          onClick={(event) => {
            if (event.target === event.currentTarget) {
              setEditing(null);
            }
          }}
        >
          <div
            className="modal modal--prompt-editor"
            role="dialog"
            aria-modal="true"
            aria-labelledby="prompt-editor-title"
          >
            <header className="modal-header">
              <h2 id="prompt-editor-title">{editing.id ? t("prompts.edit") : t("prompts.new")}</h2>
              <button
                type="button"
                className="icon-button"
                onClick={() => setEditing(null)}
                aria-label={t("common.close")}
              >
                <X size={17} strokeWidth={1.5} />
              </button>
            </header>
            <div className="modal-body">
              <label className="field">
                <span>{t("prompts.form.title")}</span>
                <input
                  autoFocus
                  value={editing.title}
                  onChange={(event) => updateField("title", event.target.value)}
                />
              </label>
              <label className="field">
                <span>{t("prompts.form.content")}</span>
                <textarea
                  rows={7}
                  value={editing.content}
                  onChange={(event) => updateField("content", event.target.value)}
                />
              </label>
              <p className="field-hint">{t("prompts.form.contentHint")}</p>
              <div className="profile-editor-grid">
                <label className="field">
                  <span>{t("prompts.form.tags")}</span>
                  <input
                    value={editing.tags.join(", ")}
                    onChange={(event) =>
                      updateField(
                        "tags",
                        event.target.value
                          .split(",")
                          .map((tag) => tag.trim())
                          .filter(Boolean),
                      )
                    }
                  />
                </label>
                <label className="field">
                  <span>{t("prompts.form.category")}</span>
                  <input
                    value={editing.category}
                    onChange={(event) => updateField("category", event.target.value)}
                  />
                </label>
              </div>
              <label className="profile-tool profile-tool--switch">
                <input
                  type="checkbox"
                  checked={editing.favorite}
                  onChange={(event) => updateField("favorite", event.target.checked)}
                />
                <span>{t("prompts.form.favorite")}</span>
              </label>
              {error && (
                <p className="mission-error" role="alert">
                  {error}
                </p>
              )}
            </div>
            <footer className="modal-actions">
              <button type="button" className="cta-button" onClick={() => setEditing(null)}>
                {t("prompts.form.cancel")}
              </button>
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => void save()}
                disabled={!editing.title.trim() || !editing.content.trim() || saving}
              >
                {editing.id ? t("prompts.form.save") : t("prompts.form.create")}
              </button>
            </footer>
          </div>
        </div>
      )}

      {variablePrompt && (
        <div
          className="modal-backdrop"
          role="presentation"
          onClick={(event) => {
            if (event.target === event.currentTarget) setVariablePrompt(null);
          }}
        >
          <div
            className="modal modal--prompt-editor"
            role="dialog"
            aria-modal="true"
            aria-labelledby="prompt-variables-title"
            data-testid="prompt-variables-dialog"
          >
            <header className="modal-header">
              <h2 id="prompt-variables-title">
                {t("prompts.variables.title")} — {variablePrompt.title}
              </h2>
              <button
                type="button"
                className="icon-button"
                onClick={() => setVariablePrompt(null)}
                aria-label={t("common.close")}
              >
                <X size={17} strokeWidth={1.5} />
              </button>
            </header>
            <div className="modal-body">
              <p className="field-hint">{t("prompts.variables.hint")}</p>
              {parsePromptVariables(variablePrompt.content).map((variable) => (
                <label className="field" key={variable.name}>
                  <span>{variable.name}</span>
                  <input
                    value={variableValues[variable.name] ?? ""}
                    placeholder={
                      variable.defaultValue
                        ? t("prompts.variables.default", { value: variable.defaultValue })
                        : variable.name
                    }
                    onChange={(event) =>
                      setVariableValues((current) => ({
                        ...current,
                        [variable.name]: event.target.value,
                      }))
                    }
                    data-testid={`prompt-variable-${variable.name}`}
                  />
                </label>
              ))}
              <div className="field">
                <span>{t("prompts.variables.preview")}</span>
                <pre className="prompt-variable-preview" data-testid="prompt-variable-preview">
                  {renderPromptTemplate(variablePrompt.content, variableValues)}
                </pre>
              </div>
            </div>
            <footer className="modal-actions">
              <button type="button" className="cta-button" onClick={() => setVariablePrompt(null)}>
                {t("prompts.form.cancel")}
              </button>
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={confirmVariables}
                data-testid="prompt-variables-insert"
              >
                {t("prompts.variables.insert")}
              </button>
            </footer>
          </div>
        </div>
      )}

      {notice && (
        <div className="topbar-toast" role="status">
          {notice}
        </div>
      )}

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("prompts.deleteTitle")}
        message={t("prompts.deleteMessage", {
          title: pendingDelete?.title ?? "",
        })}
        confirmLabel={t("prompts.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => void remove()}
      />
    </section>
  );
}
