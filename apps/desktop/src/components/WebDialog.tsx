import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ExternalLink as ExternalLinkIcon, Globe, Search, X } from "lucide-react";
import type { FetchedPage, SearchResult } from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { ExternalLink as ExternalLinkComponent } from "./ExternalLink";

function insertIntoComposer(text: string, onDone: () => void) {
  window.dispatchEvent(
    new CustomEvent("glm:composer-draft", { detail: text }),
  );
  onDone();
}

export function WebDialog({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey) => translate(locale, key);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<SearchResult[]>([]);
  const [page, setPage] = useState<FetchedPage | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  async function search() {
    if (!query.trim() || busy) return;
    setBusy(true);
    setError(null);
    setPage(null);
    try {
      setResults(await invoke<SearchResult[]>("web_search", { query }));
    } catch (searchError) {
      setError(errorMessage(searchError));
    } finally {
      setBusy(false);
    }
  }

  async function read(url: string) {
    setBusy(true);
    setError(null);
    try {
      setPage(await invoke<FetchedPage>("web_fetch", { url }));
    } catch (fetchError) {
      setError(errorMessage(fetchError));
    } finally {
      setBusy(false);
    }
  }

  function insertResults() {
    const text = [
      `Recherche web « ${query} » :`,
      ...results.map((result, index) => {
        const meta = [
          result.date ? result.date.slice(0, 10) : null,
          typeof result.score === "number" ? `score ${result.score.toFixed(2)}` : null,
        ]
          .filter(Boolean)
          .join(" · ");
        return `${index + 1}. ${result.title} — ${result.url}${
          meta ? ` (${meta})` : ""
        }\n   ${result.snippet}`;
      }),
      "",
      "Utilise ces sources si elles sont pertinentes et cite les liens.",
    ].join("\n");
    insertIntoComposer(text, onClose);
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
        className="modal modal--web"
        role="dialog"
        aria-modal="true"
        aria-labelledby="web-title"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Globe size={18} strokeWidth={1.5} />
            </span>
            <h2 id="web-title">{t("web.title")}</h2>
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

        <div className="modal-body web-body">
          <form
            className="web-search"
            onSubmit={(event) => {
              event.preventDefault();
              void search();
            }}
          >
            <Search size={16} strokeWidth={1.5} aria-hidden="true" />
            <input
              autoFocus
              value={query}
              placeholder={t("web.placeholder")}
              onChange={(event) => setQuery(event.target.value)}
            />
            <button
              type="submit"
              className="cta-button cta-primary"
              disabled={!query.trim() || busy}
            >
              {t("web.search")}
            </button>
          </form>

          <p className="web-hint">{t("web.hint")}</p>

          {error && (
            <p className="web-error" role="alert">
              {error}
            </p>
          )}

          {page ? (
            <div className="web-page">
              <header>
                <h3>{page.title || page.url}</h3>
                <ExternalLinkComponent href={page.url}>
                  {page.url} <ExternalLinkIcon size={12} />
                </ExternalLinkComponent>
                {page.source && (
                  <span className="web-page-source">
                    {t("web.source")} : {page.source}
                  </span>
                )}
              </header>
              <pre>{page.text}</pre>
              {page.truncated && <p className="web-truncated">{t("web.truncated")}</p>}
              <div className="modal-actions">
                <button type="button" className="cta-button" onClick={() => setPage(null)}>
                  {t("web.back")}
                </button>
                <button
                  type="button"
                  className="cta-button cta-primary"
                  onClick={() =>
                    insertIntoComposer(
                      `### ${page.title}\n${page.url}\n\n${page.text.slice(0, 4000)}\n\nCite cette source avec son lien.`,
                      onClose,
                    )
                  }
                >
                  {t("web.insertPage")}
                </button>
              </div>
            </div>
          ) : (
            <>
              <div className="web-results">
                {results.map((result) => (
                  <article className="web-result" key={result.url}>
                    <div className="web-result-main">
                      <h3>{result.title}</h3>
                      <ExternalLinkComponent
                        href={result.url}
                        className="web-result-url"
                      >
                        {result.url}
                      </ExternalLinkComponent>
                      {(result.siteName ||
                        result.date ||
                        typeof result.score === "number" ||
                        result.source) && (
                        <div className="web-result-meta">
                          {result.siteName && <span>{result.siteName}</span>}
                          {result.date && (
                            <span>
                              {t("web.date")} {result.date.slice(0, 10)}
                            </span>
                          )}
                          {typeof result.score === "number" && (
                            <span>
                              {t("web.score")} {result.score.toFixed(2)}
                            </span>
                          )}
                          <span>{result.source}</span>
                        </div>
                      )}
                      <p>{result.snippet}</p>
                    </div>
                    <button
                      type="button"
                      className="cta-button"
                      onClick={() => void read(result.url)}
                      disabled={busy}
                    >
                      {t("web.read")}
                    </button>
                  </article>
                ))}
              </div>

              {results.length > 0 && (
                <div className="modal-actions">
                  <button
                    type="button"
                    className="cta-button cta-primary"
                    onClick={insertResults}
                  >
                    {t("web.insertResults")}
                  </button>
                </div>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
