import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Check, FileText, Folder, FolderOpen, X } from "lucide-react";
import type { ProjectInstructionsView } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useWorkspaceStore } from "../store/workspace";
import { errorMessage, inTauri } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";

function baseName(path: string): string {
  if (path === "/") return "/";
  const parts = path.split("/").filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

export function WorkingDirMenu({ onNotice }: { onNotice: (message: string) => void }) {
  const locale = useAppStore((state) => state.locale);
  const workingDir = useWorkspaceStore((state) => state.workingDir);
  const recentDirs = useWorkspaceStore((state) => state.recentDirs);
  const setWorkingDir = useWorkspaceStore((state) => state.setWorkingDir);
  const clearWorkingDir = useWorkspaceStore((state) => state.clearWorkingDir);

  const [menuOpen, setMenuOpen] = useState(false);
  const [instructions, setInstructions] = useState<ProjectInstructionsView | null>(null);
  const [instructionsOpen, setInstructionsOpen] = useState(false);
  const [draft, setDraft] = useState("");
  const [saving, setSaving] = useState(false);
  const [instructionsError, setInstructionsError] = useState<string | null>(null);
  const wrapRef = useRef<HTMLDivElement>(null);
  const instructionsActive = Boolean(instructions?.exists && instructions.content.trim());

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const refreshInstructions = useCallback(async () => {
    if (!workingDir || !inTauri()) {
      setInstructions(null);
      return;
    }
    try {
      const view = await invoke<ProjectInstructionsView | null>("project_instructions_get", {
        directory: workingDir,
      });
      setInstructions(view);
    } catch {
      setInstructions(null);
    }
  }, [workingDir]);

  useEffect(() => {
    void refreshInstructions();
  }, [refreshInstructions]);

  useEffect(() => {
    if (!instructionsOpen) return;
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape" && !saving) setInstructionsOpen(false);
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [instructionsOpen, saving]);

  useEffect(() => {
    if (!menuOpen) return;
    void refreshInstructions();
    function onPointer(event: MouseEvent) {
      if (!wrapRef.current?.contains(event.target as Node)) setMenuOpen(false);
    }
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") setMenuOpen(false);
    }
    document.addEventListener("mousedown", onPointer);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onPointer);
      document.removeEventListener("keydown", onKey);
    };
  }, [menuOpen, refreshInstructions]);

  async function choose(path: string) {
    setMenuOpen(false);
    try {
      const saved = await setWorkingDir(path);
      onNotice(t("workingDir.toast", { path: saved }));
    } catch (error) {
      onNotice(errorMessage(error));
    }
  }

  async function browse() {
    setMenuOpen(false);
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: t("workingDir.browse"),
        defaultPath: workingDir ?? undefined,
      });
      if (typeof selected === "string") await choose(selected);
    } catch (error) {
      onNotice(errorMessage(error));
    }
  }

  async function remove() {
    setMenuOpen(false);
    try {
      await clearWorkingDir();
    } catch (error) {
      onNotice(errorMessage(error));
    }
  }

  function openInstructions() {
    setMenuOpen(false);
    setInstructionsError(null);
    setDraft(instructions?.content ?? "");
    setInstructionsOpen(true);
  }

  async function saveInstructions() {
    if (!workingDir || saving) return;
    setSaving(true);
    setInstructionsError(null);
    try {
      const view = await invoke<ProjectInstructionsView>("project_instructions_save", {
        directory: workingDir,
        content: draft,
      });
      setInstructions(view);
      setInstructionsOpen(false);
      onNotice(t("workingDir.instructionsSaved"));
    } catch (error) {
      setInstructionsError(errorMessage(error));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="working-dir-wrap" ref={wrapRef}>
      <button
        type="button"
        className={`working-dir-pill ${workingDir ? "is-set" : ""}`}
        title={`${workingDir ?? t("workingDir.none")}${instructionsActive ? ` · ${t("workingDir.instructionsActive")}` : ""}`}
        aria-label={`${t("topbar.workingDir")} : ${workingDir ? baseName(workingDir) : t("workingDir.none")}`}
        aria-haspopup="menu"
        aria-expanded={menuOpen}
        onClick={() => setMenuOpen(!menuOpen)}
      >
        <FolderOpen size={15} strokeWidth={1.5} />
        <span className="working-dir-name">
          {workingDir ? baseName(workingDir) : t("workingDir.none")}
        </span>
        {instructionsActive && (
          <FileText
            size={12}
            strokeWidth={1.8}
            className="working-dir-instructions-flag"
            aria-hidden="true"
          />
        )}
      </button>

      {menuOpen && (
        <div className="working-dir-menu" role="menu" aria-label={t("topbar.workingDir")}>
          <button
            type="button"
            role="menuitem"
            className="working-dir-item"
            onClick={() => void browse()}
          >
            <FolderOpen size={15} strokeWidth={1.5} />
            <span className="working-dir-label">
              <span>{t("workingDir.browse")}</span>
            </span>
          </button>

          <button
            type="button"
            role="menuitem"
            className="working-dir-item"
            onClick={openInstructions}
            disabled={!workingDir}
          >
            <FileText size={15} strokeWidth={1.5} />
            <span className="working-dir-label">
              <span>{t("workingDir.instructions")}</span>
              <small>
                {instructionsActive
                  ? t("workingDir.instructionsActive")
                  : t("workingDir.instructionsNone")}
              </small>
            </span>
            {instructionsActive && <Check size={13} strokeWidth={2} />}
          </button>

          {recentDirs.length > 0 && (
            <>
              <div className="working-dir-section">{t("workingDir.recent")}</div>
              {recentDirs.map((directory) => (
                <button
                  type="button"
                  role="menuitem"
                  key={directory}
                  className={`working-dir-item ${directory === workingDir ? "is-current" : ""}`}
                  title={directory}
                  onClick={() => void choose(directory)}
                >
                  <Folder size={15} strokeWidth={1.5} />
                  <span className="working-dir-label">
                    <span>{baseName(directory)}</span>
                    <small>{directory}</small>
                  </span>
                  {directory === workingDir && <Check size={13} strokeWidth={2} />}
                </button>
              ))}
            </>
          )}

          {workingDir && (
            <>
              <div className="working-dir-separator" />
              <button
                type="button"
                role="menuitem"
                className="working-dir-item is-danger"
                onClick={() => void remove()}
              >
                <X size={15} strokeWidth={1.5} />
                <span className="working-dir-label">
                  <span>{t("workingDir.remove")}</span>
                </span>
              </button>
            </>
          )}
        </div>
      )}

      {instructionsOpen && (
        <div
          className="modal-backdrop"
          role="presentation"
          onClick={(event) => {
            if (event.target === event.currentTarget && !saving) setInstructionsOpen(false);
          }}
        >
          <div
            className="modal project-instructions-modal"
            role="dialog"
            aria-modal="true"
            aria-labelledby="project-instructions-title"
          >
            <header className="modal-header">
              <div className="modal-title">
                <span className="modal-icon">
                  <FileText size={18} strokeWidth={1.5} />
                </span>
                <h2 id="project-instructions-title">{t("workingDir.instructions")}</h2>
              </div>
              <button
                type="button"
                className="icon-button"
                onClick={() => setInstructionsOpen(false)}
                disabled={saving}
                title={t("common.close")}
                aria-label={t("common.close")}
              >
                <X size={17} strokeWidth={1.5} />
              </button>
            </header>
            <div className="modal-body">
              <p className="settings-footnote">{t("workingDir.instructionsHint")}</p>
              <p className="project-instructions-path">
                <code>{instructions?.relativePath ?? ".glm/AGENTS.md"}</code>
              </p>
              {instructions?.truncated && (
                <p className="project-instructions-warning" role="status">
                  {t("workingDir.instructionsTruncated")}
                </p>
              )}
              <textarea
                className="project-instructions-editor"
                autoFocus
                value={draft}
                spellCheck={false}
                aria-label={t("workingDir.instructions")}
                placeholder={t("workingDir.instructionsPlaceholder")}
                onChange={(event) => setDraft(event.target.value)}
              />
              {instructionsError && (
                <p className="project-instructions-error" role="alert">
                  {instructionsError}
                </p>
              )}
              <footer className="project-instructions-actions">
                <span className="settings-footnote">
                  {t("workingDir.instructionsCount", { count: draft.length, max: 32000 })}
                </span>
                <span className="run-actions-spacer" />
                <button
                  type="button"
                  className="cta-button cta-ghost"
                  onClick={() => setInstructionsOpen(false)}
                  disabled={saving}
                >
                  {t("common.cancel")}
                </button>
                <button
                  type="button"
                  className="cta-button cta-primary"
                  onClick={() => void saveInstructions()}
                  disabled={saving}
                >
                  {saving ? t("workingDir.instructionsSaving") : t("workingDir.instructionsSave")}
                </button>
              </footer>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
