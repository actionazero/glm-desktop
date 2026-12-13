import { useEffect, useState } from "react";
import { Rocket, Users, X } from "lucide-react";
import { useAppStore } from "../store/app";
import { useAutomationsStore } from "../store/automations";
import { useSubagentsStore } from "../store/subagents";
import { useWorkspaceStore } from "../store/workspace";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";

export function SubagentLaunchDialog({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const profiles = useAutomationsStore((state) => state.profiles);
  const load = useAutomationsStore((state) => state.load);
  const start = useSubagentsStore((state) => state.start);
  const workingDir = useWorkspaceStore((state) => state.workingDir);

  const [repo, setRepo] = useState(workingDir ?? "");
  const [task, setTask] = useState("");
  const [profileId, setProfileId] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    if (!open) return;
    setRepo(workingDir ?? "");
    setError(null);
    setNotice(null);
    if (profiles.length === 0) void load();
  }, [open, workingDir, profiles.length, load]);

  if (!open) return null;

  async function launch() {
    if (!repo.trim() || !task.trim() || busy) return;
    setBusy(true);
    setError(null);
    try {
      const view = await start(
        repo.trim(),
        task.trim(),
        profileId || null,
      );
      setNotice(t("subagent.launched", { branch: view.branch }));
      setTask("");
      window.setTimeout(onClose, 900);
    } catch (launchError) {
      setError(errorMessage(launchError));
    } finally {
      setBusy(false);
    }
  }

  const activeProfiles = profiles.filter((profile) => profile.active);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal modal--subagent-launch"
        role="dialog"
        aria-modal="true"
        aria-labelledby="subagent-launch-title"
        onClick={(event) => event.stopPropagation()}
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
        <div className="modal-body">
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
            <span>{t("subagent.profile")}</span>
            <select
              value={profileId}
              aria-label={t("subagent.profile")}
              onChange={(event) => setProfileId(event.target.value)}
            >
              <option value="">{t("subagent.profileNone")}</option>
              {activeProfiles.map((profile) => (
                <option key={profile.id} value={profile.id}>
                  {profile.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>{t("subagent.task")}</span>
            <textarea
              rows={5}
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
  );
}
