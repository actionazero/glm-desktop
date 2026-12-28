import { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Replace, Search, X } from "lucide-react";
import type { StudioContentMatch, StudioContentSearch, StudioReplaceResult } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useStudioStore } from "../store/studio";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

export function StudioSearchReplaceDialog({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const root = useStudioStore((state) => state.root);
  const loadRoot = useStudioStore((state) => state.loadRoot);
  const selectFile = useStudioStore((state) => state.selectFile);
  const setTab = useStudioStore((state) => state.setTab);
  const refreshGit = useStudioStore((state) => state.refreshGit);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const [query, setQuery] = useState("");
  const [replacement, setReplacement] = useState("");
  const [caseSensitive, setCaseSensitive] = useState(false);
  const [regex, setRegex] = useState(false);
  const [searching, setSearching] = useState(false);
  const [replacing, setReplacing] = useState(false);
  const [result, setResult] = useState<StudioContentSearch | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [confirmReplace, setConfirmReplace] = useState(false);

  const grouped = useMemo(() => {
    const map = new Map<string, StudioContentMatch[]>();
    for (const match of result?.matches ?? []) {
      map.set(match.path, [...(map.get(match.path) ?? []), match]);
    }
    return [...map.entries()];
  }, [result]);

  async function runSearch() {
    if (!query.trim() || searching) return;
    setSearching(true);
    setError(null);
    setNotice(null);
    try {
      const next = await invoke<StudioContentSearch>("studio_search_content", {
        query: query.trim(),
        caseSensitive,
        regex,
      });
      setResult(next);
    } catch (cause) {
      setError(errorMessage(cause));
      setResult(null);
    } finally {
      setSearching(false);
    }
  }

  async function runReplace() {
    setConfirmReplace(false);
    if (!result || result.matches.length === 0 || replacing) return;
    setReplacing(true);
    setError(null);
    try {
      const paths = [...new Set(result.matches.map((match) => match.path))];
      const report = await invoke<StudioReplaceResult>("studio_replace_content", {
        query: query.trim(),
        replacement,
        caseSensitive,
        regex,
        paths,
        approved: true,
      });
      setNotice(
        t("studio.replace.replaced", {
          replacements: report.replacements,
          files: report.files.length,
        }),
      );
      setResult(null);
      if (!root) void loadRoot();
      void refreshGit();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setReplacing(false);
    }
  }

  function openMatch(match: StudioContentMatch) {
    setTab("files");
    void selectFile(match.path, match.line);
    onClose();
  }

  if (!open) return null;

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onClick={(event) => {
        if (event.target === event.currentTarget && !replacing) onClose();
      }}
    >
      <div
        className="modal modal--replace"
        role="dialog"
        aria-modal="true"
        aria-labelledby="studio-replace-title"
        data-testid="studio-replace-dialog"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Replace size={18} strokeWidth={1.5} />
            </span>
            <h2 id="studio-replace-title">{t("studio.replace.title")}</h2>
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
        <div className="modal-body studio-replace-body">
          <p className="settings-footnote">{t("studio.replace.hint")}</p>
          <div className="studio-replace-grid">
            <label className="field">
              <span>{t("studio.replace.query")}</span>
              <input
                autoFocus
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    event.preventDefault();
                    void runSearch();
                  }
                }}
                placeholder={t("studio.replace.queryPlaceholder")}
                data-testid="studio-replace-query"
              />
            </label>
            <label className="field">
              <span>{t("studio.replace.with")}</span>
              <input
                value={replacement}
                onChange={(event) => setReplacement(event.target.value)}
                placeholder={t("studio.replace.withPlaceholder")}
                data-testid="studio-replace-value"
              />
            </label>
          </div>
          <div className="studio-replace-options">
            <label>
              <input
                type="checkbox"
                checked={caseSensitive}
                onChange={(event) => setCaseSensitive(event.target.checked)}
                data-testid="studio-replace-case"
              />
              {t("studio.replace.caseSensitive")}
            </label>
            <label>
              <input
                type="checkbox"
                checked={regex}
                onChange={(event) => setRegex(event.target.checked)}
                data-testid="studio-replace-regex"
              />
              {t("studio.replace.regex")}
            </label>
          </div>
          <div className="studio-replace-toolbar">
            <button
              type="button"
              className="cta-button cta-primary"
              onClick={() => void runSearch()}
              disabled={searching || !query.trim()}
              data-testid="studio-replace-search"
            >
              <Search size={14} strokeWidth={1.6} />
              {searching ? t("studio.replace.searching") : t("studio.replace.search")}
            </button>
            <button
              type="button"
              className="cta-button"
              onClick={() => setConfirmReplace(true)}
              disabled={replacing || !result || result.matches.length === 0}
              data-testid="studio-replace-all"
            >
              <Replace size={14} strokeWidth={1.6} />
              {replacing ? t("studio.replace.replacing") : t("studio.replace.replaceAll")}
            </button>
            {result && (
              <span className="settings-footnote" data-testid="studio-replace-summary">
                {t("studio.replace.summary", {
                  matches: result.matches.length,
                  files: result.filesMatched,
                  scanned: result.filesScanned,
                })}
                {result.truncated ? ` · ${t("studio.replace.truncated")}` : ""}
              </span>
            )}
          </div>
          {error && (
            <p className="mission-error" role="alert">
              {error}
            </p>
          )}
          {notice && (
            <p className="settings-footnote studio-replace-notice" role="status">
              {notice}
            </p>
          )}
          {result && result.matches.length > 0 && (
            <div className="studio-replace-results" data-testid="studio-replace-results">
              {grouped.map(([path, matches]) => (
                <section key={path} className="studio-replace-file">
                  <h4>
                    {path} <span>{matches.length}</span>
                  </h4>
                  <ul>
                    {matches.map((match, index) => (
                      <li key={`${match.line}:${match.column}:${index}`}>
                        <button
                          type="button"
                          className="studio-replace-hit"
                          onClick={() => openMatch(match)}
                          title={match.preview}
                        >
                          <span className="studio-replace-line">
                            {match.line}:{match.column}
                          </span>
                          <span className="studio-replace-preview">{match.preview}</span>
                        </button>
                      </li>
                    ))}
                  </ul>
                </section>
              ))}
            </div>
          )}
          {result && result.matches.length === 0 && (
            <p className="settings-footnote">{t("studio.replace.noResults")}</p>
          )}
        </div>
        <ConfirmDialog
          open={confirmReplace}
          title={t("studio.replace.confirmTitle")}
          message={t("studio.replace.confirmMessage", {
            matches: result?.matches.length ?? 0,
            files: result?.filesMatched ?? 0,
          })}
          confirmLabel={t("studio.replace.replaceAll")}
          onCancel={() => setConfirmReplace(false)}
          onConfirm={() => void runReplace()}
        />
      </div>
    </div>
  );
}
