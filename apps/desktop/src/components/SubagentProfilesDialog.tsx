import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Pencil, Plus, Trash2, Users, X } from "lucide-react";
import type {
  ProviderView,
  SubagentProfile,
  SubagentProfileInput,
  ToolCatalogEntry,
} from "@glm/shared";
import { useAppStore } from "../store/app";
import { useAutomationsStore } from "../store/automations";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { DotAvatar } from "./DotAvatar";
import { ConfirmDialog } from "./ConfirmDialog";

function emptyProfile(): SubagentProfileInput {
  return {
    id: null,
    name: "",
    description: "",
    avatarSeed: "subagent",
    providerId: null,
    model: null,
    systemPrompt: "",
    tools: [],
    maxIterations: 12,
    temperature: null,
    active: true,
    sortOrder: 0,
  };
}

export function SubagentProfilesDialog({ onClose }: { onClose: () => void }) {
  const locale = useAppStore((state) => state.locale);
  const profiles = useAutomationsStore((state) => state.profiles);
  const tools = useAutomationsStore((state) => state.tools);
  const load = useAutomationsStore((state) => state.load);
  const saveProfile = useAutomationsStore((state) => state.saveProfile);
  const deleteProfile = useAutomationsStore((state) => state.deleteProfile);

  const [providers, setProviders] = useState<ProviderView[]>([]);
  const [editing, setEditing] = useState<SubagentProfileInput | null>(null);
  const [pendingDelete, setPendingDelete] = useState<SubagentProfile | null>(
    null,
  );
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    if (profiles.length === 0) void load();
    void invoke<ProviderView[]>("list_providers")
      .then(setProviders)
      .catch(() => setProviders([]));
  }, [load, profiles.length]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 3000);
    return () => window.clearTimeout(timer);
  }, [notice]);

  const toolGroups = useMemo(() => tools, [tools]);

  function edit(profile: SubagentProfile) {
    setEditing({
      id: profile.id,
      name: profile.name,
      description: profile.description,
      avatarSeed: profile.avatarSeed,
      providerId: profile.providerId,
      model: profile.model,
      systemPrompt: profile.systemPrompt,
      tools: [...profile.tools],
      maxIterations: profile.maxIterations,
      temperature: profile.temperature,
      active: profile.active,
      sortOrder: profile.sortOrder,
    });
  }

  function toggleTool(name: string) {
    setEditing((current) => {
      if (!current) return current;
      const tools = current.tools.includes(name)
        ? current.tools.filter((tool) => tool !== name)
        : [...current.tools, name];
      return { ...current, tools };
    });
  }

  async function save() {
    if (!editing || !editing.name.trim() || saving) return;
    setSaving(true);
    setError(null);
    try {
      await saveProfile(editing);
      setNotice(
        editing.id ? t("profiles.updated") : t("profiles.created"),
      );
      setEditing(null);
    } catch (saveError) {
      setError(errorMessage(saveError));
    } finally {
      setSaving(false);
    }
  }

  async function remove() {
    if (!pendingDelete) return;
    await deleteProfile(pendingDelete.id);
    setPendingDelete(null);
  }

  function updateField<K extends keyof SubagentProfileInput>(
    key: K,
    value: SubagentProfileInput[K],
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
          className="modal modal--profiles"
          role="dialog"
          aria-modal="true"
          aria-labelledby="profiles-title"
        >
          <header className="modal-header">
            <div className="modal-title">
              <span className="modal-icon">
                <Users size={18} strokeWidth={1.5} />
              </span>
              <div>
                <h2 id="profiles-title">{t("profiles.title")}</h2>
                <p className="field-hint">{t("profiles.subtitle")}</p>
              </div>
            </div>
            <div className="panel-actions">
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => setEditing(emptyProfile())}
              >
                <Plus size={14} strokeWidth={1.8} />
                {t("profiles.new")}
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
            {profiles.length === 0 && (
              <p className="skills-empty">{t("profiles.empty")}</p>
            )}
            <ul className="profile-list">
              {profiles.map((profile) => (
                <li className="profile-row" key={profile.id}>
                  <DotAvatar
                    seed={profile.avatarSeed || profile.name}
                    size={30}
                    name={profile.name}
                  />
                  <div className="profile-row-text">
                    <strong>{profile.name}</strong>
                    <span>{profile.description || profile.model || "—"}</span>
                    <span className="profile-meta">
                      {t("profiles.form.budget")} : {profile.maxIterations} ·{" "}
                      {profile.tools.length} outil(s) ·{" "}
                      {profile.active
                        ? t("profiles.active")
                        : t("profiles.inactive")}
                    </span>
                  </div>
                  <button
                    type="button"
                    className="icon-button"
                    onClick={() => edit(profile)}
                    title={t("profiles.edit")}
                    aria-label={t("profiles.edit")}
                  >
                    <Pencil size={14} strokeWidth={1.5} />
                  </button>
                  <button
                    type="button"
                    className="icon-button memory-delete"
                    onClick={() => setPendingDelete(profile)}
                    title={t("profiles.delete")}
                    aria-label={t("profiles.delete")}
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
            className="modal modal--profile-editor"
            role="dialog"
            aria-modal="true"
            aria-labelledby="profile-editor-title"
          >
            <header className="modal-header">
              <div className="modal-title">
                <span className="modal-icon">
                  <Users size={18} strokeWidth={1.5} />
                </span>
                <h2 id="profile-editor-title">
                  {editing.id ? t("profiles.edit") : t("profiles.new")}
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
                  <span>{t("profiles.form.name")}</span>
                  <input
                    autoFocus
                    value={editing.name}
                    onChange={(event) =>
                      updateField("name", event.target.value)
                    }
                  />
                </label>
                <label className="field">
                  <span>{t("profiles.form.avatar")}</span>
                  <input
                    value={editing.avatarSeed}
                    onChange={(event) =>
                      updateField("avatarSeed", event.target.value)
                    }
                  />
                </label>
              </div>
              <label className="field">
                <span>{t("profiles.form.description")}</span>
                <input
                  value={editing.description}
                  onChange={(event) =>
                    updateField("description", event.target.value)
                  }
                />
              </label>
              <div className="profile-editor-grid">
                <label className="field">
                  <span>{t("profiles.form.provider")}</span>
                  <select
                    value={editing.providerId ?? ""}
                    onChange={(event) =>
                      updateField(
                        "providerId",
                        event.target.value || null,
                      )
                    }
                  >
                    <option value="">{t("automations.form.profileInherit")}</option>
                    {providers.map((view) => (
                      <option key={view.provider.id} value={view.provider.id}>
                        {view.provider.name}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="field">
                  <span>{t("profiles.form.model")}</span>
                  <input
                    value={editing.model ?? ""}
                    placeholder="qwen2.5-coder:7b"
                    onChange={(event) =>
                      updateField("model", event.target.value || null)
                    }
                  />
                  <span className="field-hint">
                    {t("profiles.form.modelHint")}
                  </span>
                </label>
              </div>
              <label className="field">
                <span>{t("profiles.form.prompt")}</span>
                <textarea
                  rows={5}
                  maxLength={8000}
                  value={editing.systemPrompt}
                  onChange={(event) =>
                    updateField("systemPrompt", event.target.value)
                  }
                />
              </label>
              <div className="field">
                <span>{t("profiles.form.tools")}</span>
                <div className="profile-tools" role="group">
                  {toolGroups.map((tool: ToolCatalogEntry) => (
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
                  {t("profiles.form.toolsHint")}
                </span>
              </div>
              <div className="profile-editor-grid">
                <label className="field">
                  <span>{t("profiles.form.budget")}</span>
                  <input
                    type="number"
                    min={1}
                    max={50}
                    value={editing.maxIterations}
                    onChange={(event) =>
                      updateField(
                        "maxIterations",
                        Number(event.target.value) || 1,
                      )
                    }
                  />
                </label>
                <label className="field">
                  <span>{t("profiles.form.temperature")}</span>
                  <input
                    type="number"
                    min={0}
                    max={2}
                    step={0.1}
                    value={editing.temperature ?? ""}
                    onChange={(event) =>
                      updateField(
                        "temperature",
                        event.target.value === ""
                          ? null
                          : Number(event.target.value),
                      )
                    }
                  />
                </label>
                <label className="field">
                  <span>{t("profiles.form.order")}</span>
                  <input
                    type="number"
                    value={editing.sortOrder}
                    onChange={(event) =>
                      updateField("sortOrder", Number(event.target.value) || 0)
                    }
                  />
                </label>
              </div>
              <label className="profile-tool profile-tool--switch">
                <input
                  type="checkbox"
                  checked={editing.active}
                  onChange={(event) =>
                    updateField("active", event.target.checked)
                  }
                />
                <span>{t("profiles.form.active")}</span>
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
                {t("profiles.form.cancel")}
              </button>
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => void save()}
                disabled={!editing.name.trim() || saving}
              >
                {editing.id
                  ? t("profiles.form.save")
                  : t("profiles.form.create")}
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
        title={t("profiles.deleteTitle")}
        message={t("profiles.deleteMessage", {
          name: pendingDelete?.name ?? "",
        })}
        confirmLabel={t("profiles.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => void remove()}
      />
    </>
  );
}
