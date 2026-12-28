import "../styles/studio.css";
import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  FolderTree,
  GitBranch,
  FileDiff,
  Loader2,
  RefreshCw,
  Replace,
  X,
} from "lucide-react";
import { useAppStore } from "../store/app";
import { useStudioStore, type StudioTab } from "../store/studio";
import { useWorkspaceStore } from "../store/workspace";
import { buildHunkRequest } from "./DiffViewer";
import { CodeEditor } from "./CodeEditor";
import { DiffViewer, type HunkAction } from "./DiffViewer";
import { FilePreview } from "./FilePreview";
import { GitPanel } from "./GitPanel";
import { StudioTree } from "./StudioTree";
import { StudioSearchReplaceDialog } from "./StudioSearchReplaceDialog";
import { ConfirmDialog } from "./ConfirmDialog";
import type { DiffFile, DiffHunk } from "../lib/diff";
import { translate, type MessageKey } from "../i18n";

interface Confirmation {
  title: string;
  message: string;
  confirmLabel: string;
  action: () => void;
}

const TABS: Array<{ id: StudioTab; key: MessageKey; icon: typeof FolderTree }> = [
  { id: "files", key: "studio.tab.files", icon: FolderTree },
  { id: "git", key: "studio.tab.git", icon: GitBranch },
  { id: "diff", key: "studio.tab.diff", icon: FileDiff },
];

