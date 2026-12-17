import { useCallback, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { FileJson, FolderOpen, Upload } from "lucide-react";
import type { ImportFormat, ImportPreviewResponse, ImportReport } from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

const FORMATS: ImportFormat[] = ["auto", "chatgpt", "claude", "glm"];

export function SettingsImport({ onNotice }: { onNotice: (text: string) => void }) {
  const locale = useAppStore((state) => state.locale);
  const [format, setFormat] = useState<ImportFormat>("auto");
  const [file, setFile] = useState<string | null>(null);
  const [preview, setPreview] = useState<ImportPreviewResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const date = (ms: number) =>
    ms > 0
      ? new Date(ms).toLocaleString(locale, { dateStyle: "medium", timeStyle: "short" })
      : t("settings.import.unknownDate");

  const analyze = useCallback(async (path: string, nextFormat: ImportFormat) => {
    setBusy(true);
    setError(null);
    try {
      const result = await invoke<ImportPreviewResponse>("conversations_preview", {
        path,
        format: nextFormat === "auto" ? null : nextFormat,
      });
      setPreview(result);
    } catch (cause) {
      setPreview(null);
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  }, []);

  const choose = async () => {
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      if (typeof selected !== "string") return;
      setFile(selected);
      setPreview(null);
      await analyze(selected, format);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  };

  const changeFormat = async (value: ImportFormat) => {
    setFormat(value);
    if (file) await analyze(file, value);
  };

  const confirmImport = async () => {
    if (!file) return;
    setConfirmOpen(false);
    setBusy(true);
    setError(null);
    try {
      const report = await invoke<ImportReport>("conversations_import", {
        path: file,
        format: format === "auto" ? null : format,
      });
      onNotice(
        t("settings.import.done", {
          imported: report.imported,
          skipped: report.skipped,
          messages: report.messages,
        }),
      );
      await analyze(file, format);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <h3>{t("settings.section.import")}</h3>
      <p className="settings-footnote">{t("settings.import.intro")}</p>

      <div className="setting-row">
        <div>
          <strong>{t("settings.import.format")}</strong>
          <p>{t("settings.import.formatHint")}</p>
        </div>
        <select
          value={format}
          disabled={busy}
          onChange={(event) => void changeFormat(event.target.value as ImportFormat)}
        >
          {FORMATS.map((entry) => (
            <option key={entry} value={entry}>
              {t(`settings.import.format.${entry}` as MessageKey)}
            </option>
          ))}
        </select>
      </div>

      <div className="setting-row">
        <div>
          <strong>{t("settings.import.file")}</strong>
          <p>{file ?? t("settings.import.noFile")}</p>
        </div>
        <button type="button" className="cta-button" disabled={busy} onClick={() => void choose()}>
          <FolderOpen size={13} />
          {t("settings.import.choose")}
        </button>
      </div>

      {busy && <p className="settings-footnote">{t("settings.import.working")}</p>}

      {preview && (
        <div className="settings-subsection">
          <h4>{t("settings.import.previewTitle")}</h4>
          <p className="settings-footnote">
            {t("settings.import.summary", {
              total: preview.total,
              format: preview.format,
              duplicates: preview.duplicates,
            })}
          </p>
          <div className="approval-list">
            {preview.items.slice(0, 12).map((item, index) => (
              <div className="approval-row" key={`${item.sourceId}-${index}`}>
                <div>
                  <strong>
                    {item.title}{" "}
                    {item.duplicate && (
                      <span className="documents-count-badge">
                        {t("settings.import.duplicate")}
                      </span>
                    )}
                  </strong>
                  <span>
                    {t("settings.import.itemMeta", {
                      count: item.messageCount,
                      date: date(item.createdAt),
                    })}
                  </span>
                  {item.excerpt && <span>« {item.excerpt} »</span>}
                </div>
              </div>
            ))}
          </div>
          {preview.items.length > 12 && (
            <p className="settings-footnote">
              {t("settings.import.more", { count: preview.items.length - 12 })}
            </p>
          )}
          <div className="setting-row">
            <div>
              <strong>{t("settings.import.action")}</strong>
              <p>
                {preview.newCount === 0
                  ? t("settings.import.allDuplicates")
                  : t("settings.import.actionHint", { count: preview.newCount })}
              </p>
            </div>
            <button
              type="button"
              className="cta-button"
              disabled={busy || preview.newCount === 0}
              onClick={() => setConfirmOpen(true)}
            >
              <Upload size={13} />
              {t("settings.import.import")}
            </button>
          </div>
        </div>
      )}

      {!preview && !busy && (
        <div className="gallery-empty">
          <FileJson size={26} strokeWidth={1.4} />
          <div>
            <strong>{t("settings.import.emptyTitle")}</strong>
            <p>{t("settings.import.emptyHint")}</p>
          </div>
        </div>
      )}

      {error && (
        <p className="settings-warning" role="alert">
          {error}
        </p>
      )}

      <ConfirmDialog
        open={confirmOpen}
        title={t("settings.import.confirmTitle")}
        message={t("settings.import.confirmMessage", {
          count: preview?.newCount ?? 0,
        })}
        confirmLabel={t("settings.import.import")}
        onConfirm={() => void confirmImport()}
        onCancel={() => setConfirmOpen(false)}
      />
    </>
  );
}
