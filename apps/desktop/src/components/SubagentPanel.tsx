import { useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  FolderTree,
  GitBranch,
  Plus,
  Square,
  Users,
} from "lucide-react";
import { useAppStore } from "../store/app";
import { useStudioStore } from "../store/studio";
import { useSubagentsStore } from "../store/subagents";
import { filterSensitiveDiff } from "../lib/diff";
import { translate, type MessageKey } from "../i18n";
import { SubagentLaunchDialog } from "./SubagentLaunchDialog";

function statusKey(status: string): MessageKey {
  switch (status) {
    case "running":
      return "subagent.status.running";
    case "done":
      return "subagent.status.done";
    case "failed":
      return "subagent.status.failed";
    case "stopped":
      return "subagent.status.stopped";
    default:
      return "subagent.status.queued";
  }
}

function shortWorktree(path: string): string {
  const parts = path.split("/").filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

export function SubagentPanel() {
  const locale = useAppStore((state) => state.locale);
  const views = useSubagentsStore((state) => state.views);
  const cancel = useSubagentsStore((state) => state.cancel);
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [launchOpen, setLaunchOpen] = useState(false);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  return (
    <section className="subagent-panel" aria-label={t("subagent.title")}>
      <header className="subagent-panel-head">
        <Users size={14} strokeWidth={1.6} />
        <span>{t("subagent.title")}</span>
        <span className="subagent-count">{views.length}</span>
        <span className="run-actions-spacer" />
        <button
          type="button"
          className="text-button"
          onClick={() => setLaunchOpen(true)}
          title={t("subagent.launch")}
        >
          <Plus size={12} /> {t("subagent.launch")}
        </button>
      </header>
      <div className="subagent-cards">        {views.map((view) => {
          const open = expanded[view.id];
          const running = view.status === "running" || view.status === "queued";
          return (
            <article className={`subagent-card is-${view.status}`} key={view.id}>
              <header className="subagent-card-head">
                <button
                  type="button"
                  className="subagent-toggle"
                  onClick={() =>
                    setExpanded((current) => ({
                      ...current,
                      [view.id]: !current[view.id],
                    }))
                  }
                  aria-expanded={Boolean(open)}
                >
                  {open ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
                  <span className={`subagent-dot is-${view.status}`} />
                  <span className="subagent-task">{view.task}</span>
                </button>
                <span className={`subagent-status is-${view.status}`}>
                  {t(statusKey(view.status))}
                </span>
                <span className="subagent-worktree" title={view.worktree}>
                  <GitBranch size={11} /> {shortWorktree(view.worktree)}
                </span>
                {running && (
                  <button
                    type="button"
                    className="text-button subagent-stop"
                    onClick={() => void cancel(view.id)}
                    title={t("subagent.stop")}
                    aria-label={t("subagent.stop")}
                  >
                    <Square size={11} /> {t("subagent.stop")}
                  </button>
                )}
              </header>

              {open && (
                <div className="subagent-details">
                  <p className="subagent-branch">
                    {view.branch} · {view.filesChanged} fichier(s) (+
                    {view.insertions} −{view.deletions})
                  </p>
                  {view.error && <p className="subagent-error">{view.error}</p>}
                  {view.reasoning && (
                    <details open>
                      <summary>{t("subagent.reasoning")}</summary>
                      <pre>{view.reasoning}</pre>
                    </details>
                  )}
                  <details open>
                    <summary>{t("subagent.logs")}</summary>
                    <div className="subagent-logs">
                      {view.logs.map((log, index) => (
                        <div className="subagent-log" key={`${log.name}-${index}`}>
                          <span className="subagent-log-name">{log.name}</span>
                          <span className={`tool-entry-security is-${log.security ?? "safe"}`}>
                            {(log.security ?? "safe").toUpperCase()}
                          </span>
                          <span className={`subagent-log-status is-${log.status}`}>
                            {log.status}
                          </span>
                          <pre>{log.result}</pre>
                        </div>
                      ))}
                      {view.logs.length === 0 && (
                        <p className="subagent-empty">{t("subagent.noLogs")}</p>
                      )}
                    </div>
                  </details>
                  {(view.report || view.output) && (
                    <details open>
                      <summary>{t("subagent.report")}</summary>
                      <pre>{view.report || view.output}</pre>
                    </details>
                  )}
                  {view.diff && (
                    <details>
                      <summary>{t("subagent.diff")}</summary>
                      <p className="subagent-diff-bar">
                        <button
                          type="button"
                          className="text-button"
                          onClick={() => {
                            useStudioStore.getState().openDiff({
                              title: `${t("subagent.diff")} · ${view.branch}`,
                              text: filterSensitiveDiff(view.diff),
                              readOnly: true,
                              filePath: null,
                              source: "subagent",
                              staged: false,
                            });
                            useAppStore.getState().setView("studio");
                          }}
                        >
                          <FolderTree size={12} /> {t("studio.openDiff")}
                        </button>
                      </p>
                      <pre>{filterSensitiveDiff(view.diff)}</pre>
                    </details>
                  )}
                </div>
              )}
            </article>
          );
        })}
      </div>
      <SubagentLaunchDialog
        open={launchOpen}
        onClose={() => setLaunchOpen(false)}
      />
    </section>
  );
}
