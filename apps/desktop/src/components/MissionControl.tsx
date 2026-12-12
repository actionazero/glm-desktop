import { useEffect, useState } from "react";
import { CheckCircle2, Loader2, Square, Terminal, XCircle } from "lucide-react";
import { useAppStore } from "../store/app";
import { useTasksStore } from "../store/tasks";
import { translate, type MessageKey } from "../i18n";

function statusKey(status: string): MessageKey {
  switch (status) {
    case "running":
      return "tasks.status.running";
    case "done":
      return "tasks.status.done";
    case "failed":
      return "tasks.status.failed";
    case "stopped":
      return "tasks.status.stopped";
    default:
      return "tasks.status.queued";
  }
}

function elapsed(task: { startedAt: number; endedAt: number | null }): string {
  const end = task.endedAt ?? Date.now();
  const seconds = Math.max(0, Math.round((end - task.startedAt) / 1000));
  if (seconds < 60) return `${seconds}s`;
  return `${Math.floor(seconds / 60)}m ${seconds % 60}s`;
}

export function MissionControl() {
  const locale = useAppStore((state) => state.locale);
  const tasks = useTasksStore((state) => state.tasks);
  const cancel = useTasksStore((state) => state.cancel);
  const [openLogs, setOpenLogs] = useState<Record<string, boolean>>({});
  const [, tick] = useState(0);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    const running = tasks.some((task) => task.status === "running");
    if (!running) return;
    const timer = window.setInterval(() => tick((value) => value + 1), 1000);
    return () => window.clearInterval(timer);
  }, [tasks]);

  if (tasks.length === 0) {
    return (
      <div className="panel-empty">
        <span className="panel-empty-icon" aria-hidden="true">
          <Terminal size={26} />
        </span>
        <p>{t("tasks.empty")}</p>
      </div>
    );
  }

  return (
    <div className="mission-control">
      {tasks.map((task) => {
        const running = task.status === "running" || task.status === "queued";
        const showLogs = openLogs[task.id];
        return (
          <article className={`task-card is-${task.status}`} key={task.id}>
            <header className="task-head">
              {task.status === "done" ? (
                <CheckCircle2 size={14} className="task-icon is-done" />
              ) : task.status === "failed" || task.status === "stopped" ? (
                <XCircle size={14} className="task-icon is-failed" />
              ) : (
                <Loader2 size={14} className="task-icon is-running" />
              )}
              <span className="task-name" title={task.command}>
                {task.name}
              </span>
              <span className={`task-status is-${task.status}`}>
                {t(statusKey(task.status))}
              </span>
              <span className="task-time">{elapsed(task)}</span>
              {running && (
                <button
                  type="button"
                  className="text-button task-stop"
                  onClick={() => void cancel(task.id)}
                  title={t("tasks.stop")}
                  aria-label={t("tasks.stop")}
                >
                  <Square size={11} /> {t("tasks.stop")}
                </button>
              )}
            </header>
            <p className="task-command">{task.command}</p>
            <div className="task-actions">
              <button
                type="button"
                className="text-button"
                onClick={() =>
                  setOpenLogs((current) => ({ ...current, [task.id]: !current[task.id] }))
                }
              >
                {showLogs ? t("tasks.hideLogs") : t("tasks.viewLogs")}
              </button>
              {task.exitCode !== null && (
                <span className="task-exit">{t("tasks.exit", { code: task.exitCode })}</span>
              )}
            </div>
            {showLogs && (
              <pre className="task-logs">{task.output || t("tasks.noOutput")}</pre>
            )}
          </article>
        );
      })}
    </div>
  );
}
