import type { MessageKey } from "../../i18n";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

export function SettingsProviders() {
  const {
    selectedModel,
    selectedProviderId,
    providers,
    setEditor,
    setPendingDelete,
    testing,
    models,
    t,
    update,
    get,
    testProvider,
    loadModels,
    toggleProvider,
  } = useSettingsContext();

  return (
    <>
      <h3>{t("settings.section.providers")}</h3>
      <Toggle
        checked={get("providers.cloudEnabled", "true") !== "false"}
        onChange={(value) => update("providers.cloudEnabled", value ? "true" : "false")}
        label={t("settings.providers.cloudEnabled")}
        hint={t("settings.providers.cloudHint")}
      />
      <div className="setting-row">
        <div>
          <strong>{t("settings.providers.budget")}</strong>
          <p>{t("settings.providers.budgetHint")}</p>
        </div>
        <input
          className="setting-number"
          type="number"
          min={0}
          step={1}
          value={get("providers.budgetDaily", "5")}
          onChange={(event) => update("providers.budgetDaily", event.target.value)}
        />
      </div>

      <div className="settings-provider-head">
        <div className="settings-provider-title">
          <h4>{t("settings.providers.configured")}</h4>
          <span className="settings-provider-count">
            {t("settings.providers.count", { count: providers.length })}
          </span>
        </div>
        <button type="button" className="cta-button cta-primary" onClick={() => setEditor("new")}>
          {t("settings.providers.add")}
        </button>
      </div>

      <div className="provider-list">
        {providers.map((entry) => (
          <article className="provider-card" key={entry.provider.id}>
            <header>
              <div>
                <strong>{entry.provider.name}</strong>
                <span className="provider-meta">
                  {entry.provider.protocol} · {entry.provider.baseUrl}
                </span>
              </div>
              <span className={`model-badge ${entry.local ? "is-local" : "is-cloud"}`}>
                {entry.local ? t("settings.providers.local") : t("settings.providers.cloud")}
              </span>
            </header>
            <div className="provider-flags">
              <span className={entry.provider.enabled ? "is-on" : ""}>
                {entry.provider.enabled
                  ? t("settings.providers.enabled")
                  : t("settings.providers.disabled")}
              </span>
              <span>
                {entry.provider.protocol === "ollama"
                  ? t("settings.providers.noKey")
                  : entry.hasKey
                    ? t("settings.providers.keyStored", { hint: entry.keyHint ?? "" })
                    : t("settings.providers.noKey")}
              </span>
            </div>
            <div className="provider-budget">
              <label>
                <span>{t("settings.providers.budgetMonthly")}</span>
                <input
                  className="setting-number"
                  type="number"
                  min={0}
                  step={1}
                  value={get(`providers.${entry.provider.id}.budgetMonthly`, "0")}
                  title={t("settings.providers.budgetMonthlyHint")}
                  onChange={(event) =>
                    update(`providers.${entry.provider.id}.budgetMonthly`, event.target.value)
                  }
                />
              </label>
              <span className="provider-budget-hint">
                {t("settings.providers.budgetMonthlyHint")}
              </span>
            </div>
            {testing[entry.provider.id] && (
              <p className="provider-test">{testing[entry.provider.id]}</p>
            )}
            {models[entry.provider.id] && (
              <p className="provider-test">
                {t("settings.providers.modelsCount", {
                  count: models[entry.provider.id].length,
                })}
                {models[entry.provider.id].length > 0 &&
                  ` — ${models[entry.provider.id]
                    .slice(0, 4)
                    .map((model) => model.name)
                    .join(", ")}`}
              </p>
            )}
            <footer className="provider-actions">
              <button
                type="button"
                className="text-button"
                onClick={() => void testProvider(entry)}
              >
                {t("settings.providers.test")}
              </button>
              <button type="button" className="text-button" onClick={() => void loadModels(entry)}>
                {t("settings.providers.models")}
              </button>
              <button
                type="button"
                className="text-button"
                onClick={() => void toggleProvider(entry)}
              >
                {entry.provider.enabled
                  ? t("settings.providers.disable")
                  : t("settings.providers.enable")}
              </button>
              <span className="run-actions-spacer" />
              <button type="button" className="text-button" onClick={() => setEditor(entry)}>
                {t("settings.providers.edit")}
              </button>
              {!entry.provider.isBuiltin && (
                <button
                  type="button"
                  className="text-button run-delete"
                  onClick={() => setPendingDelete(entry)}
                >
                  {t("settings.providers.delete")}
                </button>
              )}
            </footer>
          </article>
        ))}
      </div>

      <h4 className="settings-subtitle">{t("settings.providers.defaults")}</h4>
      {(["chat", "code", "vision"] as const).map((usage) => {
        const raw = get(`models.default.${usage}`, "");
        let label = t("settings.providers.none");
        try {
          const parsed = JSON.parse(raw) as { providerId?: string; model?: string };
          if (parsed.providerId && parsed.model) label = `${parsed.providerId} / ${parsed.model}`;
        } catch {
          // ignore
        }
        return (
          <div className="setting-row" key={usage}>
            <div>
              <strong>{t(`settings.providers.default.${usage}` as MessageKey)}</strong>
              <p className="settings-mono">{label}</p>
            </div>
            <button
              type="button"
              className="cta-button"
              disabled={!selectedModel}
              onClick={() =>
                update(
                  `models.default.${usage}`,
                  JSON.stringify({
                    providerId: selectedProviderId,
                    model: selectedModel,
                  }),
                )
              }
            >
              {t("settings.providers.useCurrent")}
            </button>
          </div>
        );
      })}
    </>
  );
}
