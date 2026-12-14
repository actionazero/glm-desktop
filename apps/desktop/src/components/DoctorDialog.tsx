import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ExternalLink, RefreshCw, Stethoscope, X } from "lucide-react";
import type { UnslothCheck, UnslothStatus } from "@glm/shared";
import { useAppStore } from "../store/app";
import { translate, type MessageKey } from "../i18n";
import { errorMessage, inTauri } from "../lib/tauri";
import { DotAvatar } from "./DotAvatar";

const CHECK_LABEL: Record<UnslothCheck["id"], MessageKey> = {
  binary: "doctor.unsloth.binary",
  studio: "doctor.unsloth.studio",
  auth: "doctor.unsloth.auth",
  model: "doctor.unsloth.model",
  embeddings: "doctor.unsloth.embeddings",
};

const STATE_LABEL: Record<UnslothCheck["state"], MessageKey> = {
  ok: "doctor.state.ok",
  warn: "doctor.state.warn",
  error: "doctor.state.error",
};

export function DoctorDialog() {
  const open = useAppStore((state) => state.doctorOpen);
  const setOpen = useAppStore((state) => state.setDoctorOpen);
  const appInfo = useAppStore((state) => state.appInfo);
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const closeRef = useRef<HTMLButtonElement>(null);

  const [status, setStatus] = useState<UnslothStatus | null>(null);
  const [statusError, setStatusError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [opening, setOpening] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    closeRef.current?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, setOpen]);

  const refresh = useCallback(async () => {
    if (!inTauri()) {
      setStatusError(translate(locale, "doctor.unsloth.offline"));
      return;
    }
    setLoading(true);
    setStatusError(null);
    try {
      setStatus(await invoke<UnslothStatus>("unsloth_status"));
    } catch (error) {
      setStatusError(errorMessage(error));
    } finally {
    setLoading(false);
    }
  }, [locale]);

  useEffect(() => {
    if (open) void refresh();
  }, [open, refresh]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 4000);
    return () => window.clearTimeout(timer);
  }, [notice]);

  async function openStudio() {
    if (opening) return;
    setOpening(true);
    try {
      setNotice(await invoke<string>("unsloth_open_studio"));
    } catch (error) {
      setStatusError(errorMessage(error));
    } finally {
      setOpening(false);
    }
  }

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
            <X size={17} />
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

          <section className="doctor-unsloth" aria-labelledby="doctor-unsloth-title">
            <header className="doctor-unsloth-head">
              <div>
                <h3 id="doctor-unsloth-title">{t("doctor.unsloth.title")}</h3>
                {status && (
                  <p className="doctor-unsloth-url">{status.baseUrl}</p>
                )}
              </div>
              <div className="doctor-unsloth-actions">
                <button
                  type="button"
                  className="icon-button"
                  onClick={() => void refresh()}
                  title={t("doctor.unsloth.refresh")}
                  aria-label={t("doctor.unsloth.refresh")}
                  disabled={loading}
                >
                  <RefreshCw size={15} className={loading ? "spin" : undefined} />
                </button>
                <button
                  type="button"
                  className="cta-button"
                  onClick={() => void openStudio()}
                  disabled={opening}
                >
                  <ExternalLink size={14} />
                  {t("doctor.unsloth.open")}
                </button>
              </div>
            </header>

            {loading && !status && (
              <p className="doctor-loading">{t("doctor.unsloth.checking")}</p>
            )}
            {statusError && (
              <p className="doctor-error" role="alert">
                {t("doctor.unsloth.error", { error: statusError })}
              </p>
            )}

            {status && (
              <ul className="doctor-checks">
                {status.checks.map((check) => (
                  <li
                    key={check.id}
                    className={`doctor-check is-${check.state}`}
                  >
                    <span
                      className={`doctor-check-dot is-${check.state}`}
                      aria-hidden="true"
                    />
                    <div>
                      <strong>{t(CHECK_LABEL[check.id])}</strong>
                      {check.detail && <span>{check.detail}</span>}
                    </div>
                    <span className="doctor-check-state">
                      {t(STATE_LABEL[check.state])}
                    </span>
                  </li>
                ))}
              </ul>
            )}

            {status && status.models.length > 0 && (
              <div className="doctor-models">
                <span className="doctor-models-title">
                  {t("doctor.unsloth.models")}
                </span>
                <ul>
                  {status.models.map((model) => (
                    <li key={model.id}>
                      <span className="doctor-model-name" title={model.id}>
                        {model.id}
                      </span>
                      {model.loaded && (
                        <span className="model-loaded is-loaded">
                          {t("model.loaded")}
                        </span>
                      )}
                    </li>
                  ))}
                </ul>
              </div>
            )}

            <p className="doctor-unsloth-hint">{t("doctor.unsloth.hint")}</p>
            {notice && (
              <p className="doctor-notice" role="status">
                {notice}
              </p>
            )}
          </section>
        </div>
      </div>
    </div>
  );
}
