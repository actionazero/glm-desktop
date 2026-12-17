import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

export function SettingsComputer() {
  const { t, update, get } = useSettingsContext();

  return (
    <>
      <h3>{t("settings.section.computer")}</h3>
      <p className="settings-footnote">{t("settings.computer.hint")}</p>
      <Toggle
        checked={get("computer.enabled", "false") === "true"}
        onChange={(value) => update("computer.enabled", value ? "true" : "false")}
        label={t("settings.computer.enable")}
        hint={t("settings.computer.enableHint")}
      />
      <div className="setting-row">
        <div>
          <strong>{t("settings.computer.scope")}</strong>
          <p>{t("settings.computer.scopeHint")}</p>
        </div>
        <select
          value={get("computer.scope", "ask")}
          onChange={(event) => update("computer.scope", event.target.value)}
        >
          <option value="ask">{t("settings.computer.scopeAsk")}</option>
          <option value="always">{t("settings.computer.scopeAlways")}</option>
        </select>
      </div>
    </>
  );
}
