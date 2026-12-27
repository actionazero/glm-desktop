import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { RefreshCw, ShieldAlert } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import type {
  AuditChainReport,
  AuditEventItem,
  AuditToolCallItem,
  ConnectionEventItem,
  ObservabilityMetrics,
} from "@glm/shared";
import { translate, type MessageKey } from "../../i18n";
import { errorMessage } from "../../lib/tauri";
import { useSettingsContext } from "./context";

type JournalKind = "system" | "tool" | "connector";
type JournalFilter = "all" | "system" | "tool" | "connector" | "security";

export interface JournalItem {
  id: string;
  kind: JournalKind;
  timestamp: number;
  title: string;
  subtitle: string;
  detail: string;
  status: string;
  autoApproved: boolean;
  securityClass: string | null;
  injectionSeverity: number | null;
  errorClass: string | null;
  securityRelevant: boolean;
}

function clip(text: string, max = 180): string {
  const compact = text.replace(/\s+/g, " ").trim();
  return compact.length > max ? `${compact.slice(0, max - 1)}…` : compact;
}

function formatArguments(raw: string): string {
  try {
    const parsed: unknown = JSON.parse(raw);
    if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
      return clip(JSON.stringify(parsed));
    }
    if (typeof parsed === "string") return clip(parsed);
  } catch {
    // Argument brut non JSON : on affiche tel quel.
  }
  return clip(raw);
}

export function buildJournal(
  events: AuditEventItem[],
  toolCalls: AuditToolCallItem[],
  connectionEvents: ConnectionEventItem[],
): JournalItem[] {
  const items: JournalItem[] = [];
  for (const event of events) {
    items.push({
      id: `event-${event.id}`,
      kind: "system",
      timestamp: event.createdAt,
      title: `${event.category} · ${event.action}`,
      subtitle: "",
      detail: clip(event.detail),
      status: "",
      autoApproved: false,
      securityClass: null,
      injectionSeverity: null,
      errorClass: null,
      securityRelevant:
        event.category === "security" ||
        event.category === "approval" ||
        event.category === "webhook" ||
        event.category === "api",
    });
  }
  for (const call of toolCalls) {
    const injection =
      call.injectionSeverity != null && call.injectionSeverity > 0 ? call.injectionSeverity : null;
    const securityClass = call.security && call.security !== "safe" ? call.security : null;
    items.push({
      id: `tool-${call.id}`,
      kind: "tool",
      timestamp: call.createdAt,
      title: call.name,
      subtitle: call.sessionTitle || call.sessionId,
      detail: formatArguments(call.arguments),
      status: call.status,
      autoApproved: call.autoApproved,
      securityClass,
      injectionSeverity: injection,
      errorClass: call.errorClass ?? null,
      securityRelevant:
        injection !== null ||
        securityClass !== null ||
        call.status === "denied" ||
        call.status === "error",
    });
  }
  for (const event of connectionEvents) {
    items.push({
      id: `connector-${event.id}`,
      kind: "connector",
      timestamp: event.createdAt,
      title: `${event.connectionId} · ${event.title}`,
      subtitle: event.kind,
      detail: clip(event.body),
      status: "",
      autoApproved: false,
      securityClass: null,
      injectionSeverity: null,
      errorClass: null,
      securityRelevant: event.kind === "error" || event.kind === "security",
    });
  }
  return items.sort((a, b) => b.timestamp - a.timestamp);
}

export function filterJournal(items: JournalItem[], filter: JournalFilter): JournalItem[] {
  if (filter === "all") return items;
  if (filter === "security") return items.filter((item) => item.securityRelevant);
  return items.filter((item) => item.kind === filter);
}