export function StudioView() {
  const locale = useAppStore((state) => state.locale);
  const tab = useStudioStore((state) => state.tab);
  const root = useStudioStore((state) => state.root);
  const loading = useStudioStore((state) => state.loading);
  const fileLoading = useStudioStore((state) => state.fileLoading);
  const error = useStudioStore((state) => state.error);
  const file = useStudioStore((state) => state.file);
  const editor = useStudioStore((state) => state.editor);
  const saving = useStudioStore((state) => state.saving);
  const savedAt = useStudioStore((state) => state.savedAt);
  const diff = useStudioStore((state) => state.diff);
  const gitStatus = useStudioStore((state) => state.gitStatus);
  const loadRoot = useStudioStore((state) => state.loadRoot);
  const workingDir = useWorkspaceStore((state) => state.workingDir);
  const setTab = useStudioStore((state) => state.setTab);
  const refreshGit = useStudioStore((state) => state.refreshGit);
  const updateContent = useStudioStore((state) => state.updateContent);
  const setSavePath = useStudioStore((state) => state.setSavePath);
  const save = useStudioStore((state) => state.save);
  const applyHunk = useStudioStore((state) => state.applyHunk);
  const stashPush = useStudioStore((state) => state.stashPush);
  const stashPop = useStudioStore((state) => state.stashPop);
  const dismissError = useStudioStore((state) => state.dismissError);

  const [confirm, setConfirm] = useState<Confirmation | null>(null);
  const [applying, setApplying] = useState(false);
  const [replaceOpen, setReplaceOpen] = useState(false);

  const t = useCallback(
    (key: MessageKey, vars?: Record<string, string | number>) => translate(locale, key, vars),
    [locale],
  );

  useEffect(() => {
    // Le changement de dossier de travail réinitialise l'arbre, l'éditeur et
    // les diffs : rien ne doit survivre d'un dépôt à l'autre.
    useStudioStore.getState().resetForRoot();
    void (async () => {
      await loadRoot();
      await useStudioStore.getState().consumePendingNavigation();
    })();
  }, [loadRoot, workingDir]);

  useEffect(() => {
    if (root) void refreshGit();
  }, [root, refreshGit]);

  const dirty = editor ? editor.content !== editor.original : false;
  const changeCount = useMemo(() => gitStatus?.files.length ?? 0, [gitStatus]);

  const requestSave = useCallback(() => {
    if (!editor || !dirty) return;
    const target = (editor.path ?? editor.name).trim();
    if (!target) return;
    setConfirm({
      title: t("studio.confirm.save.title"),
      message: t("studio.confirm.save.message", { path: target }),
      confirmLabel: t("studio.save"),
      action: () => void save(),
    });
  }, [editor, dirty, save, t]);

  const requestHunk = useCallback(
    (target: DiffFile, hunk: DiffHunk, action: HunkAction) => {
      const verb =
        action === "apply" ? t("studio.confirm.apply.title") : t("studio.confirm.reject.title");
      const message =
        action === "apply"
          ? t("studio.confirm.apply.message", { path: target.path })
          : t("studio.confirm.reject.message", { path: target.path });
      setConfirm({
        title: verb,
        message,
        confirmLabel: action === "apply" ? t("studio.diff.apply") : t("studio.diff.reject"),
        action: () => {
          setApplying(true);
          void applyHunk(buildHunkRequest(target, hunk, action)).finally(() => setApplying(false));
        },
      });
    },
    [applyHunk, t],
  );

  return (
    <div className="studio-view">
      <header className="studio-header">
        <div className="studio-heading">
          <h2 className="studio-title">
            <FolderTree size={20} strokeWidth={1.5} />
            {t("studio.title")}
          </h2>
          <p className="studio-subtitle">{t("studio.subtitle")}</p>
        </div>
        <div className="studio-heading-actions">
          <span className="studio-root" title={root ?? t("studio.noRoot")}>
            {root ?? t("studio.noRoot")}
          </span>
          <button
            type="button"
            className="cta-button"
            onClick={() => setReplaceOpen(true)}
            data-testid="studio-search-replace-open"
          >
            <Replace size={14} strokeWidth={1.6} />
            {t("studio.replace.open")}
          </button>
          <button
            type="button"
            className="cta-button"
            onClick={() => {
              void loadRoot();
              void refreshGit();
            }}
            disabled={loading}
            title={t("studio.refresh")}
          >
            {loading ? (
              <Loader2 size={14} className="studio-spin" />
            ) : (
              <RefreshCw size={14} strokeWidth={1.6} />
            )}
            {t("studio.refresh")}
          </button>
        </div>
      </header>

      <div className="studio-tabs" role="tablist" aria-label={t("studio.title")}>
        {TABS.map(({ id, key, icon: Icon }) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={tab === id}
            className={`studio-tab ${tab === id ? "is-active" : ""}`}
            onClick={() => setTab(id)}
          >
            <Icon size={15} strokeWidth={1.6} />
            {t(key)}
            {id === "git" && changeCount > 0 && (
              <span className="studio-tab-badge">{changeCount}</span>
            )}
          </button>
        ))}
      </div>

      {error && (
        <div className="studio-error" role="alert">
          <AlertTriangle size={14} />
          <span>{error}</span>
          <button
            type="button"
            className="icon-button"
            onClick={dismissError}
            aria-label={t("common.dismiss")}
          >
            <X size={13} />
          </button>
        </div>
      )}

      <div className="studio-layout">
        <aside className="studio-explorer" aria-label={t("studio.tree")}>
          <StudioTree />
        </aside>

        <section className="studio-main">
          {tab === "files" &&
            (fileLoading ? (
              <p className="studio-empty">
                <Loader2 size={22} className="studio-spin" /> {t("studio.loading")}
              </p>
            ) : editor ? (
              <CodeEditor
                buffer={editor}
                saving={saving}
                savedAt={savedAt}
                onChange={updateContent}
                onSavePath={setSavePath}
                onSave={requestSave}
              />
            ) : file ? (
              <FilePreview file={file} />
            ) : (
              <div className="studio-empty">
                <FolderTree size={30} strokeWidth={1.2} />
                <p>{t("studio.empty")}</p>
                <span className="studio-note">{t("studio.emptyHint")}</span>
              </div>
            ))}

          {tab === "git" && (
            <GitPanel
              onStashPush={(message) =>
                setConfirm({
                  title: t("studio.confirm.stashPush.title"),
                  message: t("studio.confirm.stashPush.message"),
                  confirmLabel: t("studio.git.stashPush"),
                  action: () => void stashPush(message),
                })
              }
              onStashPop={(index) =>
                setConfirm({
                  title: t("studio.confirm.stashPop.title"),
                  message: t("studio.confirm.stashPop.message", { index }),
                  confirmLabel: t("studio.git.stashPop"),
                  action: () => void stashPop(index),
                })
              }
            />
          )}

          {tab === "diff" &&
            (diff ? (
              <DiffViewer diff={diff} busy={applying} onHunk={requestHunk} />
            ) : (
              <div className="studio-empty">
                <FileDiff size={30} strokeWidth={1.2} />
                <p>{t("studio.diff.empty")}</p>
                <span className="studio-note">{t("studio.diff.emptyHint")}</span>
                <button
                  type="button"
                  className="cta-button cta-primary"
                  onClick={() => void useStudioStore.getState().openWorktreeDiff(false, null)}
                >
                  {t("studio.git.diffAll")}
                </button>
              </div>
            ))}
        </section>
      </div>

      <div className="studio-statusbar">
        <span>{editor ? (editor.path ?? editor.name) : (file?.path ?? "")}</span>
        <span className="studio-statusbar-spacer" />
        {gitStatus && !gitStatus.clean && (
          <span className="studio-statusbar-git">
            <GitBranch size={12} /> {gitStatus.branch} ·{" "}
            {t("studio.filesChanged", { count: gitStatus.files.length })}
          </span>
        )}
      </div>

      <StudioSearchReplaceDialog open={replaceOpen} onClose={() => setReplaceOpen(false)} />
      <ConfirmDialog
        open={confirm !== null}
        title={confirm?.title ?? ""}
        message={confirm?.message ?? ""}
        confirmLabel={confirm?.confirmLabel ?? t("studio.save")}
        onCancel={() => setConfirm(null)}
        onConfirm={() => {
          const action = confirm?.action;
          setConfirm(null);
          action?.();
        }}
      />
    </div>
  );
}
