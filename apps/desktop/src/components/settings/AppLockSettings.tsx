import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Lock, LockOpen } from "lucide-react";
import { errorMessage } from "../../lib/tauri";
import { useLockStore } from "../../store/lock";
import { useSettingsContext } from "./context";

export function AppLockSettings() {
  const { t, setNotice } = useSettingsContext();
  const status = useLockStore((state) => state.status);
  const busy = useLockStore((state) => state.busy);
  const refresh = useLockStore((state) => state.refresh);
  const enable = useLockStore((state) => state.enable);
  const disable = useLockStore((state) => state.disable);
  const [passphrase, setPassphrase] = useState("");
  const [confirm, setConfirm] = useState("");
  const [current, setCurrent] = useState("");
  const [idle, setIdle] = useState(15);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    if (status?.idleMinutes) setIdle(status.idleMinutes);
  }, [status?.idleMinutes]);

  async function activate() {
    setError(null);
    if (passphrase.trim().length < 8) {
      setError(t("settings.privacy.lock.tooShort"));
      return;
    }
    if (passphrase.trim() !== confirm.trim()) {
      setError(t("settings.privacy.lock.mismatch"));
      return;
    }
    const ok = await enable(passphrase.trim(), idle);
    if (ok) {
      setPassphrase("");
      setConfirm("");
      setNotice(t("settings.privacy.lock.enabled"));
    } else {
      setError(useLockStore.getState().error ?? t("settings.privacy.lock.enableFailed"));
    }
  }

  async function deactivate() {
    setError(null);
    if (!current.trim()) {
      setError(t("settings.privacy.lock.currentRequired"));
      return;
    }
    const ok = await disable(current);
    if (ok) {
      setCurrent("");
      setNotice(t("settings.privacy.lock.disabled"));
    } else {
      setError(useLockStore.getState().error ?? t("settings.privacy.lock.disableFailed"));
    }
  }

  async function applyIdle() {
    setError(null);
    try {
      const clamped = Math.min(120, Math.max(1, Math.round(idle)));
      await invoke("set_setting", {
        key: "security.appLockIdleMin",
        value: String(clamped),
      });
      setIdle(clamped);
      await refresh();
      setNotice(t("settings.privacy.lock.idleUpdated"));
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }

  return (
    <div className="settings-subsection" data-testid="app-lock-settings">
      <h4>{t("settings.privacy.lock.title")}</h4>
      <p className="settings-footnote">{t("settings.privacy.lock.hint")}</p>
      {status?.enabled ? (
        <>
          <p className="settings-footnote app-lock-active" role="status">
            <Lock size={13} strokeWidth={1.8} />
            {t("settings.privacy.lock.active", { minutes: status.idleMinutes })}
          </p>
          <div className="setting-row">
            <div>
              <strong>{t("settings.privacy.lock.idle")}</strong>
              <p>{t("settings.privacy.lock.idleHint")}</p>
            </div>
            <div className="app-lock-inline">
              <input
                className="setting-number"
                type="number"
                min={1}
                max={120}
                aria-label={t("settings.privacy.lock.idle")}
                value={idle}
                onChange={(event) => setIdle(Number(event.target.value) || 1)}
              />
              <button
                type="button"
                className="text-button"
                onClick={() => void applyIdle()}
                data-testid="app-lock-idle-apply"
              >
                {t("settings.privacy.lock.apply")}
              </button>
            </div>
          </div>
          <div className="setting-row">
            <div>
              <strong>{t("settings.privacy.lock.disable")}</strong>
              <p>{t("settings.privacy.lock.disableHint")}</p>
            </div>
            <div className="app-lock-inline">
              <input
                type="password"
                autoComplete="current-password"
                aria-label={t("settings.privacy.lock.current")}
                placeholder={t("settings.privacy.lock.current")}
                value={current}
                onChange={(event) => setCurrent(event.target.value)}
                data-testid="app-lock-current"
              />
              <button
                type="button"
                className="cta-button cta-ghost"
                onClick={() => void deactivate()}
                disabled={busy}
                data-testid="app-lock-disable"
              >
                <LockOpen size={13} strokeWidth={1.8} />
                {t("settings.privacy.lock.disable")}
              </button>
            </div>
          </div>
        </>
      ) : (
        <>
          <label className="field">
            <span>{t("settings.privacy.lock.passphrase")}</span>
            <input
              type="password"
              autoComplete="new-password"
              value={passphrase}
              placeholder={t("settings.privacy.lock.passphrasePlaceholder")}
              onChange={(event) => setPassphrase(event.target.value)}
              data-testid="app-lock-passphrase"
            />
          </label>
          <label className="field">
            <span>{t("settings.privacy.lock.confirm")}</span>
            <input
              type="password"
              autoComplete="new-password"
              value={confirm}
              onChange={(event) => setConfirm(event.target.value)}
              data-testid="app-lock-confirm"
            />
          </label>
          <div className="setting-row">
            <div>
              <strong>{t("settings.privacy.lock.idle")}</strong>
              <p>{t("settings.privacy.lock.idleHint")}</p>
            </div>
            <input
              className="setting-number"
              type="number"
              min={1}
              max={120}
              aria-label={t("settings.privacy.lock.idle")}
              value={idle}
              onChange={(event) => setIdle(Number(event.target.value) || 1)}
              data-testid="app-lock-idle"
            />
          </div>
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={() => void activate()}
            disabled={busy}
            data-testid="app-lock-enable"
          >
            <Lock size={13} strokeWidth={1.8} />
            {t("settings.privacy.lock.enable")}
          </button>
        </>
      )}
      {error && (
        <p className="settings-warning" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
