import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Pencil, Plus, RotateCcw, Trash2, Users, X } from "lucide-react";
import type {
  SubagentTemplate,
  SubagentTemplateInput,
  ToolCatalogEntry,
} from "@glm/shared";
import { useAppStore } from "../store/app";
import { useSubagentsStore } from "../store/subagents";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { SubagentRoleIcon } from "../lib/subagentIcons";
import { ConfirmDialog } from "./ConfirmDialog";

const ICONS = [
  "bot",
  "code",
  "eye",
  "flask",
  "shield",
  "wrench",
  "server",
  "book",
  "chart",
  "search",
  "map",
] as const;

function emptyTemplate(): SubagentTemplateInput {
  return {
    id: null,
    name: "",
    description: "",
    systemPrompt: "",
    tools: [],
    maxIterations: 12,
    defaultModel: null,
    icon: "bot",
    sortOrder: 0,
  };
}

export function SubagentTemplatesDialog({ onClose }: { onClose: () => void }) {
  const locale = useAppStore((state) => state.locale);
  const templates = useSubagentsStore((state) => state.templates);
  const loadTemplates = useSubagentsStore((state) => state.loadTemplates);
  const saveTemplate = useSubagentsStore((state) => state.saveTemplate);
  const deleteTemplate = useSubagentsStore((state) => state.deleteTemplate);
  const restoreBuiltin = useSubagentsStore(
    (state) => state.restoreBuiltinTemplates,
  );

  const [tools, setTools] = useState<ToolCatalogEntry[]>([]);
  const [editing, setEditing] = useState<SubagentTemplateInput | null>(null);
  const [pendingDelete, setPendingDelete] = useState<SubagentTemplate | null>(
    null,
  );
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    void loadTemplates();
    void invoke<ToolCatalogEntry[]>("tools_catalog")
      .then((list) =>
        setTools(
          Array.isArray(list)
            ? list.filter((tool) => !tool.name.startsWith("skill__"))
            : [],
        ),
      )
      .catch(() => setTools([]));
  }, [loadTemplates]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 3200);
    return () => window.clearTimeout(timer);
  }, [notice]);

  const sorted = useMemo(
    () =>
      [...templates].sort(
        (left, right) =>
          Number(right.isPreset) - Number(left.isPreset) ||
          left.sortOrder - right.sortOrder ||
          left.name.localeCompare(right.name),
      ),
    [templates],
  );

  function edit(template: SubagentTemplate) {
    setEditing({
      id: template.id,
      name: template.name,
      description: template.description,
      systemPrompt: template.systemPrompt,
      tools: [...template.tools],
      maxIterations: template.maxIterations,
      defaultModel: template.defaultModel,
      icon: template.icon || "bot",
      sortOrder: template.sortOrder,
    });
    setError(null);
  }

  function toggleTool(name: string) {
    setEditing((current) => {
      if (!current) return current;
      const next = current.tools.includes(name)
        ? current.tools.filter((tool) => tool !== name)
        : [...current.tools, name];
      return { ...current, tools: next };
    });
  }

  async function save() {
    if (!editing || !editing.name.trim() || !editing.systemPrompt.trim() || saving) {
      return;
    }
    setSaving(true);
    setError(null);
    try {
      await saveTemplate(editing);
      setNotice(editing.id ? t("templates.updated") : t("templates.created"));
      setEditing(null);
    } catch (saveError) {
      setError(errorMessage(saveError));
    } finally {
      setSaving(false);
    }
  }

  async function remove() {
    if (!pendingDelete) return;
    try {
      await deleteTemplate(pendingDelete.id);
      setNotice(t("templates.deleted", { name: pendingDelete.name }));
    } catch (deleteError) {
      setError(errorMessage(deleteError));
    } finally {
      setPendingDelete(null);
    }
  }

  async function restore() {
    setError(null);
    try {
      const count = await restoreBuiltin();
      setNotice(
        count > 0
          ? t("templates.restored", { count })
          : t("templates.restoreNone"),
      );
    } catch (restoreError) {
      setError(errorMessage(restoreError));
    }
  }

  function updateField<K extends keyof SubagentTemplateInput>(
    key: K,
    value: SubagentTemplateInput[K],
  ) {
    setEditing((current) => (current ? { ...current, [key]: value } : current));
  }

  return (
    <>
      <div
        className="modal-backdrop"
        role="presentation"
        onClick={(event) => {
          if (event.target === event.currentTarget) {
            onClose();
          }
        }}
      >
        <div
          className="modal modal--profiles modal--templates"
          role="dialog"
          aria-modal="true"
          aria-labelledby="templates-title"
        >
          <header className="modal-header">
            <div className="modal-title">
              <span className="modal-icon">
                <Users size={18} strokeWidth={1.5} />
              </span>
              <div>
                <h2 id="templates-title">{t("templates.title")}</h2>
                <p className="field-hint">{t("templates.subtitle")}</p>
              </div>
            </div>
            <div className="panel-actions">
              <button
                type="button"
                className="cta-button"
                onClick={() => void restore()}
                title={t("templates.restoreHint")}
              >
                <RotateCcw size={14} strokeWidth={1.6} />
                {t("templates.restore")}
              </button>
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => {
                  setEditing(emptyTemplate());
                  setError(null);
                }}
              >
                <Plus size={14} strokeWidth={1.8} />
                {t("templates.new")}
              </button>
              <button
                type="button"
                className="icon-button"
                onClick={onClose}
                aria-label={t("common.close")}
              >
                <X size={17} strokeWidth={1.5} />
              </button>
            </div>
          </header>

          <div className="modal-body profiles-body">
            {error && (
              <p className="mcp-error" role="alert">
                {error}
              </p>
            )}
            {sorted.length === 0 && (
              <p className="skills-empty">{t("templates.empty")}</p>
            )}
            <ul className="profile-list">
              {sorted.map((template) => (
                <li className="profile-row" key={template.id}>
                  <span className="template-row-icon">
                    <SubagentRoleIcon icon={template.icon} size={16} />
                  </span>
                  <div className="profile-row-text">
                    <strong>
                      {template.name}
                      {template.isPreset && (
                        <span className="bot-card-preset">
                          {t("bots.preset")}
                        </span>
                      )}
                    </strong>
                    <span>{template.description || "—"}</span>
                    <span className="profile-meta">
                      {t("subagent.budget")} {template.maxIterations} ·{" "}
                      {t("subagent.toolsCount", {
                        count: template.tools.length,
                      })}
                      {template.defaultModel
                        ? ` · ${template.defaultModel}`
                        : ` · ${t("subagent.modelInherited")}`}
                    </span>
                  </div>
                  <button
                    type="button"
                    className="icon-button"
                    onClick={() => edit(template)}
                    title={t("templates.edit")}
                    aria-label={t("templates.edit")}
                  >
                    <Pencil size={14} strokeWidth={1.5} />
                  </button>
                  <button
                    type="button"
                    className="icon-button memory-delete"
                    onClick={() => setPendingDelete(template)}
                    title={t("templates.delete")}
                    aria-label={t("templates.delete")}
                  >
                    <Trash2 size={14} strokeWidth={1.5} />
                  </button>
                </li>
              ))}
            </ul>
          </div>
        </div>
      </div>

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
            className="modal modal--profile-editor modal--template-editor"
            role="dialog"
            aria-modal="true"
            aria-labelledby="template-editor-title"
          >
            <header className="modal-header">
              <div className="modal-title">
                <span className="modal-icon">
                  <SubagentRoleIcon icon={editing.icon} size={18} />
                </span>
                <h2 id="template-editor-title">
                  {editing.id ? t("templates.editTitle") : t("templates.new")}
                </h2>
              </div>
              <button
                type="button"
                className="icon-button"
                onClick={() => setEditing(null)}
                aria-label={t("common.close")}
              >
                <X size={17} strokeWidth={1.5} />
              </button>
            </header>
            <div className="modal-body profile-editor-body">
              <div className="profile-editor-grid">
                <label className="field">
                  <span>{t("templates.form.name")}</span>
                  <input
                    autoFocus
                    value={editing.name}
                    maxLength={80}
                    placeholder="Ex. Relecteur de code"
                    onChange={(event) => updateField("name", event.target.value)}
                  />
                </label>
                <label className="field">
                  <span>{t("templates.form.icon")}</span>
                  <select
                    value={editing.icon}
                    onChange={(event) => updateField("icon", event.target.value)}
                  >
                    {ICONS.map((icon) => (
                      <option key={icon} value={icon}>
                        {t(`templates.icon.${icon}` as MessageKey)}
                      </option>
                    ))}
                    {!ICONS.includes(editing.icon as (typeof ICONS)[number]) && (
                      <option value={editing.icon}>{editing.icon}</option>
                    )}
                  </select>
                </label>
              </div>
              <label className="field">
                <span>{t("templates.form.description")}</span>
                <input
                  value={editing.description}
                  maxLength={400}
                  onChange={(event) =>
                    updateField("description", event.target.value)
                  }
                />
              </label>
              <div className="profile-editor-grid">
                <label className="field">
                  <span>{t("templates.form.model")}</span>
                  <input
                    value={editing.defaultModel ?? ""}
                    placeholder={t("templates.form.modelPlaceholder")}
                    onChange={(event) =>
                      updateField("defaultModel", event.target.value || null)
                    }
                  />
                  <span className="field-hint">
                    {t("templates.form.modelHint")}
                  </span>
                </label>
                <label className="field">
                  <span>{t("templates.form.budget")}</span>
                  <input
                    type="number"
                    min={1}
                    max={50}
                    value={editing.maxIterations}
                    onChange={(event) =>
                      updateField(
                        "maxIterations",
                        Math.min(50, Math.max(1, Number(event.target.value) || 1)),
                      )
                    }
                  />
                </label>
              </div>
              <label className="field">
                <span>{t("templates.form.prompt")}</span>
                <textarea
                  rows={6}
                  maxLength={8000}
                  value={editing.systemPrompt}
                  onChange={(event) =>
                    updateField("systemPrompt", event.target.value)
                  }
                />
              </label>
              <div className="field">
                <span>{t("templates.form.tools")}</span>
                <div className="profile-tools" role="group">
                  {tools.map((tool) => (
                    <label className="profile-tool" key={tool.name}>
                      <input
                        type="checkbox"
                        checked={editing.tools.includes(tool.name)}
                        onChange={() => toggleTool(tool.name)}
                      />
                      <span>{tool.name}</span>
                    </label>
                  ))}
                </div>
                <span className="field-hint">
                  {t("templates.form.toolsHint")}
                </span>
              </div>
              <label className="field">
                <span>{t("templates.form.order")}</span>
                <input
                  type="number"
                  value={editing.sortOrder}
                  onChange={(event) =>
                    updateField("sortOrder", Number(event.target.value) || 0)
                  }
                />
              </label>
              {error && (
                <p className="mission-error" role="alert">
                  {error}
                </p>
              )}
            </div>
            <footer className="modal-actions">
              <button
                type="button"
                className="cta-button"
                onClick={() => setEditing(null)}
              >
                {t("common.cancel")}
              </button>
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => void save()}
                disabled={
                  !editing.name.trim() ||
                  !editing.systemPrompt.trim() ||
                  saving
                }
              >
                {editing.id
                  ? t("templates.form.save")
                  : t("templates.form.create")}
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
        title={t("templates.deleteTitle")}
        message={t("templates.deleteMessage", {
          name: pendingDelete?.name ?? "",
        })}
        confirmLabel={t("templates.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => void remove()}
      />
    </>
  );
}
