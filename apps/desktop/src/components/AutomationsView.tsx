import "../styles/automations.css";
import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  CalendarClock,
  Clock,
  FileSearch,
  Pencil,
  Play,
  Plus,
  Plug,
  Power,
  Square,
  Trash2,
  Users,
  X,
  Zap,
} from "lucide-react";
import type {
  AutomationInput,
  AutomationRecord,
  AutomationRun,
  AutomationActionConfig,
  AutomationActionKind,
  AutomationTriggerConfig,
  AutomationTriggerKind,
  ConnectionView,
  WebhookCondition,
  WebhookDelivery,
  WebhookInfo,
  WebhookReplaySummary,
  WebhookStatus,
  WebhookTestResult,
} from "@glm/shared";
import { useAppStore } from "../store/app";
import { useAutomationsStore } from "../store/automations";
import { useMissionsStore } from "../store/missions";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";
import { PromptLibrary } from "./PromptLibrary";
import { SubagentProfilesDialog } from "./SubagentProfilesDialog";
import { SubagentTemplatesDialog } from "./SubagentTemplatesDialog";

function formatDate(value: number | null, never: string): string {
  if (!value) return never;
  return new Date(value).toLocaleString(undefined, {
    day: "2-digit",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

type DeliveryFilter = "all" | "ok" | "errors";
type DeliveryPeriod = "all" | "24h" | "7d" | "30d";

function webhookFilterArgs(
  filter: DeliveryFilter,
  period: DeliveryPeriod,
): {
  ok: boolean | null;
  sinceMs: number | null;
} {
  const ok = filter === "ok" ? true : filter === "errors" ? false : null;
  const now = Date.now();
  const sinceMs =
    period === "24h"
      ? now - 86_400_000
      : period === "7d"
        ? now - 7 * 86_400_000
        : period === "30d"
          ? now - 30 * 86_400_000
          : null;
  return { ok, sinceMs };
}
function triggerKey(kind: AutomationTriggerKind): MessageKey {
  return `automations.trigger.${kind}` as MessageKey;
}

function statusKey(status: AutomationRun["status"]): MessageKey {
  return `automations.status.${status}` as MessageKey;
}

function triggerLabel(automation: AutomationRecord, never: string): string {
  const config = automation.triggerConfig ?? {};
  switch (automation.triggerKind) {
    case "cron":
      return `cron · ${config.expression ?? ""}`;
    case "interval":
      return `${config.minutes ?? 0} min`;
    case "connector":
      return `${config.connectionId ?? "?"}${config.eventKind ? ` · ${config.eventKind}` : ""}`;
    case "file":
      return config.path ?? ".";
    case "mission":
      return config.status ?? "any";
    case "webhook":
      return "POST /webhook";
    default:
      return never;
  }
}

function emptyAutomation(): AutomationInput {
  return {
    id: null,
    name: "",
    description: "",
    prompt: "",
    profileId: null,
    triggerKind: "cron",
    triggerConfig: { expression: "*/15 * * * *" },
    enabled: true,
    actionKind: "prompt",
    actionConfig: {},
  };
}

interface TriggerFields {
  expression: string;
  minutes: number;
  connectionId: string;
  eventKind: string;
  path: string;
  events: string[];
  missionStatus: "done" | "failed" | "canceled" | "any";
  conditions: WebhookCondition[];
}

function parseConditions(raw: unknown): WebhookCondition[] {
  if (!Array.isArray(raw)) return [];
  return raw
    .filter(
      (entry): entry is Record<string, unknown> => Boolean(entry) && typeof entry === "object",
    )
    .map((entry) => ({
      path: typeof entry.path === "string" ? entry.path : "",
      op: typeof entry.op === "string" ? entry.op : "equals",
      value: typeof entry.value === "string" ? entry.value : "",
    }));
}

function fieldsFrom(config: AutomationTriggerConfig): TriggerFields {
  return {
    expression: config.expression ?? "*/15 * * * *",
    minutes: config.minutes ?? 30,
    connectionId: config.connectionId ?? "",
    eventKind: config.eventKind ?? "",
    path: config.path ?? ".",
    events: config.events ?? ["create", "modify", "delete"],
    missionStatus: config.status ?? "any",
    conditions: parseConditions(config.conditions),
  };
}

function configFrom(kind: AutomationTriggerKind, fields: TriggerFields): AutomationTriggerConfig {
  switch (kind) {
    case "cron":
      return { expression: fields.expression.trim() };
    case "interval":
      return { minutes: fields.minutes };
    case "connector":
      return {
        connectionId: fields.connectionId.trim(),
        ...(fields.eventKind.trim() ? { eventKind: fields.eventKind.trim() } : {}),
      };
    case "file":
      return { path: fields.path.trim() || ".", events: fields.events };
    case "mission":
      return { status: fields.missionStatus };
    case "webhook": {
      const conditions = fields.conditions
        .map((condition) => ({
          path: condition.path.trim(),
          op: condition.op,
          ...(condition.op === "exists" ? {} : { value: (condition.value ?? "").trim() }),
        }))
        .filter((condition) => condition.path.length > 0);
      return conditions.length > 0 ? { conditions } : {};
    }
  }
}

function AutomationForm({
  initial,
  onClose,
  onSaved,
}: {
  initial: AutomationRecord | null;
  onClose: () => void;
  onSaved: (created: boolean) => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const profiles = useAutomationsStore((state) => state.profiles);
  const save = useAutomationsStore((state) => state.save);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const [draft, setDraft] = useState<AutomationInput>(() =>
    initial
      ? {
          id: initial.id,
          name: initial.name,
          description: initial.description,
          prompt: initial.prompt,
          profileId: initial.profileId,
          triggerKind: initial.triggerKind,
          triggerConfig: initial.triggerConfig,
          enabled: initial.enabled,
          actionKind: initial.actionKind ?? "prompt",
          actionConfig: initial.actionConfig ?? {},
        }
      : emptyAutomation(),
  );
  const [fields, setFields] = useState<TriggerFields>(() => fieldsFrom(draft.triggerConfig));
  const [connectors, setConnectors] = useState<ConnectionView[]>([]);
  const [cronNext, setCronNext] = useState<number | null>(null);
  const [cronError, setCronError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [webhook, setWebhook] = useState<WebhookInfo | null>(null);
  const [webhookBusy, setWebhookBusy] = useState(false);
  const [portInput, setPortInput] = useState("");
  const [deliveries, setDeliveries] = useState<WebhookDelivery[]>([]);
  const [webhookTest, setWebhookTest] = useState<string | null>(null);
  const [webhookNotice, setWebhookNotice] = useState<string | null>(null);
  const [outgoingSecret, setOutgoingSecret] = useState("");
  const [outgoingSecretConfigured, setOutgoingSecretConfigured] = useState(false);
  const [outgoingTestResult, setOutgoingTestResult] = useState<string | null>(null);
  const [outgoingTesting, setOutgoingTesting] = useState(false);
  const [deliveryFilter, setDeliveryFilter] = useState<DeliveryFilter>("all");
  const [deliveryPeriod, setDeliveryPeriod] = useState<DeliveryPeriod>("all");
  const [copiedDelivery, setCopiedDelivery] = useState<string | null>(null);

  useEffect(() => {
    void invoke<ConnectionView[]>("connections_list")
      .then(setConnectors)
      .catch(() => setConnectors([]));
  }, []);

  useEffect(() => {
    if (!initial || (initial.actionKind ?? "prompt") !== "webhook") {
      setOutgoingSecretConfigured(false);
      return;
    }
    let cancelled = false;
    void invoke<boolean>("automation_outgoing_token_status", { id: initial.id })
      .then((configured) => {
        if (!cancelled) setOutgoingSecretConfigured(Boolean(configured));
      })
      .catch(() => {
        if (!cancelled) setOutgoingSecretConfigured(false);
      });
    return () => {
      cancelled = true;
    };
  }, [initial]);

  useEffect(() => {
    if (!initial || initial.triggerKind !== "webhook") {
      setWebhook(null);
      return;
    }
    void invoke<WebhookInfo>("automation_webhook_info", { id: initial.id })
      .then((info) => {
        setWebhook(info);
        setPortInput(String(info.port));
      })
      .catch(() => setWebhook(null));
  }, [initial]);

  useEffect(() => {
    if (!initial || initial.triggerKind !== "webhook") return;
    let cancelled = false;
    const { ok, sinceMs } = webhookFilterArgs(deliveryFilter, deliveryPeriod);
    void invoke<WebhookDelivery[]>("automation_webhook_deliveries", {
      id: initial.id,
      limit: 50,
      ok,
      sinceMs,
    })
      .then((list) => {
        if (!cancelled) setDeliveries(Array.isArray(list) ? list : []);
      })
      .catch(() => {
        if (!cancelled) setDeliveries([]);
      });
    return () => {
      cancelled = true;
    };
  }, [initial, deliveryFilter, deliveryPeriod]);

  async function refreshDeliveries() {
    if (!initial) return;
    const { ok, sinceMs } = webhookFilterArgs(deliveryFilter, deliveryPeriod);
    const recent = await invoke<WebhookDelivery[]>("automation_webhook_deliveries", {
      id: initial.id,
      limit: 50,
      ok,
      sinceMs,
    });
    setDeliveries(Array.isArray(recent) ? recent : []);
  }

  async function replayFailures() {
    if (!initial) return;
    setWebhookBusy(true);
    setError(null);
    setWebhookNotice(null);
    setWebhookTest(null);
    try {
      const summary = await invoke<WebhookReplaySummary>("automation_webhook_replay_failures", {
        id: initial.id,
      });
      setWebhookTest(
        t("automations.form.webhookReplaySummary", {
          attempted: summary.attempted,
          succeeded: summary.succeeded,
          failed: summary.failed,
        }),
      );
      await refreshDeliveries();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setWebhookBusy(false);
    }
  }

  async function pruneDeliveries() {
    if (!initial) return;
    setWebhookBusy(true);
    setError(null);
    setWebhookNotice(null);
    try {
      const removed = await invoke<number>("automation_webhook_deliveries_prune", {
        id: initial.id,
        olderThanDays: 30,
      });
      setWebhookNotice(t("automations.form.webhookPruned", { count: removed ?? 0 }));
      await refreshDeliveries();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setWebhookBusy(false);
    }
  }

  async function copyDeliveryValue(id: number, field: "id" | "payload", value: string) {
    try {
      await navigator.clipboard.writeText(value);
      const token = `${id}:${field}`;
      setCopiedDelivery(token);
      window.setTimeout(
        () => setCopiedDelivery((current) => (current === token ? null : current)),
        1600,
      );
    } catch {
      setCopiedDelivery(null);
    }
  }

  async function rotateWebhookToken() {
    if (!initial) return;
    setWebhookBusy(true);
    try {
      const info = await invoke<WebhookInfo>("automation_webhook_token_reset", {
        id: initial.id,
      });
      setWebhook(info);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setWebhookBusy(false);
    }
  }

  async function applyWebhookPort() {
    if (!initial || !portInput.trim()) return;
    const port = Number(portInput);
    if (!Number.isInteger(port) || port < 1024 || port > 65535) {
      setError(t("automations.form.webhookPortInvalid"));
      return;
    }
    setWebhookBusy(true);
    setError(null);
    try {
      const status = await invoke<WebhookStatus>("automation_webhook_restart", { port });
      const info = await invoke<WebhookInfo>("automation_webhook_info", { id: initial.id });
      setWebhook(info);
      setPortInput(String(info.port));
      if (status.error) setError(status.error);
      await refreshDeliveries();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setWebhookBusy(false);
    }
  }

  async function testWebhook() {
    if (!initial) return;
    setWebhookBusy(true);
    setError(null);
    setWebhookTest(null);
    try {
      const result = await invoke<WebhookTestResult>("automation_webhook_test", {
        id: initial.id,
      });
      setWebhookTest(webhookResultMessage(result));
      await refreshDeliveries();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setWebhookBusy(false);
    }
  }

  function webhookResultMessage(result: WebhookTestResult): string {
    return result.ok
      ? t("automations.form.webhookTestOk", {
          status: result.statusCode,
          duration: result.durationMs,
        })
      : t("automations.form.webhookTestFailed", {
          status: result.statusCode,
          body: result.body,
        });
  }

  async function replayDelivery(deliveryId: number) {
    if (!initial) return;
    setWebhookBusy(true);
    setError(null);
    setWebhookTest(null);
    try {
      const result = await invoke<WebhookTestResult>("automation_webhook_delivery_replay", {
        id: initial.id,
        deliveryId,
      });
      setWebhookTest(webhookResultMessage(result));
      await refreshDeliveries();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setWebhookBusy(false);
    }
  }

  function updateActionConfig(patch: Partial<AutomationActionConfig>) {
    setDraft((current) => ({
      ...current,
      actionConfig: { ...(current.actionConfig ?? {}), ...patch },
    }));
  }

  const actionKind: AutomationActionKind = draft.actionKind ?? "prompt";
  const actionConfig = draft.actionConfig ?? {};

  useEffect(() => {
    if (draft.triggerKind !== "cron") return;
    const expression = fields.expression.trim();
    if (!expression) {
      setCronNext(null);
      setCronError(null);
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(() => {
      void invoke<number | null>("automation_preview_cron", {
        expression,
        after: Date.now(),
      })
        .then((next) => {
          if (cancelled) return;
          setCronNext(next);
          setCronError(null);
        })
        .catch((previewError) => {
          if (cancelled) return;
          setCronNext(null);
          setCronError(errorMessage(previewError));
        });
    }, 300);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [draft.triggerKind, fields.expression]);

  function setKind(kind: AutomationTriggerKind) {
    setDraft((current) => ({ ...current, triggerKind: kind }));
  }

  function addWebhookCondition() {
    setFields((current) => ({
      ...current,
      conditions: [...current.conditions, { path: "", op: "equals", value: "" }],
    }));
  }

  function updateWebhookCondition(index: number, patch: Partial<WebhookCondition>) {
    setFields((current) => ({
      ...current,
      conditions: current.conditions.map((condition, position) =>
        position === index ? { ...condition, ...patch } : condition,
      ),
    }));
  }

  function removeWebhookCondition(index: number) {
    setFields((current) => ({
      ...current,
      conditions: current.conditions.filter((_, position) => position !== index),
    }));
  }

  function toggleEvent(event: string) {
    setFields((current) => ({
      ...current,
      events: current.events.includes(event)
        ? current.events.filter((entry) => entry !== event)
        : [...current.events, event],
    }));
  }

  async function testOutgoing() {
    if (outgoingTesting) return;
    setOutgoingTesting(true);
    setOutgoingTestResult(null);
    setError(null);
    try {
      const result = await invoke<WebhookTestResult>("automation_outgoing_test", {
        id: initial?.id ?? null,
        url: actionConfig.url ?? "",
        token: outgoingSecret.trim() || null,
        timeoutSec: actionConfig.timeoutSec ?? 10,
      });
      setOutgoingTestResult(webhookResultMessage(result));
    } catch (testError) {
      setError(errorMessage(testError));
    } finally {
      setOutgoingTesting(false);
    }
  }

  async function clearOutgoingSecret() {
    if (!initial) {
      setOutgoingSecret("");
      setOutgoingSecretConfigured(false);
      return;
    }
    try {
      await invoke<boolean>("automation_outgoing_token_clear", { id: initial.id });
      setOutgoingSecret("");
      setOutgoingSecretConfigured(false);
    } catch (clearError) {
      setError(errorMessage(clearError));
    }
  }

  async function submit() {
    const hasGoal =
      actionKind === "mission"
        ? (actionConfig.goal ?? draft.prompt).trim()
        : actionKind === "webhook"
          ? (actionConfig.url ?? "").trim()
          : draft.prompt.trim();
    if (!draft.name.trim() || !hasGoal || saving) return;
    if (
      draft.triggerKind === "webhook" &&
      fields.conditions.some(
        (condition) =>
          !condition.path.trim() || (condition.op !== "exists" && !(condition.value ?? "").trim()),
      )
    ) {
      setError(t("automations.form.webhookConditionInvalid"));
      return;
    }
    setSaving(true);
    setError(null);
    try {
      const saved = await save({
        ...draft,
        name: draft.name.trim(),
        description: draft.description.trim(),
        prompt: draft.prompt.trim(),
        triggerConfig: configFrom(draft.triggerKind, fields),
      });
      if (saved && actionKind === "webhook" && outgoingSecret.trim()) {
        const configured = await invoke<boolean>("automation_outgoing_token_set", {
          id: saved.id,
          token: outgoingSecret.trim(),
        });
        setOutgoingSecret("");
        setOutgoingSecretConfigured(Boolean(configured));
      }
      onSaved(draft.id === null);
    } catch (saveError) {
      setError(errorMessage(saveError));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onClick={(event) => {
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
    >
      <div
        className="modal modal--automation"
        role="dialog"
        aria-modal="true"
        aria-labelledby="automation-form-title"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Zap size={18} strokeWidth={1.5} />
            </span>
            <h2 id="automation-form-title">
              {initial ? t("automations.edit") : t("automations.new")}
            </h2>
          </div>
          <button
            type="button"
            className="icon-button"
            onClick={onClose}
            aria-label={t("common.close")}
          >
            <X size={17} strokeWidth={1.5} />
          </button>
        </header>

        <div className="modal-body automation-form">
          <div className="profile-editor-grid">
            <label className="field">
              <span>{t("automations.form.name")}</span>
              <input
                autoFocus
                value={draft.name}
                onChange={(event) => setDraft({ ...draft, name: event.target.value })}
              />
            </label>
            <label className="field">
              <span>{t("automations.form.profile")}</span>
              <select
                value={draft.profileId ?? ""}
                onChange={(event) =>
                  setDraft({
                    ...draft,
                    profileId: event.target.value || null,
                  })
                }
              >
                <option value="">{t("automations.form.profileInherit")}</option>
                {profiles
                  .filter((profile) => profile.active)
                  .map((profile) => (
                    <option key={profile.id} value={profile.id}>
                      {profile.name}
                    </option>
                  ))}
              </select>
            </label>
          </div>
          <label className="field">
            <span>{t("automations.form.description")}</span>
            <input
              value={draft.description}
              onChange={(event) => setDraft({ ...draft, description: event.target.value })}
            />
          </label>
          <label className="field">
            <span>{t("automations.form.prompt")}</span>
            <textarea
              rows={5}
              maxLength={8000}
              value={draft.prompt}
              onChange={(event) => setDraft({ ...draft, prompt: event.target.value })}
            />
          </label>

          <div className="field">
            <span>{t("automations.form.action")}</span>
            <div className="automation-triggers" role="tablist">
              {(["prompt", "mission", "webhook"] as const).map((kind) => (
                <button
                  key={kind}
                  type="button"
                  role="tab"
                  aria-selected={actionKind === kind}
                  className={`skill-filter ${actionKind === kind ? "is-active" : ""}`}
                  onClick={() => setDraft({ ...draft, actionKind: kind })}
                >
                  {t(`automations.action.${kind}` as MessageKey)}
                </button>
              ))}
            </div>
          </div>

          {actionKind === "mission" && (
            <div className="profile-editor-grid">
              <label className="field">
                <span>{t("automations.form.missionRepo")}</span>
                <input
                  value={actionConfig.repo ?? ""}
                  placeholder="/chemin/du/depot"
                  onChange={(event) => updateActionConfig({ repo: event.target.value })}
                />
              </label>
              <label className="field">
                <span>{t("automations.form.missionGoal")}</span>
                <input
                  value={actionConfig.goal ?? ""}
                  placeholder={t("automations.form.missionGoalHint")}
                  onChange={(event) => updateActionConfig({ goal: event.target.value })}
                />
              </label>
              <label className="field">
                <span>{t("automations.form.missionAcceptance")}</span>
                <input
                  value={actionConfig.acceptance ?? ""}
                  onChange={(event) => updateActionConfig({ acceptance: event.target.value })}
                />
              </label>
              <label className="field">
                <span>{t("automations.form.missionVerify")}</span>
                <input
                  value={actionConfig.verifyCommand ?? ""}
                  placeholder="cargo test"
                  onChange={(event) => updateActionConfig({ verifyCommand: event.target.value })}
                />
              </label>
              <label className="field">
                <span>{t("automations.form.missionBudget")}</span>
                <input
                  type="number"
                  min={0}
                  step="0.01"
                  value={actionConfig.budgetUsd ?? ""}
                  onChange={(event) =>
                    updateActionConfig({
                      budgetUsd: event.target.value ? Number(event.target.value) : undefined,
                    })
                  }
                />
              </label>
            </div>
          )}

          {actionKind === "webhook" && (
            <>
              <div className="profile-editor-grid">
                <label className="field">
                  <span>{t("automations.form.outgoingUrl")}</span>
                  <input
                    value={actionConfig.url ?? ""}
                    placeholder="https://example.test/webhook"
                    onChange={(event) => updateActionConfig({ url: event.target.value })}
                    data-testid="automation-outgoing-url"
                  />
                </label>
                <label className="field">
                  <span>{t("automations.form.outgoingTimeout")}</span>
                  <input
                    type="number"
                    min={1}
                    max={30}
                    value={actionConfig.timeoutSec ?? 10}
                    onChange={(event) =>
                      updateActionConfig({
                        timeoutSec: event.target.value ? Number(event.target.value) : undefined,
                      })
                    }
                    data-testid="automation-outgoing-timeout"
                  />
                </label>
                <label className="field">
                  <span>{t("automations.form.outgoingSecret")}</span>
                  <input
                    type="password"
                    autoComplete="new-password"
                    value={outgoingSecret}
                    placeholder={
                      outgoingSecretConfigured
                        ? t("automations.form.outgoingSecretStored")
                        : t("automations.form.outgoingSecretOptional")
                    }
                    onChange={(event) => setOutgoingSecret(event.target.value)}
                    data-testid="automation-outgoing-secret"
                  />
                </label>
                <div className="field">
                  <span>{t("automations.form.outgoingStatus")}</span>
                  <p className="field-hint" data-testid="automation-outgoing-status">
                    {outgoingSecretConfigured
                      ? t("automations.form.outgoingSecretConfigured")
                      : t("automations.form.outgoingSecretNone")}
                  </p>
                  <div className="automation-outgoing-actions">
                    <button
                      type="button"
                      className="cta-button"
                      onClick={() => void testOutgoing()}
                      disabled={outgoingTesting || !(actionConfig.url ?? "").trim()}
                      data-testid="automation-outgoing-test"
                    >
                      {outgoingTesting
                        ? t("automations.form.outgoingTesting")
                        : t("automations.form.outgoingTest")}
                    </button>
                    {initial && outgoingSecretConfigured && (
                      <button
                        type="button"
                        className="text-button"
                        onClick={() => void clearOutgoingSecret()}
                        data-testid="automation-outgoing-secret-clear"
                      >
                        {t("automations.form.outgoingSecretClear")}
                      </button>
                    )}
                  </div>
                </div>
              </div>
              <p className="field-hint">{t("automations.form.outgoingHint")}</p>
              {outgoingTestResult && (
                <p
                  className="field-hint webhook-test-result"
                  role="status"
                  data-testid="automation-outgoing-test-result"
                >
                  {outgoingTestResult}
                </p>
              )}
            </>
          )}

          <div className="field">
            <span>{t("automations.form.trigger")}</span>
            <div className="automation-triggers" role="tablist">
              {(["cron", "interval", "connector", "file", "mission", "webhook"] as const).map(
                (kind) => (
                  <button
                    key={kind}
                    type="button"
                    role="tab"
                    aria-selected={draft.triggerKind === kind}
                    className={`skill-filter ${draft.triggerKind === kind ? "is-active" : ""}`}
                    onClick={() => setKind(kind)}
                  >
                    {t(triggerKey(kind))}
                  </button>
                ),
              )}
            </div>
          </div>

          {draft.triggerKind === "cron" && (
            <label className="field">
              <span>{t("automations.form.cron")}</span>
              <input
                value={fields.expression}
                placeholder="*/15 * * * *"
                onChange={(event) => setFields({ ...fields, expression: event.target.value })}
              />
              <span className="field-hint">
                {cronError
                  ? cronError
                  : cronNext
                    ? t("automations.form.cronPreview", {
                        date: formatDate(cronNext, t("automations.never")),
                      })
                    : t("automations.form.cronHint")}
              </span>
            </label>
          )}

          {draft.triggerKind === "interval" && (
            <label className="field">
              <span>{t("automations.form.interval")}</span>
              <input
                type="number"
                min={1}
                max={10080}
                value={fields.minutes}
                onChange={(event) =>
                  setFields({
                    ...fields,
                    minutes: Number(event.target.value) || 1,
                  })
                }
              />
            </label>
          )}

          {draft.triggerKind === "connector" && (
            <>
              <label className="field">
                <span>{t("automations.form.connector")}</span>
                <select
                  value={fields.connectionId}
                  onChange={(event) => setFields({ ...fields, connectionId: event.target.value })}
                >
                  <option value="">—</option>
                  {connectors.map((connection) => (
                    <option key={connection.id} value={connection.id}>
                      {connection.label}
                    </option>
                  ))}
                </select>
                <span className="field-hint">{t("automations.form.connectorHint")}</span>
              </label>
              <label className="field">
                <span>{t("automations.form.eventKind")}</span>
                <input
                  value={fields.eventKind}
                  placeholder="message, mention…"
                  onChange={(event) => setFields({ ...fields, eventKind: event.target.value })}
                />
              </label>
            </>
          )}

          {draft.triggerKind === "file" && (
            <>
              <label className="field">
                <span>{t("automations.form.filePath")}</span>
                <input
                  value={fields.path}
                  placeholder="src"
                  onChange={(event) => setFields({ ...fields, path: event.target.value })}
                />
              </label>
              <div className="field">
                <span>{t("automations.form.fileEvents")}</span>
                <div className="automation-events">
                  {(["create", "modify", "delete"] as const).map((event) => (
                    <label className="profile-tool" key={event}>
                      <input
                        type="checkbox"
                        checked={fields.events.includes(event)}
                        onChange={() => toggleEvent(event)}
                      />
                      <span>{t(`automations.form.event.${event}` as MessageKey)}</span>
                    </label>
                  ))}
                </div>
              </div>
            </>
          )}

          {draft.triggerKind === "mission" && (
            <label className="field">
              <span>{t("automations.form.missionStatus")}</span>
              <select
                value={fields.missionStatus}
                onChange={(event) =>
                  setFields({
                    ...fields,
                    missionStatus: event.target.value as TriggerFields["missionStatus"],
                  })
                }
              >
                <option value="any">{t("automations.form.missionStatusAny")}</option>
                <option value="done">{t("missions.status.done")}</option>
                <option value="failed">{t("missions.status.failed")}</option>
                <option value="canceled">{t("automations.form.missionStatusCanceled")}</option>
              </select>
            </label>
          )}

          {draft.triggerKind === "webhook" && (
            <div className="field">
              <span>{t("automations.form.webhookTitle")}</span>
              {webhook ? (
                <>
                  <p className="settings-mono">{webhook.url}</p>
                  <p className="field-hint">{t("automations.form.webhookHint")}</p>
                  <p
                    className={`field-hint webhook-runtime-status ${
                      webhook.running ? "is-running" : "is-stopped"
                    }`}
                    data-testid="webhook-runtime-status"
                  >
                    {webhook.running
                      ? t("automations.form.webhookRunning", {
                          port: webhook.activePort ?? webhook.port,
                        })
                      : t("automations.form.webhookStopped", { port: webhook.port })}
                  </p>
                  {webhook.error && (
                    <p className="mission-error" role="alert" data-testid="webhook-runtime-error">
                      {webhook.error}
                    </p>
                  )}
                  <div className="automation-webhook-port">
                    <label className="field">
                      <span>{t("automations.form.webhookPort")}</span>
                      <input
                        type="number"
                        min={1024}
                        max={65535}
                        value={portInput}
                        onChange={(event) => setPortInput(event.target.value)}
                        data-testid="webhook-port"
                      />
                    </label>
                    <button
                      type="button"
                      className="cta-button"
                      disabled={webhookBusy}
                      onClick={() => void applyWebhookPort()}
                      data-testid="webhook-apply-port"
                    >
                      {t("automations.form.webhookApplyPort")}
                    </button>
                  </div>
                  <button
                    type="button"
                    className="cta-button"
                    disabled={webhookBusy}
                    onClick={() => void testWebhook()}
                    data-testid="webhook-test"
                  >
                    {t("automations.form.webhookTest")}
                  </button>
                  {webhookTest && (
                    <p
                      className="field-hint webhook-test-result"
                      role="status"
                      data-testid="webhook-test-result"
                    >
                      {webhookTest}
                    </p>
                  )}
                  {webhook.token && (
                    <input readOnly value={webhook.token} data-testid="webhook-token" />
                  )}
                  <button
                    type="button"
                    className="cta-button"
                    disabled={webhookBusy}
                    onClick={() => void rotateWebhookToken()}
                  >
                    {t("automations.form.webhookRotate")}
                  </button>
                  <div className="webhook-conditions" data-testid="webhook-conditions">
                    <span className="field-hint">{t("automations.form.webhookConditions")}</span>
                    {fields.conditions.map((condition, index) => (
                      <div className="webhook-condition-row" key={index}>
                        <input
                          value={condition.path}
                          placeholder="event"
                          aria-label={t("automations.form.webhookConditionPath")}
                          onChange={(event) =>
                            updateWebhookCondition(index, { path: event.target.value })
                          }
                          data-testid={`webhook-condition-path-${index}`}
                        />
                        <select
                          value={condition.op}
                          aria-label={t("automations.form.webhookConditionOp")}
                          onChange={(event) =>
                            updateWebhookCondition(index, { op: event.target.value })
                          }
                          data-testid={`webhook-condition-op-${index}`}
                        >
                          <option value="equals">{t("automations.form.webhookOp.equals")}</option>
                          <option value="contains">
                            {t("automations.form.webhookOp.contains")}
                          </option>
                          <option value="startsWith">
                            {t("automations.form.webhookOp.startsWith")}
                          </option>
                          <option value="exists">{t("automations.form.webhookOp.exists")}</option>
                        </select>
                        {condition.op !== "exists" && (
                          <input
                            value={condition.value ?? ""}
                            placeholder="push"
                            aria-label={t("automations.form.webhookConditionValue")}
                            onChange={(event) =>
                              updateWebhookCondition(index, { value: event.target.value })
                            }
                            data-testid={`webhook-condition-value-${index}`}
                          />
                        )}
                        <button
                          type="button"
                          className="icon-button"
                          aria-label={t("automations.form.webhookConditionRemove")}
                          title={t("automations.form.webhookConditionRemove")}
                          onClick={() => removeWebhookCondition(index)}
                          data-testid={`webhook-condition-remove-${index}`}
                        >
                          <Trash2 size={13} />
                        </button>
                      </div>
                    ))}
                    <button
                      type="button"
                      className="cta-button"
                      onClick={addWebhookCondition}
                      data-testid="webhook-condition-add"
                    >
                      {t("automations.form.webhookConditionAdd")}
                    </button>
                  </div>
                  <div className="webhook-deliveries" data-testid="webhook-deliveries">
                    <span className="field-hint">{t("automations.form.webhookDeliveries")}</span>
                    <div className="webhook-deliveries-toolbar">
                      <select
                        value={deliveryFilter}
                        aria-label={t("automations.form.webhookFilterAll")}
                        onChange={(event) =>
                          setDeliveryFilter(event.target.value as DeliveryFilter)
                        }
                        data-testid="webhook-filter-status"
                      >
                        <option value="all">{t("automations.form.webhookFilterAll")}</option>
                        <option value="ok">{t("automations.form.webhookFilterOk")}</option>
                        <option value="errors">{t("automations.form.webhookFilterErrors")}</option>
                      </select>
                      <select
                        value={deliveryPeriod}
                        aria-label={t("automations.form.webhookPeriodAll")}
                        onChange={(event) =>
                          setDeliveryPeriod(event.target.value as DeliveryPeriod)
                        }
                        data-testid="webhook-filter-period"
                      >
                        <option value="all">{t("automations.form.webhookPeriodAll")}</option>
                        <option value="24h">{t("automations.form.webhookPeriod24h")}</option>
                        <option value="7d">{t("automations.form.webhookPeriod7d")}</option>
                        <option value="30d">{t("automations.form.webhookPeriod30d")}</option>
                      </select>
                      <button
                        type="button"
                        className="cta-button"
                        disabled={webhookBusy}
                        onClick={() => void replayFailures()}
                        data-testid="webhook-replay-failures"
                      >
                        {t("automations.form.webhookReplayFailures")}
                      </button>
                      <button
                        type="button"
                        className="cta-button"
                        disabled={webhookBusy}
                        onClick={() => void pruneDeliveries()}
                        data-testid="webhook-prune"
                      >
                        {t("automations.form.webhookPrune")}
                      </button>
                    </div>
                    {webhookNotice && (
                      <p className="field-hint" role="status" data-testid="webhook-notice">
                        {webhookNotice}
                      </p>
                    )}
                    {deliveries.length === 0 ? (
                      <p className="field-hint">{t("automations.form.webhookNoDeliveries")}</p>
                    ) : (
                      <ul>
                        {deliveries.map((delivery) => (
                          <li
                            key={delivery.id}
                            className={
                              delivery.skippedReason
                                ? "is-skipped"
                                : delivery.ok
                                  ? "is-ok"
                                  : "is-error"
                            }
                            data-testid={`webhook-delivery-${delivery.id}`}
                          >
                            <strong>HTTP {delivery.statusCode}</strong>
                            <span>{delivery.durationMs} ms</span>
                            {delivery.runId && <code>{delivery.runId}</code>}
                            <code>#{delivery.id}</code>
                            <span>{formatDate(delivery.createdAt, t("automations.never"))}</span>
                            {delivery.error && <em>{delivery.error}</em>}
                            {delivery.skippedReason && (
                              <span
                                className="webhook-skipped"
                                data-testid={`webhook-skipped-${delivery.id}`}
                              >
                                {delivery.skippedReason}
                              </span>
                            )}
                            <div className="webhook-delivery-copy">
                              <button
                                type="button"
                                className="text-button"
                                onClick={() =>
                                  void copyDeliveryValue(delivery.id, "id", String(delivery.id))
                                }
                                data-testid={`webhook-copy-id-${delivery.id}`}
                              >
                                {copiedDelivery === `${delivery.id}:id`
                                  ? t("automations.form.webhookCopied")
                                  : t("automations.form.webhookCopyId")}
                              </button>
                              {delivery.payload && (
                                <button
                                  type="button"
                                  className="text-button"
                                  onClick={() =>
                                    void copyDeliveryValue(
                                      delivery.id,
                                      "payload",
                                      delivery.payload ?? "",
                                    )
                                  }
                                  data-testid={`webhook-copy-payload-${delivery.id}`}
                                >
                                  {copiedDelivery === `${delivery.id}:payload`
                                    ? t("automations.form.webhookCopied")
                                    : t("automations.form.webhookCopyPayload")}
                                </button>
                              )}
                            </div>
                            {delivery.payload && !delivery.skippedReason && (
                              <>
                                <details className="webhook-delivery-payload">
                                  <summary>{t("automations.form.webhookPayload")}</summary>
                                  <pre>{delivery.payload}</pre>
                                </details>
                                <button
                                  type="button"
                                  className="text-button"
                                  disabled={webhookBusy}
                                  onClick={() => void replayDelivery(delivery.id)}
                                  data-testid={`webhook-replay-${delivery.id}`}
                                >
                                  {t("automations.form.webhookReplay")}
                                </button>
                              </>
                            )}
                          </li>
                        ))}
                      </ul>
                    )}
                  </div>
                </>
              ) : (
                <p className="field-hint">{t("automations.form.webhookSaveFirst")}</p>
              )}
            </div>
          )}

          <label className="profile-tool profile-tool--switch">
            <input
              type="checkbox"
              checked={draft.enabled}
              onChange={(event) => setDraft({ ...draft, enabled: event.target.checked })}
            />
            <span>{t("automations.form.enabled")}</span>
          </label>

          {error && (
            <p className="mission-error" role="alert">
              {t("automations.form.error", { message: error })}
            </p>
          )}
        </div>

        <footer className="modal-actions">
          <button type="button" className="cta-button" onClick={onClose}>
            {t("automations.form.cancel")}
          </button>
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={() => void submit()}
            data-testid="automation-form-save"
            disabled={
              !draft.name.trim() ||
              !(actionKind === "mission"
                ? (actionConfig.goal ?? draft.prompt).trim()
                : actionKind === "webhook"
                  ? (actionConfig.url ?? "").trim()
                  : draft.prompt.trim()) ||
              saving
            }
          >
            {saving ? t("automations.form.saving") : t("automations.form.save")}
          </button>
        </footer>
      </div>
    </div>
  );
}

function missionIdFromSummary(summary: string | null): string | null {
  if (!summary) return null;
  const match = summary.match(/Mission\s+([0-9a-fA-F-]{36})/);
  return match?.[1] ?? null;
}

function HistoryPanel({
  automation,
  onClose,
}: {
  automation: AutomationRecord;
  onClose: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const runs = useAutomationsStore((state) => state.runs);
  const loadRuns = useAutomationsStore((state) => state.loadRuns);
  const cancelRun = useAutomationsStore((state) => state.cancelRun);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    void loadRuns(automation.id);
  }, [automation.id, loadRuns]);

  function openMission(missionId: string) {
    onClose();
    useMissionsStore.setState({ selectedId: missionId });
    useAppStore.getState().setView("missions");
    void useMissionsStore.getState().load();
  }

  const filtered = runs.filter((run) => run.automationId === automation.id);

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onClick={(event) => {
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
    >
      <div
        className="modal modal--automation-history"
        role="dialog"
        aria-modal="true"
        aria-labelledby="automation-history-title"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Clock size={18} strokeWidth={1.5} />
            </span>
            <h2 id="automation-history-title">
              {t("automations.history")} · {automation.name}
            </h2>
          </div>
          <button
            type="button"
            className="icon-button"
            onClick={onClose}
            aria-label={t("common.close")}
          >
            <X size={17} strokeWidth={1.5} />
          </button>
        </header>
        <div className="modal-body automation-history">
          {filtered.length === 0 && <p className="skills-empty">{t("automations.historyEmpty")}</p>}
          {filtered.map((run) => (
            <article className={`run-row is-${run.status}`} key={run.id}>
              <header className="run-row-head">
                <span className={`run-status run-status--${run.status}`}>
                  {t(statusKey(run.status))}
                </span>
                <span className="field-hint">
                  {formatDate(run.createdAt, t("automations.never"))}
                </span>
                <span className="field-hint">{run.trigger}</span>
                <span className="run-actions-spacer" />
                {missionIdFromSummary(run.summary) && (
                  <button
                    type="button"
                    className="text-button"
                    data-testid={`run-open-mission-${run.id}`}
                    onClick={() => openMission(missionIdFromSummary(run.summary) ?? "")}
                  >
                    {t("automations.openMission")}
                  </button>
                )}
                {(run.status === "running" || run.status === "queued") && (
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => void cancelRun(run.id)}
                  >
                    <Square size={12} /> {t("automations.cancelRun")}
                  </button>
                )}
              </header>
              {run.durationMs !== null && (
                <p className="field-hint">{(run.durationMs / 1000).toFixed(1)} s</p>
              )}
              {run.error && <p className="subagent-error">{run.error}</p>}
              {run.summary && <pre className="run-summary">{run.summary}</pre>}
            </article>
          ))}
        </div>
      </div>
    </div>
  );
}

function AutomationCard({
  automation,
  onEdit,
  onHistory,
  onDelete,
}: {
  automation: AutomationRecord;
  onEdit: () => void;
  onHistory: () => void;
  onDelete: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const profiles = useAutomationsStore((state) => state.profiles);
  const toggle = useAutomationsStore((state) => state.toggle);
  const runNow = useAutomationsStore((state) => state.runNow);
  const setNotice = useAutomationsStore((state) => state.setNotice);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  async function run() {
    const result = await runNow(automation.id);
    if (!result) setNotice(t("automations.runQueued"));
  }

  return (
    <article className={`automation-card ${automation.enabled ? "is-enabled" : "is-paused"}`}>
      <header className="automation-card-head">
        <span className={`automation-dot ${automation.enabled ? "is-on" : ""}`} />
        <div className="automation-card-title">
          <strong>{automation.name}</strong>
          <span className={`automation-badge is-${automation.triggerKind}`}>
            {t(triggerKey(automation.triggerKind))} ·{" "}
            {triggerLabel(automation, t("automations.never"))}
          </span>
        </div>
        <span className={`automation-state ${automation.enabled ? "is-on" : ""}`}>
          {automation.enabled ? t("automations.enabled") : t("automations.disabled")}
        </span>
      </header>

      {automation.description && <p className="automation-description">{automation.description}</p>}

      <div className="automation-meta">
        <span>
          <CalendarClock size={12} />{" "}
          {t("automations.nextRun", {
            date: formatDate(automation.nextRunAt, t("automations.never")),
          })}
        </span>
        <span>
          <Clock size={12} />{" "}
          {t("automations.lastRun", {
            date: formatDate(automation.lastRunAt, t("automations.never")),
          })}
        </span>
        {automation.profileId && (
          <span>
            <Users size={12} />{" "}
            {profiles.find((profile) => profile.id === automation.profileId)?.name ??
              automation.profileId}
          </span>
        )}
      </div>

      <footer className="automation-card-actions">
        <button type="button" className="cta-button cta-primary" onClick={() => void run()}>
          <Play size={14} strokeWidth={1.8} />
          {t("automations.runNow")}
        </button>
        <button type="button" className="cta-button" onClick={onHistory}>
          <Clock size={14} strokeWidth={1.5} />
          {t("automations.history")}
        </button>
        <span className="skill-card-spacer" />
        <button
          type="button"
          className={`icon-button ${automation.enabled ? "is-active" : ""}`}
          onClick={() => void toggle(automation.id, !automation.enabled)}
          title={automation.enabled ? t("automations.disabled") : t("automations.enabled")}
          aria-label={automation.enabled ? t("automations.disabled") : t("automations.enabled")}
        >
          <Power size={14} strokeWidth={1.5} />
        </button>
        <button
          type="button"
          className="icon-button"
          onClick={onEdit}
          title={t("automations.edit")}
          aria-label={t("automations.edit")}
        >
          <Pencil size={14} strokeWidth={1.5} />
        </button>
        <button
          type="button"
          className="icon-button memory-delete"
          onClick={onDelete}
          title={t("automations.delete")}
          aria-label={t("automations.delete")}
        >
          <Trash2 size={14} strokeWidth={1.5} />
        </button>
      </footer>
    </article>
  );
}

export function AutomationsView() {
  const locale = useAppStore((state) => state.locale);
  const automations = useAutomationsStore((state) => state.automations);
  const loading = useAutomationsStore((state) => state.loading);
  const error = useAutomationsStore((state) => state.error);
  const notice = useAutomationsStore((state) => state.notice);
  const load = useAutomationsStore((state) => state.load);
  const remove = useAutomationsStore((state) => state.remove);
  const setError = useAutomationsStore((state) => state.setError);
  const setNotice = useAutomationsStore((state) => state.setNotice);

  const [tab, setTab] = useState<"automations" | "prompts">("automations");
  const [editor, setEditor] = useState<AutomationRecord | null | undefined>(undefined);
  const [history, setHistory] = useState<AutomationRecord | null>(null);
  const [pendingDelete, setPendingDelete] = useState<AutomationRecord | null>(null);
  const [profilesOpen, setProfilesOpen] = useState(false);
  const [templatesOpen, setTemplatesOpen] = useState(false);
  const [webhookStatus, setWebhookStatus] = useState<WebhookStatus | null>(null);

  const t = useCallback(
    (key: MessageKey, vars?: Record<string, string | number>) => translate(locale, key, vars),
    [locale],
  );

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    void invoke<WebhookStatus>("automation_webhook_status")
      .then(setWebhookStatus)
      .catch(() => setWebhookStatus(null));
  }, [automations.length, editor]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 3600);
    return () => window.clearTimeout(timer);
  }, [notice, setNotice]);

  const counts = useMemo(
    () => ({
      enabled: automations.filter((item) => item.enabled).length,
      paused: automations.filter((item) => !item.enabled).length,
    }),
    [automations],
  );

  async function removeAutomation() {
    if (!pendingDelete) return;
    await remove(pendingDelete.id);
    setPendingDelete(null);
  }

  return (
    <div className="automations-view">
      <div className="automations-column">
        <header className="automations-header">
          <div>
            <h2 className="automations-title">
              <Zap size={20} strokeWidth={1.5} />
              {t("automations.title")}
              <span className="skills-count">{automations.length}</span>
            </h2>
            <p className="automations-subtitle">{t("automations.subtitle")}</p>
          </div>
          <div className="skills-header-actions">
            <button type="button" className="cta-button" onClick={() => setTemplatesOpen(true)}>
              <Users size={15} strokeWidth={1.5} />
              {t("templates.manage")}
            </button>
            <button type="button" className="cta-button" onClick={() => setProfilesOpen(true)}>
              <Users size={15} strokeWidth={1.5} />
              {t("profiles.title")}
            </button>
            <button
              type="button"
              className="cta-button cta-primary"
              onClick={() => setEditor(null)}
            >
              <Plus size={16} strokeWidth={1.8} />
              {t("automations.new")}
            </button>
          </div>
        </header>

        <div className="skills-filters automations-tabs" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={tab === "automations"}
            className={`skill-filter ${tab === "automations" ? "is-active" : ""}`}
            onClick={() => setTab("automations")}
          >
            {t("automations.tab.automations")}
            <span>{automations.length}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === "prompts"}
            className={`skill-filter ${tab === "prompts" ? "is-active" : ""}`}
            onClick={() => setTab("prompts")}
          >
            {t("automations.tab.prompts")}
          </button>
        </div>

        {webhookStatus && (
          <div
            className={`automations-webhook-status ${
              webhookStatus.running ? "is-running" : "is-stopped"
            }`}
            data-testid="webhook-server-status"
          >
            <Plug size={13} aria-hidden="true" />
            <span>
              {webhookStatus.running
                ? t("automations.webhook.running", {
                    port: webhookStatus.activePort ?? webhookStatus.configuredPort,
                  })
                : t("automations.webhook.stopped", {
                    port: webhookStatus.configuredPort,
                  })}
            </span>
            {webhookStatus.error && <strong>{webhookStatus.error}</strong>}
            {!webhookStatus.running && (
              <button
                type="button"
                className="text-button"
                onClick={() => {
                  void invoke<WebhookStatus>("automation_webhook_restart", {})
                    .then(setWebhookStatus)
                    .catch(() => undefined);
                }}
              >
                {t("automations.webhook.retry")}
              </button>
            )}
          </div>
        )}

        {error && (
          <div className="fleet-error" role="alert">
            <span>{error}</span>
            <button type="button" className="text-button" onClick={() => setError(null)}>
              {t("common.dismiss")}
            </button>
          </div>
        )}

        {tab === "prompts" ? (
          <PromptLibrary />
        ) : loading && automations.length === 0 ? (
          <p className="view-loading" role="status">
            {t("studio.loading")}
          </p>
        ) : automations.length === 0 ? (
          <div className="automations-empty">
            <span className="automation-empty-icon">
              {counts.enabled + counts.paused === 0 ? (
                <FileSearch size={38} strokeWidth={1.2} />
              ) : (
                <Plug size={38} strokeWidth={1.2} />
              )}
            </span>
            <p>{t("automations.empty")}</p>
            <span>{t("automations.emptyHint")}</span>
            <button
              type="button"
              className="cta-button cta-primary"
              onClick={() => setEditor(null)}
            >
              <Plus size={15} strokeWidth={1.8} />
              {t("automations.new")}
            </button>
          </div>
        ) : (
          <div className="automations-grid">
            {automations.map((automation) => (
              <AutomationCard
                key={automation.id}
                automation={automation}
                onEdit={() => setEditor(automation)}
                onHistory={() => setHistory(automation)}
                onDelete={() => setPendingDelete(automation)}
              />
            ))}
          </div>
        )}
      </div>

      {notice && (
        <div className="topbar-toast" role="status">
          {notice}
        </div>
      )}

      {editor !== undefined && (
        <AutomationForm
          initial={editor}
          onClose={() => setEditor(undefined)}
          onSaved={(created) => {
            setEditor(undefined);
            setNotice(created ? t("automations.created") : t("automations.updated"));
            void load();
          }}
        />
      )}

      {history && <HistoryPanel automation={history} onClose={() => setHistory(null)} />}

      {profilesOpen && <SubagentProfilesDialog onClose={() => setProfilesOpen(false)} />}

      {templatesOpen && <SubagentTemplatesDialog onClose={() => setTemplatesOpen(false)} />}

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("automations.deleteTitle")}
        message={t("automations.deleteMessage", {
          name: pendingDelete?.name ?? "",
        })}
        confirmLabel={t("automations.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => void removeAutomation()}
      />
    </div>
  );
}