export function SettingsAudit() {
  const { locale } = useSettingsContext();
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const [events, setEvents] = useState<AuditEventItem[]>([]);
  const [toolCalls, setToolCalls] = useState<AuditToolCallItem[]>([]);
  const [connectionEvents, setConnectionEvents] = useState<ConnectionEventItem[]>([]);
  const [chain, setChain] = useState<AuditChainReport | null>(null);
  const [metrics, setMetrics] = useState<ObservabilityMetrics | null>(null);
  const [exportBusy, setExportBusy] = useState(false);
  const [exportNotice, setExportNotice] = useState<string | null>(null);
  const [filter, setFilter] = useState<JournalFilter>("all");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [eventsResult, callsResult, connectionsResult, chainResult, metricsResult] =
        await Promise.allSettled([
          invoke<AuditEventItem[]>("audit_events", { limit: 100 }),
          invoke<AuditToolCallItem[]>("audit_tool_calls", { limit: 200 }),
          invoke<ConnectionEventItem[]>("connection_events", { limit: 50 }),
          invoke<AuditChainReport>("audit_verify"),
          invoke<ObservabilityMetrics>("observability_metrics"),
        ]);
      if (eventsResult.status === "fulfilled") setEvents(eventsResult.value);
      if (callsResult.status === "fulfilled") setToolCalls(callsResult.value);
      if (connectionsResult.status === "fulfilled") {
        setConnectionEvents(connectionsResult.value);
      }
      if (chainResult.status === "fulfilled") setChain(chainResult.value);
      if (
        metricsResult.status === "fulfilled" &&
        metricsResult.value &&
        metricsResult.value.counts
      ) {
        setMetrics(metricsResult.value);
      }
      const firstError = [eventsResult, callsResult, connectionsResult].find(
        (result) => result.status === "rejected",
      );
      if (firstError && firstError.status === "rejected") {
        setError(errorMessage(firstError.reason));
      }
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const journal = useMemo(
    () => buildJournal(events, toolCalls, connectionEvents),
    [events, toolCalls, connectionEvents],
  );
  const visible = useMemo(() => filterJournal(journal, filter), [journal, filter]);
  const formatDate = (timestamp: number) =>
    new Date(timestamp).toLocaleString(locale, {
      dateStyle: "short",
      timeStyle: "medium",
    });
  async function exportAudit() {
    setExportBusy(true);
    setError(null);
    setExportNotice(null);
    try {
      const path = await save({
        title: t("settings.audit.export"),
        defaultPath: `glm-audit-${new Date().toISOString().slice(0, 10)}.json`,
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      if (!path) return;
      const written = await invoke<string>("audit_export", { path });
      setExportNotice(t("settings.audit.exported", { path: written }));
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setExportBusy(false);
    }
  }

  const formatStatus = (status: string) => {
    if (status === "done") return t("settings.audit.status.done");
    if (status === "denied") return t("settings.audit.status.denied");
    if (status === "error" || status === "failed") return t("settings.audit.status.error");
    return status;
  };

  return (
    <>
      <div className="settings-audit-head">
        <div>
          <h3>{t("settings.section.audit")}</h3>
          <p className="settings-footnote">{t("settings.audit.intro")}</p>
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          <button
            type="button"
            className="cta-button"
            disabled={exportBusy}
            onClick={() => void exportAudit()}
          >
            {exportBusy ? t("settings.audit.exporting") : t("settings.audit.export")}
          </button>
          <button
            type="button"
            className="cta-button"
            disabled={loading}
            onClick={() => void load()}
          >
            <RefreshCw size={13} />
            {t("settings.audit.refresh")}
          </button>
        </div>
      </div>

      {exportNotice && (
        <p className="settings-footnote" role="status">
          {exportNotice}
        </p>
      )}
      {metrics && (
        <div className="stats-grid">
          <div>
            <span>{t("data.count.sessions")}</span>
            <strong>{metrics.counts.sessions}</strong>
          </div>
          <div>
            <span>{t("data.count.messages")}</span>
            <strong>{metrics.counts.messages}</strong>
          </div>
          <div>
            <span>{t("data.count.documents")}</span>
            <strong>{metrics.counts.documents}</strong>
          </div>
          <div>
            <span>{t("settings.audit.metricsCodeFiles")}</span>
            <strong>{metrics.codeFiles}</strong>
          </div>
          <div>
            <span>{t("settings.audit.metricsCodeSymbols")}</span>
            <strong>{metrics.codeSymbols}</strong>
          </div>
          <div>
            <span>{t("settings.audit.metricsAuditEvents")}</span>
            <strong>{metrics.auditEvents}</strong>
          </div>
          <div>
            <span>{t("settings.audit.metricsSchema")}</span>
            <strong>v{metrics.schemaVersion}</strong>
          </div>
          <div>
            <span>{t("settings.audit.metricsCost30d")}</span>
            <strong>{(metrics.cost30dUsd ?? 0).toFixed(2)} $</strong>
          </div>
          <div>
            <span>{t("settings.audit.metricsTokens30d")}</span>
            <strong>{metrics.tokens30d ?? 0}</strong>
          </div>
          <div>
            <span>{t("settings.audit.metricsToolCalls")}</span>
            <strong>{metrics.toolCalls ?? 0}</strong>
          </div>
          <div>
            <span>{t("settings.audit.metricsToolFailures")}</span>
            <strong>{metrics.toolFailures ?? 0}</strong>
          </div>
          <div>
            <span>{t("settings.audit.metricsLatencyAvg")}</span>
            <strong>
              {metrics.toolLatencyAvgMs == null
                ? "—"
                : `${Math.round(metrics.toolLatencyAvgMs)} ms`}
            </strong>
          </div>
          <div>
            <span>{t("settings.audit.metricsLatencyP95")}</span>
            <strong>
              {metrics.toolLatencyP95Ms == null ? "—" : `${metrics.toolLatencyP95Ms} ms`}
            </strong>
          </div>
          <div>
            <span>{t("settings.audit.metricsLatencyMax")}</span>
            <strong>
              {metrics.toolLatencyMaxMs == null ? "—" : `${metrics.toolLatencyMaxMs} ms`}
            </strong>
          </div>
        </div>
      )}
      {metrics && (metrics.toolPerformance?.length ?? 0) > 0 && (
        <div className="settings-subsection" data-testid="observability-tools">
          <h4>{t("settings.audit.toolPerformance")}</h4>
          <ul className="data-backup-list">
            {metrics.toolPerformance.map((tool) => (
              <li key={tool.name}>
                <span className="settings-mono">{tool.name}</span>
                <span>
                  {t("settings.audit.toolPerformanceRow", {
                    calls: tool.calls,
                    failures: tool.failures,
                    avg: Math.round(tool.avgMs),
                    max: tool.maxMs,
                  })}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}

      <div className="settings-audit-filters">
        <label>
          <span>{t("settings.audit.filter")}</span>
          <select
            value={filter}
            onChange={(event) => setFilter(event.target.value as JournalFilter)}
          >
            <option value="all">{t("settings.audit.filter.all")}</option>
            <option value="system">{t("settings.audit.filter.system")}</option>
            <option value="tool">{t("settings.audit.filter.tool")}</option>
            <option value="connector">{t("settings.audit.filter.connector")}</option>
            <option value="security">{t("settings.audit.filter.security")}</option>
          </select>
        </label>
        <span className="settings-audit-count">
          {t("settings.audit.count", { count: visible.length })}
        </span>
      </div>

      {chain && (
        <p
          className={chain.ok ? "settings-footnote" : "settings-warning"}
          role={chain.ok ? "status" : "alert"}
        >
          {chain.ok
            ? t("settings.audit.chainOk", { count: chain.events })
            : t("settings.audit.chainBroken", { message: chain.message })}
        </p>
      )}
      {error && (
        <p className="settings-warning" role="alert">
          {error}
        </p>
      )}

      {loading && visible.length === 0 ? (
        <p className="settings-footnote">{t("settings.audit.loading")}</p>
      ) : visible.length === 0 ? (
        <p className="settings-footnote">{t("settings.audit.empty")}</p>
      ) : (
        <ul className="audit-journal">
          {visible.map((item) => (
            <li
              key={item.id}
              className={`audit-entry${item.securityRelevant ? " is-security" : ""}`}
            >
              <div className="audit-entry-top">
                <span className={`audit-kind is-${item.kind}`}>
                  {t(`settings.audit.kind.${item.kind}` as MessageKey)}
                </span>
                <strong>{item.title}</strong>
                <time dateTime={new Date(item.timestamp).toISOString()}>
                  {formatDate(item.timestamp)}
                </time>
              </div>
              <div className="audit-entry-meta">
                {item.subtitle && <span>{item.subtitle}</span>}
                {item.status && <span>{formatStatus(item.status)}</span>}
                {item.kind === "tool" && (
                  <span>
                    {item.autoApproved
                      ? t("settings.audit.autoApproved")
                      : t("settings.audit.approvalRequired")}
                  </span>
                )}
                {item.securityClass && (
                  <span className="audit-flag">
                    <ShieldAlert size={12} />
                    {t("settings.audit.security", { class: item.securityClass })}
                  </span>
                )}
                {item.injectionSeverity !== null && (
                  <span className="audit-flag">
                    {t("settings.audit.injection", { severity: item.injectionSeverity })}
                  </span>
                )}
                {item.errorClass && <span>{item.errorClass}</span>}
              </div>
              {item.detail && <code className="audit-detail">{item.detail}</code>}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
