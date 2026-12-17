import { bytes } from "./format";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

export function SettingsDocuments() {
  const { setView, documentStats, providers, t, update, get } = useSettingsContext();

  return (
    <>
      <h3>{t("settings.section.documents")}</h3>
      <p className="settings-footnote">{t("settings.documents.providerHint")}</p>
      <div className="setting-row">
        <div>
          <strong>{t("settings.documents.provider")}</strong>
          <p>{t("settings.documents.providerHint")}</p>
        </div>
        <select
          value={get("documents.embedProvider", "ollama")}
          onChange={(event) => update("documents.embedProvider", event.target.value)}
        >
          <option value="ollama">Ollama (local)</option>
          <option value="openai">OpenAI-compatible</option>
          <option value="local">{t("settings.documents.local")}</option>
        </select>
      </div>
      {get("documents.embedProvider", "ollama") !== "local" && (
        <div className="setting-row">
          <div>
            <strong>{t("settings.documents.model")}</strong>
            <p>{t("settings.documents.modelHint")}</p>
          </div>
          <input
            type="text"
            value={get(
              "documents.embedModel",
              get("documents.embedProvider", "ollama") === "openai"
                ? "text-embedding-3-small"
                : "nomic-embed-text",
            )}
            placeholder="nomic-embed-text"
            onChange={(event) => update("documents.embedModel", event.target.value)}
          />
        </div>
      )}
      {get("documents.embedProvider", "ollama") === "openai" && (
        <div className="setting-row">
          <div>
            <strong>{t("settings.documents.providerId")}</strong>
            <p>{t("settings.documents.providerIdHint")}</p>
          </div>
          <select
            value={get("documents.embedProviderId", "")}
            onChange={(event) => update("documents.embedProviderId", event.target.value)}
          >
            <option value="">—</option>
            {providers
              .filter((entry) => entry.provider.protocol !== "ollama")
              .map((entry) => (
                <option key={entry.provider.id} value={entry.provider.id}>
                  {entry.provider.name}
                </option>
              ))}
          </select>
        </div>
      )}
      {get("documents.embedProvider", "ollama") !== "local" && (
        <div className="setting-row">
          <div>
            <strong>{t("settings.documents.baseUrl")}</strong>
            <p>{t("settings.documents.baseUrlHint")}</p>
          </div>
          <input
            type="text"
            value={get("documents.embedBaseUrl", "")}
            placeholder="http://127.0.0.1:11434"
            onChange={(event) => update("documents.embedBaseUrl", event.target.value)}
          />
        </div>
      )}
      <div className="setting-row">
        <div>
          <strong>{t("settings.documents.topK")}</strong>
          <p>{t("settings.documents.topKHint")}</p>
        </div>
        <input
          type="number"
          min={1}
          max={50}
          value={get("documents.topK", "8")}
          onChange={(event) => update("documents.topK", event.target.value)}
        />
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.documents.quota")}</strong>
          <p>{t("settings.documents.quotaHint")}</p>
        </div>
        <input
          type="number"
          min={16}
          max={8192}
          value={get("documents.quotaMb", "512")}
          onChange={(event) => update("documents.quotaMb", event.target.value)}
        />
      </div>
      <Toggle
        checked={get("documents.inject", "false") === "true"}
        onChange={(value) => update("documents.inject", value ? "true" : "false")}
        label={t("documents.inject")}
        hint={t("documents.injectHint")}
      />
      <Toggle
        checked={get("documents.autoRag", "false") === "true"}
        onChange={(value) => update("documents.autoRag", value ? "true" : "false")}
        label={t("documents.autoRag")}
        hint={t("documents.autoRagHint")}
      />
      <div className="setting-row">
        <div>
          <strong>{t("documents.autoRagThreshold")}</strong>
          <p>{t("documents.autoRagThresholdHint")}</p>
        </div>
        <input
          type="number"
          min={0}
          max={1}
          step={0.001}
          disabled={get("documents.autoRag", "false") !== "true"}
          value={get("documents.autoRagThreshold", "0.010")}
          onChange={(event) => update("documents.autoRagThreshold", event.target.value)}
        />
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("documents.title")}</strong>
          <p>
            {documentStats
              ? t("settings.documents.stats", {
                  documents: documentStats.documents,
                  chunks: documentStats.chunks,
                  size: bytes(documentStats.corpusBytes),
                })
              : t("documents.empty")}
          </p>
        </div>
        <button type="button" className="cta-button" onClick={() => setView("documents")}>
          {t("settings.documents.openView")}
        </button>
      </div>
    </>
  );
}
