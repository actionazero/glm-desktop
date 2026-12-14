import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, ExternalLink, KeyRound, Loader2, PlugZap, RefreshCw } from "lucide-react";
import type {
  ProviderView,
  ProviderTestResult,
  UnslothStatus,
} from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage, inTauri } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { useChatStore } from "../store/chat";

const DEFAULT_URL = "http://127.0.0.1:8888/v1";

type Feedback = { state: "ok" | "error"; text: string } | null;

export function UnslothPanel({ onSaved }: { onSaved?: () => void }) {
  const locale = useAppStore((state) => state.locale);
  const refreshProviders = useChatStore((state) => state.refreshProviders);
  const refreshModels = useChatStore((state) => state.refreshModels);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const [status, setStatus] = useState<UnslothStatus | null>(null);
  const [url, setUrl] = useState(DEFAULT_URL);
  const [apiKey, setApiKey] = useState("");
  const [clearKey, setClearKey] = useState(false);
  const [feedback, setFeedback] = useState<Feedback>(null);
  const [busy, setBusy] = useState<"status" | "save" | "test" | "open" | null>(null);

  const refresh = useCallback(async () => {
    if (!inTauri()) return;
    setBusy("status");
    try {
      const next = await invoke<UnslothStatus>("unsloth_status");
      setStatus(next);
      setUrl(next.baseUrl || DEFAULT_URL);
      setFeedback((current) =>
        current && current.state === "error"
          ? { state: "error", text: next.error ?? current.text }
          : current,
      );
    } catch (error) {
      setFeedback({ state: "error", text: errorMessage(error) });
    } finally {
      setBusy(null);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function save() {
    if (!url.trim() || busy) return;
    setBusy("save");
    setFeedback(null);
    try {
      const providerId = status?.providerId ?? "unsloth-local";
      await invoke<ProviderView>("save_provider", {
        input: {
          id: providerId,
          name: status?.providerName ?? "Unsloth Studio (local)",
          protocol: "unsloth",
          baseUrl: url.trim(),
          enabled: true,
          apiKey: apiKey.trim() ? apiKey.trim() : null,
          clearKey,
        },
      });
      setApiKey("");
      setClearKey(false);
      setFeedback({ state: "ok", text: t("settings.unsloth.saved") });
      window.dispatchEvent(new Event("glm:providers-changed"));
      onSaved?.();
      await refreshProviders();
      await refresh();
      await refreshModels();
    } catch (error) {
      setFeedback({ state: "error", text: errorMessage(error) });
    } finally {
      setBusy(null);
    }
  }

  async function test() {
    if (!url.trim() || busy) return;
    setBusy("test");
    setFeedback(null);
    try {
      const result = await invoke<ProviderTestResult>("test_provider_draft", {
        input: {
          protocol: "unsloth",
          baseUrl: url.trim(),
          apiKey: apiKey.trim() ? apiKey.trim() : null,
          providerId: status?.providerId ?? "unsloth-local",
        },
      });
      setFeedback(
        result.ok
          ? {
              state: "ok",
              text: t("settings.unsloth.testOk", {
                latency: result.latencyMs,
                models: result.models,
              }),
            }
          : {
              state: "error",
              text: result.error ?? t("settings.unsloth.testError"),
            },
      );
    } catch (error) {
      setFeedback({ state: "error", text: errorMessage(error) });
    } finally {
      setBusy(null);
      window.dispatchEvent(new Event("glm:providers-changed"));
    }
  }

  async function openStudio() {
    if (busy) return;
    setBusy("open");
    setFeedback(null);
    try {
      const message = await invoke<string>("unsloth_open_studio");
      setFeedback({
        state: "ok",
        text: `${message} · ${t("settings.unsloth.openHint")}`,
      });
    } catch (error) {
      setFeedback({ state: "error", text: errorMessage(error) });
    } finally {
      setBusy(null);
    }
  }

  const reachable = status?.reachable ?? false;
  const authenticated = status?.authenticated ?? false;
  const loaded = status?.models.filter((model) => model.loaded) ?? [];
  const level = !status
    ? "idle"
    : reachable && authenticated
      ? "ok"
      : reachable
        ? "warn"
        : "error";

  return (
    <section className="unsloth-panel" aria-labelledby="unsloth-panel-title">
      <header className="unsloth-panel-head">
        <div className="unsloth-panel-title">
          <span className={`unsloth-dot is-${level}`} aria-hidden="true" />
          <div>
            <h4 id="unsloth-panel-title">{t("settings.unsloth.title")}</h4>
            <p>
              {!status
                ? t("settings.unsloth.status.unknown")
                : !reachable
                  ? t("settings.unsloth.status.unreachable", {
                      url: status.baseUrl,
                    })
                  : !authenticated
                    ? t("settings.unsloth.status.unauthorized")
                    : loaded.length > 0
                      ? t("settings.unsloth.status.loaded", {
                          count: loaded.length,
                          model: loaded[0]?.id ?? "",
                        })
                      : t("settings.unsloth.status.none")}
            </p>
          </div>
        </div>
        <div className="unsloth-panel-actions">
          <button
            type="button"
            className="icon-button"
            onClick={() => void refresh()}
            title={t("settings.unsloth.refresh")}
            aria-label={t("settings.unsloth.refresh")}
            disabled={busy !== null}
          >
            <RefreshCw size={15} className={busy === "status" ? "spin" : undefined} />
          </button>
          <button
            type="button"
            className="cta-button"
            onClick={() => void openStudio()}
            disabled={busy !== null}
          >
            {busy === "open" ? (
              <Loader2 size={14} className="spin" />
            ) : (
              <ExternalLink size={14} />
            )}
            {t("settings.unsloth.open")}
          </button>
        </div>
      </header>

      <div className="unsloth-fields">
        <label className="field">
          <span>{t("settings.unsloth.url")}</span>
          <input
            value={url}
            placeholder={DEFAULT_URL}
            onChange={(event) => setUrl(event.target.value)}
            spellCheck={false}
          />
          <span className="field-hint">{t("settings.unsloth.urlHint")}</span>
        </label>
        <label className="field">
          <span>{t("settings.unsloth.apiKey")}</span>
          <input
            type="password"
            value={apiKey}
            placeholder={status?.keyHint ?? t("settings.unsloth.apiKeyHint")}
            onChange={(event) => setApiKey(event.target.value)}
            autoComplete="off"
          />
          <span className="field-hint">
            {status?.hasKey
              ? t("settings.unsloth.keyStored", {
                  hint: status.keyHint ?? "••••",
                })
              : t("settings.unsloth.keyMissing")}
          </span>
        </label>
        {status?.hasKey && (
          <label className="unsloth-clear">
            <input
              type="checkbox"
              checked={clearKey}
              onChange={(event) => setClearKey(event.target.checked)}
            />
            {t("settings.providers.clearKey")}
          </label>
        )}
      </div>

      <div className="unsloth-buttons">
        <button
          type="button"
          className="cta-button"
          onClick={() => void test()}
          disabled={busy !== null || !url.trim()}
        >
          {busy === "test" ? (
            <Loader2 size={14} className="spin" />
          ) : (
            <PlugZap size={14} />
          )}
          {busy === "test"
            ? t("settings.unsloth.testing")
            : t("settings.unsloth.test")}
        </button>
        <button
          type="button"
          className="cta-button cta-primary"
          onClick={() => void save()}
          disabled={busy !== null || !url.trim()}
        >
          {busy === "save" ? (
            <Loader2 size={14} className="spin" />
          ) : (
            <KeyRound size={14} />
          )}
          {t("common.save")}
        </button>
      </div>

      {feedback && (
        <p
          className={`unsloth-feedback is-${feedback.state}`}
          role={feedback.state === "error" ? "alert" : "status"}
        >
          {feedback.state === "ok" && <Check size={13} />}
          {feedback.text}
        </p>
      )}

      {status && (
        <div className="unsloth-summary">
          <div className="unsloth-models">
            <span className="unsloth-summary-title">
              {t("settings.unsloth.models")}
            </span>
            {status.models.length === 0 ? (
              <p className="unsloth-empty">{t("settings.unsloth.modelsEmpty")}</p>
            ) : (
              <ul>
                {status.models.map((model) => (
                  <li key={model.id}>
                    <span className="unsloth-model-name" title={model.id}>
                      {model.id}
                    </span>
                    <span
                      className={`unsloth-model-badge ${
                        model.loaded ? "is-loaded" : "is-available"
                      }`}
                    >
                      {model.loaded
                        ? t("model.loaded")
                        : t("model.available")}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </div>
          <div className="unsloth-embedding">
            <span className="unsloth-summary-title">
              {t("settings.unsloth.embeddings")}
            </span>
            {status.embedding.ready && status.embeddingDimension ? (
              <p className="unsloth-ok">
                <Check size={13} />
                {t("settings.unsloth.embeddingOk", {
                  model: status.embedding.model,
                  dim: status.embeddingDimension,
                })}
              </p>
            ) : (
              <p className="unsloth-warn">
                {status.embeddingError ??
                  status.embedding.error ??
                  t("settings.unsloth.embeddingMissing")}
              </p>
            )}
          </div>
          {!status.binaryPath && (
            <p className="unsloth-warn">{t("settings.unsloth.binaryMissing")}</p>
          )}
          <p className="unsloth-hint">
            {t("settings.unsloth.hint")}
          </p>
        </div>
      )}
    </section>
  );
}
