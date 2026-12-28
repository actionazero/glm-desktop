import type { ThemeName } from "@glm/shared";
import { applyAppearance } from "../../lib/appearance";
import { useAppStore, type InterfaceMode } from "../../store/app";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

export function SettingsAppearance() {
  const { theme, setTheme, settings, t, update, get } = useSettingsContext();
  const interfaceMode = useAppStore((state) => state.interfaceMode);
  const setInterfaceMode = useAppStore((state) => state.setInterfaceMode);

  return (
    <>
      <h3>{t("settings.section.appearance")}</h3>
      <div className="setting-row">
        <div>
          <strong>{t("settings.appearance.theme")}</strong>
        </div>
        <div className="segmented">
          {(["dark", "light", "oled"] as ThemeName[]).map((value) => (
            <button
              key={value}
              type="button"
              className={theme === value ? "is-active" : ""}
              onClick={() => setTheme(value)}
            >
              {value === "dark" ? "Sombre" : value === "light" ? "Clair" : "OLED"}
            </button>
          ))}
        </div>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.appearance.fontScale")}</strong>
        </div>
        <select
          value={get("appearance.fontScale", "100")}
          onChange={(event) => {
            update("appearance.fontScale", event.target.value);
            applyAppearance({ ...settings, "appearance.fontScale": event.target.value });
          }}
        >
          {[90, 100, 110, 120].map((value) => (
            <option key={value} value={value}>
              {value} %
            </option>
          ))}
        </select>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.appearance.interface")}</strong>
        </div>
        <div className="segmented">
          {(["essential", "advanced"] as InterfaceMode[]).map((value) => (
            <button
              key={value}
              type="button"
              className={interfaceMode === value ? "is-active" : ""}
              onClick={() => setInterfaceMode(value)}
            >
              {value === "essential"
                ? t("settings.appearance.essential")
                : t("settings.appearance.advanced")}
            </button>
          ))}
        </div>
      </div>
      <p className="settings-footnote">{t("settings.appearance.interfaceHint")}</p>
      <div className="setting-row">
        <div>
          <strong>{t("settings.appearance.density")}</strong>
        </div>
        <select
          value={get("appearance.density", "comfortable")}
          onChange={(event) => update("appearance.density", event.target.value)}
        >
          <option value="comfortable">{t("settings.appearance.comfortable")}</option>
          <option value="compact">{t("settings.appearance.compact")}</option>
        </select>
      </div>
      <Toggle
        checked={get("appearance.grain", "false") === "true"}
        onChange={(value) => update("appearance.grain", value ? "true" : "false")}
        label={t("settings.appearance.grain")}
      />
      <Toggle
        checked={get("appearance.animations", "true") !== "false"}
        onChange={(value) => update("appearance.animations", value ? "true" : "false")}
        label={t("settings.appearance.animations")}
      />
      <Toggle
        checked={get("appearance.homeDashboard", "true") !== "false"}
        onChange={(value) => {
          update("appearance.homeDashboard", value ? "true" : "false");
          useAppStore.getState().setHomeDashboard(value);
        }}
        label={t("settings.appearance.homeDashboard")}
        hint={t("settings.appearance.homeDashboardHint")}
      />
    </>
  );
}
