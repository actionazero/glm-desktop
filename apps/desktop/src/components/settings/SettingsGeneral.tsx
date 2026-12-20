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
