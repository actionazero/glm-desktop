import { useEffect, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Check, Folder, FolderOpen, X } from "lucide-react";
import { useAppStore } from "../store/app";
import { useWorkspaceStore } from "../store/workspace";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";

function baseName(path: string): string {
  if (path === "/") return "/";
  const parts = path.split("/").filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

export function WorkingDirMenu({
  onNotice,
}: {
  onNotice: (message: string) => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const workingDir = useWorkspaceStore((state) => state.workingDir);
  const recentDirs = useWorkspaceStore((state) => state.recentDirs);
  const setWorkingDir = useWorkspaceStore((state) => state.setWorkingDir);
  const clearWorkingDir = useWorkspaceStore((state) => state.clearWorkingDir);

  const [menuOpen, setMenuOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement>(null);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    if (!menuOpen) return;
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
  }, [menuOpen]);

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

  return (
    <div className="working-dir-wrap" ref={wrapRef}>
      <button
        type="button"
        className={`working-dir-pill ${workingDir ? "is-set" : ""}`}
        title={workingDir ?? t("workingDir.none")}
        aria-label={`${t("topbar.workingDir")} : ${workingDir ? baseName(workingDir) : t("workingDir.none")}`}
        aria-haspopup="menu"
        aria-expanded={menuOpen}
        onClick={() => setMenuOpen(!menuOpen)}
      >
        <FolderOpen size={15} strokeWidth={1.5} />
        <span className="working-dir-name">
          {workingDir ? baseName(workingDir) : t("workingDir.none")}
        </span>
      </button>

      {menuOpen && (
        <div
          className="working-dir-menu"
          role="menu"
          aria-label={t("topbar.workingDir")}
        >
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

          {recentDirs.length > 0 && (
            <>
              <div className="working-dir-section">{t("workingDir.recent")}</div>
              {recentDirs.map((directory) => (
                <button
                  type="button"
                  role="menuitem"
                  key={directory}
                  className={`working-dir-item ${
                    directory === workingDir ? "is-current" : ""
                  }`}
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
    </div>
  );
}
