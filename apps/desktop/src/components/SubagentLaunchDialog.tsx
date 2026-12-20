import { useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import { Rocket, Search, Settings2, Users, X } from "lucide-react";
import { useAppStore } from "../store/app";
import { useSubagentsStore } from "../store/subagents";
import { useWorkspaceStore } from "../store/workspace";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { SubagentRoleIcon } from "../lib/subagentIcons";
import { SubagentTemplatesDialog } from "./SubagentTemplatesDialog";

export function SubagentLaunchDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const locale = useAppStore((state) => state.locale);
  const templates = useSubagentsStore((state) => state.templates);
  const loadTemplates = useSubagentsStore((state) => state.loadTemplates);
  const maxParallel = useSubagentsStore((state) => state.maxParallel);
  const setMaxParallel = useSubagentsStore((state) => state.setMaxParallel);
  const views = useSubagentsStore((state) => state.views);
  const start = useSubagentsStore((state) => state.start);
  const workingDir = useWorkspaceStore((state) => state.workingDir);

  const [repo, setRepo] = useState(workingDir ?? "");
  const [task, setTask] = useState("");
  const [templateId, setTemplateId] = useState("");
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [manageOpen, setManageOpen] = useState(false);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    if (!open) return;
    setRepo(workingDir ?? "");
    setError(null);
    setNotice(null);
    setManageOpen(false);
    void loadTemplates();
  }, [open, workingDir, loadTemplates]);

  useEffect(() => {
    if (!open) return;
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape" && !manageOpen) onClose();
    }
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [open, manageOpen, onClose]);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const list = [...templates].sort(
      (left, right) =>
        Number(right.isPreset) - Number(left.isPreset) ||
        left.sortOrder - right.sortOrder ||
        left.name.localeCompare(right.name),
    );
    if (!needle) return list;
    return list.filter(
      (template) =>
        template.name.toLowerCase().includes(needle) ||
        template.description.toLowerCase().includes(needle) ||
        template.id.toLowerCase().includes(needle) ||
        (template.defaultModel ?? "").toLowerCase().includes(needle) ||
        template.tools.some((tool) => tool.toLowerCase().includes(needle)),
    );
  }, [templates, query]);

  if (!open) return null;

  const activeCount = views.filter(
    (view) => view.status === "running" || view.status === "queued",
  ).length;

  async function launch() {
    if (!repo.trim() || !task.trim() || busy) return;
    setBusy(true);
    setError(null);
    try {
      const view = await start(repo.trim(), task.trim(), templateId || null, null);
      setNotice(t("subagent.launched", { branch: view.branch }));
      setTask("");
      window.setTimeout(onClose, 900);
    } catch (launchError) {
      setError(errorMessage(launchError));
    } finally {
      setBusy(false);
    }
  }

  async function changeParallel(value: number) {
    setError(null);
    try {
      await setMaxParallel(value);
    } catch (parallelError) {
      setError(errorMessage(parallelError));
    }
  }

  return createPortal(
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
          className="modal modal--subagent-launch"
          role="dialog"
          aria-modal="true"
          aria-labelledby="subagent-launch-title"
        >
          <header className="modal-header">
            <div className="modal-title">
              <span className="modal-icon">
                <Users size={18} strokeWidth={1.5} />
              </span>
              <h2 id="subagent-launch-title">{t("subagent.launchTitle")}</h2>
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
          <div className="modal-body subagent-launch-body">
            <div className="subagent-launch-grid">
              <label className="field">
                <span>{t("subagent.repo")}</span>
                <input
                  value={repo}
                  aria-label={t("subagent.repo")}
                  placeholder="/chemin/vers/depot"
                  onChange={(event) => setRepo(event.target.value)}
                />
                <span className="field-hint">{t("subagent.repoHint")}</span>
              </label>
              <label className="field">
                <span>{t("subagent.parallelism")}</span>
                <select
                  value={maxParallel}
                  aria-label={t("subagent.parallelism")}
                  onChange={(event) => void changeParallel(Number(event.target.value) || 1)}
                >
                  {[1, 2, 3, 4, 5, 6, 7, 8].map((value) => (
                    <option key={value} value={value}>
                      {value}
                    </option>
                  ))}
                </select>
                <span className="field-hint">
                  {t("subagent.parallelismHint", {
                    active: activeCount,
                    max: maxParallel,
                  })}
                </span>
              </label>
            </div>

            <section className="field">
              <div className="subagent-role-head">
                <span>{t("subagent.role")}</span>
                <button type="button" className="text-button" onClick={() => setManageOpen(true)}>
                  <Settings2 size={13} strokeWidth={1.6} />
                  {t("templates.manage")}
                </button>
              </div>
              <div className="subagent-role-search">
                <Search size={14} strokeWidth={1.6} aria-hidden="true" />
                <input
                  value={query}
                  aria-label={t("subagent.roleSearch")}
                  placeholder={t("subagent.roleSearch")}
                  onChange={(event) => setQuery(event.target.value)}
                />
              </div>
              <div className="subagent-role-list" role="radiogroup" aria-label={t("subagent.role")}>
                <button
                  type="button"
                  role="radio"
                  aria-checked={templateId === ""}
                  className={`subagent-role-option${templateId === "" ? " is-selected" : ""}`}
                  onClick={() => setTemplateId("")}
                >
                  <span className="subagent-role-option-icon">
                    <SubagentRoleIcon icon="bot" size={16} />
                  </span>
                  <span className="subagent-role-option-text">
                    <strong>{t("subagent.roleNone")}</strong>
                    <span>{t("subagent.roleNoneHint")}</span>
                  </span>
                </button>
                {filtered.map((template) => (
                  <button
                    key={template.id}
                    type="button"
                    role="radio"
                    aria-checked={templateId === template.id}
                    className={`subagent-role-option${templateId === template.id ? " is-selected" : ""}`}
                    onClick={() => setTemplateId(template.id)}
                  >
                    <span className="subagent-role-option-icon">
                      <SubagentRoleIcon icon={template.icon} size={16} />
                    </span>
                    <span className="subagent-role-option-text">
                      <strong>
                        {template.name}
                        {template.isPreset && (
                          <span className="bot-card-preset">{t("bots.preset")}</span>
                        )}
                      </strong>
                      <span>{template.description}</span>
                      <span className="subagent-role-option-meta">
                        {t("subagent.budget")} {template.maxIterations} ·{" "}
                        {t("subagent.toolsCount", {
                          count: template.tools.length,
                        })}
                        {template.defaultModel
                          ? ` · ${template.defaultModel}`
                          : ` · ${t("subagent.modelInherited")}`}
                      </span>
                    </span>
                  </button>
                ))}
                {filtered.length === 0 && (
                  <p className="subagent-empty">{t("subagent.roleEmpty")}</p>
                )}
              </div>
            </section>

            <label className="field">
              <span>{t("subagent.task")}</span>
              <textarea
                rows={4}
                maxLength={8000}
                aria-label={t("subagent.task")}
                value={task}
                onChange={(event) => setTask(event.target.value)}
              />
            </label>
            {error && (
              <p className="mission-error" role="alert">
                {error}
              </p>
            )}
            {notice && (
              <p className="field-hint" role="status">
                {notice}
              </p>
            )}
            <div className="modal-actions">
              <button type="button" className="cta-button" onClick={onClose}>
                {t("common.cancel")}
              </button>
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => void launch()}
                disabled={!repo.trim() || !task.trim() || busy}
              >
                <Rocket size={15} strokeWidth={1.5} />
                {busy ? t("subagent.launching") : t("subagent.launch")}
              </button>
            </div>
          </div>
        </div>
      </div>
      {manageOpen && <SubagentTemplatesDialog onClose={() => setManageOpen(false)} />}
    </>,
    document.body,
  );
}
