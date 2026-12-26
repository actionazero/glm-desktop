import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

export function SettingsGeneral() {
  const { locale, setLocale, setResetOpen, t, update, get } = useSettingsContext();

  return (
    <>
      <h3>{t("settings.section.general")}</h3>
      <div className="setting-row">
        <div>
          <strong>{t("settings.general.language")}</strong>
          <p>{t("settings.general.languageHint")}</p>
        </div>
        <div className="segmented">
          <button
            type="button"
            className={locale === "fr" ? "is-active" : ""}
            onClick={() => setLocale("fr")}
          >
            Français
          </button>
          <button
            type="button"
            className={locale === "en" ? "is-active" : ""}
            onClick={() => setLocale("en")}
          >
            English
          </button>
        </div>
      </div>
      <Toggle
        checked={get("general.enterToSend", "true") !== "false"}
        onChange={(value) => update("general.enterToSend", value ? "true" : "false")}
        label={t("settings.general.enterToSend")}
        hint={t("settings.general.enterToSendHint")}
      />
      <Toggle
        checked={get("agent.toolRouting", "true") !== "false"}
        onChange={(value) => update("agent.toolRouting", value ? "true" : "false")}
        label={t("settings.general.toolRouting")}
        hint={t("settings.general.toolRoutingHint")}
      />
      <Toggle
        checked={get("agent.toolRoutingSemantic", "true") !== "false"}
        onChange={(value) => update("agent.toolRoutingSemantic", value ? "true" : "false")}
        label={t("settings.general.toolRoutingSemantic")}
        hint={t("settings.general.toolRoutingSemanticHint")}
      />
      <div className="settings-subsection">
        <h4>{t("settings.general.ollamaTitle")}</h4>
        <p className="settings-footnote">{t("settings.general.ollamaHint")}</p>
        <Toggle
          checked={get("ollama.speculativeEnabled", "true") !== "false"}
          onChange={(value) => update("ollama.speculativeEnabled", value ? "true" : "false")}
          label={t("settings.general.speculative")}
          hint={t("settings.general.speculativeHint")}
        />
        <div className="setting-row">
          <div>
            <strong>{t("settings.general.speculativeModel")}</strong>
            <p>{t("settings.general.speculativeModelHint")}</p>
          </div>
          <input
            type="text"
            aria-label={t("settings.general.speculativeModel")}
            value={get("ollama.speculativeDraftModel", "lfm3:1.7b")}
            placeholder="lfm3:1.7b"
            onChange={(event) => update("ollama.speculativeDraftModel", event.target.value)}
          />
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("settings.general.speculativeTokens")}</strong>
            <p>{t("settings.general.speculativeTokensHint")}</p>
          </div>
          <input
            type="number"
            aria-label={t("settings.general.speculativeTokens")}
            min={0}
            max={16}
            value={get("ollama.speculativeDraftTokens", "4")}
            onChange={(event) => update("ollama.speculativeDraftTokens", event.target.value)}
          />
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("settings.general.keepAlive")}</strong>
            <p>{t("settings.general.keepAliveHint")}</p>
          </div>
          <input
            type="text"
            aria-label={t("settings.general.keepAlive")}
            value={get("ollama.keepAlive", "30m")}
            placeholder="30m"
            onChange={(event) => update("ollama.keepAlive", event.target.value)}
          />
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("settings.general.missionParallel")}</strong>
            <p>{t("settings.general.missionParallelHint")}</p>
          </div>
          <input
            type="number"
            aria-label={t("settings.general.missionParallel")}
            min={0}
            max={8}
            value={get("missions.maxParallel", "0")}
            onChange={(event) => update("missions.maxParallel", event.target.value)}
          />
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("settings.general.missionAutoFix")}</strong>
            <p>{t("settings.general.missionAutoFixHint")}</p>
          </div>
          <input
            type="number"
            aria-label={t("settings.general.missionAutoFix")}
            min={0}
            max={5}
            value={get("missions.maxReplans", "2")}
            onChange={(event) => update("missions.maxReplans", event.target.value)}
          />
        </div>
        <Toggle
          checked={get("missions.cleanupTaskWorktrees", "true") !== "false"}
          onChange={(value) => update("missions.cleanupTaskWorktrees", value ? "true" : "false")}
          label={t("settings.general.cleanupTaskWorktrees")}
          hint={t("settings.general.cleanupTaskWorktreesHint")}
        />
        <Toggle
          checked={get("missions.lessonLlm", "true") !== "false"}
          onChange={(value) => update("missions.lessonLlm", value ? "true" : "false")}
          label={t("settings.general.lessonLlm")}
          hint={t("settings.general.lessonLlmHint")}
        />
        <Toggle
          checked={get("missions.planCritique", "true") !== "false"}
          onChange={(value) => update("missions.planCritique", value ? "true" : "false")}
          label={t("settings.general.missionPlanCritique")}
          hint={t("settings.general.missionPlanCritiqueHint")}
        />
        <Toggle
          checked={get("missions.diffReview", "true") !== "false"}
          onChange={(value) => update("missions.diffReview", value ? "true" : "false")}
          label={t("settings.general.missionDiffReview")}
          hint={t("settings.general.missionDiffReviewHint")}
        />
      </div>
      <div className="settings-subsection">
        <h4>{t("settings.general.budgetTitle")}</h4>
        <p className="settings-footnote">{t("settings.general.budgetHint")}</p>
        <div className="budget-fields">
          {(
            [
              ["low", "agent.effort.low", 5],
              ["medium", "agent.effort.medium", 15],
              ["max", "agent.effort.max", 50],
            ] as const
          ).map(([level, key, count]) => (
            <div className="field" key={level}>
              <span>{t(key)}</span>
              <strong>{t("settings.general.budgetIterations", { count })}</strong>
            </div>
          ))}
        </div>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.general.reset")}</strong>
          <p>{t("settings.general.resetHint")}</p>
        </div>
        <button type="button" className="cta-button" onClick={() => setResetOpen(true)}>
          {t("settings.general.reset")}
        </button>
      </div>
      <p className="settings-footnote">{t("settings.general.confirmations")}</p>
    </>
  );
}
