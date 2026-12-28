import { useEffect, useState } from "react";
import {
  Archive,
  ArrowDownToLine,
  ArrowUpFromLine,
  Eye,
  GitBranch,
  GitCommitHorizontal,
  History,
  Loader2,
  Minus,
  Plus,
  RefreshCw,
  ScrollText,
  UserRound,
  X,
} from "lucide-react";
import type { GitFileStatus } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useStudioStore } from "../store/studio";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

function statusLabel(file: GitFileStatus): string {
  if (file.untracked) return "??";
  return `${file.index}${file.worktree}`.trim() || "M";
}

/** Panneau Git en lecture seule, avec actions d'écriture confirmées. */
export function GitPanel({
  onStashPush,
  onStashPop,
}: {
  onStashPush: (message: string) => void;
  onStashPop: (index: number) => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const root = useStudioStore((state) => state.root);
  const gitAvailable = useStudioStore((state) => state.gitAvailable);
  const gitLoading = useStudioStore((state) => state.gitLoading);
  const status = useStudioStore((state) => state.gitStatus);
  const log = useStudioStore((state) => state.gitLog);
  const branches = useStudioStore((state) => state.gitBranches);
  const stash = useStudioStore((state) => state.gitStash);
  const refresh = useStudioStore((state) => state.refreshGit);
  const openDiff = useStudioStore((state) => state.openWorktreeDiff);
  const selectFile = useStudioStore((state) => state.selectFile);
  const loadBlame = useStudioStore((state) => state.loadBlame);
  const blame = useStudioStore((state) => state.blame);
  const clearBlame = useStudioStore((state) => state.clearBlame);
  const blameLoading = useStudioStore((state) => state.blameLoading);
  const gitFocus = useStudioStore((state) => state.gitFocus);
  const stagePaths = useStudioStore((state) => state.stagePaths);
  const unstagePaths = useStudioStore((state) => state.unstagePaths);
  const previewStagedDiff = useStudioStore((state) => state.previewStagedDiff);
  const commitChanges = useStudioStore((state) => state.commit);
  const [stashMessage, setStashMessage] = useState("");
  const [commitMessage, setCommitMessage] = useState("");
  const [amend, setAmend] = useState(false);
  const [commitPreview, setCommitPreview] = useState<string | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [commitBusy, setCommitBusy] = useState(false);
  const [confirmCommit, setConfirmCommit] = useState(false);
  const [commitNotice, setCommitNotice] = useState<string | null>(null);
  const [stageBusy, setStageBusy] = useState<string | null>(null);

  useEffect(() => {
    if (!gitFocus) return;
    const targetId =
      gitFocus === "status"
        ? "studio-git-status"
        : gitFocus === "log"
          ? "studio-git-log"
          : "studio-git-branches";
    document.getElementById(targetId)?.scrollIntoView?.({ behavior: "smooth", block: "start" });
  }, [gitFocus]);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const stagedFiles = (status?.files ?? []).filter((file) => file.staged);
  const canCommit =
    Boolean(commitMessage.trim()) &&
    (amend || stagedFiles.length > 0) &&
    !commitBusy &&
    gitAvailable !== false;

  async function toggleStage(file: GitFileStatus) {
    setStageBusy(file.path);
    const ok = file.staged ? await unstagePaths([file.path]) : await stagePaths([file.path]);
    if (ok) setCommitPreview(null);
    setStageBusy(null);
  }

  async function togglePreview() {
    if (commitPreview !== null) {
      setCommitPreview(null);
      return;
    }
    setPreviewLoading(true);
    const text = await previewStagedDiff();
    setCommitPreview(text.trim() ? text : t("studio.git.noStaged"));
    setPreviewLoading(false);
  }

  async function runCommit() {
    setConfirmCommit(false);
    setCommitBusy(true);
    const result = await commitChanges(commitMessage, amend);
    setCommitBusy(false);
    if (!result) return;
    setCommitMessage("");
    setAmend(false);
    setCommitPreview(null);
    setCommitNotice(
      t("studio.git.commitDone", {
        short: result.short,
        subject: result.subject,
      }),
    );
    window.setTimeout(() => setCommitNotice(null), 5000);
  }

  return (
    <div className="studio-git">
      <header className="studio-git-head">
        <div>
          <h3 className="studio-section-title">
            <GitBranch size={16} strokeWidth={1.6} />
            {t("studio.git.title")}
          </h3>
          <p className="studio-section-subtitle">{root ?? t("studio.noRoot")}</p>
        </div>
        <div className="studio-git-actions">
          <button
            type="button"
            className="cta-button"
            onClick={() => void refresh()}
            disabled={gitLoading}
          >
            {gitLoading ? (
              <Loader2 size={14} className="studio-spin" />
            ) : (
              <RefreshCw size={14} strokeWidth={1.6} />
            )}
            {t("studio.refresh")}
          </button>
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={() => void openDiff(false, null)}
            disabled={gitAvailable === false}
          >
            <ScrollText size={14} strokeWidth={1.6} />
            {t("studio.git.diffAll")}
          </button>
        </div>
      </header>

      {gitAvailable === false && (
        <p className="studio-note studio-note--block">{t("studio.git.noRepo")}</p>
      )}

      {gitAvailable !== false && (
        <>
          <section
            className={`studio-git-status ${gitFocus === "status" ? "is-focused" : ""}`}
            id="studio-git-status"
            data-git-focused={gitFocus === "status" || undefined}
          >
            <h4 className="studio-git-subtitle">
              <GitCommitHorizontal size={14} /> {t("studio.git.status")}
            </h4>
            <div className="studio-git-branchline">
              <span className="studio-git-branch">
                <GitBranch size={13} /> {status?.branch || "—"}
              </span>
              {(status?.ahead ?? 0) > 0 && (
                <span className="studio-chip is-ahead">
                  ↑ {t("studio.git.ahead", { count: status?.ahead ?? 0 })}
                </span>
              )}
              {(status?.behind ?? 0) > 0 && (
                <span className="studio-chip is-behind">
                  ↓ {t("studio.git.behind", { count: status?.behind ?? 0 })}
                </span>
              )}
              {status?.clean && (
                <span className="studio-chip is-clean">{t("studio.git.clean")}</span>
              )}
            </div>
            <ul className="studio-git-files">
              {(status?.files ?? []).map((file) => (
                <li key={file.path} className="studio-git-file">
                  <span
                    className={`studio-git-code ${
                      file.untracked ? "is-new" : file.conflicted ? "is-conflict" : ""
                    }`}
                    title={
                      file.untracked
                        ? t("studio.git.untracked")
                        : file.staged
                          ? t("studio.git.staged")
                          : t("studio.git.unstaged")
                    }
                  >
                    {statusLabel(file)}
                  </span>
                  <button
                    type="button"
                    className="studio-git-path"
                    onClick={() => void selectFile(file.path)}
                    title={file.path}
                  >
                    {file.path}
                  </button>
                  <button
                    type="button"
                    className="text-button studio-git-stage-toggle"
                    onClick={() => void toggleStage(file)}
                    disabled={stageBusy === file.path}
                    title={file.staged ? t("studio.git.unstage") : t("studio.git.stage")}
                    aria-label={file.staged ? t("studio.git.unstage") : t("studio.git.stage")}
                    data-testid={`git-toggle-stage-${file.path}`}
                  >
                    {file.staged ? <Minus size={12} /> : <Plus size={12} />}
                    {file.staged ? t("studio.git.unstage") : t("studio.git.stage")}
                  </button>
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => void openDiff(false, file.path)}
                    title={t("studio.git.diffFile")}
                  >
                    {t("studio.git.diff")}
                  </button>
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => void loadBlame(file.path)}
                    title={t("studio.git.blame")}
                  >
                    {t("studio.git.blame")}
                  </button>
                </li>
              ))}
              {status?.clean && <li className="studio-git-empty">{t("studio.git.noChange")}</li>}
            </ul>
          </section>

          <section className="studio-git-commit-panel" data-testid="git-commit-panel">
            <h4 className="studio-git-subtitle">
              <GitCommitHorizontal size={14} /> {t("studio.git.commitTitle")}
            </h4>
            <p className="studio-note">{t("studio.git.commitHint")}</p>
            <div className="studio-git-staged-summary">
              <span>
                {t("studio.git.stagedFiles")} : {stagedFiles.length}
              </span>
              {stagedFiles.length > 0 ? (
                <ul className="studio-git-staged-list">
                  {stagedFiles.map((file) => (
                    <li key={file.path}>
                      <code>{file.path}</code>
                      <button
                        type="button"
                        className="icon-button"
                        onClick={() => void toggleStage(file)}
                        disabled={stageBusy === file.path}
                        title={t("studio.git.unstage")}
                        aria-label={`${t("studio.git.unstage")} ${file.path}`}
                      >
                        <Minus size={12} />
                      </button>
                    </li>
                  ))}
                </ul>
              ) : (
                <span className="studio-git-empty">{t("studio.git.noStaged")}</span>
              )}
            </div>
            <label className="field studio-git-commit-message">
              <span>{t("studio.git.commitMessage")}</span>
              <textarea
                rows={3}
                value={commitMessage}
                maxLength={5000}
                placeholder={t("studio.git.commitPlaceholder")}
                onChange={(event) => setCommitMessage(event.target.value)}
                data-testid="git-commit-message"
              />
            </label>
            <label className="profile-tool profile-tool--switch studio-git-amend">
              <input
                type="checkbox"
                checked={amend}
                onChange={(event) => setAmend(event.target.checked)}
                data-testid="git-commit-amend"
              />
              <span>{t("studio.git.amend")}</span>
            </label>
            {amend && <p className="studio-note">{t("studio.git.amendHint")}</p>}
            {commitPreview !== null && (
              <pre className="studio-git-commit-preview" data-testid="git-commit-preview">
                {commitPreview}
              </pre>
            )}
            <div className="studio-git-commit-actions">
              <button
                type="button"
                className="cta-button"
                onClick={() => void togglePreview()}
                disabled={previewLoading}
                data-testid="git-commit-preview-button"
              >
                {previewLoading ? (
                  <Loader2 size={13} className="studio-spin" />
                ) : (
                  <Eye size={13} strokeWidth={1.6} />
                )}
                {commitPreview !== null ? t("studio.git.hidePreview") : t("studio.git.preview")}
              </button>
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => setConfirmCommit(true)}
                disabled={!canCommit}
                data-testid="git-commit-button"
              >
                {commitBusy ? (
                  <Loader2 size={13} className="studio-spin" />
                ) : (
                  <GitCommitHorizontal size={13} strokeWidth={1.6} />
                )}
                {t("studio.git.commit")}
              </button>
            </div>
            {commitNotice && (
              <p className="studio-git-commit-notice" role="status">
                {commitNotice}
              </p>
            )}
          </section>

          <section
            className={`studio-git-graph-card ${gitFocus === "log" ? "is-focused" : ""}`}
            id="studio-git-log"
            data-git-focused={gitFocus === "log" || undefined}
          >
            <h4 className="studio-git-subtitle">
              <History size={14} /> {t("studio.git.graph")}
            </h4>
            <pre className="studio-git-graph">
              {log?.graph?.trim() || t("studio.git.noCommits")}
            </pre>
            <ul className="studio-git-commits">
              {(log?.commits ?? []).slice(0, 12).map((commit) => (
                <li key={commit.hash} className="studio-git-commit">
                  <code>{commit.short}</code>
                  <span className="studio-git-subject">{commit.subject}</span>
                  <span className="studio-git-author">
                    <UserRound size={11} /> {commit.author}
                  </span>
                  <span className="studio-git-date">{formatDate(commit.date)}</span>
                </li>
              ))}
            </ul>
          </section>

          <section
            className={`studio-git-branches ${gitFocus === "branches" ? "is-focused" : ""}`}
            id="studio-git-branches"
            data-git-focused={gitFocus === "branches" || undefined}
          >
            <h4 className="studio-git-subtitle">
              <GitBranch size={14} /> {t("studio.git.branches")}
            </h4>
            <ul className="studio-git-branchlist">
              {(branches?.branches ?? []).map((branch) => (
                <li
                  key={`${branch.name}:${branch.remote}`}
                  className={`studio-git-branchitem ${branch.current ? "is-current" : ""}`}
                >
                  <GitBranch size={12} />
                  <span className="studio-git-branchname">{branch.name}</span>
                  {branch.current && (
                    <span className="studio-chip is-clean">{t("studio.git.current")}</span>
                  )}
                  {branch.upstream && (
                    <span className="studio-git-upstream">{branch.upstream}</span>
                  )}
                  {branch.ahead > 0 && (
                    <span className="studio-chip is-ahead">↑{branch.ahead}</span>
                  )}
                  {branch.behind > 0 && (
                    <span className="studio-chip is-behind">↓{branch.behind}</span>
                  )}
                  <span className="studio-git-branchsubject" title={branch.subject}>
                    {branch.subject}
                  </span>
                </li>
              ))}
            </ul>
          </section>

          <section className="studio-git-stash">
            <h4 className="studio-git-subtitle">
              <Archive size={14} /> {t("studio.git.stash")}
            </h4>
            <div className="studio-stash-form">
              <input
                value={stashMessage}
                onChange={(event) => setStashMessage(event.target.value)}
                placeholder={t("studio.git.stashPlaceholder")}
                aria-label={t("studio.git.stashPlaceholder")}
                maxLength={200}
              />
              <button
                type="button"
                className="cta-button"
                onClick={() => onStashPush(stashMessage)}
                disabled={!status || status.clean}
                title={t("studio.git.stashPushHint")}
              >
                <ArrowDownToLine size={14} strokeWidth={1.6} />
                {t("studio.git.stashPush")}
              </button>
            </div>
            <ul className="studio-stash-list">
              {(stash?.stashes ?? []).map((item) => (
                <li key={item.name} className="studio-stash-item">
                  <Archive size={12} />
                  <span className="studio-stash-name">{item.name}</span>
                  <span className="studio-stash-branch">{item.branch}</span>
                  <span className="studio-stash-subject" title={item.subject}>
                    {item.subject}
                  </span>
                  <span className="studio-stash-date">{item.date}</span>
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => onStashPop(item.index)}
                    title={t("studio.git.stashPopHint")}
                  >
                    <ArrowUpFromLine size={12} /> {t("studio.git.stashPop")}
                  </button>
                </li>
              ))}
              {(stash?.stashes.length ?? 0) === 0 && (
                <li className="studio-git-empty">{t("studio.git.stashEmpty")}</li>
              )}
            </ul>
          </section>

          {(blame || blameLoading) && (
            <section className="studio-blame">
              <h4 className="studio-git-subtitle">
                <UserRound size={14} /> {t("studio.git.blameTitle")}{" "}
                {blame && <code>{blame.path}</code>}
                <button
                  type="button"
                  className="icon-button studio-blame-close"
                  onClick={clearBlame}
                  aria-label={t("common.close")}
                  title={t("common.close")}
                >
                  <X size={13} />
                </button>
              </h4>
              {blameLoading && (
                <p className="studio-note">
                  <Loader2 size={13} className="studio-spin" /> {t("studio.loading")}
                </p>
              )}
              {blame && (
                <div className="studio-blame-scroll">
                  {blame.lines.map((line) => (
                    <div className="studio-blame-line" key={`${line.sha}:${line.line}`}>
                      <span className="studio-blame-sha" title={line.sha}>
                        {line.short}
                      </span>
                      <span className="studio-blame-author">{line.author}</span>
                      <span className="studio-blame-date">{line.date}</span>
                      <span className="studio-blame-num">{line.line}</span>
                      <span className="studio-blame-text">{line.text || " "}</span>
                    </div>
                  ))}
                </div>
              )}
            </section>
          )}
        </>
      )}
      <ConfirmDialog
        open={confirmCommit}
        title={t("studio.confirm.commit.title")}
        message={
          t("studio.confirm.commit.message", {
            branch: status?.branch || "—",
            count: stagedFiles.length,
            message: commitMessage.trim(),
          }) + (amend ? ` ${t("studio.git.amendHint")}` : "")
        }
        confirmLabel={t("studio.git.commit")}
        onCancel={() => setConfirmCommit(false)}
        onConfirm={() => void runCommit()}
      />
    </div>
  );
}

function formatDate(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleDateString(undefined, {
    day: "2-digit",
    month: "short",
    year: "numeric",
  });
}
