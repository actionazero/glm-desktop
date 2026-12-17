import { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, Check, Copy, GitMerge, LoaderCircle, X } from "lucide-react";
import type { AgentRun, MergeProposal, MergeResult } from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

type Step = "select" | "review" | "result";

export function MergeDialog({ runs, onClose }: { runs: AgentRun[]; onClose: () => void }) {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const repos = useMemo(() => {
    const map = new Map<string, AgentRun[]>();
    for (const run of runs) {
      map.set(run.repo, [...(map.get(run.repo) ?? []), run]);
    }
    return [...map.entries()];
  }, [runs]);

  const [repo, setRepo] = useState(repos[0]?.[0] ?? "");
  const [selected, setSelected] = useState<string[]>(repos[0]?.[1].map((run) => run.id) ?? []);
  const [step, setStep] = useState<Step>("select");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [proposal, setProposal] = useState<MergeProposal | null>(null);
  const [result, setResult] = useState<MergeResult | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [copied, setCopied] = useState(false);

  const repoRuns = repos.find(([path]) => path === repo)?.[1] ?? [];
  const agentsById = (id: string) => id;

  function chooseRepo(path: string) {
    setRepo(path);
    const found = repos.find(([candidate]) => candidate === path)?.[1] ?? [];
    setSelected(found.map((run) => run.id));
  }

  function toggle(runId: string) {
    setSelected((current) =>
      current.includes(runId) ? current.filter((id) => id !== runId) : [...current, runId],
    );
  }

  async function propose() {
    if (selected.length === 0 || busy) return;
    setBusy(true);
    setError(null);
    try {
      const response = await invoke<MergeProposal>("propose_fleet_merge", {
        runIds: selected,
      });
      setProposal(response);
      setStep("review");
    } catch (proposeError) {
      setError(errorMessage(proposeError));
    } finally {
      setBusy(false);
    }
  }

  async function applyMerge() {
    if (!proposal || busy) return;
    setConfirming(false);
    setBusy(true);
    setError(null);
    try {
      const response = await invoke<MergeResult>("apply_fleet_merge", {
        branch: proposal.branch,
        runIds: selected,
      });
      setResult(response);
      setStep("result");
    } catch (applyError) {
      setError(errorMessage(applyError));
    } finally {
      setBusy(false);
    }
  }

  async function cleanup() {
    if (!proposal) return;
    try {
      await invoke("cleanup_fleet_merge", {
        repo,
        worktree: proposal.worktree,
      });
    } catch {
      // nettoyage best-effort
    }
    onClose();
  }

  async function copyReport() {
    if (!result) return;
    try {
      await navigator.clipboard.writeText(result.report);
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
        className="modal modal--merge"
        role="dialog"
        aria-modal="true"
        aria-labelledby="merge-title"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <GitMerge size={18} strokeWidth={1.5} />
            </span>
            <h2 id="merge-title">{t("merge.title")}</h2>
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

        <div className="modal-body merge-body">
          {error && (
            <p className="tool-error" role="alert">
              {error}
            </p>
          )}

          {step === "select" && (
            <>
              <p className="merge-intro">{t("merge.selectHint")}</p>
              {repos.map(([path, items]) => (
                <label className="merge-repo" key={path}>
                  <input
                    type="radio"
                    name="merge-repo"
                    checked={repo === path}
                    onChange={() => chooseRepo(path)}
                  />
                  <span className="merge-repo-path">{path}</span>
                  <span className="merge-repo-count">
                    {t("merge.runsCount", { count: items.length })}
                  </span>
                </label>
              ))}
              <div className="merge-runs">
                {repoRuns.map((run) => (
                  <label className="merge-run" key={run.id}>
                    <input
                      type="checkbox"
                      checked={selected.includes(run.id)}
                      onChange={() => toggle(run.id)}
                    />
                    <span className="merge-run-agent">{agentsById(run.agent)}</span>
                    <span className="merge-run-branch" title={run.branch}>
                      {run.branch}
                    </span>
                    <span className="merge-run-stats">
                      +{run.insertions} / −{run.deletions}
                    </span>
                  </label>
                ))}
              </div>
              <div className="modal-actions">
                <button
                  type="button"
                  className="cta-button cta-primary"
                  onClick={() => void propose()}
                  disabled={selected.length === 0 || busy}
                >
                  {busy ? (
                    <LoaderCircle size={15} className="spin" />
                  ) : (
                    <GitMerge size={15} strokeWidth={1.5} />
                  )}
                  {t("merge.propose")}
                </button>
              </div>
            </>
          )}

          {step === "review" && proposal && (
            <>
              <dl className="merge-summary">
                <div>
                  <dt>{t("merge.branch")}</dt>
                  <dd>
                    <code>{proposal.branch}</code>
                  </dd>
                </div>
                <div>
                  <dt>{t("merge.worktree")}</dt>
                  <dd>
                    <code>{proposal.worktree}</code>
                  </dd>
                </div>
                <div>
                  <dt>{t("merge.files")}</dt>
                  <dd>{proposal.files.length}</dd>
                </div>
              </dl>

              {proposal.conflicts.length > 0 && (
                <div className="merge-conflicts" role="alert">
                  <p>
                    <AlertTriangle size={15} strokeWidth={1.6} />
                    {t("merge.conflicts", {
                      count: proposal.conflicts.length,
                    })}
                  </p>
                  {proposal.conflicts.map((conflict) => (
                    <div className="merge-conflict" key={conflict.runId}>
                      <strong>{conflict.runId}</strong>
                      <span>{conflict.files.join(", ") || conflict.message}</span>
                    </div>
                  ))}
                  <p className="merge-hint">{t("merge.conflictsHint")}</p>
                </div>
              )}

              {proposal.tests && (
                <details
                  className={`merge-tests ${proposal.tests.success ? "is-ok" : "is-fail"}`}
                  open={!proposal.tests.success}
                >
                  <summary>
                    {proposal.tests.success ? (
                      <Check size={14} strokeWidth={2} />
                    ) : (
                      <AlertTriangle size={14} strokeWidth={1.6} />
                    )}
                    {t("merge.tests", {
                      command: proposal.tests.command,
                      duration: proposal.tests.durationMs,
                    })}
                  </summary>
                  <pre>{proposal.tests.output || "—"}</pre>
                </details>
              )}

              {proposal.review && (
                <details className="merge-review">
                  <summary>
                    {t("merge.review.title")}
                    {proposal.review.findings.length > 0
                      ? ` · ${t("merge.review.count", {
                          count: proposal.review.findings.length,
                        })}`
                      : ""}
                  </summary>
                  {proposal.review.error ? (
                    <p className="merge-review-error">
                      {t("merge.review.error", { error: proposal.review.error })}
                    </p>
                  ) : proposal.review.findings.length === 0 ? (
                    <p className="merge-review-empty">{t("merge.review.none")}</p>
                  ) : (
                    <ul className="merge-review-findings">
                      {proposal.review.findings.map((finding, index) => (
                        <li
                          key={`${finding.file}-${finding.line ?? 0}-${index}`}
                          className={`is-${finding.severity}`}
                        >
                          <span className="merge-review-severity">
                            {finding.severity === "blocking"
                              ? t("merge.review.blocking")
                              : t("merge.review.nonBlocking")}
                          </span>
                          <code>
                            {finding.file}
                            {finding.line != null ? `:${finding.line}` : ""}
                          </code>
                          <p>{finding.justification}</p>
                        </li>
                      ))}
                    </ul>
                  )}
                  <p className="merge-hint">{t("merge.review.failOpen")}</p>
                </details>
              )}

              <details className="merge-diff">
                <summary>{t("merge.diff")}</summary>
                <pre>{proposal.diff || "—"}</pre>
              </details>

              <div className="modal-actions">
                <button type="button" className="cta-button" onClick={() => void cleanup()}>
                  {t("merge.discard")}
                </button>
                <button
                  type="button"
                  className="cta-button cta-primary"
                  onClick={() => setConfirming(true)}
                  disabled={busy || proposal.conflicts.length > 0}
                >
                  {busy ? (
                    <LoaderCircle size={15} className="spin" />
                  ) : (
                    <GitMerge size={15} strokeWidth={1.5} />
                  )}
                  {t("merge.apply")}
                </button>
              </div>
            </>
          )}

          {step === "result" && result && (
            <>
              <p className="merge-success">
                <Check size={16} strokeWidth={2} />
                {t("merge.applied", { branch: result.branch })}
              </p>
              <pre className="merge-report">{result.report}</pre>
              <div className="modal-actions">
                <button type="button" className="cta-button" onClick={() => void copyReport()}>
                  <Copy size={14} strokeWidth={1.5} />
                  {copied ? t("fleet.copied") : t("merge.copyReport")}
                </button>
                <button
                  type="button"
                  className="cta-button cta-primary"
                  onClick={() => void cleanup()}
                >
                  {t("merge.done")}
                </button>
              </div>
            </>
          )}
        </div>
      </div>

      <ConfirmDialog
        open={confirming}
        title={t("merge.confirmTitle")}
        message={t("merge.confirmMessage")}
        confirmLabel={t("merge.apply")}
        onCancel={() => setConfirming(false)}
        onConfirm={() => void applyMerge()}
      />
    </div>
  );
}
