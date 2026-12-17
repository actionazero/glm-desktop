import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Cpu, X } from "lucide-react";
import type { ProviderCatalogEntry, ProviderView } from "@glm/shared";
import { useAppStore } from "../../store/app";
import { errorMessage } from "../../lib/tauri";
import { translate, type MessageKey } from "../../i18n";
import { Toggle } from "./Toggle";

export function ProviderEditor({
  provider,
  catalog,
  onClose,
  onSaved,
}: {
  provider: ProviderView | null;
  catalog: ProviderCatalogEntry[];
  onClose: () => void;
  onSaved: () => Promise<void>;
}) {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey) => translate(locale, key);
  const [name, setName] = useState(provider?.provider.name ?? "");
  const [protocol, setProtocol] = useState(provider?.provider.protocol ?? "openai");
  const [baseUrl, setBaseUrl] = useState(provider?.provider.baseUrl ?? "");
  const [apiKey, setApiKey] = useState("");
  const [numCtx, setNumCtx] = useState("32768");
  const [enabled, setEnabled] = useState(provider?.provider.enabled ?? true);
  const [clearKey, setClearKey] = useState(false);
  const [suggestedId, setSuggestedId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (protocol !== "ollama") return;
    let cancelled = false;
    void invoke<Record<string, string>>("get_settings")
      .then((settings) => {
        if (cancelled) return;
        const id = provider?.provider.id;
        const specific = id ? settings[`ollama.numCtx.${id}`] : undefined;
        setNumCtx(specific ?? settings["ollama.numCtx"] ?? "32768");
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [protocol, provider?.provider.id]);

  async function submit() {
    if (!name.trim() || !baseUrl.trim() || busy) return;
    setBusy(true);
    setError(null);
    try {
      // « Ajouter » est une création pure (jamais un upsert) ; seul « Modifier »
      // passe par save_provider avec l'id du provider édité.
      const saved = await invoke<ProviderView>(provider ? "save_provider" : "create_provider", {
        input: {
          id: provider?.provider.id ?? suggestedId,
          name: name.trim(),
          protocol,
          baseUrl: baseUrl.trim(),
          enabled,
          apiKey: apiKey.trim() ? apiKey.trim() : null,
          clearKey,
        },
      });
      if (protocol === "ollama") {
        const parsed = Math.round(Number(numCtx));
        const value = Number.isFinite(parsed) && parsed >= 512 ? Math.min(parsed, 262144) : 32768;
        await invoke("set_setting", {
          key: `ollama.numCtx.${saved.provider.id}`,
          value: String(value),
        }).catch(() => undefined);
      }
      await onSaved();
      onClose();
    } catch (saveError) {
      setError(errorMessage(saveError));
    } finally {
      setBusy(false);
    }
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
        className="modal modal--editor"
        role="dialog"
        aria-modal="true"
        aria-labelledby="provider-editor-title"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Cpu size={18} strokeWidth={1.5} />
            </span>
            <h2 id="provider-editor-title">
              {provider ? t("settings.providers.edit") : t("settings.providers.add")}
            </h2>
          </div>
          <button
            type="button"
            className="icon-button"
            onClick={onClose}
            aria-label={t("common.close")}
          >
            <X size={17} />
          </button>
        </header>

        <div className="modal-body setting-editor">
          {!provider && (
            <label className="field">
              <span>{t("settings.providers.catalog")}</span>
              <select
                value=""
                onChange={(event) => {
                  const entry = catalog[Number(event.target.value)];
                  if (!entry) return;
                  setName(entry.name);
                  setProtocol(entry.protocol);
                  setBaseUrl(entry.baseUrl);
                  setSuggestedId(entry.id ?? null);
                }}
              >
                <option value="">—</option>
                {catalog.map((entry, index) => (
                  <option key={entry.name} value={index}>
                    {entry.name} · {entry.baseUrl}
                  </option>
                ))}
              </select>
            </label>
          )}

          <label className="field">
            <span>{t("settings.providers.name")}</span>
            <input value={name} onChange={(event) => setName(event.target.value)} autoFocus />
          </label>

          <label className="field">
            <span>{t("settings.providers.protocol")}</span>
            <select value={protocol} onChange={(event) => setProtocol(event.target.value)}>
              <option value="openai">OpenAI-compatible</option>
              <option value="anthropic">Anthropic</option>
              <option value="google">Google Gemini</option>
              <option value="ollama">{t("settings.providers.protocolOllama")}</option>
            </select>
          </label>

          <label className="field">
            <span>{t("settings.providers.baseUrl")}</span>
            <input
              value={baseUrl}
              placeholder="https://api.example.com/v1"
              onChange={(event) => setBaseUrl(event.target.value)}
            />
          </label>

          {protocol === "ollama" && (
            <label className="field">
              <span>{t("settings.providers.numCtx")}</span>
              <input
                type="number"
                min={512}
                max={262144}
                step={1024}
                value={numCtx}
                onChange={(event) => setNumCtx(event.target.value)}
              />
              <span className="field-hint">{t("settings.providers.numCtxHint")}</span>
            </label>
          )}

          {protocol !== "ollama" && (
            <label className="field">
              <span>{t("settings.providers.apiKey")}</span>
              <input
                type="password"
                value={apiKey}
                placeholder={provider?.keyHint ?? t("settings.providers.apiKeyHint")}
                onChange={(event) => setApiKey(event.target.value)}
                autoComplete="off"
              />
              <span className="field-hint">{t("settings.providers.apiKeyHint")}</span>
            </label>
          )}

          <Toggle checked={enabled} onChange={setEnabled} label={t("settings.providers.enabled")} />
          {provider?.hasKey && (
            <Toggle
              checked={clearKey}
              onChange={setClearKey}
              label={t("settings.providers.clearKey")}
            />
          )}

          {error && (
            <p className="setting-error" role="alert">
              {error}
            </p>
          )}
        </div>

        <div className="modal-body">
          <div className="modal-actions">
            <button type="button" className="cta-button" onClick={onClose}>
              {t("common.cancel")}
            </button>
            <button
              type="button"
              className="cta-button cta-primary"
              onClick={() => void submit()}
              disabled={!name.trim() || !baseUrl.trim() || busy}
            >
              {t("common.save")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
