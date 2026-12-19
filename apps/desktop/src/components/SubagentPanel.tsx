import { useEffect, useRef, useState } from "react";
import { FolderTree, GitBranch, History, Plus, RefreshCw, Square, Users, X } from "lucide-react";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useStudioStore } from "../store/studio";
import { useSubagentsStore } from "../store/subagents";
import { filterSensitiveDiff } from "../lib/diff";
import { translate, type MessageKey } from "../i18n";
import { SubagentLaunchDialog } from "./SubagentLaunchDialog";
import { SubagentRoleIcon } from "../lib/subagentIcons";
import { DotAvatar } from "./DotAvatar";

/** Vrai si le sous-agent est un bot compagnon (Dot) délégué par le chat. */
function isBotView(view: { templateId: string | null }): boolean {
  return Boolean(view.templateId?.startsWith("bot:"));
}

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
    case "interrupted":
      return "subagent.status.interrupted";
    default:
      return "subagent.status.queued";
  }
}

function canResume(status: string): boolean {
  return status === "interrupted" || status === "failed" || status === "stopped";
}

function shortWorktree(path: string): string {
  const parts = path.split("/").filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

function isActive(status: string): boolean {
  return status === "running" || status === "queued";
}

/**
 * Bandeau des sous-agents : une seule ligne, collée au composer.
 * Le bandeau est strictement limité à la session de chat active : un nouveau
 * chat repart de zéro (aucune mission ni historique hérité des autres
 * conversations). Seules les missions actives (en attente ou en cours) y
 * figurent ; les missions terminées/arrêtées restent accessibles à la demande
 * via le bouton « Terminés (N) » (rapport, diff, reprise) ainsi que dans les
 * cartes de délégation du chat. Le détail d'une mission s'ouvre dans un
 * popover flottant au-dessus du bandeau, sans jamais pousser le chat.
 */
export function SubagentPanel() {
  const locale = useAppStore((state) => state.locale);
  const activeSessionId = useChatStore((state) => state.activeSessionId);
  const views = useSubagentsStore((state) => state.views);
  const cancel = useSubagentsStore((state) => state.cancel);
  const resume = useSubagentsStore((state) => state.resume);
  const [openId, setOpenId] = useState<string | null>(null);
  const [showFinished, setShowFinished] = useState(false);
  const [launchOpen, setLaunchOpen] = useState(false);
  const railRef = useRef<HTMLDivElement | null>(null);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const sessionViews = activeSessionId
    ? views.filter((view) => view.parentSession === activeSessionId)
    : [];
  const activeViews = sessionViews.filter((view) => isActive(view.status));
  const finishedViews = sessionViews.filter((view) => !isActive(view.status));
  const displayedViews = showFinished ? [...activeViews, ...finishedViews] : activeViews;
  const selected = displayedViews.find((view) => view.id === openId) ?? null;

  // Nouveau chat / changement de conversation : remise à zéro de l'état local
  // du bandeau (popover fermé, historique replié).
  useEffect(() => {
    setOpenId(null);
    setShowFinished(false);
  }, [activeSessionId]);

  // Ferme le popover si le sous-agent n'est plus visible dans la session
  // active (terminé masqué, autre session, ou supprimé).
  useEffect(() => {
    if (
      openId &&
      !views.some(
        (view) =>
          view.id === openId &&
          view.parentSession === activeSessionId &&
          (showFinished || isActive(view.status)),
      )
    ) {
      setOpenId(null);
    }
  }, [activeSessionId, openId, showFinished, views]);

  // Ferme le popover au clic extérieur et sur Échap.
  useEffect(() => {
    if (!openId) return;
    function onPointerDown(event: MouseEvent) {
      const target = event.target as Node | null;
      if (railRef.current && target && !railRef.current.contains(target)) {
        setOpenId(null);
      }
    }
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") setOpenId(null);
    }
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [openId]);

  // Aucun sous-agent dans la session active (dont nouveau chat) : le bandeau
  // ne prend aucune place.
  if (sessionViews.length === 0) return null;

  return (
    <div className="subagent-rail" ref={railRef}>
      <div className="subagent-rail-bar">
        <span className="subagent-rail-summary">
          <Users size={13} strokeWidth={1.7} />
          {activeViews.length > 0 && (
            <>
              <span className="subagent-count">{activeViews.length}</span>
              <span
                className="subagent-rail-running"
                title={t("subagent.running", { count: activeViews.length })}
              >
                <span className="subagent-dot is-running" />
                {t("subagent.running", { count: activeViews.length })}
              </span>
            </>
          )}
        </span>

        {displayedViews.length > 0 && (
          <div className="subagent-rail-chips">
            {displayedViews.map((view) => {
              const open = openId === view.id;
              const status = t(statusKey(view.status));
              const roleName = view.templateName ?? view.profileName;
              const budget = `${view.budgetUsed ?? 0}/${view.budgetTotal ?? 0}`;
              const toolLabel = view.activeTool
                ? t("subagent.toolActive", { name: view.activeTool })
                : t("subagent.toolsCount", { count: (view.logs ?? []).length });
              const cost = `$${(view.costUsd ?? 0).toFixed(4)}`;
              return (
                <button
                  key={view.id}
                  type="button"
                  className={`subagent-chip is-${view.status}${open ? " is-open" : ""}`}
                  onClick={() => setOpenId(open ? null : view.id)}
                  aria-expanded={open}
                  aria-label={`${view.task} — ${status}`}
                  title={`${view.task}\n${roleName ?? t("subagent.noRole")} · ${status} · ${t("subagent.budget")} ${budget} · ${toolLabel} · ${cost}\n${shortWorktree(view.worktree)}`}
                >
                  <span className={`subagent-dot is-${view.status}`} />
                  {isBotView(view) ? (
                    <span className="subagent-chip-bot" aria-hidden="true">
                      <DotAvatar
                        seed={view.templateIcon || view.templateName || "bot"}
                        size={14}
                        name={view.templateName ?? "Bot"}
                      />
                    </span>
                  ) : (
                    roleName && (
                      <span className="subagent-chip-role" aria-hidden="true">
                        <SubagentRoleIcon icon={view.templateIcon} size={11} />
                      </span>
                    )
                  )}
                  <span className="subagent-chip-task">
                    {isBotView(view) ? (roleName ?? view.task) : view.task}
                  </span>
                </button>
              );
            })}
          </div>
        )}

        {finishedViews.length > 0 && (
          <button
            type="button"
            className={`subagent-history-toggle${showFinished ? " is-open" : ""}`}
            onClick={() => setShowFinished((value) => !value)}
            aria-expanded={showFinished}
            aria-label={t("subagent.history", { count: finishedViews.length })}
            title={t("subagent.historyTitle")}
          >
            <History size={12} strokeWidth={1.7} />
            {t("subagent.history", { count: finishedViews.length })}
          </button>
        )}

        <button
          type="button"
          className="subagent-rail-launch"
          onClick={() => setLaunchOpen(true)}
          title={t("subagent.launch")}
          aria-label={t("subagent.launch")}
        >
          <Plus size={13} strokeWidth={1.9} />
          <span className="subagent-rail-launch-label">{t("subagent.launchShort")}</span>
        </button>

        {selected && (
          <div className="subagent-popover" role="dialog" aria-label={selected.task}>
            <header className="subagent-popover-head">
              <span className={`subagent-dot is-${selected.status}`} />
              {(selected.templateName ?? selected.profileName) && (
                <span className="subagent-role-badge" title={t("subagent.role")}>
                  {isBotView(selected) ? (
                    <span className="subagent-chip-bot" aria-hidden="true">
                      <DotAvatar
                        seed={selected.templateIcon || selected.templateName || "bot"}
                        size={12}
                        name={selected.templateName ?? "Bot"}
                      />
                    </span>
                  ) : (
                    <SubagentRoleIcon icon={selected.templateIcon} size={11} />
                  )}
                  {selected.templateName ?? selected.profileName}
                </span>
              )}
              <span className={`subagent-status is-${selected.status}`}>
                {t(statusKey(selected.status))}
              </span>
              <span className="subagent-popover-branch" title={selected.worktree}>
                <GitBranch size={11} /> {selected.branch}
              </span>
              <span className="run-actions-spacer" />
              {isActive(selected.status) ? (
                <button
                  type="button"
                  className="text-button subagent-stop"
                  onClick={() => void cancel(selected.id)}
                  title={t("subagent.stop")}
                >
                  <Square size={11} /> {t("subagent.stop")}
                </button>
              ) : canResume(selected.status) ? (
                <button
                  type="button"
                  className="text-button subagent-resume"
                  onClick={() => void resume(selected.id).catch(() => undefined)}
                  title={t("subagent.resume")}
                >
                  <RefreshCw size={11} /> {t("subagent.resume")}
                </button>
              ) : null}
              <button
                type="button"
                className="subagent-popover-close"
                onClick={() => setOpenId(null)}
                title={t("subagent.close")}
                aria-label={t("subagent.close")}
              >
                <X size={12} strokeWidth={1.8} />
              </button>
            </header>

            <p className="subagent-popover-task">{selected.task}</p>

            <div className="subagent-metrics">
              <span
                className={`subagent-metric subagent-budget-${
                  selected.budgetExhausted ? "exhausted" : "used"
                }`}
                title={t("subagent.budgetTitle")}
              >
                {t("subagent.budget")}{" "}
                <strong>
                  {selected.budgetUsed ?? 0}/{selected.budgetTotal ?? 0}
                </strong>
              </span>
              <span className="subagent-metric subagent-cost">
                {t("subagent.cost")} <strong>${(selected.costUsd ?? 0).toFixed(4)}</strong>
              </span>
              <span className="subagent-metric subagent-tools-live">
                {selected.activeTool ? (
                  <>
                    <span className="subagent-dot is-running" />
                    {t("subagent.toolActive", { name: selected.activeTool })}
                  </>
                ) : (
                  t("subagent.toolsCount", {
                    count: (selected.logs ?? []).length,
                  })
                )}
              </span>
              {selected.budgetExhausted && (
                <span className="subagent-metric is-warning">{t("subagent.budgetExhausted")}</span>
              )}
            </div>

            <p className="subagent-branch">
              {selected.filesChanged} fichier(s) (+{selected.insertions} −{selected.deletions}) ·{" "}
              {shortWorktree(selected.worktree)}
            </p>
            {selected.error && <p className="subagent-error">{selected.error}</p>}

            {selected.reasoning && (
              <details open>
                <summary>{t("subagent.reasoning")}</summary>
                <pre>{selected.reasoning}</pre>
              </details>
            )}

            <details open>
              <summary>{t("subagent.logs")}</summary>
              <div className="subagent-logs">
                {selected.logs.map((log, index) => (
                  <div className="subagent-log" key={`${log.name}-${index}`}>
                    <span className="subagent-log-name">{log.name}</span>
                    <span className={`tool-entry-security is-${log.security ?? "safe"}`}>
                      {(log.security ?? "safe").toUpperCase()}
                    </span>
                    <span className={`subagent-log-status is-${log.status}`}>{log.status}</span>
                    <pre>{log.result}</pre>
                  </div>
                ))}
                {selected.logs.length === 0 && (
                  <p className="subagent-empty">{t("subagent.noLogs")}</p>
                )}
              </div>
            </details>

            {(selected.report || selected.output) && (
              <details open>
                <summary>{t("subagent.report")}</summary>
                <pre>{selected.report || selected.output}</pre>
              </details>
            )}

            {selected.diff && (
              <details>
                <summary>{t("subagent.diff")}</summary>
                <p className="subagent-diff-bar">
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => {
                      useStudioStore.getState().openDiff({
                        title: `${t("subagent.diff")} · ${selected.branch}`,
                        text: filterSensitiveDiff(selected.diff ?? ""),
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
                <pre>{filterSensitiveDiff(selected.diff)}</pre>
              </details>
            )}
          </div>
        )}
      </div>

      <SubagentLaunchDialog open={launchOpen} onClose={() => setLaunchOpen(false)} />
    </div>
  );
}
