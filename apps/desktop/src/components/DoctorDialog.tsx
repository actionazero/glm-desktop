import { useEffect, useRef, useState } from "react";
import { Stethoscope, X } from "lucide-react";
import type { DataDoctorReport } from "@glm/shared";
import { useAppStore } from "../store/app";
import { translate } from "../i18n";
import { dataDoctor } from "../lib/backup";
import { DotAvatar } from "./DotAvatar";
import { trapFocus } from "../lib/focusTrap";

function formatBytes(value: number): string {
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1)} Mo`;
  if (value >= 1_000) return `${Math.round(value / 1_000)} ko`;
  return `${value} o`;
}

export function DoctorDialog() {
  const open = useAppStore((state) => state.doctorOpen);
  const setOpen = useAppStore((state) => state.setDoctorOpen);
  const appInfo = useAppStore((state) => state.appInfo);
  const locale = useAppStore((state) => state.locale);
  const t = (key: Parameters<typeof translate>[1], vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const closeRef = useRef<HTMLButtonElement>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const previousFocus = useRef<HTMLElement | null>(null);
  const [data, setData] = useState<DataDoctorReport | null>(null);

  useEffect(() => {
    if (!open) return;
    previousFocus.current = document.activeElement as HTMLElement | null;
    closeRef.current?.focus();
    let cancelled = false;
    setData(null);
    void dataDoctor()
      .then((report) => {
        if (!cancelled) setData(report);
      })
      .catch(() => undefined);
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => {
      cancelled = true;
      window.removeEventListener("keydown", onKey);
      const previous = previousFocus.current;
      if (previous?.isConnected) previous.focus();
    };
  }, [open, setOpen]);

  if (!open) return null;

  const rows: Array<[string, string]> = appInfo
    ? [
        [t("doctor.version"), appInfo.version],
        [t("doctor.tauri"), appInfo.tauriVersion],
        [t("doctor.dataDir"), appInfo.dataDir],
        [t("doctor.platform"), appInfo.platform],
        [t("doctor.arch"), appInfo.arch],
        [t("doctor.mode"), appInfo.debug ? t("doctor.debug") : t("doctor.release")],
      ]
    : [];

  const dataRows: Array<[string, string]> = data
    ? [
        [
          t("doctor.data.integrity"),
          data.integrityOk ? t("doctor.data.ok") : t("doctor.data.corrupted"),
        ],
        [t("doctor.data.size"), formatBytes(data.databaseBytes)],
        [t("doctor.data.schema"), `v${data.schemaVersion}`],
        [t("doctor.data.sessions"), String(data.counts.sessions)],
        [t("doctor.data.messages"), String(data.counts.messages)],
        [
          t("doctor.data.lastBackup"),
          data.lastBackup ? `${data.lastBackup.name} · ${formatBytes(data.lastBackup.bytes)}` : "—",
        ],
        [
          t("doctor.data.bundle"),
          data.lastBundleIntegrity === null
            ? "—"
            : data.lastBundleIntegrity
              ? t("doctor.data.ok")
              : t("doctor.data.corrupted"),
        ],
        [
          t("doctor.data.encryption"),
          data.lastBundleEncrypted == null
            ? "—"
            : data.lastBundleEncrypted
              ? t("doctor.data.encryptedAge")
              : t("doctor.data.unencrypted"),
        ],
        [t("doctor.data.backups"), t("doctor.data.backupsCount", { count: data.backups.length })],
      ]
    : [];

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onClick={(event) => {
        if (event.target === event.currentTarget) {
          setOpen(false);
        }
      }}
    >
      <div
        ref={dialogRef}
        onKeyDownCapture={(event) => trapFocus(event, dialogRef.current)}
        className="modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="doctor-title"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Stethoscope size={18} strokeWidth={1.5} />
            </span>
            <h2 id="doctor-title">{t("doctor.title")}</h2>
          </div>
          <button
            ref={closeRef}
            type="button"
            className="icon-button"
            onClick={() => setOpen(false)}
            title={t("doctor.close")}
            aria-label={t("doctor.close")}
          >
            <X size={17} strokeWidth={1.5} />
          </button>
        </header>

        <div className="modal-body">
          <div className="doctor-hero">
            <DotAvatar seed="glm" size={56} state="happy" name="GLM" />
            <p>{t("doctor.note")}</p>
          </div>

          {appInfo ? (
            <dl className="doctor-grid">
              {rows.map(([label, value]) => (
                <div className="doctor-row" key={label}>
                  <dt>{label}</dt>
                  <dd title={value}>{value}</dd>
                </div>
              ))}
            </dl>
          ) : (
            <p className="doctor-loading">{t("doctor.loading")}</p>
          )}

          <h3 className="doctor-section-title">{t("doctor.data.title")}</h3>
          {data ? (
            <dl className="doctor-grid" data-testid="doctor-data">
              {dataRows.map(([label, value]) => (
                <div className="doctor-row" key={label}>
                  <dt>{label}</dt>
                  <dd title={value}>{value}</dd>
                </div>
              ))}
            </dl>
          ) : (
            <p className="doctor-loading">{t("doctor.loading")}</p>
          )}
        </div>
      </div>
    </div>
  );
}
