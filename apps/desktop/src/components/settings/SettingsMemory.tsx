import { bytes } from "./format";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

export function SettingsMemory() {
  const { setMemoryOpen, setDotsMemoryOpen, stats, setPurgeOpen, t, update, get, exportData } =
    useSettingsContext();

  return (
    <>
      <h3>{t("settings.section.memory")}</h3>
      <div className="stats-grid">
        <div>
          <span>{t("settings.memory.db")}</span>
          <strong>{stats ? bytes(stats.databaseBytes) : "—"}</strong>
        </div>
        <div>
          <span>{t("settings.memory.sessions")}</span>
          <strong>{stats?.sessions ?? "—"}</strong>
        </div>
        <div>
          <span>{t("settings.memory.messages")}</span>
          <strong>{stats?.messages ?? "—"}</strong>
        </div>
        <div>
          <span>{t("settings.memory.attachments")}</span>
          <strong>{stats?.attachments ?? "—"}</strong>
        </div>
        <div>
          <span>{t("settings.memory.memories")}</span>
          <strong>{stats?.memories ?? "—"}</strong>
        </div>
      </div>
      <Toggle
        checked={get("memory.autoExtract", "true") !== "false"}
        onChange={(value) => update("memory.autoExtract", value ? "true" : "false")}
        label={t("settings.memory.auto")}
        hint={t("settings.memory.autoHint")}
      />
      <Toggle
        checked={get("memory.inject", "true") !== "false"}
        onChange={(value) => update("memory.inject", value ? "true" : "false")}
        label={t("settings.memory.inject")}
        hint={t("settings.memory.injectHint")}
      />
      <Toggle
        checked={get("memory.semanticRecall", "true") !== "false"}
        onChange={(value) => update("memory.semanticRecall", value ? "true" : "false")}
        label={t("settings.memory.semantic")}
        hint={t("settings.memory.semanticHint")}
      />
      <div className="setting-row">
        <div>
          <strong>{t("settings.memory.semanticThreshold")}</strong>
          <p>{t("settings.memory.semanticThresholdHint")}</p>
        </div>
        <input
          type="number"
          min={0}
          max={1}
          step={0.05}
          value={get("memory.semanticThreshold", "0.35")}
          disabled={get("memory.semanticRecall", "true") === "false"}
          onChange={(event) => update("memory.semanticThreshold", event.target.value)}
        />
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.memory.agentManage")}</strong>
          <p>{t("settings.memory.agentManageHint")}</p>
        </div>
        <button type="button" className="cta-button" onClick={() => setMemoryOpen(true)}>
          {t("settings.memory.agentOpen")}
        </button>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.memory.dotsManage")}</strong>
          <p>{t("settings.memory.dotsManageHint")}</p>
        </div>
        <button type="button" className="cta-button" onClick={() => setDotsMemoryOpen(true)}>
          {t("settings.memory.openDots")}
        </button>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.memory.export")}</strong>
          <p>{t("settings.memory.exportHint")}</p>
        </div>
        <button type="button" className="cta-button" onClick={() => void exportData()}>
          {t("settings.memory.export")}
        </button>
      </div>
      <div className="settings-subsection">
        <h4>{t("settings.memory.agentTitle")}</h4>
        <p className="settings-footnote">{t("settings.memory.agentHint")}</p>
        <div className="setting-row">
          <div>
            <strong>{t("settings.memory.agentManage")}</strong>
            <p>{t("settings.memory.agentManageHint")}</p>
          </div>
          <button type="button" className="cta-button" onClick={() => setMemoryOpen(true)}>
            {t("settings.memory.agentOpen")}
          </button>
        </div>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.memory.purge")}</strong>
          <p>{t("settings.memory.purgeHint")}</p>
        </div>
        <button type="button" className="cta-button cta-danger" onClick={() => setPurgeOpen(true)}>
          {t("settings.memory.purge")}
        </button>
      </div>
      <p className="settings-mono">{stats?.dataDir}</p>
    </>
  );
}
