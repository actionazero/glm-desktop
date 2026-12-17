import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  BookOpen,
  Boxes,
  Check,
  Copy,
  Download,
  Eye,
  Globe,
  Pencil,
  Plus,
  RotateCcw,
  Search,
  Trash2,
  Wrench,
  X,
} from "lucide-react";
import type {
  Skill,
  SkillCategory,
  SkillDraft,
  SkillRequirement,
} from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

const CATEGORIES: SkillCategory[] = [
  "development",
  "writing",
  "analysis",
  "productivity",
  "learning",
  "system",
  "other",
];

const REQUIREMENTS: SkillRequirement[] = ["web", "vision", "tools", "artifacts"];

const REQUIREMENT_ICON: Record<SkillRequirement, typeof Globe> = {
  web: Globe,
  vision: Eye,
  tools: Wrench,
  artifacts: Boxes,
};

type EditorState = { mode: "create" } | { mode: "edit"; skill: Skill } | null;

export function SkillsView() {
  const locale = useAppStore((state) => state.locale);
  const setView = useAppStore((state) => state.setView);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const [skills, setSkills] = useState<Skill[]>([]);
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<SkillCategory | "all">("all");
  const [selected, setSelected] = useState<Skill | null>(null);
  const [editor, setEditor] = useState<EditorState>(null);
  const [pendingDelete, setPendingDelete] = useState<Skill | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [restoring, setRestoring] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [importUrl, setImportUrl] = useState("");
  const [importDraft, setImportDraft] = useState<SkillDraft | null>(null);
  const [importing, setImporting] = useState(false);
  const [importError, setImportError] = useState<string | null>(null);

  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [content, setContent] = useState("");
  const [keywords, setKeywords] = useState("");
  const [editCategory, setEditCategory] = useState<SkillCategory>("development");
  const [requires, setRequires] = useState<SkillRequirement[]>([]);
  const [saving, setSaving] = useState(false);

  const refresh = useCallback(async () => {
    try {
      setSkills(await invoke<Skill[]>("list_skills"));
      setError(null);
    } catch (loadError) {
      setError(errorMessage(loadError));
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 4000);
    return () => window.clearTimeout(timer);
  }, [notice]);

  const counts = useMemo(() => {
    const result: Record<string, number> = { all: skills.length };
    for (const entry of CATEGORIES) result[entry] = 0;
    for (const skill of skills) {
      result[skill.category] = (result[skill.category] ?? 0) + 1;
    }
    return result;
  }, [skills]);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return skills.filter((skill) => {
      if (category !== "all" && skill.category !== category) return false;
      if (!needle) return true;
      return (
        skill.name.toLowerCase().includes(needle) ||
        skill.id.toLowerCase().includes(needle) ||
        skill.description.toLowerCase().includes(needle) ||
        skill.keywords.some((keyword) => keyword.toLowerCase().includes(needle))
      );
    });
  }, [skills, query, category]);

  const groups = useMemo(() => {
    const visibleCategories =
      category === "all" ? CATEGORIES : [category as SkillCategory];
    return visibleCategories
      .map((entry) => ({
        category: entry,
        items: filtered.filter((skill) => skill.category === entry),
      }))
      .filter((group) => group.items.length > 0);
  }, [filtered, category]);

  function openEditor(skill?: Skill) {
    if (skill) {
      setName(skill.name);
      setDescription(skill.description);
      setContent(skill.content);
      setKeywords(skill.keywords.join(", "));
      setEditCategory(skill.category);
      setRequires(skill.requires);
      setEditor({ mode: "edit", skill });
    } else {
      setName("");
      setDescription("");
      setContent("");
      setKeywords("");
      setEditCategory("development");
      setRequires([]);
      setEditor({ mode: "create" });
    }
  }

  async function save() {
    if (!name.trim() || !content.trim() || saving) return;
    setSaving(true);
    try {
      const payload = {
        name: name.trim(),
        description: description.trim(),
        content: content.trim(),
        keywords: keywords.trim(),
        category: editCategory,
        requires: requires.join(", "),
      };
      if (editor?.mode === "edit") {
        await invoke("update_skill", {
          skillId: editor.skill.id,
          ...payload,
        });
        setNotice(t("skills.updated"));
      } else {
        await invoke("create_skill", payload);
      }
      setEditor(null);
      setSelected(null);
      await refresh();
    } catch (saveError) {
      setError(errorMessage(saveError));
    } finally {
      setSaving(false);
    }
  }

  async function remove(skill: Skill) {
    try {
      await invoke("delete_skill", { skillId: skill.id });
      if (selected?.id === skill.id) setSelected(null);
      await refresh();
    } catch (deleteError) {
      setError(errorMessage(deleteError));
    }
  }

  async function duplicate(skill: Skill) {
    try {
      const copy = await invoke<Skill>("duplicate_skill", { skillId: skill.id });
      setNotice(t("skills.duplicated", { name: copy.name }));
      await refresh();
    } catch (copyError) {
      setError(errorMessage(copyError));
    }
  }

  async function restoreOne(skill: Skill) {
    try {
      const restored = await invoke<Skill>("restore_builtin_skill", {
        skillId: skill.id,
      });
      setSelected(restored);
      setNotice(t("skills.restoreOneDone", { name: restored.name }));
      await refresh();
    } catch (restoreError) {
      setError(errorMessage(restoreError));
    }
  }

  async function restore() {
    if (restoring) return;
    setRestoring(true);
    try {
      const restored = await invoke<number>("restore_builtin_skills");
      setNotice(
        restored > 0
          ? t("skills.restored", { count: restored })
          : t("skills.restoreNone"),
      );
      await refresh();
    } catch (restoreError) {
      setError(errorMessage(restoreError));
    } finally {
      setRestoring(false);
    }
  }

  function applySkill(skill: Skill) {
    window.dispatchEvent(
      new CustomEvent("glm:composer-draft", {
        detail: t("skills.useDraft", { name: skill.name }),
      }),
    );
    setSelected(null);
    setView("chat");
    window.setTimeout(() => {
      document.getElementById("composer-input")?.focus();
    }, 80);
  }

  function openImport() {
    setImportUrl("");
    setImportDraft(null);
    setImportError(null);
    setImportOpen(true);
  }

  async function previewImport() {
    if (!importUrl.trim() || importing) return;
    setImporting(true);
    setImportError(null);
    setImportDraft(null);
    try {
      setImportDraft(
        await invoke<SkillDraft>("preview_skill_url", {
          url: importUrl.trim(),
        }),
      );
    } catch (previewError) {
      setImportError(
        t("skills.importError", { message: errorMessage(previewError) }),
      );
    } finally {
      setImporting(false);
    }
  }

  async function confirmImport() {
    if (!importDraft || importing) return;
    setImporting(true);
    setImportError(null);
    try {
      const imported = await invoke<Skill>("import_skill_draft", {
        draft: importDraft,
      });
      setNotice(t("skills.imported", { name: imported.name }));
      setImportOpen(false);
      setImportDraft(null);
      await refresh();
    } catch (importFailure) {
      setImportError(
        t("skills.importError", { message: errorMessage(importFailure) }),
      );
    } finally {
      setImporting(false);
    }
  }

  function categoryLabel(entry: SkillCategory) {
    return t(`skills.category.${entry}` as MessageKey);
  }

  function requirements(skill: Skill) {
    return skill.requires.map((entry) => {
      const Icon = REQUIREMENT_ICON[entry];
      return (
        <span
          className="skill-requires-badge"
          key={entry}
          title={t(`skills.requires.${entry}` as MessageKey)}
        >
          <Icon size={12} strokeWidth={1.6} />
          {t(`skills.requires.${entry}` as MessageKey)}
        </span>
      );
    });
  }

  function card(skill: Skill) {
    return (
      <article className="skill-card" key={skill.id}>
        <header className="skill-card-head">
          <button
            type="button"
            className="skill-card-title"
            onClick={() => setSelected(skill)}
            title={t("skills.open")}
          >
            <span className="skill-card-name">{skill.name}</span>
            <span
              className={`skill-origin ${skill.builtin ? "is-builtin" : ""}`}
            >
              {skill.builtin ? t("skills.builtin") : t("skills.personal")}
            </span>
          </button>
          <span className="skill-version">
            {t("skills.version", { version: skill.version })}
          </span>
        </header>
        <p className="skill-description">{skill.description}</p>
        <div className="skill-card-meta">
          <span className={`skill-category is-${skill.category}`}>
            {categoryLabel(skill.category)}
          </span>
          {requirements(skill)}
        </div>
        <footer className="skill-card-actions">
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={() => applySkill(skill)}
          >
            {t("skills.use")}
          </button>
          <span className="skill-card-spacer" />
          <button
            type="button"
            className="icon-button"
            onClick={() => openEditor(skill)}
            title={t("skills.edit")}
            aria-label={t("skills.edit")}
          >
            <Pencil size={14} strokeWidth={1.5} />
          </button>
          <button
            type="button"
            className="icon-button memory-delete"
            onClick={() => setPendingDelete(skill)}
            title={t("skills.delete")}
            aria-label={t("skills.delete")}
          >
            <Trash2 size={14} strokeWidth={1.5} />
          </button>
        </footer>
      </article>
    );
  }

  return (
    <div className="skills-view">
      <div className="skills-column">
        <header className="skills-header">
          <div>
            <h2 className="skills-title">
              <BookOpen size={20} strokeWidth={1.5} />
              {t("skills.title")}
              <span className="skills-count">{skills.length}</span>
            </h2>
            <p className="skills-subtitle">{t("skills.subtitle")}</p>
          </div>
          <div className="skills-header-actions">
            <button
              type="button"
              className="cta-button"
              onClick={openImport}
            >
              <Download size={15} strokeWidth={1.5} />
              {t("skills.import")}
            </button>
            <button
              type="button"
              className="cta-button"
              onClick={() => void restore()}
              disabled={restoring}
            >
              <RotateCcw size={15} strokeWidth={1.5} />
              {t("skills.restore")}
            </button>
            <button
              type="button"
              className="cta-button cta-primary"
              onClick={() => openEditor()}
            >
              <Plus size={16} strokeWidth={1.5} />
              {t("skills.new")}
            </button>
          </div>
        </header>

        <div className="skills-toolbar">
          <div className="skills-search">
            <Search size={15} strokeWidth={1.5} />
            <input
              value={query}
              placeholder={t("skills.search")}
              onChange={(event) => setQuery(event.target.value)}
            />
            {query && (
              <button
                type="button"
                className="icon-button"
                onClick={() => setQuery("")}
                aria-label={t("skills.search")}
              >
                <X size={14} strokeWidth={1.5} />
              </button>
            )}
          </div>
          <div className="skills-filters" role="tablist">
            {(["all", ...CATEGORIES] as const).map((entry) => (
              <button
                key={entry}
                type="button"
                role="tab"
                aria-selected={category === entry}
                className={`skill-filter ${category === entry ? "is-active" : ""}`}
                onClick={() => setCategory(entry)}
              >
                {entry === "all" ? t("skills.filter.all") : categoryLabel(entry)}
                <span>{counts[entry] ?? 0}</span>
              </button>
            ))}
          </div>
        </div>

        {error && (
          <p className="mcp-error" role="alert">
            {error}
          </p>
        )}

        {groups.map((group) => (
          <section className="skills-group" key={group.category}>
            <header className="skills-group-head">
              <h3>{categoryLabel(group.category)}</h3>
              <span>{group.items.length}</span>
            </header>
            <div className="skills-grid">{group.items.map(card)}</div>
          </section>
        ))}

        {filtered.length === 0 && !error && (
          <p className="skills-empty">{t("skills.empty")}</p>
        )}

        <p className="skills-hint">{t("skills.hint")}</p>
      </div>

      {notice && (
        <div className="topbar-toast skills-toast" role="status">
          {notice}
        </div>
      )}

      {selected && (
        <div
        className="modal-backdrop"
        role="presentation"
        onClick={(event) => {
          if (event.target === event.currentTarget) {
            setSelected(null);
          }
        }}
      >
          <div
            className="modal modal--skill"
            role="dialog"
            aria-modal="true"
            aria-labelledby="skill-detail-title"
          >
            <header className="modal-header">
              <div className="modal-title">
                <span className="modal-icon">
                  <BookOpen size={18} strokeWidth={1.5} />
                </span>
                <div>
                  <h2 id="skill-detail-title">{selected.name}</h2>
                  <span className="skill-detail-meta">
                    <span
                      className={`skill-origin ${
                        selected.builtin ? "is-builtin" : ""
                      }`}
                    >
                      {selected.builtin
                        ? t("skills.builtin")
                        : t("skills.personal")}
                    </span>
                    <span>{categoryLabel(selected.category)}</span>
                    <span>
                      {t("skills.version", { version: selected.version })}
                    </span>
                  </span>
                </div>
              </div>
              <button
                type="button"
                className="icon-button"
                onClick={() => setSelected(null)}
                aria-label={t("common.close")}
              >
                <X size={17} strokeWidth={1.5} />
              </button>
            </header>
            <div className="modal-body skill-detail">
              <p className="skill-detail-description">
                {selected.description}
              </p>
              {selected.requires.length > 0 && (
                <div className="skill-detail-row">
                  <span className="skill-detail-label">
                    {t("skills.requires")}
                  </span>
                  <div className="skill-detail-badges">
                    {requirements(selected)}
                  </div>
                </div>
              )}
              {selected.keywords.length > 0 && (
                <div className="skill-detail-row">
                  <span className="skill-detail-label">
                    {t("skills.keywords")}
                  </span>
                  <div className="skill-keywords">
                    {selected.keywords.map((keyword) => (
                      <span key={keyword}>{keyword}</span>
                    ))}
                  </div>
                </div>
              )}
              <pre className="skill-detail-content">{selected.content}</pre>
            </div>
            <footer className="modal-actions skill-detail-actions">
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => applySkill(selected)}
                title={t("skills.useHint")}
              >
                <Check size={15} strokeWidth={2} />
                {t("skills.use")}
              </button>
              <button
                type="button"
                className="cta-button"
                onClick={() => void duplicate(selected)}
              >
                <Copy size={14} strokeWidth={1.5} />
                {t("skills.duplicate")}
              </button>
              {selected.builtin && (
                <button
                  type="button"
                  className="cta-button"
                  onClick={() => void restoreOne(selected)}
                  title={t("skills.restoreOneHint")}
                >
                  <RotateCcw size={14} strokeWidth={1.5} />
                  {t("skills.restoreOne")}
                </button>
              )}
              <button
                type="button"
                className="cta-button"
                onClick={() => openEditor(selected)}
              >
                <Pencil size={14} strokeWidth={1.5} />
                {t("skills.edit")}
              </button>
              <button
                type="button"
                className="cta-button cta-danger"
                onClick={() => setPendingDelete(selected)}
              >
                <Trash2 size={14} strokeWidth={1.5} />
                {t("skills.delete")}
              </button>
            </footer>
          </div>
        </div>
      )}

      {editor && (
        <div
        className="modal-backdrop"
        role="presentation"
        onClick={(event) => {
          if (event.target === event.currentTarget) {
            setEditor(null);
          }
        }}
      >
          <div
            className="modal modal--editor"
            role="dialog"
            aria-modal="true"
            aria-labelledby="skill-editor-title"
          >
            <header className="modal-header">
              <div className="modal-title">
                <span className="modal-icon">
                  <BookOpen size={18} strokeWidth={1.5} />
                </span>
                <h2 id="skill-editor-title">
                  {editor.mode === "edit"
                    ? t("skills.editTitle")
                    : t("skills.create")}
                </h2>
              </div>
              <button
                type="button"
                className="icon-button"
                onClick={() => setEditor(null)}
                aria-label={t("common.close")}
              >
                <X size={17} strokeWidth={1.5} />
              </button>
            </header>

            <form
              className="modal-body skill-editor"
              onSubmit={(event) => {
                event.preventDefault();
                void save();
              }}
            >
              <label className="field">
                <span>{t("skills.name")}</span>
                <input
                  value={name}
                  autoFocus
                  maxLength={60}
                  onChange={(event) => setName(event.target.value)}
                />
              </label>
              <label className="field">
                <span>{t("skills.description")}</span>
                <input
                  value={description}
                  maxLength={240}
                  placeholder={t("skills.descriptionPlaceholder")}
                  onChange={(event) => setDescription(event.target.value)}
                />
              </label>
              <label className="field">
                <span>{t("skills.keywordsLabel")}</span>
                <input
                  value={keywords}
                  placeholder={t("skills.keywordsPlaceholder")}
                  onChange={(event) => setKeywords(event.target.value)}
                />
              </label>
              <div className="skill-editor-row">
                <label className="field">
                  <span>{t("skills.categoryLabel")}</span>
                  <select
                    value={editCategory}
                    onChange={(event) =>
                      setEditCategory(event.target.value as SkillCategory)
                    }
                  >
                    {CATEGORIES.map((entry) => (
                      <option key={entry} value={entry}>
                        {categoryLabel(entry)}
                      </option>
                    ))}
                  </select>
                </label>
                <div className="field">
                  <span>{t("skills.requiresLabel")}</span>
                  <div className="skill-requires-picker">
                    {REQUIREMENTS.map((entry) => {
                      const checked = requires.includes(entry);
                      return (
                        <button
                          type="button"
                          key={entry}
                          className={`skill-requires-toggle ${
                            checked ? "is-checked" : ""
                          }`}
                          aria-pressed={checked}
                          onClick={() =>
                            setRequires((current) =>
                              checked
                                ? current.filter((item) => item !== entry)
                                : [...current, entry],
                            )
                          }
                        >
                          {t(`skills.requires.${entry}` as MessageKey)}
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>
              <label className="field">
                <span>{t("skills.content")}</span>
                <textarea
                  value={content}
                  rows={14}
                  maxLength={40000}
                  placeholder={t("skills.contentPlaceholder")}
                  onChange={(event) => setContent(event.target.value)}
                />
                <span className="field-hint">{t("skills.contentHint")}</span>
              </label>

              <div className="modal-actions">
                <button
                  type="button"
                  className="cta-button"
                  onClick={() => setEditor(null)}
                >
                  {t("common.cancel")}
                </button>
                <button
                  type="submit"
                  className="cta-button cta-primary"
                  disabled={!name.trim() || !content.trim() || saving}
                >
                  {editor.mode === "edit"
                    ? t("skills.save")
                    : t("skills.create")}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {importOpen && (
        <div
        className="modal-backdrop"
        role="presentation"
        onClick={(event) => {
          if (event.target === event.currentTarget) {
            setImportOpen(false);
          }
        }}
      >
          <div
            className="modal modal--skill-import"
            role="dialog"
            aria-modal="true"
            aria-labelledby="skill-import-title"
          >
            <header className="modal-header">
              <div className="modal-title">
                <span className="modal-icon">
                  <Download size={18} strokeWidth={1.5} />
                </span>
                <div>
                  <h2 id="skill-import-title">{t("skills.importTitle")}</h2>
                  <p className="field-hint">{t("skills.importSubtitle")}</p>
                </div>
              </div>
              <button
                type="button"
                className="icon-button"
                onClick={() => setImportOpen(false)}
                aria-label={t("common.close")}
              >
                <X size={17} strokeWidth={1.5} />
              </button>
            </header>
            <div className="modal-body skill-import-body">
              <label className="field">
                <span>{t("skills.importUrl")}</span>
                <div className="skill-import-url">
                  <input
                    autoFocus
                    value={importUrl}
                    placeholder="https://exemple.test/SKILL.md"
                    onChange={(event) => setImportUrl(event.target.value)}
                  />
                  <button
                    type="button"
                    className="cta-button"
                    onClick={() => void previewImport()}
                    disabled={!importUrl.trim() || importing}
                  >
                    {importing && !importDraft
                      ? t("skills.importDownloading")
                      : t("skills.importPreview")}
                  </button>
                </div>
              </label>

              {importError && (
                <p className="mission-error" role="alert">
                  {importError}
                </p>
              )}

              {importDraft && (
                <div className="skill-import-preview">
                  <header className="skill-import-head">
                    <div>
                      <strong>{importDraft.name}</strong>
                      <p className="field-hint">{importDraft.description}</p>
                    </div>
                    <span className={`skill-category is-${importDraft.category}`}>
                      {categoryLabel(importDraft.category)}
                    </span>
                    <span className="skill-origin">
                      {importDraft.manifest
                        ? t("skills.importManifest")
                        : t("skills.importMarkdown")}
                    </span>
                  </header>
                  {importDraft.keywords.length > 0 && (
                    <div className="skill-keywords">
                      {importDraft.keywords.map((keyword) => (
                        <span key={keyword}>{keyword}</span>
                      ))}
                    </div>
                  )}
                  <pre className="skill-detail-content">{importDraft.content}</pre>
                  <p className="field-hint">
                    {t("skills.version", { version: importDraft.version })}
                  </p>
                </div>
              )}
            </div>
            <footer className="modal-actions">
              <button
                type="button"
                className="cta-button"
                onClick={() => setImportOpen(false)}
              >
                {t("common.cancel")}
              </button>
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => void confirmImport()}
                disabled={!importDraft || importing}
              >
                {importing
                  ? t("skills.importing")
                  : t("skills.importConfirm")}
              </button>
            </footer>
          </div>
        </div>
      )}

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("skills.deleteTitle")}
        message={translate(locale, "skills.deleteMessage", {
          name: pendingDelete?.name ?? "",
        })}
        confirmLabel={t("skills.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => {
          const target = pendingDelete;
          setPendingDelete(null);
          if (target) void remove(target);
        }}
      />
    </div>
  );
}
