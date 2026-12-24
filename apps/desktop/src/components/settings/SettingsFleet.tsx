import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { isChatModelName } from "../../lib/models";
import { errorMessage } from "../../lib/tauri";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

interface PlannerCapabilityReport {
  providerId: string;
  model: string;
  passed: number;
  total: number;
  required: number;
}

interface PlannerCapabilityRecord {
  passed: number;
  total: number;
  required: number;
}

function readCapability(
  raw: string,
  providerId: string,
  model: string,
): PlannerCapabilityRecord | null {
  if (!providerId || !model) return null;
  try {
    const records = JSON.parse(raw || "{}") as Record<string, PlannerCapabilityRecord>;
    return records[`${providerId}/${model}`] ?? null;
  } catch {
    return null;
  }
}

export function SettingsFleet() {
  const { setNotice, t, update, get, providers, models, loadModels, load } = useSettingsContext();
  const [validating, setValidating] = useState(false);
  const plannerProvider = get("fleet.plannerProvider", "");
  const plannerModel = get("fleet.plannerModel", "");
  const requested = useRef(new Set<string>());

  useEffect(() => {
    if (!plannerProvider || requested.current.has(plannerProvider)) return;
    const entry = providers.find((candidate) => candidate.provider.id === plannerProvider);
    if (entry && !models[plannerProvider]) {
      requested.current.add(plannerProvider);
      void loadModels(entry);
    }
  }, [plannerProvider, providers, models, loadModels]);

  const plannerModels = (models[plannerProvider] ?? []).filter((model) =>
    isChatModelName(model.name),
  );
  const capability = readCapability(
    get("fleet.plannerCapability", ""),
    plannerProvider,
    plannerModel,
  );

  return (
    <>
      <h3>{t("settings.section.fleet")}</h3>
      <div className="setting-row">
        <div>
          <strong>{t("settings.fleet.maxParallel")}</strong>
          <p>{t("settings.fleet.maxParallelHint")}</p>
        </div>
        <input
          className="setting-number"
          type="number"
          min={1}
          max={8}
          value={get("fleet.maxParallel", "4")}
          onChange={(event) => update("fleet.maxParallel", event.target.value)}
        />
      </div>
      <Toggle
        checked={get("fleet.autoReplan", "true") !== "false"}
        onChange={(value) => update("fleet.autoReplan", value ? "true" : "false")}
        label={t("settings.fleet.autoReplan")}
        hint={t("settings.fleet.autoReplanHint")}
      />
      <div className="setting-row">
        <div>
          <strong>{t("settings.fleet.planner")}</strong>
          <p>{t("settings.fleet.plannerHint")}</p>
        </div>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.fleet.plannerProvider")}</strong>
          <p>{t("settings.fleet.plannerProviderHint")}</p>
        </div>
        <select
          className="setting-input"
          value={plannerProvider}
          onChange={(event) => {
            update("fleet.plannerProvider", event.target.value);
            update("fleet.plannerModel", "");
            requested.current.delete(event.target.value);
          }}
        >
          <option value="">{t("settings.fleet.plannerProviderAuto")}</option>
          {providers
            .filter((entry) => entry.provider.enabled || entry.provider.id === plannerProvider)
            .map((entry) => (
              <option value={entry.provider.id} key={entry.provider.id}>
                {entry.provider.name}
              </option>
            ))}
        </select>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.fleet.plannerModel")}</strong>
          <p>{t("settings.fleet.plannerModelHint")}</p>
        </div>
        <select
          className="setting-input"
          value={plannerModel}
          disabled={!plannerProvider}
          onChange={(event) => update("fleet.plannerModel", event.target.value)}
        >
          <option value="">{t("settings.fleet.plannerModelChoose")}</option>
          {plannerModel && !plannerModels.some((model) => model.name === plannerModel) && (
            <option value={plannerModel}>{plannerModel}</option>
          )}
          {plannerModels.map((model) => (
            <option value={model.name} key={model.name}>
              {model.name}
            </option>
          ))}
        </select>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.fleet.plannerThinkingMode")}</strong>
          <p>{t("settings.fleet.plannerThinkingModeHint")}</p>
        </div>
        <select
          className="setting-input"
          value={get(
            "fleet.plannerThinkingMode",
            get("fleet.plannerDisableThinking", "false") === "true" ? "off" : "auto",
          )}
          onChange={(event) => {
            const mode = event.target.value;
            update("fleet.plannerThinkingMode", mode);
            update("fleet.plannerDisableThinking", mode === "off" ? "true" : "false");
          }}
        >
          <option value="auto">{t("settings.fleet.plannerThinkingAuto")}</option>
          <option value="off">{t("settings.fleet.plannerThinkingOff")}</option>
          <option value="on">{t("settings.fleet.plannerThinkingOn")}</option>
        </select>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.fleet.plannerCapability")}</strong>
          <p>
            {!plannerProvider || !plannerModel
              ? t("settings.fleet.plannerCapabilityNoTarget")
              : capability
                ? capability.passed >= capability.required
                  ? t("settings.fleet.plannerCapabilityPassed", {
                      passed: capability.passed,
                      total: capability.total,
                      required: capability.required,
                    })
                  : t("settings.fleet.plannerCapabilityFailed", {
                      passed: capability.passed,
                      total: capability.total,
                      required: capability.required,
                    })
                : t("settings.fleet.plannerCapabilityUnknown")}
          </p>
          <p className="field-hint">{t("settings.fleet.plannerCapabilityHint")}</p>
        </div>
        <button
          type="button"
          className="cta-button"
          disabled={!plannerProvider || !plannerModel || validating}
          onClick={async () => {
            setValidating(true);
            try {
              const report = await invoke<PlannerCapabilityReport>("validate_planner_capability");
              setNotice(
                t("settings.fleet.plannerCapabilityDone", {
                  passed: report.passed,
                  total: report.total,
                }),
              );
              await load();
            } catch (error) {
              setNotice(errorMessage(error));
            } finally {
              setValidating(false);
            }
          }}
        >
          {validating ? t("settings.fleet.plannerValidating") : t("settings.fleet.plannerValidate")}
        </button>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.fleet.testCommand")}</strong>
          <p>{t("settings.fleet.testCommandHint")}</p>
        </div>
        <input
          className="setting-input"
          value={get("fleet.testCommand", "")}
          placeholder="pnpm test"
          onChange={(event) => update("fleet.testCommand", event.target.value)}
        />
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.fleet.cleanup")}</strong>
          <p>{t("settings.fleet.cleanupHint")}</p>
        </div>
        <button
          type="button"
          className="cta-button cta-danger"
          onClick={async () => {
            try {
              const cleaned = await invoke<number>("cleanup_fleet_worktrees");
              setNotice(t("settings.fleet.cleaned", { count: cleaned }));
            } catch (error) {
              setNotice(errorMessage(error));
            }
          }}
        >
          {t("settings.fleet.cleanup")}
        </button>
      </div>
      <p className="settings-footnote">{t("settings.fleet.budgetHint")}</p>
    </>
  );
}
