import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Database, HardDrive, RefreshCw, Trash2 } from "lucide-react";
import type { StoragePurgeResult, StorageReport } from "@glm/shared";
import { errorMessage, inTauri } from "../../lib/tauri";
import { translate, type MessageKey } from "../../i18n";
import { ConfirmDialog } from "../ConfirmDialog";
import { useSettingsContext } from "./context";

function formatBytes(value: number): string {
  if (value >= 1_000_000_000) return `${(value / 1_000_000_000).toFixed(1)} Go`;
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1)} Mo`;
  if (value >= 1_000) return `${Math.round(value / 1_000)} Ko`;
  return `${value} o`;
}

export function StorageCenter({ onNotice }: { onNotice: (text: string) => void }) {
  const { t, locale } = useSettingsContext();
  const [report, setReport] = useState<StorageReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [pending, setPending] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    if (!inTauri()) return;
    setLoading(true);
    setError(null);
    try {
      const next = await invoke<StorageReport>("storage_report");
      setReport(next);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  function entryLabel(id: string, fallback: string): string {
    const key = `storage.entry.${id}` as MessageKey;
    const value = translate(locale, key);
    return value === key ? fallback : value;
  }

  function entryDetail(id: string, items: number): string {
    if (id === "embeddingCache") return t("storage.detail.embeddings", { count: items });
    if (id === "codeIndex") return t("storage.detail.codeIndex", { count: items });
    if (id === "database") return t("storage.detail.database");
    return t("storage.detail.files", { count: items });
  }

  function purgeKindLabel(kind: string): string {
    switch (kind) {
      case "embeddings":
        return t("storage.purge.embeddings");
      case "code_index":
        return t("storage.purge.codeIndex");
      default:
        return t("storage.purge.orphans");
    }
  }

  async function copyReport() {
    if (!report) return;
    const lines = [
      `GLM Desktop — ${t("storage.title")}`,
      `${t("storage.total")} : ${formatBytes(report.totalBytes)}`,
      ...report.entries.map(
        (entry) =>
          `- ${entryLabel(entry.id, entry.label)} : ${formatBytes(entry.bytes)} (${entry.items})`,
      ),
    ];
    try {
      await navigator.clipboard.writeText(lines.join("\n"));
      onNotice(t("storage.copied"));
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }

  async function purge(kind: string) {
    const target = pending;
    setPending(null);
    if (!target || busy) return;
    setBusy(kind);
    setError(null);
    try {
      const result = await invoke<StoragePurgeResult>("storage_purge", { kind });
      onNotice(
        t("storage.purged", {
          kind: purgeKindLabel(kind),
          size: formatBytes(result.freedBytes),
          count: result.removedFiles + result.removedRows,
        }),
      );
      await refresh();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(null);
    }
  }

  function clearSearchHistory() {
    try {
      window.localStorage.removeItem("glm-documents-search-history");
    } catch {
      // stockage indisponible
    }
    window.dispatchEvent(new Event("glm:documents-history-cleared"));
    onNotice(t("storage.historyCleared"));
  }

  return (
    <div className="settings-subsection" data-testid="storage-center">
      <div className="data-subhead">
        <h4>
          <Database size={15} strokeWidth={1.5} /> {t("storage.title")}
        </h4>
        <div className="storage-head-actions">
          <button
            type="button"
            className="text-button"
            onClick={() => void copyReport()}
            disabled={!report}
            data-testid="storage-copy"
          >
            {t("storage.copy")}
          </button>
          <button
            type="button"
            className="cta-button"
            onClick={() => void refresh()}
            disabled={loading}
            data-testid="storage-refresh"
          >
            <RefreshCw size={13} strokeWidth={1.5} className={loading ? "spin" : undefined} />
            {t("storage.refresh")}
          </button>
        </div>
      </div>
      <p className="settings-footnote">{t("storage.hint")}</p>
      {report && (
        <p className="storage-total" data-testid="storage-total">
          <strong>
            {t("storage.total")} : {formatBytes(report.totalBytes)}
          </strong>
          {report.freeBytes != null && (
            <span>{t("storage.free", { size: formatBytes(report.freeBytes) })}</span>
          )}
        </p>
      )}
      {error && (
        <p className="settings-warning" role="alert">
          {error}
        </p>
      )}
      {report && (
        <ul className="storage-list" data-testid="storage-list">
          {report.entries.map((entry) => (
            <li key={entry.id} data-testid={`storage-entry-${entry.id}`}>
              <div className="storage-entry-main">
                <strong>{entryLabel(entry.id, entry.label)}</strong>
                <span className="settings-footnote">{entryDetail(entry.id, entry.items)}</span>
              </div>
              <span className="storage-bytes">{formatBytes(entry.bytes)}</span>
              {entry.purgeable && (
                <button
                  type="button"
                  className="text-button run-delete"
                  disabled={busy !== null}
                  onClick={() =>
                    setPending(entry.id === "embeddingCache" ? "embeddings" : "code_index")
                  }
                  data-testid={`storage-purge-${entry.id}`}
                >
                  <Trash2 size={13} strokeWidth={1.6} />
                  {t("storage.purgeAction")}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
      {!report && loading && <p className="settings-footnote">{t("storage.loading")}</p>}
      <div className="storage-footer">
        <button
          type="button"
          className="text-button"
          disabled={busy !== null}
          onClick={() => setPending("orphan_attachments")}
          data-testid="storage-purge-orphans"
        >
          <HardDrive size={13} strokeWidth={1.6} />
          {t("storage.purge.orphans")}
        </button>
        <button
          type="button"
          className="text-button"
          onClick={clearSearchHistory}
          data-testid="storage-clear-history"
        >
          <Trash2 size={13} strokeWidth={1.6} />
          {t("storage.clearHistory")}
        </button>
      </div>
      <ConfirmDialog
        open={pending !== null}
        title={t("storage.confirmTitle")}
        message={t("storage.confirmMessage", {
          kind: pending ? purgeKindLabel(pending) : "",
        })}
        confirmLabel={t("storage.purgeAction")}
        onCancel={() => setPending(null)}
        onConfirm={() => {
          if (pending) void purge(pending);
        }}
      />
    </div>
  );
}
