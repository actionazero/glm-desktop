import { invoke } from "@tauri-apps/api/core";
import { Trash2 } from "lucide-react";
import type { MessageKey } from "../../i18n";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

export function SettingsPrivacy() {
  const {
    locale,
    stats,
    providers,
    approvals,
    setNotice,
    t,
    refresh,
    update,
    get,
    refreshApprovals,
  } = useSettingsContext();

  return (
    <>
      <h3>{t("settings.section.privacy")}</h3>
      <p className="settings-footnote">{t("settings.privacy.intro")}</p>
      <Toggle
        checked={get("providers.cloudEnabled", "true") !== "false"}
        onChange={(value) => update("providers.cloudEnabled", value ? "true" : "false")}
        label={t("settings.privacy.cloud")}
        hint={t("settings.privacy.cloudHint")}
      />

      <div className="settings-subsection settings-subsection--tools">
        <h4>{t("settings.tools.title")}</h4>
        <p className="settings-footnote">{t("settings.tools.intro")}</p>
        <Toggle
          checked={get("tools.alwaysAllow", "true") !== "false"}
          onChange={(value) => {
            update("tools.alwaysAllow", value ? "true" : "false");
            void refreshApprovals();
          }}
          label={t("settings.tools.alwaysAllow")}
          hint={t("settings.tools.alwaysAllowHint")}
        />
        <Toggle
          checked={get("tools.trustMode", "false") === "true"}
          onChange={(value) => {
            update("tools.trustMode", value ? "true" : "false");
            void refreshApprovals();
          }}
          label={t("settings.tools.trust")}
          hint={t("settings.tools.trustHint")}
        />
        {get("tools.trustMode", "false") === "true" && (
          <p className="settings-warning">{t("settings.tools.trustWarning")}</p>
        )}
        <div className="setting-row">
          <div>
            <strong>{t("settings.privacy.injectionPolicy")}</strong>
            <p>{t("settings.privacy.injectionPolicyHint")}</p>
          </div>
          <select
            value={get("security.injectionPolicy", "log")}
            onChange={(event) => update("security.injectionPolicy", event.target.value)}
          >
            <option value="log">{t("settings.privacy.injectionPolicy.log")}</option>
            <option value="strict">{t("settings.privacy.injectionPolicy.strict")}</option>
          </select>
        </div>

        <div className="setting-row">
          <div>
            <strong>{t("settings.tools.approvals")}</strong>
            <p>{t("settings.tools.approvalsHint")}</p>
          </div>
          <button
            type="button"
            className="cta-button"
            disabled={!approvals || approvals.approvals.length === 0}
            onClick={async () => {
              await invoke("approvals_revoke_all").catch(() => undefined);
              await refreshApprovals();
              setNotice(t("settings.tools.revokedAll"));
            }}
          >
            <Trash2 size={13} />
            {t("settings.tools.revokeAll")}
          </button>
        </div>
        {approvals && approvals.approvals.length > 0 ? (
          <div className="approval-list">
            {approvals.approvals.map((entry) => (
              <div className="approval-row" key={`${entry.scope}-${entry.toolName}`}>
                <div>
                  <strong>{entry.toolName}</strong>
                  <span>
                    {t(`settings.tools.scope.${entry.scope}` as MessageKey)}
                    {" · "}
                    {t("settings.tools.uses", {
                      count: entry.timesUsed,
                    })}
                  </span>
                  <span>
                    {entry.lastUsedAt
                      ? t("settings.tools.lastUsed", {
                          date: new Date(entry.lastUsedAt).toLocaleString(locale, {
                            dateStyle: "short",
                            timeStyle: "short",
                          }),
                        })
                      : t("settings.tools.never")}
                  </span>
                </div>
                <button
                  type="button"
                  className="text-button"
                  onClick={async () => {
                    await invoke("approvals_revoke", {
                      tool: entry.toolName,
                    }).catch(() => undefined);
                    await refreshApprovals();
                    setNotice(t("settings.tools.revoked", { name: entry.toolName }));
                  }}
                >
                  {t("settings.tools.revoke")}
                </button>
              </div>
            ))}
          </div>
        ) : (
          <p className="settings-footnote">{t("settings.tools.empty")}</p>
        )}

        <details className="settings-advanced">
          <summary>{t("settings.tools.blacklist")}</summary>
          <p className="settings-footnote">{t("settings.tools.blacklistHint")}</p>
          {approvals?.tools.map((tool) => (
            <label className="connection-settings-toggle" key={tool.name}>
              <input
                type="checkbox"
                checked={tool.blacklisted}
                onChange={async () => {
                  await invoke("approvals_set_blacklist", {
                    tool: tool.name,
                    blacklisted: !tool.blacklisted,
                  }).catch(() => undefined);
                  await refreshApprovals();
                }}
              />
              <span>
                <strong>{tool.name}</strong>
                {" — "}
                {t(`settings.tools.reason.${tool.reason}` as MessageKey)}
              </span>
            </label>
          ))}
        </details>
      </div>

      <div className="setting-row">
        <div>
          <strong>{t("settings.privacy.keys")}</strong>
          <p>{t("settings.privacy.keysHint")}</p>
        </div>
        <button
          type="button"
          className="cta-button"
          onClick={async () => {
            for (const entry of providers) {
              if (!entry.hasKey) continue;
              await invoke("save_provider", {
                input: {
                  id: entry.provider.id,
                  name: entry.provider.name,
                  protocol: entry.provider.protocol,
                  baseUrl: entry.provider.baseUrl,
                  enabled: entry.provider.enabled,
                  apiKey: null,
                  clearKey: true,
                },
              }).catch(() => undefined);
            }
            setNotice(t("settings.privacy.keysCleared"));
            await refresh();
          }}
        >
          {t("settings.privacy.clearKeys")}
        </button>
      </div>
      <p className="settings-mono">{stats?.dataDir}</p>
      <p className="settings-footnote">{t("settings.privacy.local")}</p>
    </>
  );
}
