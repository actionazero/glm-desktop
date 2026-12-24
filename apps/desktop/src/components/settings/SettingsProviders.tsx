import { useEffect, useMemo } from "react";
import { RefreshCw, Trash2 } from "lucide-react";
import type { OllamaModel } from "@glm/shared";
import type { MessageKey } from "../../i18n";
import { localModelPresetsForVram } from "../../lib/modelPresets";
import { useChatStore } from "../../store/chat";
import { useCostStore } from "../../store/costs";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

export function SettingsProviders() {
  const {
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
  const modelGroups = useChatStore((state) => state.modelGroups);
  const modelsLoading = useChatStore((state) => state.modelsLoading);
  const loadAllModels = useChatStore((state) => state.loadAllModels);
  const hardware = useChatStore((state) => state.hardware);
  const vramMib = hardware?.gpu?.totalMib ?? null;
  const { tierGb, presets: localPresets } = localModelPresetsForVram(vramMib);
  const dailyBudget = useCostStore((state) => state.dailyBudget);

  const budgetEnabled = get("providers.budgetDailyEnabled", "true") !== "false";
  const budgetInput = get("providers.budgetDaily", "5");
  const budgetStatusLevel = !budgetEnabled ? "disabled" : (dailyBudget?.level ?? "ok");
  const budgetStatus = (() => {
    if (!budgetEnabled) return t("settings.providers.budgetDisabled");
    if (!dailyBudget) return null;
    const parsedInput = Number(budgetInput.replace(",", "."));
    const budget = dailyBudget.budgetUsd ?? (Number.isFinite(parsedInput) ? parsedInput : 0);
    const detail = t("settings.providers.budgetSpent", {
      spent: dailyBudget.spentTodayUsd.toFixed(2),
      budget: budget.toFixed(2),
      percent: Math.round(dailyBudget.ratio * 100),
    });
    if (dailyBudget.level === "exceeded") {
      return `${detail} — ${
        budget <= 0 ? t("settings.providers.budgetZero") : t("settings.providers.budgetExceeded")
      }`;
    }
    if (dailyBudget.level === "warning") {
      return `${detail} — ${t("settings.providers.budgetWarning")}`;
    }
    return `${detail} — ${t("settings.providers.budgetOk")}`;
  })();

  const activeProviderIds = useMemo(
    () =>
      providers
        .filter((entry) => entry.provider.enabled)
        .map((entry) => entry.provider.id)
        .sort()
        .join("|"),
    [providers],
  );

  useEffect(() => {
    void loadAllModels();
  }, [activeProviderIds, loadAllModels]);

  const activeGroups = useMemo(() => {
    const active = new Set(
      providers.filter((entry) => entry.provider.enabled).map((entry) => entry.provider.id),
    );
    if (active.size === 0) return [];
    return (modelGroups ?? []).filter((group) => active.has(group.providerId));
  }, [modelGroups, providers]);

  const providerErrors = useMemo(
    () => (modelGroups ?? []).filter((group) => group.error && group.error.trim().length > 0),
    [modelGroups],
  );
  const defaultsLoading = modelsLoading || modelGroups === null;
  const optionValue = (providerId: string, model: string) => JSON.stringify([providerId, model]);
  const parseDefault = (raw: string): { providerId: string; model: string } | null => {
    if (!raw.trim()) return null;
    try {
      const parsed = JSON.parse(raw) as { providerId?: unknown; model?: unknown };
      if (
        typeof parsed.providerId === "string" &&
        parsed.providerId.trim() &&
        typeof parsed.model === "string" &&
        parsed.model.trim()
      ) {
        return { providerId: parsed.providerId, model: parsed.model };
      }
    } catch {
      // Valeur héritée invalide : traitée comme non définie.
    }
    return null;
  };
  const providerLabel = (providerId: string) =>
    providers.find((entry) => entry.provider.id === providerId)?.provider.name ?? providerId;

  return (
    <>
      <h3>{t("settings.section.providers")}</h3>
      <Toggle
        checked={get("providers.cloudEnabled", "true") !== "false"}
        onChange={(value) => update("providers.cloudEnabled", value ? "true" : "false")}
        label={t("settings.providers.cloudEnabled")}
        hint={t("settings.providers.cloudHint")}
      />
      <Toggle
        checked={budgetEnabled}
        onChange={(value) => update("providers.budgetDailyEnabled", value ? "true" : "false")}
        label={t("settings.providers.budgetEnabled")}
        hint={t("settings.providers.budgetEnabledHint")}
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
          disabled={!budgetEnabled}
          aria-label={t("settings.providers.budget")}
          value={budgetInput}
          onChange={(event) => update("providers.budgetDaily", event.target.value)}
        />
      </div>
      {budgetStatus && (
        <p className={`setting-budget-status is-${budgetStatusLevel}`} role="status">
          {budgetStatus}
        </p>
      )}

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

      <div className="settings-defaults-head">
        <div>
          <h4 className="settings-subtitle">{t("settings.providers.localPresets")}</h4>
          <p className="settings-footnote settings-defaults-hint">
            {vramMib
              ? t("settings.providers.localPresetsHint", {
                  vram: (vramMib / 1024).toFixed(1),
                  tier: tierGb,
                })
              : t("settings.providers.localPresetsNoGpu")}
          </p>
        </div>
      </div>
      <div className="provider-list">
        {localPresets.map((preset) => {
          const command = `ollama pull ${preset.name}`;
          const installed =
            modelGroups?.some(
              (group) =>
                providers.some(
                  (entry) =>
                    entry.provider.id === group.providerId && entry.provider.protocol === "ollama",
                ) && group.models.some((model) => model.name === preset.name),
            ) ?? false;
          return (
            <article className="provider-card" key={preset.name}>
              <header>
                <div>
                  <strong>{preset.label}</strong>
                  <span className="provider-meta">
                    {preset.name} · {preset.sizeGb.toString().replace(".", ",")} Go
                  </span>
                </div>
                <span className={`model-badge ${preset.tierGb <= 6 ? "is-local" : "is-cloud"}`}>
                  {t(`settings.providers.localPresetRole.${preset.role}` as MessageKey)}
                </span>
              </header>
              <div className="provider-actions">
                <code>{command}</code>
                <span className="run-actions-spacer" />
                {installed ? (
                  <span className="model-badge is-local">
                    {t("settings.providers.localPresetInstalled")}
                  </span>
                ) : (
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => void navigator.clipboard?.writeText(command)}
                  >
                    {t("settings.providers.localPresetCopy")}
                  </button>
                )}
              </div>
            </article>
          );
        })}
      </div>
      <p className="settings-footnote">{t("settings.providers.localPresetsValidate")}</p>

      <div className="settings-defaults-head">
        <div>
          <h4 className="settings-subtitle">{t("settings.providers.defaults")}</h4>
          <p className="settings-footnote settings-defaults-hint">
            {t("settings.providers.defaultsHint")}
          </p>
        </div>
        <button
          type="button"
          className="cta-button cta-ghost"
          onClick={() => void loadAllModels()}
          disabled={modelsLoading}
        >
          <RefreshCw
            size={14}
            strokeWidth={1.7}
            className={modelsLoading ? "is-spinning" : undefined}
          />
          {t("settings.providers.defaultsRefresh")}
        </button>
      </div>

      <p
        className={`settings-defaults-status ${
          defaultsLoading ? "" : activeGroups.length === 0 ? "is-warning" : ""
        }`}
        role="status"
      >
        {defaultsLoading
          ? t("settings.providers.defaultsLoading")
          : activeGroups.length === 0
            ? t("settings.providers.defaultsEmpty")
            : t("settings.providers.defaultsActive", {
                providers: activeGroups.length,
                models: activeGroups.reduce((sum, group) => sum + group.models.length, 0),
              })}
      </p>

      {providerErrors.map((group) => (
        <p className="settings-defaults-error" key={group.providerId}>
          {t("settings.providers.defaultsProviderError", {
            provider: group.providerName,
            error: group.error ?? "",
          })}
        </p>
      ))}

      {(["chat", "code", "vision"] as const).map((usage) => {
        const raw = get(`models.default.${usage}`, "");
        const current = parseDefault(raw);
        const currentValue = current ? optionValue(current.providerId, current.model) : "";
        const currentAvailable =
          current !== null &&
          activeGroups.some(
            (group) =>
              group.providerId === current.providerId &&
              group.models.some((model) => model.name === current.model),
          );
        const usageLabel = t(`settings.providers.default.${usage}` as MessageKey);
        const selectId = `default-model-${usage}`;
        const saveValue = (value: string) => {
          if (!value) {
            update(`models.default.${usage}`, "");
            return;
          }
          try {
            const [providerId, model] = JSON.parse(value) as [string, string];
            if (providerId && model) {
              update(`models.default.${usage}`, JSON.stringify({ providerId, model }));
            }
          } catch {
            // Ignorer une valeur illisible.
          }
        };
        return (
          <div className="setting-row settings-default-row" key={usage}>
            <div>
              <strong>{usageLabel}</strong>
              <p className="settings-mono">
                {current
                  ? `${providerLabel(current.providerId)} / ${current.model}`
                  : t("settings.providers.none")}
              </p>
            </div>
            <div className="settings-default-control">
              <label className="sr-only" htmlFor={selectId}>
                {t("settings.providers.defaults")} — {usageLabel}
              </label>
              <select
                id={selectId}
                value={currentValue}
                disabled={defaultsLoading && activeGroups.length === 0 && !current}
                onChange={(event) => saveValue(event.target.value)}
              >
                <option value="">{t("settings.providers.none")}</option>
                {current && !currentAvailable && (
                  <option value={currentValue}>
                    {providerLabel(current.providerId)} / {current.model}
                  </option>
                )}
                {activeGroups.map((group) => (
                  <optgroup key={group.providerId} label={group.providerName}>
                    {group.models.map((model: OllamaModel) => (
                      <option
                        key={`${group.providerId}:${model.name}`}
                        value={optionValue(group.providerId, model.name)}
                      >
                        {model.name}
                        {model.vision ? " · vision" : ""}
                      </option>
                    ))}
                  </optgroup>
                ))}
              </select>
              <button
                type="button"
                className="icon-button settings-default-clear"
                onClick={() => update(`models.default.${usage}`, "")}
                disabled={!raw}
                title={t("settings.providers.defaultClear")}
                aria-label={`${t("settings.providers.defaultClear")} ${usageLabel}`}
              >
                <Trash2 size={14} strokeWidth={1.5} />
              </button>
            </div>
          </div>
        );
      })}
    </>
  );
}
