import { invoke } from "@tauri-apps/api/core";
import { errorMessage } from "../../lib/tauri";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

export function SettingsFleet() {
  const { setNotice, t, update, get } = useSettingsContext();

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
