import "../styles/fleet.css";
import { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import {
  Copy,
  Cpu,
  FolderGit2,
  GitBranch,
  GitMerge,
  Plus,
  RefreshCw,
  Rocket,
  Settings2,
  Sparkles,
  Square,
  Terminal,
  Trash2,
  Users,
  X,
} from "lucide-react";
import type {
  AgentInfo,
  AgentRun,
  CustomAgent,
  FleetReplan,
  FleetTask,
  ProviderView,
} from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useFleetStore } from "../store/fleet";
import { useStudioStore } from "../store/studio";
import { useWorkspaceStore } from "../store/workspace";
import { filterSensitiveDiff } from "../lib/diff";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { DotAvatar } from "./DotAvatar";
import { ConfirmDialog } from "./ConfirmDialog";
import { MergeDialog } from "./MergeDialog";
import { AgentGallery } from "./AgentGallery";
import { CustomAgentDialog } from "./CustomAgentDialog";
import { SubagentLaunchDialog } from "./SubagentLaunchDialog";

const EVENT_UPDATE = "fleet://update";
const EVENT_TASK = "fleet://task";
const EVENT_REPLAN = "fleet://replan";

function taskStatusKey(status: string): MessageKey {
  switch (status) {
    case "running":
      return "fleet.taskStatus.running";
    case "done":
      return "fleet.taskStatus.done";
    case "failed":
      return "fleet.taskStatus.failed";
    default:
      return "fleet.taskStatus.pending";
  }
}

/** Fournisseurs utilisateur, pour le sélecteur d'endpoint des agents. */
function useProviders(): ProviderView[] {
  const [providers, setProviders] = useState<ProviderView[]>([]);
  useEffect(() => {
    void invoke<ProviderView[]>("list_providers")
      .then(setProviders)
      .catch(() => setProviders([]));
  }, []);
  return providers;
}

function statusKey(status: string): MessageKey {
  switch (status) {
    case "running":
      return "fleet.status.running";
    case "done":
      return "fleet.status.done";
    case "failed":
      return "fleet.status.failed";
    case "stopped":
      return "fleet.status.stopped";
    default:
      return "fleet.status.queued";
  }
}

