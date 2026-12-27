import "../styles/missions.css";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import { ClipboardList, GitMerge, Pencil, Play, RefreshCw, Trash2, X } from "lucide-react";
import type {
  MissionDetail,
  MissionLesson,
  MissionPlanPreview,
  MissionTaskView,
} from "@glm/shared";
import { useAppStore } from "../store/app";
import { useMissionsStore } from "../store/missions";
import { useStudioStore } from "../store/studio";
import { useWorkspaceStore } from "../store/workspace";
import { errorMessage, inTauri } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { filterSensitiveDiff, parseUnifiedDiff, sideBySideRows } from "../lib/diff";
import { ConfirmDialog } from "./ConfirmDialog";
import { FirstMissionGuide } from "./FirstMissionGuide";

function formatUsd(value: number): string {
  if (value === 0) return "$0.00";
  if (Math.abs(value) < 0.01) return `$${value.toFixed(4)}`;
  return `$${value.toFixed(2)}`;
}

function formatDuration(ms: number): string {
  const seconds = Math.max(0, Math.round(ms / 1000));
  if (seconds < 60) return `${seconds}s`;
  return `${Math.floor(seconds / 60)}m ${seconds % 60}s`;
}

function formatTokens(value: number): string {
  return new Intl.NumberFormat().format(value);
}

function statusKey(status: string): MessageKey {
  switch (status) {
    case "running":
      return "missions.status.running";
    case "verifying":
      return "missions.status.verifying";
    case "done":
      return "missions.status.done";
    case "failed":
      return "missions.status.failed";
    case "replaced":
      return "missions.status.replaced";
    default:
      return "missions.status.pending";
  }
}

function taskDuration(task: MissionTaskView): string {
  if (task.startedAt == null) return "—";
  return formatDuration((task.finishedAt ?? Date.now()) - task.startedAt);
}

function taskLayers(tasks: MissionTaskView[]): Map<string, number> {
  const byId = new Map(tasks.map((task) => [task.id, task]));
  const memo = new Map<string, number>();
  const depth = (id: string, stack: Set<string>): number => {
    const cached = memo.get(id);
    if (cached != null) return cached;
    if (stack.has(id)) return 0;
    stack.add(id);
    const task = byId.get(id);
    const deps = task?.dependsOn ?? [];
    const level = deps.length === 0 ? 0 : 1 + Math.max(...deps.map((dep) => depth(dep, stack)));
    stack.delete(id);
    memo.set(id, level);
    return level;
  };
  for (const task of tasks) depth(task.id, new Set());
  return memo;
}

const DAG_STATUSES = ["pending", "running", "verifying", "done", "failed"] as const;

function MissionDag({
  tasks,
  focusedTaskId,
  onSelect,
}: {
  tasks: MissionTaskView[];
  focusedTaskId: string | null;
  onSelect: (taskId: string) => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey) => translate(locale, key);
  if (tasks.length === 0) return null;
  const layers = taskLayers(tasks);
  const columns = new Map<number, MissionTaskView[]>();
  for (const task of tasks) {
    const level = layers.get(task.id) ?? 0;
    columns.set(level, [...(columns.get(level) ?? []), task]);
  }
  const nodeWidth = 176;
  const nodeHeight = 48;
  const colGap = 56;
  const rowGap = 16;
  const positions = new Map<string, { x: number; y: number }>();
  let height = 0;
  for (const [level, column] of columns) {
    column.forEach((task, row) => {
      positions.set(task.id, {
        x: level * (nodeWidth + colGap) + 8,
        y: row * (nodeHeight + rowGap) + 8,
      });
    });
    height = Math.max(height, column.length * (nodeHeight + rowGap) + 8);
  }
  const width = Math.max(
    ...[...columns.keys()].map((level) => level * (nodeWidth + colGap) + nodeWidth + 16),
  );
  return (
    <>
      <div
        className="mission-dag"
        data-testid="mission-dag"
        role="group"
        aria-label={t("missions.dag")}
      >
        <svg width={width} height={height} aria-hidden="true">
          {tasks.flatMap((task) =>
            task.dependsOn.map((dep) => {
              const from = positions.get(dep);
              const to = positions.get(task.id);
              if (!from || !to) return null;
              const x1 = from.x + nodeWidth;
              const y1 = from.y + nodeHeight / 2;
              const x2 = to.x;
              const y2 = to.y + nodeHeight / 2;
              const mid = (x1 + x2) / 2;
              return (
                <path
                  key={`${dep}-${task.id}`}
                  d={`M ${x1} ${y1} C ${mid} ${y1}, ${mid} ${y2}, ${x2} ${y2}`}
                  className="mission-dag-edge"
                />
              );
            }),
          )}
        </svg>
        {tasks.map((task) => {
          const position = positions.get(task.id) ?? { x: 8, y: 8 };
          const focused = focusedTaskId === task.id;
          return (
            <button
              key={task.id}
              type="button"
              className={`mission-dag-node is-${task.status} ${focused ? "is-focused" : ""}`}
              style={{
                left: position.x,
                top: position.y,
                width: nodeWidth,
                height: nodeHeight,
              }}
              title={task.prompt}
              aria-label={`${task.id} — ${task.agentId} — ${t(statusKey(task.status))}`}
              aria-current={focused ? "true" : undefined}
              onClick={() => onSelect(task.id)}
            >
              <strong>{task.id}</strong>
              <span>{task.agentId}</span>
            </button>
          );
        })}
      </div>
      <div className="mission-dag-legend" aria-label={t("missions.dagLegend")}>
        {DAG_STATUSES.map((status) => (
          <span key={status} className={`mission-dag-legend-item is-${status}`}>
            <i aria-hidden="true" />
            {t(statusKey(status))}
          </span>
        ))}
      </div>
    </>
  );
}

