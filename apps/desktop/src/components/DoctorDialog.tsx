import { useEffect, useRef } from "react";
import { Stethoscope, X } from "lucide-react";
import { useAppStore } from "../store/app";
import { translate } from "../i18n";
import { DotAvatar } from "./DotAvatar";

export function DoctorDialog() {
  const open = useAppStore((state) => state.doctorOpen);
  const setOpen = useAppStore((state) => state.setDoctorOpen);
  const appInfo = useAppStore((state) => state.appInfo);
  const locale = useAppStore((state) => state.locale);
  const t = (key: Parameters<typeof translate>[1]) => translate(locale, key);
  const closeRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) return;
    closeRef.current?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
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

  return (
    <div className="modal-backdrop" onClick={() => setOpen(false)}>
      <div
        className="modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="doctor-title"
        onClick={(event) => event.stopPropagation()}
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
        </div>
      </div>
    </div>
  );
}
