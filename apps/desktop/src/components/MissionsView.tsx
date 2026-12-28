import "../styles/missions.css";
import { useCallback, useEffect, useRef, useState } from "react";
import type { ChangeEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import {
  ClipboardList,
  Copy,
  Download,
  GitMerge,
  Pencil,
  Play,
  RefreshCw,
  RotateCcw,
  Save,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import type {
  MissionDetail,
  MissionLesson,
  MissionPlanPreview,
  MissionPlanTaskPreview,
  MissionRequest,
  ScheduledMission,
  MissionTemplate,
  MissionTaskView,
} from "@glm/shared";
import { useAppStore } from "../store/app";
import { useMissionsStore } from "../store/missions";
import { useStudioStore } from "../store/studio";
import { useWorkspaceStore } from "../store/workspace";
import { errorMessage, inTauri } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { filterSensitiveDiff, parseUnifiedDiff, sideBySideRows } from "../lib/diff";
import {
  diffPlanTasks,
  parseMissionLibrary,
  parseMissionPlanFile,
  serializeMissionLibrary,
  serializeMissionPlanFile,
  validatePlanTasks,
  type PlanIssue,
  type PlanTaskField,
} from "../lib/missionPlan";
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

function apiRequestStatusKey(status: string): MessageKey {
  switch (status) {
    case "queued":
      return "missions.apiRequestStatus.queued";
    case "accepted":
      return "missions.apiRequestStatus.accepted";
    case "failed":
      return "missions.apiRequestStatus.failed";
    case "canceled":
      return "missions.apiRequestStatus.canceled";
    default:
      return "missions.apiRequestStatus.unknown";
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

function toDateTimeLocal(ms: number): string {
  const date = new Date(ms);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(
    date.getHours(),
  )}:${pad(date.getMinutes())}`;
}

function fromDateTimeLocal(value: string): number | null {
  const timestamp = new Date(value).getTime();
  return Number.isFinite(timestamp) ? timestamp : null;
}

function clonePlanTasks(tasks: MissionPlanTaskPreview[]): MissionPlanTaskPreview[] {
  return tasks.map((task) => ({
    ...task,
    dependsOn: [...task.dependsOn],
    filesScope: [...task.filesScope],
  }));
}

function nextTaskId(tasks: MissionPlanTaskPreview[], base = tasks.length + 1): string {
  const used = new Set(tasks.map((task) => task.id.trim()));
  let index = Math.max(1, base);
  while (used.has(`t${index}`)) index += 1;
  return `t${index}`;
}

function ScheduledMissionRow({
  entry,
  formatDate,
  onCancel,
  onReschedule,
  onOpen,
}: {
  entry: ScheduledMission;
  formatDate: (ms: number) => string;
  onCancel: () => void;
  onReschedule: (runAt: number) => void;
  onOpen: (missionId: string) => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const [when, setWhen] = useState(() => toDateTimeLocal(entry.runAt));
  useEffect(() => {
    setWhen(toDateTimeLocal(entry.runAt));
  }, [entry.runAt]);
  const statusKey = (status: string): MessageKey => {
    switch (status) {
      case "launched":
        return "missions.scheduleStatus.launched";
      case "failed":
        return "missions.scheduleStatus.failed";
      case "canceled":
        return "missions.scheduleStatus.canceled";
      default:
        return "missions.scheduleStatus.pending";
    }
  };
  return (
    <li data-testid={`mission-scheduled-${entry.id}`}>
      <span className={`mission-status is-${entry.status === "launched" ? "done" : entry.status}`}>
        {t(statusKey(entry.status))}
      </span>
      <div className="mission-api-request-main">
        <strong>{entry.goal}</strong>
        <span className="missions-footnote">
          {entry.repo} · {formatDate(entry.runAt)}
        </span>
        {entry.error && <span className="mission-error">{entry.error}</span>}
        {entry.missionId && (
          <button
            type="button"
            className="text-button mission-api-request-open"
            onClick={() => {
              if (entry.missionId) onOpen(entry.missionId);
            }}
            data-testid={`mission-scheduled-open-${entry.id}`}
          >
            {t("missions.apiRequestOpen")} · {entry.missionId}
          </button>
        )}
      </div>
      {entry.status === "pending" && (
        <div className="mission-scheduled-actions">
          <input
            type="datetime-local"
            value={when}
            aria-label={t("missions.scheduleAt")}
            onChange={(event) => setWhen(event.target.value)}
            data-testid={`mission-scheduled-when-${entry.id}`}
          />
          <button
            type="button"
            className="cta-button"
            onClick={() => {
              const timestamp = fromDateTimeLocal(when);
              if (timestamp != null) onReschedule(timestamp);
            }}
            data-testid={`mission-scheduled-reschedule-${entry.id}`}
          >
            {t("missions.reschedule")}
          </button>
          <button
            type="button"
            className="cta-button"
            onClick={onCancel}
            data-testid={`mission-scheduled-cancel-${entry.id}`}
          >
            {t("missions.scheduleCancel")}
          </button>
        </div>
      )}
    </li>
  );
}

function PlanPreviewDialog({
  onClose,
  onStarted,
  onScheduled,
}: {
  onClose: () => void;
  onStarted: (detail: MissionDetail) => void;
  onScheduled?: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const workingDir = useWorkspaceStore((state) => state.workingDir);
  const [goal, setGoal] = useState("");
  const [repo, setRepo] = useState(workingDir ?? "");
  const [acceptance, setAcceptance] = useState("");
  const [verifyCommand, setVerifyCommand] = useState("");
  const [preview, setPreview] = useState<MissionPlanPreview | null>(null);
  const [originalPreview, setOriginalPreview] = useState<MissionPlanPreview | null>(null);
  const [templates, setTemplates] = useState<MissionTemplate[]>([]);
  const [activeTemplateId, setActiveTemplateId] = useState<string | null>(null);
  const [templateName, setTemplateName] = useState("");
  const [tagsInput, setTagsInput] = useState("");
  const [templateSearch, setTemplateSearch] = useState("");
  const [templateTagFilter, setTemplateTagFilter] = useState("all");
  const [templateBusy, setTemplateBusy] = useState(false);
  const [templateNotice, setTemplateNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [critiqueBusy, setCritiqueBusy] = useState(false);
  const [launching, setLaunching] = useState(false);
  const [scheduling, setScheduling] = useState(false);
  const [scheduleAt, setScheduleAt] = useState(() => toDateTimeLocal(Date.now() + 3_600_000));
  const [error, setError] = useState<string | null>(null);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    let cancelled = false;
    void invoke<MissionTemplate[]>("mission_template_list")
      .then((list) => {
        if (!cancelled) setTemplates(Array.isArray(list) ? list : []);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  const planIssues: PlanIssue[] = preview ? validatePlanTasks(preview.tasks) : [];
  const planInvalid = !preview || planIssues.length > 0;
  const planDiff =
    preview && originalPreview ? diffPlanTasks(originalPreview.tasks, preview.tasks) : null;
  const goalChanged = Boolean(originalPreview && originalPreview.goal.trim() !== goal.trim());
  const acceptanceChanged = Boolean(
    originalPreview && originalPreview.acceptance.trim() !== acceptance.trim(),
  );
  const diffEmpty = Boolean(
    planDiff &&
    planDiff.added.length === 0 &&
    planDiff.removed.length === 0 &&
    planDiff.changed.length === 0 &&
    !goalChanged &&
    !acceptanceChanged,
  );
  const templateDate = new Intl.DateTimeFormat(locale === "fr" ? "fr-FR" : "en-US", {
    dateStyle: "short",
    timeStyle: "short",
  });

  function fieldLabel(field: PlanTaskField): MessageKey {
    switch (field) {
      case "agent":
        return "missions.diff.field.agent";
      case "prompt":
        return "missions.diff.field.prompt";
      case "acceptance":
        return "missions.diff.field.acceptance";
      case "depends":
        return "missions.diff.field.depends";
      default:
        return "missions.diff.field.files";
    }
  }
  const needsVerify = Boolean(
    preview &&
    (preview.requiresVerification ||
      preview.tasks.some((task) => task.filesScope.some((entry) => entry.trim()))) &&
    !verifyCommand.trim(),
  );

  function issueLabel(issue: PlanIssue): string {
    switch (issue.kind) {
      case "empty":
        return t("missions.planIssue.empty");
      case "tooMany":
        return t("missions.planIssue.tooMany");
      case "missingId":
        return t("missions.planIssue.missingId", { index: issue.index + 1 });
      case "missingAgent":
        return t("missions.planIssue.missingAgent", { id: issue.id });
      case "missingPrompt":
        return t("missions.planIssue.missingPrompt", { id: issue.id });
      case "duplicateId":
        return t("missions.planIssue.duplicateId", { id: issue.id });
      case "selfDependency":
        return t("missions.planIssue.selfDependency", { id: issue.id });
      case "unknownDependency":
        return t("missions.planIssue.unknownDependency", {
          id: issue.id,
          dependency: issue.dependency,
        });
      default:
        return t("missions.planIssue.cycle");
    }
  }

  function parseTagsInput(value: string): string[] {
    const unique: string[] = [];
    for (const raw of value.split(",")) {
      const tag = raw.trim().slice(0, 32);
      if (!tag) continue;
      if (!unique.some((existing) => existing.toLowerCase() === tag.toLowerCase())) {
        unique.push(tag);
      }
      if (unique.length >= 8) break;
    }
    return unique;
  }

  function updateTask(index: number, patch: Partial<MissionPlanTaskPreview>) {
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
      const fallbackAgent = current.tasks[0]?.agentId ?? "";
      return {
        ...current,
        tasks: [
          ...current.tasks,
          {
            id: nextTaskId(current.tasks),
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

  function duplicateTask(index: number) {
    setPreview((current) => {
      if (!current) return current;
      const source = current.tasks[index];
      if (!source) return current;
      const copy: MissionPlanTaskPreview = {
        ...source,
        id: nextTaskId(current.tasks),
        dependsOn: [...source.dependsOn],
        filesScope: [...source.filesScope],
      };
      const tasks = [...current.tasks];
      tasks.splice(index + 1, 0, copy);
      return { ...current, tasks };
    });
  }

  function resetPlan() {
    if (!originalPreview) return;
    setGoal(originalPreview.goal);
    setAcceptance(originalPreview.acceptance);
    setPreview({
      ...originalPreview,
      tasks: clonePlanTasks(originalPreview.tasks),
      critique: originalPreview.critique ? { ...originalPreview.critique } : null,
    });
    setError(null);
    setTemplateNotice(null);
  }

  async function runPreview() {
    if (!goal.trim() || !repo.trim() || busy) return;
    setBusy(true);
    setError(null);
    setTemplateNotice(null);
    try {
      const result = await invoke<MissionPlanPreview>("mission_plan_preview", {
        goal: goal.trim(),
        repo: repo.trim(),
        acceptance: acceptance.trim() || null,
      });
      setPreview(result);
      setOriginalPreview({
        ...result,
        tasks: clonePlanTasks(result.tasks),
        critique: result.critique ? { ...result.critique } : null,
      });
    } catch (cause) {
      setPreview(null);
      setOriginalPreview(null);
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

  async function saveTemplate() {
    if (!preview || !templateName.trim() || planInvalid || templateBusy) return;
    setTemplateBusy(true);
    setError(null);
    setTemplateNotice(null);
    try {
      const saved = await invoke<MissionTemplate>("mission_template_save", {
        name: templateName.trim(),
        goal: goal.trim(),
        acceptance: acceptance.trim() || null,
        requiresVerification:
          preview.requiresVerification ||
          preview.tasks.some((task) => task.filesScope.some((entry) => entry.trim())),
        tags: parseTagsInput(tagsInput),
        plan: {
          tasks: preview.tasks,
          integrationStrategy: preview.integrationStrategy,
        },
        critique: preview.critique,
      });
      setTemplates((current) => [saved, ...current.filter((item) => item.id !== saved.id)]);
      setActiveTemplateId(saved.id);
      setTemplateName(saved.name);
      setTemplateNotice(t("missions.templateSaved", { name: saved.name }));
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setTemplateBusy(false);
    }
  }

  async function updateTemplate() {
    if (!preview || !activeTemplateId || !templateName.trim() || planInvalid || templateBusy) {
      return;
    }
    setTemplateBusy(true);
    setError(null);
    setTemplateNotice(null);
    try {
      const updated = await invoke<MissionTemplate>("mission_template_update", {
        id: activeTemplateId,
        name: templateName.trim(),
        goal: goal.trim(),
        acceptance: acceptance.trim() || null,
        requiresVerification:
          preview.requiresVerification ||
          preview.tasks.some((task) => task.filesScope.some((entry) => entry.trim())),
        tags: parseTagsInput(tagsInput),
        plan: {
          tasks: preview.tasks,
          integrationStrategy: preview.integrationStrategy,
        },
        critique: preview.critique,
      });
      setTemplates((current) => current.map((item) => (item.id === updated.id ? updated : item)));
      setTemplateNotice(t("missions.templateUpdated", { name: updated.name }));
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setTemplateBusy(false);
    }
  }

  async function duplicateTemplate(template: MissionTemplate) {
    setError(null);
    try {
      const copy = await invoke<MissionTemplate>("mission_template_duplicate", {
        id: template.id,
      });
      setTemplates((current) => [copy, ...current.filter((item) => item.id !== copy.id)]);
      setTemplateNotice(t("missions.templateDuplicated", { name: copy.name }));
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }

  function loadTemplate(template: MissionTemplate) {
    const nextTasks = clonePlanTasks(template.plan.tasks);
    setGoal(template.goal);
    setAcceptance(template.acceptance);
    setPreview({
      goal: template.goal,
      repo,
      acceptance: template.acceptance,
      integrationStrategy: template.plan.integrationStrategy || "séquentiel",
      tasks: nextTasks,
      critique: template.critique,
      requiresVerification: template.requiresVerification,
    });
    setActiveTemplateId(template.id);
    setTemplateName(template.name);
    setTagsInput((template.tags ?? []).join(", "));
    setError(null);
    setTemplateNotice(t("missions.templateLoaded", { name: template.name }));
    void invoke<MissionTemplate>("mission_template_mark_used", { id: template.id })
      .then((updated) => {
        if (updated && typeof updated === "object" && "id" in updated) {
          setTemplates((current) =>
            current.map((item) => (item.id === updated.id ? updated : item)),
          );
        }
      })
      .catch(() => undefined);
  }

  async function launchTemplate(template: MissionTemplate) {
    setError(null);
    if (!repo.trim()) {
      loadTemplate(template);
      setError(t("missions.templateRepoRequired"));
      return;
    }
    const templateNeedsVerify = Boolean(template.requiresVerification && !verifyCommand.trim());
    loadTemplate(template);
    if (templateNeedsVerify) return;
    setLaunching(true);
    try {
      const created = await invoke<MissionDetail>("mission_start_with_plan", {
        goal: template.goal,
        repo: repo.trim(),
        acceptance: template.acceptance.trim() || null,
        verifyCommand: verifyCommand.trim() || null,
        budgetUsd: null,
        plan: {
          tasks: template.plan.tasks,
          integrationStrategy: template.plan.integrationStrategy,
        },
        critique: template.critique,
      });
      onStarted(created);
      onClose();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setLaunching(false);
    }
  }

  function exportLibrary() {
    if (templates.length === 0) return;
    try {
      const content = serializeMissionLibrary(templates);
      if (typeof URL !== "undefined" && typeof URL.createObjectURL === "function") {
        const url = URL.createObjectURL(new Blob([content], { type: "application/json" }));
        const link = document.createElement("a");
        link.href = url;
        link.download = `glm-mission-templates-${Date.now()}.json`;
        document.body.appendChild(link);
        link.click();
        link.remove();
        URL.revokeObjectURL(url);
      } else {
        void navigator.clipboard?.writeText(content);
      }
      setTemplateNotice(t("missions.libraryExported"));
      setError(null);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }

  async function importLibrary(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    if (!file) return;
    setTemplateBusy(true);
    setError(null);
    try {
      const parsed = parseMissionLibrary(await file.text());
      if (!parsed.ok) {
        setError(parsed.error);
        return;
      }
      const imported: MissionTemplate[] = [];
      for (const item of parsed.templates) {
        const saved = await invoke<MissionTemplate>("mission_template_save", {
          name: item.name,
          goal: item.goal,
          acceptance: item.acceptance || null,
          requiresVerification: item.requiresVerification,
          tags: item.tags,
          plan: item.plan,
          critique: item.critique,
        });
        imported.push(saved);
      }
      setTemplates((current) => {
        const importedIds = new Set(imported.map((item) => item.id));
        return [...imported, ...current.filter((item) => !importedIds.has(item.id))];
      });
      setTemplateNotice(t("missions.libraryImported", { count: imported.length }));
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      event.target.value = "";
      setTemplateBusy(false);
    }
  }

  async function deleteTemplate(id: string) {
    setError(null);
    try {
      const removed = await invoke<boolean>("mission_template_delete", { id });
      if (removed !== false) {
        setTemplates((current) => current.filter((item) => item.id !== id));
        if (activeTemplateId === id) {
          setActiveTemplateId(null);
          setTemplateName("");
        }
      }
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }

  function exportPlan() {
    if (!preview) return;
    const content = serializeMissionPlanFile({
      goal,
      acceptance,
      requiresVerification:
        preview.requiresVerification ||
        preview.tasks.some((task) => task.filesScope.some((entry) => entry.trim())),
      plan: { tasks: preview.tasks, integrationStrategy: preview.integrationStrategy },
      critique: preview.critique,
    });
    try {
      if (typeof URL !== "undefined" && typeof URL.createObjectURL === "function") {
        const url = URL.createObjectURL(new Blob([content], { type: "application/json" }));
        const link = document.createElement("a");
        link.href = url;
        link.download = `mission-plan-${Date.now()}.json`;
        document.body.appendChild(link);
        link.click();
        link.remove();
        URL.revokeObjectURL(url);
      }
      setTemplateNotice(t("missions.planExported"));
      setError(null);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }

  async function importPlanFile(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    if (!file) return;
    setError(null);
    try {
      const parsed = parseMissionPlanFile(await file.text());
      if (!parsed.ok) {
        setError(parsed.error);
        return;
      }
      const data = parsed.data;
      const nextGoal = data.goal.trim() || goal;
      setGoal(nextGoal);
      setAcceptance(data.acceptance);
      setPreview({
        goal: nextGoal,
        repo,
        acceptance: data.acceptance,
        integrationStrategy: data.plan.integrationStrategy,
        tasks: clonePlanTasks(data.plan.tasks),
        critique: data.critique,
        requiresVerification: data.requiresVerification,
      });
      setTemplateNotice(t("missions.planImported"));
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      event.target.value = "";
    }
  }

  async function launch() {
    if (!preview || !goal.trim() || !repo.trim() || launching || needsVerify || planInvalid) {
      return;
    }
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

  async function schedule() {
    if (!preview || !goal.trim() || !repo.trim() || scheduling || needsVerify || planInvalid) {
      return;
    }
    const runAt = fromDateTimeLocal(scheduleAt);
    if (runAt == null) {
      setError(t("missions.scheduleInvalidDate"));
      return;
    }
    if (runAt <= Date.now()) {
      setError(t("missions.schedulePastDate"));
      return;
    }
    setScheduling(true);
    setError(null);
    try {
      await invoke<ScheduledMission>("mission_schedule_create", {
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
        runAt,
      });
      setTemplateNotice(t("missions.scheduleCreated"));
      onScheduled?.();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setScheduling(false);
    }
  }

  const allTemplateTags = Array.from(
    new Set(templates.flatMap((template) => template.tags ?? [])),
  ).sort();
  const filteredTemplates = templates.filter((template) => {
    const tags = template.tags ?? [];
    if (templateTagFilter !== "all" && !tags.includes(templateTagFilter)) return false;
    const needle = templateSearch.trim().toLowerCase();
    if (!needle) return true;
    return (
      template.name.toLowerCase().includes(needle) ||
      template.goal.toLowerCase().includes(needle) ||
      tags.some((tag) => tag.toLowerCase().includes(needle))
    );
  });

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
            <label className="field mission-schedule-field">
              <span className="sr-only">{t("missions.scheduleAt")}</span>
              <input
                type="datetime-local"
                value={scheduleAt}
                onChange={(event) => setScheduleAt(event.target.value)}
                aria-label={t("missions.scheduleAt")}
                data-testid="plan-preview-schedule-at"
              />
            </label>
            <button
              type="button"
              className="cta-button"
              disabled={scheduling || !preview || needsVerify || planInvalid}
              onClick={() => void schedule()}
              data-testid="plan-preview-schedule"
            >
              {scheduling ? t("missions.scheduling") : t("missions.schedule")}
            </button>
          </div>
          {preview && (
            <div className="mission-plan-preview-toolbar">
              <button
                type="button"
                className="cta-button"
                disabled={!originalPreview}
                onClick={resetPlan}
                data-testid="plan-preview-reset"
              >
                <RotateCcw size={13} strokeWidth={1.6} />
                {t("missions.previewReset")}
              </button>
              <button
                type="button"
                className="cta-button"
                onClick={exportPlan}
                data-testid="plan-preview-export"
              >
                <Download size={13} strokeWidth={1.6} />
                {t("missions.previewExport")}
              </button>
              <label className="cta-button plan-preview-import">
                <Upload size={13} strokeWidth={1.6} />
                {t("missions.previewImport")}
                <input
                  type="file"
                  accept="application/json,.json"
                  onChange={(event) => void importPlanFile(event)}
                  data-testid="plan-preview-import"
                />
              </label>
            </div>
          )}
          <div className="mission-plan-preview-templates" data-testid="plan-preview-templates">
            <div className="mission-plan-preview-actions">
              <input
                value={templateName}
                onChange={(event) => setTemplateName(event.target.value)}
                placeholder={t("missions.templateName")}
                aria-label={t("missions.templateName")}
                data-testid="plan-preview-template-name"
              />
              <input
                value={tagsInput}
                onChange={(event) => setTagsInput(event.target.value)}
                placeholder={t("missions.templateTagsPlaceholder")}
                aria-label={t("missions.templateTags")}
                data-testid="plan-preview-template-tags"
              />
              <button
                type="button"
                className="cta-button"
                disabled={!preview || planInvalid || templateBusy || !templateName.trim()}
                onClick={() => void saveTemplate()}
                data-testid="plan-preview-template-save"
              >
                <Save size={13} strokeWidth={1.6} />
                {t("missions.templateSave")}
              </button>
              {activeTemplateId && (
                <button
                  type="button"
                  className="cta-button"
                  disabled={!preview || planInvalid || templateBusy || !templateName.trim()}
                  onClick={() => void updateTemplate()}
                  data-testid="plan-preview-template-update"
                >
                  <Save size={13} strokeWidth={1.6} />
                  {t("missions.templateUpdate")}
                </button>
              )}
            </div>
            {templateNotice && (
              <p
                className="missions-footnote"
                role="status"
                data-testid="plan-preview-template-notice"
              >
                {templateNotice}
              </p>
            )}
            <div className="mission-plan-preview-actions">
              <button
                type="button"
                className="cta-button"
                disabled={templateBusy || templates.length === 0}
                onClick={exportLibrary}
                data-testid="template-library-export"
              >
                <Download size={13} strokeWidth={1.6} />
                {t("missions.libraryExport")}
              </button>
              <label className="cta-button plan-preview-import">
                <Upload size={13} strokeWidth={1.6} />
                {t("missions.libraryImport")}
                <input
                  type="file"
                  accept="application/json,.json"
                  onChange={(event) => void importLibrary(event)}
                  data-testid="template-library-import"
                />
              </label>
            </div>
            {templates.length > 0 && (
              <div className="mission-plan-preview-actions">
                <input
                  value={templateSearch}
                  onChange={(event) => setTemplateSearch(event.target.value)}
                  placeholder={t("missions.templateSearch")}
                  aria-label={t("missions.templateSearch")}
                  data-testid="template-search"
                />
                <select
                  value={templateTagFilter}
                  aria-label={t("missions.templateTagFilter")}
                  onChange={(event) => setTemplateTagFilter(event.target.value)}
                  data-testid="template-tag-filter"
                >
                  <option value="all">{t("missions.templateAllTags")}</option>
                  {allTemplateTags.map((tag) => (
                    <option key={tag} value={tag}>
                      {tag}
                    </option>
                  ))}
                </select>
              </div>
            )}
            {templates.length > 0 && (
              <ul className="mission-plan-preview-template-list">
                {filteredTemplates.map((template) => (
                  <li key={template.id} data-testid={`mission-template-${template.id}`}>
                    <div>
                      <strong>{template.name}</strong>
                      <span className="missions-footnote">{template.goal}</span>
                      {(template.tags ?? []).length > 0 && (
                        <span className="mission-template-tags">
                          {(template.tags ?? []).map((tag) => (
                            <span className="mission-template-tag" key={tag}>
                              {tag}
                            </span>
                          ))}
                        </span>
                      )}
                      {template.usageCount > 0 && (
                        <span
                          className="missions-footnote"
                          data-testid={`template-usage-${template.id}`}
                        >
                          {t("missions.templateUsage", {
                            count: template.usageCount,
                            date: template.lastUsedAt
                              ? templateDate.format(new Date(template.lastUsedAt))
                              : "—",
                          })}
                        </span>
                      )}
                    </div>
                    <button
                      type="button"
                      className="icon-button"
                      aria-label={t("missions.templateLaunch")}
                      title={t("missions.templateLaunch")}
                      disabled={launching || templateBusy}
                      onClick={() => void launchTemplate(template)}
                      data-testid={`template-launch-${template.id}`}
                    >
                      <Play size={13} strokeWidth={1.6} />
                    </button>
                    <button
                      type="button"
                      className="cta-button"
                      onClick={() => loadTemplate(template)}
                      data-testid={`template-load-${template.id}`}
                    >
                      {t("missions.templateLoad")}
                    </button>
                    <button
                      type="button"
                      className="icon-button"
                      aria-label={t("missions.templateDuplicated", { name: template.name })}
                      title={t("missions.templateDuplicated", { name: template.name })}
                      onClick={() => void duplicateTemplate(template)}
                      data-testid={`template-duplicate-${template.id}`}
                    >
                      <Copy size={13} strokeWidth={1.6} />
                    </button>
                    <button
                      type="button"
                      className="icon-button"
                      aria-label={t("missions.templateDelete")}
                      title={t("missions.templateDelete")}
                      onClick={() => void deleteTemplate(template.id)}
                      data-testid={`template-delete-${template.id}`}
                    >
                      <Trash2 size={13} strokeWidth={1.6} />
                    </button>
                  </li>
                ))}
              </ul>
            )}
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
              {t("missions.previewPlanInvalid")}{" "}
              {planIssues.slice(0, 3).map(issueLabel).join(" · ")}
            </p>
          )}
          {preview && (
            <div className="mission-plan-preview-result" data-testid="plan-preview-result">
              {originalPreview && planDiff && (
                <div className="mission-plan-preview-diff" data-testid="plan-preview-diff">
                  <h4>{t("missions.previewDiff")}</h4>
                  {diffEmpty ? (
                    <p className="missions-footnote">{t("missions.previewNoDiff")}</p>
                  ) : (
                    <ul>
                      {goalChanged && <li>{t("missions.diffGoal")}</li>}
                      {acceptanceChanged && <li>{t("missions.diffAcceptance")}</li>}
                      {planDiff.added.map((task) => (
                        <li key={`added-${task.id}`} data-testid={`plan-diff-added-${task.id}`}>
                          {t("missions.diffAdded", { id: task.id })}
                        </li>
                      ))}
                      {planDiff.removed.map((task) => (
                        <li key={`removed-${task.id}`} data-testid={`plan-diff-removed-${task.id}`}>
                          {t("missions.diffRemoved", { id: task.id })}
                        </li>
                      ))}
                      {planDiff.changed.map((change) => (
                        <li
                          key={`changed-${change.id}`}
                          data-testid={`plan-diff-changed-${change.id}`}
                        >
                          {t("missions.diffChanged", {
                            id: change.id,
                            fields: change.fields.map((field) => t(fieldLabel(field))).join(", "),
                          })}
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              )}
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
                        aria-label={t("missions.previewDuplicateTask")}
                        title={t("missions.previewDuplicateTask")}
                        onClick={() => duplicateTask(index)}
                        data-testid={`plan-preview-duplicate-${task.id}`}
                      >
                        <Copy size={12} />
                      </button>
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
                    <label className="field">
                      <span>{t("missions.previewTaskFiles")}</span>
                      <input
                        value={task.filesScope.join(", ")}
                        onChange={(event) =>
                          updateTask(index, {
                            filesScope: event.target.value
                              .split(",")
                              .map((value) => value.trim())
                              .filter(Boolean),
                          })
                        }
                        placeholder="src/lib.rs, README.md"
                        data-testid={`plan-preview-files-${task.id}`}
                      />
                    </label>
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
  const requestPanelRef = useRef<HTMLElement | null>(null);
  const [requests, setRequests] = useState<MissionRequest[]>([]);
  const [requestsLoading, setRequestsLoading] = useState(false);
  const [requestError, setRequestError] = useState<string | null>(null);
  const [requestNotice, setRequestNotice] = useState<string | null>(null);
  const [requestStatusFilter, setRequestStatusFilter] = useState("all");
  const [scheduled, setScheduled] = useState<ScheduledMission[]>([]);
  const [scheduledLoading, setScheduledLoading] = useState(false);
  const [scheduledError, setScheduledError] = useState<string | null>(null);
  const [scheduledNotice, setScheduledNotice] = useState<string | null>(null);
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

  const refreshRequests = useCallback(async () => {
    setRequestsLoading(true);
    try {
      const list = await invoke<MissionRequest[]>("mission_requests_list", {
        status: requestStatusFilter === "all" ? null : requestStatusFilter,
        limit: 20,
      });
      setRequests(Array.isArray(list) ? list : []);
      setRequestError(null);
    } catch (cause) {
      setRequestError(errorMessage(cause));
    } finally {
      setRequestsLoading(false);
    }
  }, [requestStatusFilter]);

  useEffect(() => {
    void refreshRequests();
    const timer = window.setInterval(() => void refreshRequests(), 8000);
    return () => window.clearInterval(timer);
  }, [refreshRequests]);

  const refreshScheduled = useCallback(async () => {
    setScheduledLoading(true);
    try {
      const list = await invoke<ScheduledMission[]>("mission_schedule_list");
      setScheduled(Array.isArray(list) ? list : []);
      setScheduledError(null);
    } catch (cause) {
      setScheduledError(errorMessage(cause));
    } finally {
      setScheduledLoading(false);
    }
  }, []);

  useEffect(() => {
    void refreshScheduled();
    const timer = window.setInterval(() => void refreshScheduled(), 20_000);
    return () => window.clearInterval(timer);
  }, [refreshScheduled]);

  async function cancelScheduled(id: string) {
    setScheduledError(null);
    setScheduledNotice(null);
    try {
      await invoke<ScheduledMission>("mission_schedule_cancel", { id });
      setScheduledNotice(t("missions.scheduleCanceled"));
      await refreshScheduled();
    } catch (cause) {
      setScheduledError(errorMessage(cause));
    }
  }

  async function rescheduleScheduled(id: string, runAt: number) {
    setScheduledError(null);
    setScheduledNotice(null);
    try {
      await invoke<ScheduledMission>("mission_schedule_reschedule", { id, runAt });
      setScheduledNotice(t("missions.scheduleRescheduled"));
      await refreshScheduled();
    } catch (cause) {
      setScheduledError(errorMessage(cause));
    }
  }

  async function cancelRequest(id: string) {
    setRequestError(null);
    setRequestNotice(null);
    try {
      await invoke<MissionRequest>("mission_request_cancel", { id });
      setRequestNotice(t("missions.apiRequestCanceled"));
      await refreshRequests();
    } catch (cause) {
      setRequestError(errorMessage(cause));
    }
  }

  async function retryRequest(id: string) {
    setRequestError(null);
    setRequestNotice(null);
    try {
      await invoke<MissionRequest>("mission_request_retry", { id });
      setRequestNotice(t("missions.apiRequestRetried"));
      await refreshRequests();
    } catch (cause) {
      setRequestError(errorMessage(cause));
    }
  }

  useEffect(() => {
    function onOpenPlanPreview() {
      setPreviewOpen(true);
    }
    window.addEventListener("glm:open-mission-plan-preview", onOpenPlanPreview);
    return () => window.removeEventListener("glm:open-mission-plan-preview", onOpenPlanPreview);
  }, []);

  useEffect(() => {
    function onOpenRequests() {
      requestPanelRef.current?.scrollIntoView?.({ behavior: "smooth", block: "start" });
    }
    window.addEventListener("glm:open-mission-requests", onOpenRequests);
    return () => window.removeEventListener("glm:open-mission-requests", onOpenRequests);
  }, []);

  useEffect(() => {
    if (!inTauri()) return;
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    void listen("mission://update", () => {
      if (!cancelled) {
        void refresh();
        void refreshRequests();
      }
    }).then((dispose) => {
      if (cancelled) dispose();
      else unlisten = dispose;
    });
    let scheduledListener: (() => void) | undefined;
    void listen("mission://scheduled", () => {
      if (!cancelled) void refreshScheduled();
    }).then((dispose) => {
      if (cancelled) dispose();
      else scheduledListener = dispose;
    });
    return () => {
      cancelled = true;
      unlisten?.();
      scheduledListener?.();
    };
  }, [refresh, refreshRequests, refreshScheduled]);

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

      <section className="mission-api-requests mission-scheduled" data-testid="mission-scheduled">
        <div className="data-subhead">
          <h3>{t("missions.scheduledTitle")}</h3>
          <button
            type="button"
            className="cta-button"
            disabled={scheduledLoading}
            onClick={() => void refreshScheduled()}
            data-testid="mission-scheduled-refresh"
          >
            <RefreshCw
              size={13}
              strokeWidth={1.5}
              className={scheduledLoading ? "spin" : undefined}
            />
            {t("missions.refresh")}
          </button>
        </div>
        <p className="missions-footnote">{t("missions.scheduledHint")}</p>
        {scheduledError && (
          <p className="missions-error" role="alert">
            {scheduledError}
          </p>
        )}
        {scheduledNotice && (
          <p className="missions-footnote" role="status">
            {scheduledNotice}
          </p>
        )}
        {scheduled.length === 0 ? (
          <p className="missions-footnote">{t("missions.scheduledEmpty")}</p>
        ) : (
          <ul className="mission-api-request-list mission-scheduled-list">
            {scheduled.map((entry) => (
              <ScheduledMissionRow
                key={entry.id}
                entry={entry}
                formatDate={(ms) => date.format(new Date(ms))}
                onCancel={() => void cancelScheduled(entry.id)}
                onReschedule={(runAt) => void rescheduleScheduled(entry.id, runAt)}
                onOpen={(missionId) => void select(missionId)}
              />
            ))}
          </ul>
        )}
      </section>

      <section
        className="mission-api-requests"
        data-testid="mission-api-requests"
        ref={requestPanelRef}
      >
        <div className="data-subhead">
          <h3>{t("missions.apiRequestsTitle")}</h3>
          <div className="mission-api-requests-actions">
            <label className="field mission-api-request-filter">
              <span className="sr-only">{t("missions.apiRequestStatusFilter")}</span>
              <select
                value={requestStatusFilter}
                aria-label={t("missions.apiRequestStatusFilter")}
                onChange={(event) => setRequestStatusFilter(event.target.value)}
                data-testid="mission-api-status-filter"
              >
                <option value="all">{t("missions.apiRequestAll")}</option>
                <option value="queued">{t("missions.apiRequestStatus.queued")}</option>
                <option value="accepted">{t("missions.apiRequestStatus.accepted")}</option>
                <option value="failed">{t("missions.apiRequestStatus.failed")}</option>
                <option value="canceled">{t("missions.apiRequestStatus.canceled")}</option>
              </select>
            </label>
            <button
              type="button"
              className="cta-button"
              disabled={requestsLoading}
              onClick={() => void refreshRequests()}
              data-testid="mission-api-requests-refresh"
            >
              <RefreshCw
                size={13}
                strokeWidth={1.5}
                className={requestsLoading ? "spin" : undefined}
              />
              {t("missions.refresh")}
            </button>
          </div>
        </div>
        <p className="missions-footnote">{t("missions.apiRequestsHint")}</p>
        {requestError && (
          <p className="missions-error" role="alert">
            {requestError}
          </p>
        )}
        {requestNotice && (
          <p className="missions-footnote" role="status">
            {requestNotice}
          </p>
        )}
        {requests.length === 0 ? (
          <p className="missions-footnote">{t("missions.apiRequestsEmpty")}</p>
        ) : (
          <ul className="mission-api-request-list">
            {requests.map((request) => (
              <li key={request.id} data-testid={`mission-api-request-${request.id}`}>
                <span className={`mission-status is-${request.status}`}>
                  {t(apiRequestStatusKey(request.status))}
                </span>
                <div className="mission-api-request-main">
                  <strong>{request.goal}</strong>
                  <span className="missions-footnote">
                    {request.repo} · {date.format(new Date(request.createdAt))}
                  </span>
                  {request.error && <span className="mission-error">{request.error}</span>}
                  {request.missionId && (
                    <button
                      type="button"
                      className="text-button mission-api-request-open"
                      onClick={() => {
                        if (request.missionId) void select(request.missionId);
                      }}
                      data-testid={`mission-api-open-${request.id}`}
                    >
                      {t("missions.apiRequestOpen")} · {request.missionId}
                    </button>
                  )}
                </div>
                {request.status === "queued" && (
                  <button
                    type="button"
                    className="cta-button"
                    onClick={() => void cancelRequest(request.id)}
                    data-testid={`mission-api-cancel-${request.id}`}
                  >
                    {t("missions.apiRequestCancel")}
                  </button>
                )}
                {(request.status === "failed" || request.status === "canceled") && (
                  <button
                    type="button"
                    className="cta-button"
                    onClick={() => void retryRequest(request.id)}
                    data-testid={`mission-api-retry-${request.id}`}
                  >
                    {t("missions.apiRequestRetry")}
                  </button>
                )}
              </li>
            ))}
          </ul>
        )}
      </section>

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
          onScheduled={() => void refreshScheduled()}
          onStarted={(created) => {
            useMissionsStore.setState({ selectedId: created.id, detail: created });
            void load();
          }}
        />
      )}
    </div>
  );
}