function MissionSplitDiff({ diff }: { diff: string }) {
  const files = parseUnifiedDiff(filterSensitiveDiff(diff));
  if (files.length === 0) return <pre>{diff}</pre>;
  return (
    <div className="mission-split-diff">
      {files.map((file) => (
        <div key={file.path} className="mission-split-file">
          <p className="settings-mono">
            {file.path} · +{file.additions} / −{file.deletions}
          </p>
          {file.hunks.map((hunk) => (
            <div key={hunk.id} className="mission-split-hunk">
              <p className="settings-mono">{hunk.header}</p>
              {sideBySideRows(hunk).map((row, index) => (
                <div key={`${hunk.id}-${index}`} className={`mission-split-row is-${row.kind}`}>
                  <span className="mission-split-cell is-old">{row.left?.text ?? ""}</span>
                  <span className="mission-split-cell is-new">{row.right?.text ?? ""}</span>
                </div>
              ))}
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}

export function DetailView({ detail, onCancel }: { detail: MissionDetail; onCancel?: () => void }) {
  const locale = useAppStore((state) => state.locale);
  const setView = useAppStore((state) => state.setView);
  const [lessons, setLessons] = useState<MissionLesson[]>([]);
  const [editingLessonId, setEditingLessonId] = useState<number | null>(null);
  const [lessonDraft, setLessonDraft] = useState("");
  const [lessonError, setLessonError] = useState<string | null>(null);
  const [lessonBusy, setLessonBusy] = useState(false);
  const [lessonToDelete, setLessonToDelete] = useState<MissionLesson | null>(null);
  const [impactedTests, setImpactedTests] = useState<string[]>([]);
  const [prBusy, setPrBusy] = useState(false);
  const [prNotice, setPrNotice] = useState<string | null>(null);
  const [prError, setPrError] = useState<string | null>(null);
  const [exportBusy, setExportBusy] = useState(false);
  const [exportNotice, setExportNotice] = useState<string | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);
  const [reviewBusy, setReviewBusy] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [resumeBusy, setResumeBusy] = useState(false);
  const [resumeTaskId, setResumeTaskId] = useState<string | null>(null);
  const [diffMode, setDiffMode] = useState<"unified" | "split">("unified");
  const [focusedTaskId, setFocusedTaskId] = useState<string | null>(null);
  const refreshMissions = useMissionsStore((state) => state.refresh);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    if (!inTauri()) return;
    let cancelled = false;
    void invoke<MissionLesson[]>("mission_lessons_list", { repo: detail.repo, limit: 10 })
      .then((list) => {
        if (!cancelled) setLessons(Array.isArray(list) ? list : []);
      })
      .catch(() => {
        if (!cancelled) setLessons([]);
      });
    return () => {
      cancelled = true;
    };
  }, [detail.repo]);

  useEffect(() => {
    if (!inTauri() || !detail.integrationCommit) {
      setImpactedTests([]);
      return;
    }
    let cancelled = false;
    void invoke<string[]>("mission_impacted_tests", { id: detail.id })
      .then((tests) => {
        if (!cancelled) setImpactedTests(Array.isArray(tests) ? tests : []);
      })
      .catch(() => {
        if (!cancelled) setImpactedTests([]);
      });
    return () => {
      cancelled = true;
    };
  }, [detail.id, detail.integrationCommit]);

  async function createPullRequest() {
    setPrBusy(true);
    setPrError(null);
    setPrNotice(null);
    try {
      const url = await invoke<string>("mission_create_pr", { id: detail.id });
      setPrNotice(t("missions.prCreated", { url }));
    } catch (cause) {
      setPrError(errorMessage(cause));
    } finally {
      setPrBusy(false);
    }
  }

  async function exportMissionHtml() {
    setExportBusy(true);
    setExportError(null);
    setExportNotice(null);
    try {
      if (!inTauri()) {
        setExportError("Export HTML disponible dans l'application desktop.");
        return;
      }
      const path = await save({
        title: t("missions.exportHtml"),
        defaultPath: `mission-${detail.id.slice(0, 8)}.html`,
        filters: [{ name: "HTML", extensions: ["html"] }],
      });
      if (!path) return;
      const written = await invoke<string>("mission_export_html", { id: detail.id, path });
      setExportNotice(t("missions.exported", { path: written }));
    } catch (cause) {
      setExportError(errorMessage(cause));
    } finally {
      setExportBusy(false);
    }
  }

  async function rerunReview() {
    setReviewBusy(true);
    setActionError(null);
    try {
      await invoke("mission_review_diff", { id: detail.id });
      await refreshMissions();
    } catch (cause) {
      setActionError(errorMessage(cause));
    } finally {
      setReviewBusy(false);
    }
  }

  async function resumeMission() {
    setResumeBusy(true);
    setActionError(null);
    try {
      await invoke("mission_resume", { id: detail.id });
      await refreshMissions();
    } catch (cause) {
      setActionError(errorMessage(cause));
    } finally {
      setResumeBusy(false);
    }
  }

  async function resumeTask(taskId: string) {
    setResumeBusy(true);
    setResumeTaskId(taskId);
    setActionError(null);
    try {
      await invoke("mission_resume", { id: detail.id, taskId });
      await refreshMissions();
    } catch (cause) {
      setActionError(errorMessage(cause));
    } finally {
      setResumeBusy(false);
      setResumeTaskId(null);
    }
  }

  function openInStudio(file: string, line: number | null) {
    const targetLine = line && line > 0 ? line : null;
    setView("studio");
    const studio = useStudioStore.getState();
    if (studio.root) {
      void studio.selectFile(file, targetLine);
    } else {
      useStudioStore.setState({ pendingFile: { path: file, line: targetLine } });
    }
  }

  function selectTask(taskId: string) {
    setFocusedTaskId(taskId);
    const node = document.getElementById(`mission-task-${taskId}`);
    node?.scrollIntoView?.({ behavior: "smooth", block: "center" });
    node?.focus?.({ preventScroll: true });
  }

  async function saveLesson(id: number) {
    const text = lessonDraft.trim();
    if (!text || text.length > 500) {
      setLessonError(t("missions.lessonInvalid"));
      return;
    }
    setLessonBusy(true);
    setLessonError(null);
    try {
      if (inTauri()) {
        await invoke("mission_lesson_update", { id, lesson: text });
      }
      setLessons((current) =>
        current.map((lesson) => (lesson.id === id ? { ...lesson, lesson: text } : lesson)),
      );
      setEditingLessonId(null);
    } catch (cause) {
      setLessonError(errorMessage(cause));
    } finally {
      setLessonBusy(false);
    }
  }

  async function deleteLesson(lesson: MissionLesson) {
    setLessonBusy(true);
    setLessonError(null);
    try {
      if (inTauri()) {
        await invoke("mission_lesson_delete", { id: lesson.id });
      }
      setLessons((current) => current.filter((item) => item.id !== lesson.id));
      if (editingLessonId === lesson.id) setEditingLessonId(null);
      setLessonToDelete(null);
    } catch (cause) {
      setLessonError(errorMessage(cause));
    } finally {
      setLessonBusy(false);
    }
  }
  const date = new Intl.DateTimeFormat(locale === "fr" ? "fr-FR" : "en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  });

  return (
    <div className="mission-detail-body">
      <header className="mission-detail-head">
        <div>
          <span className={`mission-status is-${detail.status}`}>
            {t(statusKey(detail.status))}
          </span>
          <h3>{detail.goal}</h3>
        </div>
        <div className="mission-detail-actions">
          {(detail.status === "failed" || detail.status === "canceled") && (
            <button
              type="button"
              className="cta-button cta-primary"
              disabled={resumeBusy}
              onClick={() => void resumeMission()}
              data-testid="mission-resume"
            >
              <Play size={13} />
              {resumeBusy ? t("missions.resuming") : t("missions.resume")}
            </button>
          )}
          <button
            type="button"
            className="cta-button"
            disabled={exportBusy}
            onClick={() => void exportMissionHtml()}
          >
            {exportBusy ? t("missions.exporting") : t("missions.exportHtml")}
          </button>
          {detail.integrationCommit && (
            <button
              type="button"
              className="cta-button"
              disabled={prBusy}
              onClick={() => void createPullRequest()}
            >
              {prBusy ? t("missions.creatingPr") : t("missions.createPr")}
            </button>
          )}
          {onCancel && (
            <button type="button" className="cta-button" onClick={onCancel}>
              {t("missions.cancel")}
            </button>
          )}
          <span className="mission-detail-id">{detail.id}</span>
        </div>
      </header>
      {detail.acceptance && (
        <p className="mission-acceptance">
          <strong>{t("missions.acceptance")} :</strong> {detail.acceptance}
        </p>
      )}
      {detail.error && (
        <p className="mission-error" role="alert">
          {detail.error}
        </p>
      )}
      {exportNotice && (
        <p className="missions-footnote" role="status">
          {exportNotice}
        </p>
      )}
      {prNotice && (
        <p className="missions-footnote" role="status">
          {prNotice}
        </p>
      )}
      {prError && (
        <p className="mission-error" role="alert">
          {prError}
        </p>
      )}
      {exportError && (
        <p className="mission-error" role="alert">
          {exportError}
        </p>
      )}
      {actionError && (
        <p className="mission-error" role="alert">
          {actionError}
        </p>
      )}

      <div className="mission-metrics">
        <div>
          <span>{t("missions.cost")}</span>
          <strong>{formatUsd(detail.cost.totalUsd)}</strong>
        </div>
        {detail.budgetUsd != null && (
          <div>
            <span>{t("missions.budget")}</span>
            <strong
              className={
                detail.cost.totalUsd >= detail.budgetUsd ? "mission-budget-exceeded" : undefined
              }
            >
              {formatUsd(detail.budgetUsd)}
            </strong>
          </div>
        )}
        <div>
          <span>{t("missions.tokens")}</span>
          <strong>
            {formatTokens(detail.cost.promptTokens)} → {formatTokens(detail.cost.evalTokens)}
          </strong>
        </div>
        <div>
          <span>{t("missions.duration")}</span>
          <strong>{formatDuration(detail.durationMs)}</strong>
        </div>
        <div>
          <span>{t("missions.replans")}</span>
          <strong>{detail.replans}</strong>
        </div>
        <div>
          <span>{t("missions.agentCost")}</span>
          <strong>{formatUsd(detail.cost.workerUsd)}</strong>
        </div>
        <div>
          <span>{t("missions.orchestrationCost")}</span>
          <strong>
            {formatUsd(
              detail.cost.plannerUsd +
                detail.cost.verifierUsd +
                detail.cost.replanUsd +
                detail.cost.otherUsd,
            )}
          </strong>
        </div>
      </div>

      <dl className="mission-meta">
        {detail.providerId && (
          <>
            <dt>{t("missions.provider")}</dt>
            <dd>{detail.providerId}</dd>
          </>
        )}
        {detail.model && (
          <>
            <dt>{t("missions.model")}</dt>
            <dd>{detail.model}</dd>
          </>
        )}
        <dt>{t("missions.branch")}</dt>
        <dd>
          <code>{detail.integrationBranch}</code>
        </dd>
        <dt>{t("missions.worktree")}</dt>
        <dd>
          <code>{detail.integrationWorktree}</code>
        </dd>
        {detail.integrationCommit && (
          <>
            <dt>{t("missions.commit")}</dt>
            <dd>
              <code>{detail.integrationCommit.slice(0, 12)}</code>
            </dd>
          </>
        )}
        <dt>{t("missions.created")}</dt>
        <dd>{date.format(new Date(detail.createdAt))}</dd>
        {detail.finishedAt && (
          <>
            <dt>{t("missions.finished")}</dt>
            <dd>{date.format(new Date(detail.finishedAt))}</dd>
          </>
        )}
      </dl>

      {impactedTests.length > 0 && (
        <section>
          <h4>{t("missions.impactedTests")}</h4>
          <p className="missions-footnote">{t("missions.impactedTestsHint")}</p>
          <ul className="mission-impacted-tests">
            {impactedTests.map((testPath) => (
              <li key={testPath}>
                <code>{testPath}</code>
              </li>
            ))}
          </ul>
        </section>
      )}

      {(detail.planCritique || detail.review) && (
        <div className="mission-review-grid">
          {detail.planCritique && (
            <section className="mission-plan-critique" data-testid="mission-plan-critique">
              <h4>{t("missions.planCritique")}</h4>
              <p className="missions-footnote">
                {t("missions.critiqueVerdict")} : <strong>{detail.planCritique.verdict}</strong> —{" "}
                {detail.planCritique.summary}
              </p>
              {detail.planCritique.issues.length > 0 && (
                <ul>
                  {detail.planCritique.issues.map((issue, index) => (
                    <li key={`${issue}-${index}`}>{issue}</li>
                  ))}
                </ul>
              )}
            </section>
          )}
          {detail.review && (
            <section className="mission-diff-review" data-testid="mission-diff-review">
              <div className="data-subhead">
                <h4>{t("missions.diffReview")}</h4>
                <button
                  type="button"
                  className="cta-button"
                  disabled={reviewBusy || !detail.integrationCommit}
                  onClick={() => void rerunReview()}
                  data-testid="mission-review-rerun"
                >
                  <GitMerge size={13} />
                  {reviewBusy ? t("missions.reviewing") : t("missions.reviewRerun")}
                </button>
              </div>
              {detail.review.error ? (
                <p className="missions-footnote">
                  {t("missions.reviewError")} : {detail.review.error}
                </p>
              ) : (
                <>
                  <p className="missions-footnote">
                    {detail.review.summary || t("missions.reviewNoSummary")}{" "}
                    {t("missions.reviewCounts", {
                      findings: detail.review.findings.length,
                      blocking: detail.review.findings.filter(
                        (finding) => finding.severity === "blocking",
                      ).length,
                    })}
                  </p>
                  {detail.review.findings.length > 0 && (
                    <ul className="mission-review-findings">
                      {detail.review.findings.map((finding, index) => (
                        <li
                          key={`${finding.file}-${finding.line}-${index}`}
                          className={finding.severity === "blocking" ? "is-blocking" : undefined}
                        >
                          <strong>{finding.severity}</strong>{" "}
                          <button
                            type="button"
                            className="mission-finding-link"
                            onClick={() => openInStudio(finding.file, finding.line)}
                            title={t("missions.openInStudio")}
                          >
                            <code>
                              {finding.file}
                              {finding.line ? `:${finding.line}` : ""}
                            </code>
                          </button>{" "}
                          — {finding.justification}
                        </li>
                      ))}
                    </ul>
                  )}
                </>
              )}
            </section>
          )}
        </div>
      )}

      {detail.tasks.length > 0 && (
        <section>
          <h4>{t("missions.dag")}</h4>
          <MissionDag tasks={detail.tasks} focusedTaskId={focusedTaskId} onSelect={selectTask} />
        </section>
      )}

      {(detail.events?.length ?? 0) > 0 && (
        <section>
          <h4>{t("missions.timeline")}</h4>
          <ol className="mission-timeline">
            {detail.events?.map((event, index) => (
              <li key={`${event.at}-${index}`} className={`mission-event is-${event.kind}`}>
                <time dateTime={new Date(event.at).toISOString()}>
                  {date.format(new Date(event.at))}
                </time>
                <strong>{event.kind}</strong>
                <span>{event.message}</span>
              </li>
            ))}
          </ol>
        </section>
      )}

      {(detail.status === "failed" || detail.status === "canceled") &&
        detail.tasks.some((task) => task.status === "failed") && (
          <section className="mission-failed-remaining" data-testid="mission-failed-remaining">
            <h4>
              {t("missions.remainingFailuresTitle", {
                count: detail.tasks.filter((task) => task.status === "failed").length,
              })}
            </h4>
            <p className="missions-footnote">{t("missions.remainingFailuresHint")}</p>
            <div className="mission-failed-remaining-list">
              {detail.tasks
                .filter((task) => task.status === "failed")
                .map((task) => (
                  <button
                    key={task.id}
                    type="button"
                    className="cta-button"
                    disabled={resumeBusy}
                    onClick={() => void resumeTask(task.id)}
                    data-testid={`mission-remaining-resume-${task.id}`}
                  >
                    <Play size={11} />
                    {t("missions.resumeTask")} · {task.id}
                  </button>
                ))}
            </div>
          </section>
        )}

      <section>
        <h4>{t("missions.tasks")}</h4>
        {detail.tasks.length === 0 ? (
          <p className="missions-footnote">{t("missions.noTasks")}</p>
        ) : (
          <div className="mission-tasks">
            {detail.tasks.map((task) => (
              <article
                className={`mission-task is-${task.status} ${
                  focusedTaskId === task.id ? "is-focused" : ""
                }`}
                key={task.id}
                id={`mission-task-${task.id}`}
                tabIndex={-1}
              >
                <header className="mission-task-head">
                  <span className={`mission-status is-${task.status}`}>
                    {t(statusKey(task.status))}
                  </span>
                  <strong>{task.id}</strong>
                  <span className="mission-task-role">{task.agentId}</span>
                  <span className="mission-task-time">{taskDuration(task)}</span>
                  {task.status === "failed" && (
                    <button
                      type="button"
                      className="cta-button mission-task-resume"
                      disabled={resumeBusy}
                      onClick={() => void resumeTask(task.id)}
                      data-testid={`mission-task-resume-${task.id}`}
                    >
                      <Play size={11} />
                      {resumeTaskId === task.id
                        ? t("missions.resumingTask")
                        : t("missions.resumeTask")}
                    </button>
                  )}
                </header>
                {task.error && <p className="mission-task-error">{task.error}</p>}
                <details>
                  <summary>{t("missions.prompt")}</summary>
                  <pre>{task.prompt}</pre>
                </details>
                {task.report && (
                  <details>
                    <summary>{t("missions.taskReport")}</summary>
                    <pre>{task.report}</pre>
                  </details>
                )}
                {task.commit && (
                  <p className="mission-task-commit">
                    {t("missions.commit")} <code>{task.commit.slice(0, 12)}</code>
                  </p>
                )}
              </article>
            ))}
          </div>
        )}
      </section>

      <section>
        <h4>{t("missions.deterministic")}</h4>
        {detail.testReport ? (
          <div className="mission-test">
            <p>
              <span
                className={`mission-verdict ${detail.testReport.success ? "is-pass" : "is-fail"}`}
              >
                {detail.testReport.success ? t("missions.testPassed") : t("missions.testFailed")}
              </span>{" "}
              <code>{detail.testReport.command}</code>
            </p>
            <p className="mission-test-meta">
              {t("missions.exitCode")} : <code>{detail.testReport.exitCode ?? "—"}</code> ·{" "}
              {formatDuration(detail.testReport.durationMs)}
            </p>
            {detail.testReport.output && <pre>{detail.testReport.output}</pre>}
          </div>
        ) : (
          <p className="missions-footnote">{t("missions.noTest")}</p>
        )}
      </section>

      {lessons.length > 0 && (
        <section>
          <h4>{t("missions.lessons")}</h4>
          <ul className="mission-lessons">
            {lessons.map((lesson) => (
              <li key={lesson.id} className="mission-lesson-item">
                {editingLessonId === lesson.id ? (
                  <div className="mission-lesson-editor">
                    <textarea
                      aria-label={t("missions.lessonEditLabel")}
                      rows={2}
                      maxLength={500}
                      value={lessonDraft}
                      onChange={(event) => setLessonDraft(event.target.value)}
                    />
                    <div className="mission-lesson-actions">
                      <button
                        type="button"
                        className="cta-button cta-primary"
                        disabled={lessonBusy}
                        onClick={() => void saveLesson(lesson.id)}
                      >
                        {t("missions.lessonSave")}
                      </button>
                      <button
                        type="button"
                        className="cta-button"
                        disabled={lessonBusy}
                        onClick={() => {
                          setEditingLessonId(null);
                          setLessonError(null);
                        }}
                      >
                        {t("missions.lessonCancel")}
                      </button>
                    </div>
                  </div>
                ) : (
                  <>
                    <span>{lesson.lesson}</span>
                    <div className="mission-lesson-actions">
                      <button
                        type="button"
                        className="icon-button"
                        aria-label={t("missions.lessonEdit")}
                        title={t("missions.lessonEdit")}
                        onClick={() => {
                          setEditingLessonId(lesson.id);
                          setLessonDraft(lesson.lesson);
                          setLessonError(null);
                        }}
                      >
                        <Pencil size={12} strokeWidth={1.6} />
                      </button>
                      <button
                        type="button"
                        className="icon-button"
                        aria-label={t("missions.lessonDelete")}
                        title={t("missions.lessonDelete")}
                        onClick={() => setLessonToDelete(lesson)}
                      >
                        <Trash2 size={12} strokeWidth={1.6} />
                      </button>
                    </div>
                  </>
                )}
              </li>
            ))}
          </ul>
          {lessonError && (
            <p className="mission-error" role="alert">
              {lessonError}
            </p>
          )}
          <ConfirmDialog
            open={lessonToDelete !== null}
            title={t("missions.lessonDeleteTitle")}
            message={t("missions.lessonDeleteConfirm")}
            confirmLabel={t("missions.lessonDelete")}
            onConfirm={() => {
              if (lessonToDelete) void deleteLesson(lessonToDelete);
            }}
            onCancel={() => setLessonToDelete(null)}
          />
        </section>
      )}

      {detail.verification && (
        <section>
          <h4>{t("missions.verification")}</h4>
          <div className="mission-verification">
            <span
              className={`mission-verdict ${detail.verification.passed ? "is-pass" : "is-fail"}`}
            >
              {detail.verification.passed ? "PASS" : "FAIL"}
            </span>
            <p>{detail.verification.summary}</p>
            {detail.verification.findings.length > 0 && (
              <ul>
                {detail.verification.findings.map((finding, index) => (
                  <li key={`${finding.justification}-${index}`}>
                    <strong>{finding.severity}</strong>
                    {finding.file && (
                      <>
                        {" "}
                        <button
                          type="button"
                          className="mission-finding-link"
                          onClick={() => openInStudio(finding.file ?? "", finding.line)}
                          title={t("missions.openInStudio")}
                        >
                          <code>
                            {finding.file}
                            {finding.line ? `:${finding.line}` : ""}
                          </code>
                        </button>
                      </>
                    )}{" "}
                    — {finding.justification}
                  </li>
                ))}
              </ul>
            )}
            {detail.verification.missing.length > 0 && (
              <p>
                <strong>{t("missions.missing")} :</strong> {detail.verification.missing.join(", ")}
              </p>
            )}
          </div>
        </section>
      )}

      {detail.report && (
        <section>
          <h4>{t("missions.report")}</h4>
          <pre className="mission-report">{detail.report}</pre>
        </section>
      )}

      {detail.integrationDiff && (
        <details open={diffMode === "split"}>
          <summary>{t("missions.integrationDiff")}</summary>
          <div className="mission-diff-toolbar">
            <button
              type="button"
              className={`cta-button ${diffMode === "unified" ? "cta-primary" : ""}`}
              onClick={() => setDiffMode("unified")}
            >
              {t("missions.diffUnified")}
            </button>
            <button
              type="button"
              className={`cta-button ${diffMode === "split" ? "cta-primary" : ""}`}
              onClick={() => setDiffMode("split")}
            >
              {t("missions.diffSplit")}
            </button>
          </div>
          {diffMode === "split" ? (
            <MissionSplitDiff diff={detail.integrationDiff} />
          ) : (
            <pre>{detail.integrationDiff}</pre>
          )}
        </details>
      )}
    </div>
  );
}

function PlanPreviewDialog({
  onClose,
  onStarted,
}: {
  onClose: () => void;
  onStarted: (detail: MissionDetail) => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const workingDir = useWorkspaceStore((state) => state.workingDir);
  const [goal, setGoal] = useState("");
  const [repo, setRepo] = useState(workingDir ?? "");
  const [acceptance, setAcceptance] = useState("");
  const [verifyCommand, setVerifyCommand] = useState("");
  const [preview, setPreview] = useState<MissionPlanPreview | null>(null);
  const [busy, setBusy] = useState(false);
  const [critiqueBusy, setCritiqueBusy] = useState(false);
  const [launching, setLaunching] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const needsVerify = Boolean(preview?.requiresVerification && !verifyCommand.trim());
  const planInvalid =
    !preview ||
    preview.tasks.length === 0 ||
    preview.tasks.some((task) => !task.id.trim() || !task.agentId.trim() || !task.prompt.trim());

  function updateTask(index: number, patch: Partial<MissionPlanPreview["tasks"][number]>) {
    setPreview((current) =>
      current
        ? {
            ...current,
            tasks: current.tasks.map((task, position) =>
              position === index ? { ...task, ...patch } : task,
            ),
          }
        : current,
    );
  }

  function removeTask(index: number) {
    setPreview((current) =>
      current
        ? { ...current, tasks: current.tasks.filter((_, position) => position !== index) }
        : current,
    );
  }

  function addTask() {
    setPreview((current) => {
      if (!current) return current;
      const used = new Set(current.tasks.map((task) => task.id));
      let index = current.tasks.length + 1;
      while (used.has(`t${index}`)) index += 1;
      const fallbackAgent = current.tasks[0]?.agentId ?? "";
      return {
        ...current,
        tasks: [
          ...current.tasks,
          {
            id: `t${index}`,
            agentId: fallbackAgent,
            prompt: "",
            dependsOn: [],
            filesScope: [],
            acceptance: "",
          },
        ],
      };
    });
  }

  async function runPreview() {
    if (!goal.trim() || !repo.trim() || busy) return;
    setBusy(true);
    setError(null);
    try {
      const result = await invoke<MissionPlanPreview>("mission_plan_preview", {
        goal: goal.trim(),
        repo: repo.trim(),
        acceptance: acceptance.trim() || null,
      });
      setPreview(result);
    } catch (cause) {
      setPreview(null);
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  }

  async function rerunCritique() {
    if (!preview || !goal.trim() || !repo.trim() || critiqueBusy) return;
    setCritiqueBusy(true);
    setError(null);
    try {
      const critique = await invoke<NonNullable<MissionPlanPreview["critique"]>>(
        "mission_preview_critique",
        {
          goal: goal.trim(),
          repo: repo.trim(),
          acceptance: acceptance.trim() || null,
          plan: {
            tasks: preview.tasks,
            integrationStrategy: preview.integrationStrategy,
          },
        },
      );
      setPreview({ ...preview, critique });
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setCritiqueBusy(false);
    }
  }

  async function launch() {
    if (!preview || !goal.trim() || !repo.trim() || launching || needsVerify || planInvalid) return;
    setLaunching(true);
    setError(null);
    try {
      const created = await invoke<MissionDetail>("mission_start_with_plan", {
        goal: goal.trim(),
        repo: repo.trim(),
        acceptance: acceptance.trim() || null,
        verifyCommand: verifyCommand.trim() || null,
        budgetUsd: null,
        plan: {
          tasks: preview.tasks,
          integrationStrategy: preview.integrationStrategy,
        },
        critique: preview.critique,
      });
      onStarted(created);
      onClose();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setLaunching(false);
    }
  }

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onClick={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        className="modal modal--plan-preview"
        role="dialog"
        aria-modal="true"
        aria-labelledby="mission-plan-preview-title"
        data-testid="mission-plan-preview"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <ClipboardList size={18} strokeWidth={1.5} />
            </span>
            <h2 id="mission-plan-preview-title">{t("missions.previewTitle")}</h2>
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
        <div className="modal-body mission-plan-preview-body">
          <p className="settings-footnote">{t("missions.previewIntro")}</p>
          <label className="field">
            <span>{t("missions.previewGoal")}</span>
            <textarea
              rows={3}
              value={goal}
              onChange={(event) => setGoal(event.target.value)}
              placeholder={t("missions.previewGoalPlaceholder")}
              data-testid="plan-preview-goal"
            />
          </label>
          <label className="field">
            <span>{t("missions.previewRepo")}</span>
            <input
              value={repo}
              onChange={(event) => setRepo(event.target.value)}
              placeholder="/chemin/du/depot"
              data-testid="plan-preview-repo"
            />
          </label>
          <div className="profile-editor-grid">
            <label className="field">
              <span>{t("missions.previewAcceptance")}</span>
              <input
                value={acceptance}
                onChange={(event) => setAcceptance(event.target.value)}
                data-testid="plan-preview-acceptance"
              />
            </label>
            <label className="field">
              <span>{t("missions.previewVerify")}</span>
              <input
                value={verifyCommand}
                onChange={(event) => setVerifyCommand(event.target.value)}
                placeholder="cargo test"
                data-testid="plan-preview-verify"
              />
            </label>
          </div>
          <div className="mission-plan-preview-actions">
            <button
              type="button"
              className="cta-button"
              disabled={busy || !goal.trim() || !repo.trim()}
              onClick={() => void runPreview()}
              data-testid="plan-preview-run"
            >
              {busy ? t("missions.previewRunning") : t("missions.previewRun")}
            </button>
            <button
              type="button"
              className="cta-button cta-primary"
              disabled={launching || !preview || needsVerify || planInvalid}
              onClick={() => void launch()}
              data-testid="plan-preview-launch"
            >
              {launching ? t("missions.previewLaunching") : t("missions.previewLaunch")}
            </button>
          </div>
          {error && (
            <p className="mission-error" role="alert" data-testid="plan-preview-error">
              {error}
            </p>
          )}
          {needsVerify && (
            <p className="settings-warning" role="note" data-testid="plan-preview-verify-warning">
              {t("missions.previewVerifyRequired")}
            </p>
          )}
          {preview && planInvalid && (
            <p className="settings-warning" role="note" data-testid="plan-preview-invalid">
              {t("missions.previewPlanInvalid")}
            </p>
          )}
          {preview && (
            <div className="mission-plan-preview-result" data-testid="plan-preview-result">
              <h4>{t("missions.previewTasks", { count: preview.tasks.length })}</h4>
              {preview.integrationStrategy && (
                <p className="missions-footnote">{preview.integrationStrategy}</p>
              )}
              <ol className="mission-plan-preview-tasks">
                {preview.tasks.map((task, index) => (
                  <li key={`${task.id}-${index}`} data-testid={`plan-preview-task-${task.id}`}>
                    <header>
                      <strong>{task.id}</strong>
                      <input
                        className="plan-preview-agent"
                        aria-label={t("missions.previewAgent")}
                        value={task.agentId}
                        onChange={(event) => updateTask(index, { agentId: event.target.value })}
                        data-testid={`plan-preview-agent-${task.id}`}
                      />
                      <button
                        type="button"
                        className="icon-button"
                        aria-label={t("missions.previewRemoveTask")}
                        title={t("missions.previewRemoveTask")}
                        onClick={() => removeTask(index)}
                        data-testid={`plan-preview-remove-${task.id}`}
                      >
                        <Trash2 size={12} />
                      </button>
                    </header>
                    <label className="field">
                      <span>{t("missions.previewTaskPrompt")}</span>
                      <textarea
                        rows={2}
                        value={task.prompt}
                        onChange={(event) => updateTask(index, { prompt: event.target.value })}
                        data-testid={`plan-preview-prompt-${task.id}`}
                      />
                    </label>
                    <div className="profile-editor-grid">
                      <label className="field">
                        <span>{t("missions.previewTaskAcceptance")}</span>
                        <input
                          value={task.acceptance}
                          onChange={(event) =>
                            updateTask(index, { acceptance: event.target.value })
                          }
                          data-testid={`plan-preview-acceptance-${task.id}`}
                        />
                      </label>
                      <label className="field">
                        <span>{t("missions.previewTaskDepends")}</span>
                        <input
                          value={task.dependsOn.join(", ")}
                          onChange={(event) =>
                            updateTask(index, {
                              dependsOn: event.target.value
                                .split(",")
                                .map((value) => value.trim())
                                .filter(Boolean),
                            })
                          }
                          placeholder="t1, t2"
                          data-testid={`plan-preview-depends-${task.id}`}
                        />
                      </label>
                    </div>
                  </li>
                ))}
              </ol>
              <button
                type="button"
                className="cta-button"
                onClick={addTask}
                data-testid="plan-preview-add-task"
              >
                {t("missions.previewAddTask")}
              </button>
              <div className="mission-plan-preview-critique" data-testid="plan-preview-critique">
                <div className="data-subhead">
                  <h4>{t("missions.planCritique")}</h4>
                  <button
                    type="button"
                    className="cta-button"
                    disabled={critiqueBusy}
                    onClick={() => void rerunCritique()}
                    data-testid="plan-preview-rerun-critique"
                  >
                    {critiqueBusy
                      ? t("missions.previewCritiquing")
                      : t("missions.previewRerunCritique")}
                  </button>
                </div>
                {preview.critique ? (
                  <>
                    <p className="missions-footnote">
                      <strong>{preview.critique.verdict}</strong> — {preview.critique.summary}
                    </p>
                    {preview.critique.issues.length > 0 && (
                      <ul>
                        {preview.critique.issues.map((issue, index) => (
                          <li key={`${issue}-${index}`}>{issue}</li>
                        ))}
                      </ul>
                    )}
                  </>
                ) : (
                  <p className="missions-footnote">{t("missions.previewNoCritique")}</p>
                )}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

export function MissionsView() {
  const locale = useAppStore((state) => state.locale);
  const missions = useMissionsStore((state) => state.missions);
  const selectedId = useMissionsStore((state) => state.selectedId);
  const detail = useMissionsStore((state) => state.detail);
  const loading = useMissionsStore((state) => state.loading);
  const detailLoading = useMissionsStore((state) => state.detailLoading);
  const error = useMissionsStore((state) => state.error);
  const load = useMissionsStore((state) => state.load);
  const select = useMissionsStore((state) => state.select);
  const refresh = useMissionsStore((state) => state.refresh);
  const cancel = useMissionsStore((state) => state.cancel);
  const [previewOpen, setPreviewOpen] = useState(false);
  const firstMissionGuideDismissed = useAppStore((state) => state.firstMissionGuideDismissed);
  const dismissFirstMissionGuide = useAppStore((state) => state.dismissFirstMissionGuide);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const date = new Intl.DateTimeFormat(locale === "fr" ? "fr-FR" : "en-US", {
    dateStyle: "short",
    timeStyle: "short",
  });

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    function onOpenPlanPreview() {
      setPreviewOpen(true);
    }
    window.addEventListener("glm:open-mission-plan-preview", onOpenPlanPreview);
    return () => window.removeEventListener("glm:open-mission-plan-preview", onOpenPlanPreview);
  }, []);

  useEffect(() => {
    if (!inTauri()) return;
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    void listen("mission://update", () => {
      if (!cancelled) void refresh();
    }).then((dispose) => {
      if (cancelled) dispose();
      else unlisten = dispose;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [refresh]);

  return (
    <div className="missions-view">
      <header className="missions-head">
        <div>
          <h2>{t("missions.title")}</h2>
          <p>{t("missions.subtitle")}</p>
        </div>
        <div className="missions-head-actions">
          <button
            type="button"
            className="cta-button"
            onClick={() => setPreviewOpen(true)}
            data-testid="mission-plan-preview-open"
          >
            <ClipboardList size={14} strokeWidth={1.6} />
            {t("missions.previewPlan")}
          </button>
          <button
            type="button"
            className="cta-button"
            disabled={loading}
            onClick={() => void refresh()}
          >
            <RefreshCw size={14} strokeWidth={1.6} />
            {t("missions.refresh")}
          </button>
        </div>
      </header>

      {error && (
        <p className="missions-error" role="alert">
          {error}
        </p>
      )}
      {loading && missions.length === 0 && (
        <p className="missions-footnote">{t("missions.loading")}</p>
      )}
      {!loading && missions.length === 0 && !error && !firstMissionGuideDismissed && (
        <FirstMissionGuide onDismiss={dismissFirstMissionGuide} />
      )}
      {!loading && missions.length === 0 && (error || firstMissionGuideDismissed) && (
        <p className="missions-footnote">{t("missions.empty")}</p>
      )}

      {missions.length > 0 && (
        <div className="missions-layout">
          <aside className="missions-list" aria-label={t("missions.title")}>
            {missions.map((mission) => (
              <button
                type="button"
                key={mission.id}
                className={`mission-card ${
                  selectedId === mission.id ? "is-active" : ""
                } is-${mission.status}`}
                onClick={() => void select(mission.id)}
                aria-current={selectedId === mission.id ? "true" : undefined}
              >
                <span className="mission-card-top">
                  <span className={`mission-status is-${mission.status}`}>
                    {t(statusKey(mission.status))}
                  </span>
                  <span className="mission-card-time">
                    {date.format(new Date(mission.updatedAt))}
                  </span>
                </span>
                <strong>{mission.goal}</strong>
                <span className="mission-card-meta">
                  <span>
                    {t("missions.tasksProgress", {
                      done: mission.tasksDone,
                      total: mission.tasksTotal,
                    })}
                  </span>
                  <span>{formatUsd(mission.cost.totalUsd)}</span>
                </span>
                {mission.verificationPassed !== null && (
                  <span className="mission-card-verdict">
                    {t("missions.verdict")} : {mission.verificationPassed ? "PASS" : "FAIL"}
                  </span>
                )}
              </button>
            ))}
          </aside>

          <section className="mission-detail" aria-live="polite">
            {detailLoading && !detail ? (
              <p className="missions-footnote">{t("missions.loading")}</p>
            ) : detail ? (
              <DetailView
                detail={detail}
                onCancel={
                  detail.status === "running" || detail.status === "verifying"
                    ? () => void cancel(detail.id)
                    : undefined
                }
              />
            ) : (
              <p className="missions-footnote">{t("missions.noSelection")}</p>
            )}
          </section>
        </div>
      )}
      {previewOpen && (
        <PlanPreviewDialog
          onClose={() => setPreviewOpen(false)}
          onStarted={(created) => {
            useMissionsStore.setState({ selectedId: created.id, detail: created });
            void load();
          }}
        />
      )}
    </div>
  );
}
