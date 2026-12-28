import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Trash2 } from "lucide-react";
import type { MessageKey } from "../../i18n";
import { ConfirmDialog } from "../ConfirmDialog";
import { AppLockSettings } from "./AppLockSettings";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

interface RetentionPolicy {
  sessionsDays: number;
  auditDays: number;
  webhookDays: number;
  requestsDays: number;
  imagesDays: number;
}

interface RetentionCounts {
  sessions: number;
  messages: number;
  auditEvents: number;
  webhookDeliveries: number;
  missionRequests: number;
  images: number;
}

const RETENTION_FIELDS: Array<{
  field: keyof RetentionPolicy;
  key: string;
  label: MessageKey;
  testId: string;
}> = [
  {
    field: "sessionsDays",
    key: "privacy.retention.sessionsDays",
    label: "settings.privacy.retention.sessions",
    testId: "retention-sessions",
  },
  {
    field: "auditDays",
    key: "privacy.retention.auditDays",
    label: "settings.privacy.retention.audit",
    testId: "retention-audit",
  },
  {
    field: "webhookDays",
    key: "privacy.retention.webhookDays",
    label: "settings.privacy.retention.webhook",
    testId: "retention-webhook",
  },
  {
    field: "requestsDays",
    key: "privacy.retention.requestsDays",
    label: "settings.privacy.retention.requests",
    testId: "retention-requests",
  },
  {
    field: "imagesDays",
    key: "privacy.retention.imagesDays",
    label: "settings.privacy.retention.images",
    testId: "retention-images",
  },
];

function totalCounts(counts: RetentionCounts | null): number {
  if (!counts) return 0;
  return (
    counts.sessions +
    counts.messages +
    counts.auditEvents +
    counts.webhookDeliveries +
    counts.missionRequests +
    counts.images
  );
}

function errorText(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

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

  const [policy, setPolicy] = useState<RetentionPolicy>(() => ({
    sessionsDays: Number(get("privacy.retention.sessionsDays", "0")) || 0,
    auditDays: Number(get("privacy.retention.auditDays", "0")) || 0,
    webhookDays: Number(get("privacy.retention.webhookDays", "0")) || 0,
    requestsDays: Number(get("privacy.retention.requestsDays", "0")) || 0,
    imagesDays: Number(get("privacy.retention.imagesDays", "0")) || 0,
  }));
  const [preview, setPreview] = useState<RetentionCounts | null>(null);
  const [retentionBusy, setRetentionBusy] = useState(false);
  const [retentionError, setRetentionError] = useState<string | null>(null);
  const [confirmPurgeOpen, setConfirmPurgeOpen] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setRetentionBusy(true);
    void invoke<RetentionCounts>("retention_preview", { policy })
      .then((counts) => {
        if (cancelled) return;
        setPreview(counts);
        setRetentionError(null);
      })
      .catch((cause) => {
        if (!cancelled) setRetentionError(errorText(cause));
      })
      .finally(() => {
        if (!cancelled) setRetentionBusy(false);
      });
    return () => {
      cancelled = true;
    };
  }, [policy]);

  function changeRetention(field: keyof RetentionPolicy, key: string, raw: string) {
    const value = Math.min(3650, Math.max(0, Number(raw.replace(/[^0-9]/g, "")) || 0));
    setPolicy((current) => ({ ...current, [field]: value }));
    void update(key, String(value));
  }

  async function purgeNow() {
    setConfirmPurgeOpen(false);
    setRetentionBusy(true);
    setRetentionError(null);
    try {
      const result = await invoke<RetentionCounts>("retention_purge", { policy });
      setNotice(t("settings.privacy.retention.purged", { total: totalCounts(result) }));
      setPolicy((current) => ({ ...current }));
      await refresh();
    } catch (cause) {
      setRetentionError(errorText(cause));
    } finally {
      setRetentionBusy(false);
    }
  }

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

      <AppLockSettings />

      <div className="settings-subsection" data-testid="privacy-retention">
        <h4>{t("settings.privacy.retention.title")}</h4>
        <p className="settings-footnote">{t("settings.privacy.retention.hint")}</p>
        <div className="retention-grid">
          {RETENTION_FIELDS.map((entry) => (
            <label className="field" key={entry.field}>
              <span>{t(entry.label)}</span>
              <input
                type="number"
                min={0}
                max={3650}
                value={policy[entry.field]}
                onChange={(event) => changeRetention(entry.field, entry.key, event.target.value)}
                data-testid={entry.testId}
              />
            </label>
          ))}
        </div>
        <p className="settings-footnote" data-testid="retention-preview">
          {preview
            ? t("settings.privacy.retention.preview", {
                sessions: preview.sessions,
                messages: preview.messages,
                audit: preview.auditEvents,
                webhooks: preview.webhookDeliveries,
                requests: preview.missionRequests,
                images: preview.images,
              })
            : t("settings.privacy.retention.loading")}
        </p>
        {retentionError && (
          <p className="settings-warning" role="alert">
            {retentionError}
          </p>
        )}
        <div className="setting-row">
          <div>
            <strong>{t("settings.privacy.retention.purge")}</strong>
            <p>{t("settings.privacy.retention.purgeHint")}</p>
          </div>
          <button
            type="button"
            className="cta-button"
            disabled={retentionBusy || totalCounts(preview) === 0}
            onClick={() => setConfirmPurgeOpen(true)}
            data-testid="retention-purge"
          >
            <Trash2 size={13} />
            {t("settings.privacy.retention.purge")}
          </button>
        </div>
      </div>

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
      <ConfirmDialog
        open={confirmPurgeOpen}
        title={t("settings.privacy.retention.confirmTitle")}
        message={t("settings.privacy.retention.confirmMessage", {
          sessions: preview?.sessions ?? 0,
          messages: preview?.messages ?? 0,
          audit: preview?.auditEvents ?? 0,
          webhooks: preview?.webhookDeliveries ?? 0,
          requests: preview?.missionRequests ?? 0,
          images: preview?.images ?? 0,
        })}
        confirmLabel={t("settings.privacy.retention.purge")}
        onConfirm={() => void purgeNow()}
        onCancel={() => setConfirmPurgeOpen(false)}
      />
    </>
  );
}
