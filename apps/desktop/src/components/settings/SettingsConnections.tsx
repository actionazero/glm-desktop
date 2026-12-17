import { invoke } from "@tauri-apps/api/core";
import { Cable, Trash2 } from "lucide-react";
import type { MessageKey } from "../../i18n";
import { useSettingsContext } from "./context";

export function SettingsConnections() {
  const { setView, connections, t, load, update, get } = useSettingsContext();

  return (
    <>
      <h3>{t("settings.section.connections")}</h3>
      <p className="settings-footnote">{t("settings.connections.intro")}</p>
      <div className="setting-row">
        <div>
          <strong>{t("settings.connections.open")}</strong>
        </div>
        <button type="button" className="cta-button" onClick={() => setView("connections")}>
          <Cable size={14} />
          {t("nav.connections")}
        </button>
      </div>
      <label className="field">
        <span>{t("settings.connections.interval")}</span>
        <select
          value={get("connections.interval", "120")}
          onChange={(event) => update("connections.interval", event.target.value)}
        >
          {[30, 60, 120, 300, 600, 900].map((value) => (
            <option key={value} value={value}>
              {value < 60
                ? t("connections.seconds", { count: value })
                : t("connections.minutes", {
                    count: Math.round(value / 60),
                  })}
            </option>
          ))}
        </select>
        <span className="field-hint">{t("settings.connections.intervalHint")}</span>
      </label>
      <div className="connection-settings-list">
        {connections.map((connection) => (
          <div className="connection-settings-row" key={connection.id}>
            <div>
              <strong>{t(`connections.${connection.id}.label` as MessageKey)}</strong>
              <span>{t(`connections.status.${connection.status}` as MessageKey)}</span>
            </div>
            <label className="connection-settings-toggle">
              <input
                type="checkbox"
                checked={connection.enabled}
                onChange={async () => {
                  await invoke("connection_set_enabled", {
                    id: connection.id,
                    enabled: !connection.enabled,
                  }).catch(() => undefined);
                  await load();
                }}
              />
              {t("connections.enabled")}
            </label>
            <label className="connection-settings-toggle">
              <input
                type="checkbox"
                checked={connection.sendAllowed}
                onChange={async () => {
                  await invoke("connection_set_send_allowed", {
                    id: connection.id,
                    allowed: !connection.sendAllowed,
                  }).catch(() => undefined);
                  await load();
                }}
              />
              {t("connections.sendAllowed")}
            </label>
            <button
              type="button"
              className="text-button"
              onClick={async () => {
                await invoke("connection_purge", {
                  id: connection.id,
                }).catch(() => undefined);
                await load();
              }}
            >
              <Trash2 size={13} />
              {t("connections.purge")}
            </button>
          </div>
        ))}
      </div>
    </>
  );
}