export function MissionDialog({ onClose }: { onClose: () => void }) {
  const locale = useAppStore((state) => state.locale);
  const agents = useFleetStore((state) => state.agents);
  const start = useFleetStore((state) => state.start);
  const draft = useFleetStore((state) => state.missionDraft);
  const setDraft = useFleetStore((state) => state.setMissionDraft);
  const selectedProviderId = useChatStore((state) => state.selectedProviderId);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const reliability = useFleetStore((state) => state.reliability);
  const workingDir = useWorkspaceStore((state) => state.workingDir);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const [repo, setRepo] = useState(workingDir ?? "");
  const [task, setTask] = useState(draft);
  const [selected, setSelected] = useState<string[]>([]);
  const [prefilled, setPrefilled] = useState(false);
  const [repoIsGit, setRepoIsGit] = useState<boolean | null>(null);

  // Seuls les agents activés dans la flotte sont proposés à la mission.
  const fleetAgents = useMemo(() => agents.filter((agent) => agent.enabled !== false), [agents]);
  const disabledCount = agents.length - fleetAgents.length;
  const recommended = useMemo(() => {
    const candidates = fleetAgents
      .flatMap((agent) => {
        const stats = reliability[agent.id];
        return agent.installed && stats && stats.runs >= 5 ? [{ agent, stats }] : [];
      })
      .sort(
        (left, right) =>
          right.stats.successRate - left.stats.successRate ||
          left.stats.avgDurationMs - right.stats.avgDurationMs ||
          left.stats.costUsd - right.stats.costUsd,
      );
    return candidates[0] ?? null;
  }, [fleetAgents, reliability]);

  useEffect(() => {
    if (draft) setDraft("");
  }, [draft, setDraft]);

  useEffect(() => {
    if (prefilled || agents.length === 0) return;
    setPrefilled(true);
    void invoke<Record<string, string>>("get_settings")
      .then((settings) => {
        const raw = settings["fleet.defaultAgents"];
        if (!raw) return;
        try {
          const ids = JSON.parse(raw) as string[];
          setSelected(
            ids.filter((id) => fleetAgents.some((agent) => agent.id === id && agent.installed)),
          );
        } catch {
          // réglage invalide : aucune présélection
        }
      })
      .catch(() => undefined);
  }, [agents, fleetAgents, prefilled]);

  // Badge « non-git » : information seule, le choix manuel reste possible.
  useEffect(() => {
    const trimmed = repo.trim();
    if (!trimmed) {
      setRepoIsGit(null);
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(() => {
      void invoke<boolean>("is_git_repo", { path: trimmed })
        .then((value) => {
          if (!cancelled) setRepoIsGit(value);
        })
        .catch(() => {
          if (!cancelled) setRepoIsGit(null);
        });
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [repo]);

  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function browse() {
    try {
      const directory = await open({
        directory: true,
        multiple: false,
        title: t("fleet.chooseRepo"),
      });
      if (typeof directory === "string") setRepo(directory);
    } catch {
      // annulé
    }
  }

  function toggle(id: string) {
    setSelected((current) =>
      current.includes(id) ? current.filter((item) => item !== id) : [...current, id],
    );
  }

  async function launch() {
    if (!repo.trim() || !task.trim() || selected.length === 0 || busy) return;
    setBusy(true);
    setError(null);
    try {
      await start(repo.trim(), task.trim(), selected, {
        providerId: selectedProviderId,
        model: selectedModel,
      });
      onClose();
    } catch (launchError) {
      setError(errorMessage(launchError));
    } finally {
      setBusy(false);
    }
  }

  return (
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
        className="modal modal--mission"
        role="dialog"
        aria-modal="true"
        aria-labelledby="mission-title"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Rocket size={18} strokeWidth={1.5} />
            </span>
            <h2 id="mission-title">{t("fleet.mission")}</h2>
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

        <div className="modal-body mission-body">
          <label className="field">
            <span>
              {t("fleet.repo")}
              {repo.trim() !== "" && repoIsGit === false && (
                <span className="repo-badge">{t("fleet.notGit")}</span>
              )}
            </span>
            <div className="mission-repo">
              <input
                value={repo}
                autoFocus
                placeholder={t("fleet.repoPlaceholder")}
                onChange={(event) => setRepo(event.target.value)}
              />
              <button type="button" className="cta-button" onClick={() => void browse()}>
                <FolderGit2 size={15} strokeWidth={1.5} />
                {t("fleet.browse")}
              </button>
            </div>
            {repo.trim() !== "" && repoIsGit === false && (
              <span className="field-hint">{t("fleet.directHint")}</span>
            )}
          </label>

          <label className="field">
            <span>{t("fleet.task")}</span>
            <textarea
              value={task}
              rows={5}
              maxLength={8000}
              placeholder={t("fleet.taskPlaceholder")}
              onChange={(event) => setTask(event.target.value)}
            />
          </label>

          <div className="field">
            <span>{t("fleet.agents")}</span>
            {recommended && (
              <div className="mission-recommended">
                <button
                  type="button"
                  className={`agent-recommend-chip ${
                    selected.includes(recommended.agent.id) ? "is-selected" : ""
                  }`}
                  aria-pressed={selected.includes(recommended.agent.id)}
                  title={t("fleet.recommendedHint", { runs: recommended.stats.runs })}
                  onClick={() => toggle(recommended.agent.id)}
                >
                  <Sparkles size={12} strokeWidth={1.6} />
                  {t("fleet.recommended", {
                    name: recommended.agent.name,
                    percent: Math.round(recommended.stats.successRate * 100),
                    runs: recommended.stats.runs,
                  })}
                </button>
              </div>
            )}
            <AgentGallery agents={fleetAgents} selected={selected} onToggle={toggle} searchable />
            {disabledCount > 0 && (
              <span className="field-hint">
                {t("fleet.someDisabled", { count: disabledCount })}
              </span>
            )}
            <span className="field-hint">
              {repoIsGit === false ? t("fleet.directInstances") : t("fleet.instances")}
            </span>
          </div>

          {error && (
            <p className="mission-error" role="alert">
              {error}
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
              disabled={!repo.trim() || !task.trim() || selected.length === 0 || busy}
            >
              <Rocket size={15} strokeWidth={1.5} />
              {busy ? t("fleet.launching") : t("fleet.launch")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

function RunCard({
  run,
  onDiff,
  onLog,
  onRefresh,
  onDelete,
}: {
  run: AgentRun;
  onDiff: () => void;
  onLog: () => void;
  onRefresh: () => void;
  onDelete: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const agents = useFleetStore((state) => state.agents);
  const stop = useFleetStore((state) => state.stop);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const agentName = agents.find((agent) => agent.id === run.agent)?.name ?? run.agent;
  const running = run.status === "running" || run.status === "queued";
  const providerName = run.providerName ?? run.providerId;

  return (
    <article className={`run-card run-card--${run.status}`}>
      <header className="run-card-head">
        <DotAvatar seed={run.agent} size={30} name={agentName} />
        <div className="run-card-title">
          <strong>{agentName}</strong>
          <span className={`run-status run-status--${run.status}`}>{t(statusKey(run.status))}</span>
        </div>
      </header>

      <p className="run-task">{run.task}</p>

      <div className="run-meta">
        <span
          className={`run-provider ${providerName ? "" : "run-provider--default"}`}
          title={t("fleet.run.providerTitle")}
        >
          <Cpu size={12} />
          {providerName
            ? `${providerName} · ${run.model ?? t("fleet.run.defaultModel")}`
            : t("fleet.run.defaultProvider")}
        </span>
        <span className="run-branch" title={run.branch}>
          <GitBranch size={12} />
          {run.branch}
        </span>
        {run.mode === "direct" && <span className="run-mode">{t("fleet.modeDirect")}</span>}
        {run.filesChanged > 0 && (
          <span className="run-stats">
            {t("fleet.files", { count: run.filesChanged })}{" "}
            <span className="run-add">+{run.insertions}</span>{" "}
            <span className="run-del">−{run.deletions}</span>
          </span>
        )}
      </div>

      <footer className="run-actions">
        <button type="button" className="text-button" onClick={onDiff} disabled={!run.diff}>
          {t("fleet.diff")}
        </button>
        <button type="button" className="text-button" onClick={onLog} disabled={!run.output}>
          <Terminal size={13} /> {t("fleet.log")}
        </button>
        <button
          type="button"
          className="text-button"
          onClick={onRefresh}
          title={t("fleet.refreshRun")}
        >
          <RefreshCw size={12} /> {t("fleet.refreshRun")}
        </button>
        <span className="run-actions-spacer" />
        {running ? (
          <button type="button" className="text-button run-stop" onClick={() => void stop(run.id)}>
            <Square size={12} /> {t("fleet.stop")}
          </button>
        ) : (
          <button type="button" className="text-button run-delete" onClick={onDelete}>
            <Trash2 size={13} /> {t("fleet.delete")}
          </button>
        )}
      </footer>
    </article>
  );
}

function PanelDialog({
  title,
  content,
  onClose,
}: {
  title: string;
  content: string;
  onClose: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const [copied, setCopied] = useState(false);
  const t = (key: MessageKey) => translate(locale, key);

  async function copy() {
    try {
      await navigator.clipboard.writeText(content);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      setCopied(false);
    }
  }

  return (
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
        className="modal modal--panel"
        role="dialog"
        aria-modal="true"
        aria-labelledby="panel-title"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Terminal size={18} strokeWidth={1.5} />
            </span>
            <h2 id="panel-title">{title}</h2>
          </div>
          <div className="panel-actions">
            <button type="button" className="cta-button" onClick={() => void copy()}>
              <Copy size={14} strokeWidth={1.5} />
              {copied ? t("fleet.copied") : t("fleet.copy")}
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
        <div className="modal-body panel-body">
          <pre>{content}</pre>
        </div>
      </div>
    </div>
  );
}

function AgentManagerDialog({ onClose }: { onClose: () => void }) {
  const locale = useAppStore((state) => state.locale);
  const agents = useFleetStore((state) => state.agents);
  const load = useFleetStore((state) => state.load);
  const setEnabled = useFleetStore((state) => state.setEnabled);
  const setEndpoint = useFleetStore((state) => state.setEndpoint);
  const providers = useProviders();
  const [editing, setEditing] = useState<CustomAgent | null | undefined>(undefined);
  const [editingEndpoint, setEditingEndpoint] = useState<{
    providerId: string | null;
    model: string | null;
  }>({ providerId: null, model: null });
  const [pendingDelete, setPendingDelete] = useState<CustomAgent | null>(null);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  async function edit(agent: AgentInfo) {
    const customs = await invoke<CustomAgent[]>("custom_agents_list").catch(() => []);
    setEditing(customs.find((item) => item.id === agent.id) ?? null);
    setEditingEndpoint({
      providerId: agent.endpointProvider,
      model: agent.endpointModel,
    });
  }

  async function confirmDelete(agent: AgentInfo) {
    const customs = await invoke<CustomAgent[]>("custom_agents_list").catch(() => []);
    setPendingDelete(customs.find((item) => item.id === agent.id) ?? null);
  }

  async function remove() {
    if (!pendingDelete) return;
    await invoke("custom_agent_delete", { id: pendingDelete.id }).catch(() => undefined);
    setPendingDelete(null);
    await load();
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
          className="modal modal--agent-manager"
          role="dialog"
          aria-modal="true"
          aria-labelledby="agent-manager-title"
        >
          <header className="modal-header">
            <div className="modal-title">
              <span className="modal-icon">
                <Users size={18} strokeWidth={1.5} />
              </span>
              <h2 id="agent-manager-title">{t("fleet.manageAgents")}</h2>
            </div>
            <div className="panel-actions">
              <button
                type="button"
                className="cta-button"
                onClick={() => {
                  setEditing(null);
                  setEditingEndpoint({ providerId: null, model: null });
                }}
              >
                <Plus size={14} />
                {t("fleet.addAgent")}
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
          <div className="modal-body agent-manager-body">
            <AgentGallery
              agents={agents}
              onEdit={(agent) => void edit(agent)}
              onDelete={(agent) => void confirmDelete(agent)}
              onEnabledChange={(id, enabled) => void setEnabled(id, enabled)}
              onEndpointChange={(id, providerId, model) => void setEndpoint(id, providerId, model)}
              providers={providers}
              searchable
            />
          </div>
        </div>
      </div>

      {editing !== undefined && (
        <CustomAgentDialog
          initial={editing}
          providers={providers}
          initialProviderId={editingEndpoint.providerId}
          initialModel={editingEndpoint.model}
          onClose={() => setEditing(undefined)}
          onSaved={async () => {
            await load();
            setEditing(undefined);
          }}
          onDelete={(agent) => {
            setEditing(undefined);
            setPendingDelete(agent);
          }}
        />
      )}

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("fleet.deleteAgent")}
        message={t("fleet.deleteAgentMessage", {
          name: pendingDelete?.name ?? "",
        })}
        confirmLabel={t("fleet.deleteAgent")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => void remove()}
      />
    </>
  );
}

export function FleetView() {
  const locale = useAppStore((state) => state.locale);
  const agents = useFleetStore((state) => state.agents);
  const runs = useFleetStore((state) => state.runs);
  const tasks = useFleetStore((state) => state.tasks);
  const replans = useFleetStore((state) => state.replans);
  const loading = useFleetStore((state) => state.loading);
  const error = useFleetStore((state) => state.error);
  const load = useFleetStore((state) => state.load);
  const apply = useFleetStore((state) => state.apply);
  const applyTask = useFleetStore((state) => state.applyTask);
  const applyReplan = useFleetStore((state) => state.applyReplan);
  const retryTask = useFleetStore((state) => state.retryTask);
  const remove = useFleetStore((state) => state.remove);
  const setError = useFleetStore((state) => state.setError);
  const missionOpen = useFleetStore((state) => state.missionOpen);
  const setMissionOpen = useFleetStore((state) => state.setMissionOpen);

  const [panel, setPanel] = useState<{ title: string; content: string } | null>(null);
  const [mergeOpen, setMergeOpen] = useState(false);
  const [pendingDelete, setPendingDelete] = useState<AgentRun | null>(null);
  const [managerOpen, setManagerOpen] = useState(false);
  const [addOpen, setAddOpen] = useState(false);
  const [subagentOpen, setSubagentOpen] = useState(false);
  const providers = useProviders();

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const counts = useMemo(() => {
    const builtin = agents.filter((agent) => agent.kind === "builtin");
    return {
      installed: builtin.filter((agent) => agent.installed).length,
      available: builtin.filter((agent) => !agent.installed).length,
      custom: agents.filter((agent) => agent.kind === "custom").length,
    };
  }, [agents]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    const listener = listen<AgentRun>(EVENT_UPDATE, (event) => apply(event.payload));
    const taskListener = listen<FleetTask>(EVENT_TASK, (event) => applyTask(event.payload));
    const replanListener = listen<FleetReplan>(EVENT_REPLAN, (event) => applyReplan(event.payload));
    return () => {
      void listener.then((unlisten) => unlisten());
      void taskListener.then((unlisten) => unlisten());
      void replanListener.then((unlisten) => unlisten());
    };
  }, [apply, applyTask, applyReplan]);

  const missions = useMemo(() => {
    const grouped = new Map<string, FleetTask[]>();
    for (const task of tasks) {
      const list = grouped.get(task.runId) ?? [];
      list.push(task);
      grouped.set(task.runId, list);
    }
    return Array.from(grouped.entries()).map(([runId, items]) => ({
      runId,
      tasks: items.slice().sort((left, right) => left.position - right.position),
    }));
  }, [tasks]);

  const groups = useMemo(
    () => ({
      active: runs.filter((run) => run.status === "queued" || run.status === "running"),
      done: runs.filter((run) => run.status === "done"),
      failed: runs.filter((run) => run.status === "failed" || run.status === "stopped"),
    }),
    [runs],
  );

  const agentName = (id: string) => agents.find((agent) => agent.id === id)?.name ?? id;

  const refreshRun = async (runId: string) => {
    try {
      const fresh = await invoke<AgentRun | null>("get_agent_run", { runId });
      if (fresh) apply(fresh);
    } catch {
      // silencieux : le prochain événement fleet://update rafraîchira
    }
  };

  return (
    <div className="fleet-view">
      <div className="fleet-column">
        <header className="fleet-header">
          <div>
            <h2 className="fleet-title">
              <Rocket size={20} strokeWidth={1.5} />
              {t("fleet.title")}
            </h2>
            <p className="fleet-subtitle">{t("fleet.subtitle")}</p>
          </div>
          <div className="fleet-header-actions">
            <button
              type="button"
              className="cta-button"
              onClick={() => void load()}
              title={t("fleet.reevaluate")}
            >
              <RefreshCw size={15} strokeWidth={1.5} />
              {t("fleet.reevaluate")}
            </button>
            {groups.done.some((run) => run.mode === "worktree") && (
              <button type="button" className="cta-button" onClick={() => setMergeOpen(true)}>
                <GitMerge size={16} strokeWidth={1.5} />
                {t("fleet.merge")}
              </button>
            )}
            <button
              type="button"
              className="cta-button"
              onClick={() => setManagerOpen(true)}
              title={t("fleet.manageAgents")}
            >
              <Settings2 size={15} strokeWidth={1.5} />
              {t("fleet.manageAgents")}
            </button>
            <button
              type="button"
              className="cta-button"
              onClick={() => setSubagentOpen(true)}
              title={t("subagent.launch")}
            >
              <Users size={15} strokeWidth={1.5} />
              {t("subagent.launch")}
            </button>
            <button type="button" className="cta-button" onClick={() => setAddOpen(true)}>
              <Plus size={15} strokeWidth={1.5} />
              {t("fleet.addAgent")}
            </button>
            <button
              type="button"
              className="cta-button cta-primary"
              onClick={() => setMissionOpen(true)}
              autoFocus
            >
              <Rocket size={16} strokeWidth={1.5} />
              {t("fleet.new")}
            </button>
          </div>
        </header>

        {error && (
          <div className="fleet-error" role="alert">
            <span>{error}</span>
            <button type="button" className="text-button" onClick={() => setError(null)}>
              {t("common.dismiss")}
            </button>
          </div>
        )}

        <div className="fleet-summary">
          <span className="fleet-counts">
            {t("fleet.counts", {
              installed: counts.installed,
              available: counts.available,
              custom: counts.custom,
            })}
          </span>
        </div>

        {missions.length > 0 && (
          <section className="fleet-tasks" aria-label={t("fleet.tasks.title")}>
            <header className="fleet-tasks-head">
              <h3>{t("fleet.tasks.title")}</h3>
            </header>
            {missions.map((mission) => {
              const missionReplans = replans.filter((entry) => entry.runId === mission.runId);
              return (
                <div className="fleet-mission" key={mission.runId}>
                  <header className="fleet-mission-head">
                    <strong>{t("fleet.tasks.mission", { id: mission.runId.slice(0, 8) })}</strong>
                    {missionReplans.length > 0 && (
                      <span className="fleet-replan-badge" title={t("fleet.replannedHint")}>
                        {t("fleet.replanned")}
                      </span>
                    )}
                    <span>{t("fleet.tasks.count", { count: mission.tasks.length })}</span>
                  </header>
                  {missionReplans.length > 0 && (
                    <details className="fleet-replan-history">
                      <summary>{t("fleet.replanHistory")}</summary>
                      {missionReplans.map((replan) => (
                        <div className="fleet-replan-entry" key={replan.id}>
                          <p>
                            {t("fleet.replanFailed", {
                              task: replan.failedTaskId,
                              error: replan.error || "—",
                            })}
                          </p>
                          <p>
                            {t("fleet.replanTasks", {
                              tasks: replan.tasks
                                .map((task) => `${task.taskId} (${agentName(task.agentId)})`)
                                .join(", "),
                            })}
                          </p>
                        </div>
                      ))}
                    </details>
                  )}
                  <div className="fleet-task-graph">
                    {mission.tasks.map((task) => (
                      <article
                        key={`${task.runId}-${task.taskId}`}
                        className={`fleet-task fleet-task--${task.status}`}
                      >
                        <header>
                          <span className="fleet-task-id">{task.taskId}</span>
                          <strong>{agentName(task.agentId)}</strong>
                          <span className={`fleet-task-status is-${task.status}`}>
                            {t(taskStatusKey(task.status))}
                          </span>
                        </header>
                        <p className="fleet-task-prompt">{task.prompt}</p>
                        {task.dependsOn.length > 0 && (
                          <span className="fleet-task-deps">
                            {t("fleet.tasks.dependsOn", {
                              deps: task.dependsOn.join(", "),
                            })}
                          </span>
                        )}
                        {task.resultSummary && (
                          <p className="fleet-task-summary">{task.resultSummary}</p>
                        )}
                        <footer>
                          {task.diff && (
                            <button
                              type="button"
                              className="text-button"
                              onClick={() =>
                                setPanel({
                                  title: t("fleet.tasks.diffTitle", {
                                    task: task.taskId,
                                  }),
                                  content: filterSensitiveDiff(task.diff),
                                })
                              }
                            >
                              {t("fleet.diff")}
                            </button>
                          )}
                          <span className="run-actions-spacer" />
                          {(task.status === "failed" || task.status === "done") && (
                            <button
                              type="button"
                              className="text-button"
                              onClick={() =>
                                void retryTask(task.runId, task.taskId).catch(() => undefined)
                              }
                            >
                              <RefreshCw size={12} /> {t("fleet.tasks.retry")}
                            </button>
                          )}
                        </footer>
                      </article>
                    ))}
                  </div>
                </div>
              );
            })}
          </section>
        )}

        {runs.length === 0 && !loading ? (
          <div className="fleet-empty">
            <DotAvatar seed="fleet" size={96} glow state="happy" name="Fleet" />
            <p>{t("fleet.empty")}</p>
            <span>{t("fleet.emptyHint")}</span>
            <button
              type="button"
              className="cta-button cta-primary"
              onClick={() => setMissionOpen(true)}
            >
              <Plus size={15} strokeWidth={1.5} />
              {t("fleet.new")}
            </button>
          </div>
        ) : (
          <div className="kanban">
            {(
              [
                ["active", t("fleet.active"), groups.active],
                ["done", t("fleet.done"), groups.done],
                ["failed", t("fleet.failed"), groups.failed],
              ] as const
            ).map(([key, label, items]) => (
              <section className="kanban-column" key={key}>
                <header className="kanban-head">
                  <span>{label}</span>
                  <span className="kanban-count">{items.length}</span>
                </header>
                <div className="kanban-cards">
                  {items.map((run) => (
                    <RunCard
                      key={run.id}
                      run={run}
                      onDiff={() => {
                        useStudioStore.getState().openDiff({
                          title: t("fleet.diffTitle", {
                            agent: agentName(run.agent),
                          }),
                          text: filterSensitiveDiff(run.diff),
                          readOnly: true,
                          filePath: null,
                          source: "fleet",
                          staged: false,
                        });
                        useAppStore.getState().setView("studio");
                      }}
                      onLog={() =>
                        setPanel({
                          title: t("fleet.logTitle", {
                            agent: agentName(run.agent),
                          }),
                          content: run.output || t("fleet.noDiff"),
                        })
                      }
                      onRefresh={() => void refreshRun(run.id)}
                      onDelete={() => setPendingDelete(run)}
                    />
                  ))}
                  {items.length === 0 && <p className="kanban-empty">—</p>}
                </div>
              </section>
            ))}
          </div>
        )}
      </div>

      {missionOpen && <MissionDialog onClose={() => setMissionOpen(false)} />}

      {managerOpen && <AgentManagerDialog onClose={() => setManagerOpen(false)} />}

      <SubagentLaunchDialog open={subagentOpen} onClose={() => setSubagentOpen(false)} />

      {addOpen && (
        <CustomAgentDialog
          initial={null}
          providers={providers}
          onClose={() => setAddOpen(false)}
          onSaved={async () => {
            await load();
            setAddOpen(false);
          }}
        />
      )}

      {mergeOpen && (
        <MergeDialog
          runs={groups.done.filter((run) => run.mode === "worktree")}
          onClose={() => {
            setMergeOpen(false);
            void load();
          }}
        />
      )}

      {panel && (
        <PanelDialog title={panel.title} content={panel.content} onClose={() => setPanel(null)} />
      )}

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("fleet.deleteTitle")}
        message={t("fleet.deleteMessage")}
        confirmLabel={t("fleet.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => {
          const target = pendingDelete;
          setPendingDelete(null);
          if (target) void remove(target.id);
        }}
      />
    </div>
  );
}
