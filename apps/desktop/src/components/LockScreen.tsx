import { useEffect, useRef, useState } from "react";
import { Lock, Unlock } from "lucide-react";
import { useAppStore } from "../store/app";
import { useLockStore } from "../store/lock";
import { translate, type MessageKey } from "../i18n";

export function LockScreen() {
  const locale = useAppStore((state) => state.locale);
  const busy = useLockStore((state) => state.busy);
  const storeError = useLockStore((state) => state.error);
  const verify = useLockStore((state) => state.verify);
  const clearError = useLockStore((state) => state.clearError);
  const [passphrase, setPassphrase] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const t = (key: MessageKey) => translate(locale, key);

  useEffect(() => {
    inputRef.current?.focus();
    return () => clearError();
  }, [clearError]);

  async function submit() {
    if (!passphrase || busy) return;
    setMessage(null);
    const ok = await verify(passphrase);
    if (!ok) {
      setMessage(t("lock.wrong"));
      setPassphrase("");
      inputRef.current?.focus();
    }
  }

  return (
    <div className="lock-screen" role="dialog" aria-modal="true" aria-labelledby="lock-title">
      <form
        className="lock-card"
        onSubmit={(event) => {
          event.preventDefault();
          void submit();
        }}
      >
        <span className="lock-badge" aria-hidden="true">
          <Lock size={22} strokeWidth={1.7} />
        </span>
        <h1 id="lock-title">{t("lock.title")}</h1>
        <p className="lock-subtitle">{t("lock.subtitle")}</p>
        <label className="field lock-field">
          <span>{t("lock.passphrase")}</span>
          <input
            ref={inputRef}
            type="password"
            autoComplete="current-password"
            value={passphrase}
            disabled={busy}
            aria-label={t("lock.passphrase")}
            placeholder={t("lock.placeholder")}
            onChange={(event) => setPassphrase(event.target.value)}
          />
        </label>
        {(message || storeError) && (
          <p className="lock-error" role="alert">
            {message ?? storeError}
          </p>
        )}
        <button
          type="submit"
          className="cta-button cta-primary lock-submit"
          disabled={busy || passphrase.length === 0}
        >
          <Unlock size={15} strokeWidth={1.8} />
          {busy ? t("lock.unlocking") : t("lock.unlock")}
        </button>
      </form>
    </div>
  );
}
