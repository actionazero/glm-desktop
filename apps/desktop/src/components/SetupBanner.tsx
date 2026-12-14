import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, CheckCircle2, RefreshCw, Settings2, X } from "lucide-react";
import type { ProviderTestResult, SetupStatus } from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage, inTauri } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";

/** Événement interne : une connexion a été testée ou enregistrée. */
export const PROVIDERS_CHANGED_EVENT = "glm:providers-changed";

type Feedback = { state: "ok" | "error"; text: string } | null;

/**
 * Bannière de reconfiguration du backend local (migration v19).
 *
 * Visible tant que le réglage `setup.unsloth.reconfigure` est posé. Le test
 * réussi et l'enregistrement de la clé effacent ce réglage côté backend ; la
 * bannière se retire alors d'elle-même. Aucun échec silencieux : une erreur
 * reste affichée avec son message.
 */
export function SetupBanner() {
  const locale = useAppStore((state) => state.locale);
  const setView = useAppStore((state) => state.setView);
  const setSettingsSection = useAppStore((state) => state.setSettingsSection);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const [status, setStatus] = useState<SetupStatus | null>(null);
  const [feedback, setFeedback] = useState<Feedback>(null);
  const [testing, setTesting] = useState(false);

  const load = useCallback(async () => {
    if (!inTauri()) return;
    try {
      setStatus(await invoke<SetupStatus>("unsloth_setup_status"));
    } catch {
      // Une lecture impossible ne doit pas bloquer le chat : le backend
      // réessaiera au prochain événement ou redémarrage.
      setStatus(null);
    }
  }, []);

  useEffect(() => {
    void load();
    if (!inTauri()) return;
    const reload = () => void load();
    window.addEventListener(PROVIDERS_CHANGED_EVENT, reload);
    return () => window.removeEventListener(PROVIDERS_CHANGED_EVENT, reload);
  }, [load]);

  if (!status) return null;
  const success = feedback?.state === "ok";
  if (!status.reconfigure && !success) return null;

  async function test() {
    if (!status || testing) return;
    setTesting(true);
    setFeedback(null);
    try {
      const result = await invoke<ProviderTestResult>("test_provider", {
        providerId: status.providerId,
      });
      if (result.ok) {
        setStatus({ ...status, reconfigure: false });
        setFeedback({
          state: "ok",
          text: t("setup.ok", { models: result.models }),
        });
        window.dispatchEvent(new Event(PROVIDERS_CHANGED_EVENT));
      } else {
        setFeedback({
          state: "error",
          text: t("setup.error", {
            error: result.error ?? t("setup.error.unknown"),
          }),
        });
      }
    } catch (error) {
      setFeedback({
        state: "error",
        text: t("setup.error", { error: errorMessage(error) }),
      });
    } finally {
      setTesting(false);
    }
  }

  const hint = !status.providerReady
    ? t("setup.providerMissing")
    : !status.hasKey
      ? t("setup.keyMissing")
      : null;

  return (
    <section
      className={`setup-banner ${success ? "is-ok" : ""}`}
      role={feedback?.state === "error" ? "alert" : "status"}
      data-testid="setup-banner"
      aria-labelledby="setup-banner-title"
    >
      {success ? (
        <CheckCircle2 size={17} strokeWidth={1.6} />
      ) : (
        <AlertTriangle size={17} strokeWidth={1.6} />
      )}
      <div className="setup-banner-body">
        <strong id="setup-banner-title">
          {success ? t("setup.done") : t("setup.title")}
        </strong>
        <span>
          {success
            ? feedback?.text
            : hint ?? t("setup.message")}
        </span>
        {!success && feedback?.state === "error" && (
          <span className="setup-banner-error">{feedback.text}</span>
        )}
      </div>
      {success ? (
        <button
          type="button"
          className="icon-button"
          onClick={() => setStatus(null)}
          aria-label={t("common.close")}
          title={t("common.close")}
        >
          <X size={15} />
        </button>
      ) : (
        <div className="setup-banner-actions">
          <button
            type="button"
            className="cta-button"
            onClick={() => {
              setSettingsSection("providers");
              setView("settings");
            }}
          >
            <Settings2 size={14} strokeWidth={1.5} />
            {t("setup.open")}
          </button>
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={() => void test()}
            disabled={testing}
          >
            {testing && <RefreshCw size={14} className="spin" />}
            {testing ? t("setup.testing") : t("setup.test")}
          </button>
        </div>
      )}
    </section>
  );
}
