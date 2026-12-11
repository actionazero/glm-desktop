import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { BookOpen, Plus, Trash2, X } from "lucide-react";
import type { Skill } from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

export function SkillsView() {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey) => translate(locale, key);

  const [skills, setSkills] = useState<Skill[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [editorOpen, setEditorOpen] = useState(false);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [content, setContent] = useState("");
  const [saving, setSaving] = useState(false);
  const [pendingDelete, setPendingDelete] = useState<Skill | null>(null);

  const refresh = useCallback(async () => {
    try {
      const result = await invoke<Skill[]>("list_skills");
      setSkills(result);
      setError(null);
    } catch (loadError) {
      setError(errorMessage(loadError));
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function save() {
    if (!name.trim() || !content.trim() || saving) return;
    setSaving(true);
    try {
      await invoke("create_skill", {
        name: name.trim(),
        description: description.trim(),
        content: content.trim(),
      });
      setEditorOpen(false);
      setName("");
      setDescription("");
      setContent("");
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
      await refresh();
    } catch (deleteError) {
      setError(errorMessage(deleteError));
    }
  }

  return (
    <div className="skills-view">
      <div className="skills-column">
        <header className="skills-header">
          <div>
            <h2 className="skills-title">
              <BookOpen size={20} strokeWidth={1.5} />
              {t("skills.title")}
            </h2>
            <p className="skills-subtitle">{t("skills.subtitle")}</p>
          </div>
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={() => setEditorOpen(true)}
          >
            <Plus size={16} strokeWidth={1.5} />
            {t("skills.new")}
          </button>
        </header>

        {error && (
          <p className="mcp-error" role="alert">
            {error}
          </p>
        )}

        <div className="skills-grid">
          {skills.map((skill) => (
            <article className="skill-card" key={skill.id}>
              <header className="skill-card-head">
                <h3>{skill.name}</h3>
                <button
                  type="button"
                  className="icon-button skill-delete"
                  onClick={() => setPendingDelete(skill)}
                  title={t("skills.delete")}
                  aria-label={t("skills.delete")}
                >
                  <Trash2 size={15} strokeWidth={1.5} />
                </button>
              </header>
              <p className="skill-description">{skill.description}</p>
              <p className="skill-preview">
                {skill.content.slice(0, 220)}
                {skill.content.length > 220 ? "…" : ""}
              </p>
              <span className="skill-path">{skill.path}</span>
            </article>
          ))}
        </div>

        {skills.length === 0 && !error && (
          <p className="skills-empty">{t("skills.empty")}</p>
        )}

        <p className="skills-hint">{t("skills.hint")}</p>
      </div>

      {editorOpen && (
        <div className="modal-backdrop" onClick={() => setEditorOpen(false)}>
          <div
            className="modal modal--editor"
            role="dialog"
            aria-modal="true"
            aria-labelledby="skill-editor-title"
            onClick={(event) => event.stopPropagation()}
          >
            <header className="modal-header">
              <div className="modal-title">
                <span className="modal-icon">
                  <BookOpen size={18} strokeWidth={1.5} />
                </span>
                <h2 id="skill-editor-title">{t("skills.create")}</h2>
              </div>
              <button
                type="button"
                className="icon-button"
                onClick={() => setEditorOpen(false)}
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
                  placeholder="Revue de sécurité"
                  onChange={(event) => setName(event.target.value)}
                />
              </label>
              <label className="field">
                <span>{t("skills.description")}</span>
                <input
                  value={description}
                  maxLength={200}
                  placeholder={t("skills.descriptionPlaceholder")}
                  onChange={(event) => setDescription(event.target.value)}
                />
              </label>
              <label className="field">
                <span>{t("skills.content")}</span>
                <textarea
                  value={content}
                  rows={10}
                  maxLength={20000}
                  placeholder={t("skills.contentPlaceholder")}
                  onChange={(event) => setContent(event.target.value)}
                />
                <span className="field-hint">{t("skills.contentHint")}</span>
              </label>

              <div className="modal-actions">
                <button
                  type="button"
                  className="cta-button"
                  onClick={() => setEditorOpen(false)}
                >
                  {t("common.cancel")}
                </button>
                <button
                  type="submit"
                  className="cta-button cta-primary"
                  disabled={!name.trim() || !content.trim() || saving}
                >
                  {t("skills.create")}
                </button>
              </div>
            </form>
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
