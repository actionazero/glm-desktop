import "../styles/connections.css";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Cable, Check, RefreshCw, Search, ShieldCheck, Trash2, X } from "lucide-react";
import type {
  ConnectorConfigView,
  ConnectionCategory,
  ConnectionEventItem,
  ConnectionView,
} from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage, inTauri } from "../lib/tauri";
import { VIRTUALIZE_THRESHOLD, useScrollMargin } from "../lib/virtualList";
import { ConnectorIcon } from "../lib/connectorIcons";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

const CATEGORIES: ConnectionCategory[] = ["messaging", "email-calendar", "productivity"];

type ConfigDraft = ConnectorConfigView;
type Translate = (key: MessageKey, vars?: Record<string, string | number>) => string;

function categoryKey(category: ConnectionCategory): MessageKey {
  return `connections.category.${category}` as MessageKey;
}

function statusKey(status: ConnectionView["status"]): MessageKey {
  return `connections.status.${status}` as MessageKey;
}

function errorText(t: Translate, connection: ConnectionView): string {
  const name = t(`connections.${connection.id}.label` as MessageKey);
  switch (connection.errorCode) {
    case "auth":
      return t("connections.error.auth", { name });
    case "network":
    case "io":
      return t("connections.error.network");
    case "rate_limit":
      return t("connections.error.rateLimit");
    case "dependency":
      return t("connections.error.dependency", {
        detail: connection.message ?? "",
      });
    case "pairing":
      return t("connections.error.pairing");
    case "denied":
      return t("connections.error.denied");
    default:
      return t("connections.error.api", {
        detail: connection.message ?? "—",
      });
  }
}

interface E2EConnectionsMock {
  connections?: ConnectionView[];
  connectionEvents?: ConnectionEventItem[];
  connectionTestSequence?: Array<"401" | "connected">;
  connectionCalls?: string[];
}

function browserConnectionsMock(): E2EConnectionsMock | undefined {
  if (typeof window === "undefined") return undefined;
  return (window as unknown as { __glmE2E?: E2EConnectionsMock }).__glmE2E;
}

function withLog(connection: ConnectionView, level: string, message: string): ConnectionView {
  const now = Date.now();
  return {
    ...connection,
    logs: [
      {
        level,
        message,
        items: 0,
        kind: "test",
        createdAt: now,
      },
      ...connection.logs,
    ],
  };
}

export function ConnectionsView() {
  const locale = useAppStore((state) => state.locale);
  const t = useCallback<Translate>((key, vars) => translate(locale, key, vars), [locale]);

  const [connections, setConnections] = useState<ConnectionView[]>([]);
  const [events, setEvents] = useState<ConnectionEventItem[]>([]);
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<ConnectionCategory | "all">("all");
  const [tab, setTab] = useState<"connectors" | "feed">("connectors");
  const [selected, setSelected] = useState<ConnectionView | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [oauthBusy, setOauthBusy] = useState(false);
  const [oauthError, setOauthError] = useState<string | null>(null);
  const [whatsappQr, setWhatsappQr] = useState<string | null>(null);
  const [pendingDisconnect, setPendingDisconnect] = useState<ConnectionView | null>(null);

  const [draft, setDraft] = useState<ConfigDraft>({
    baseUrl: "",
    clientId: "",
    username: "",
    extra: {},
  });
  const [token, setToken] = useState("");
  const [password, setPassword] = useState("");
  const [clientSecret, setClientSecret] = useState("");
  const [interval, setIntervalValue] = useState("120");

  useEffect(() => {
    if (!selected) return;
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        setSelected(null);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [selected]);

  const load = useCallback(async (): Promise<ConnectionView[] | null> => {
    try {
      if (!inTauri()) {
        const mock = (
          window as unknown as {
            __glmE2E?: {
              connections?: ConnectionView[];
              connectionEvents?: ConnectionEventItem[];
            };
          }
        ).__glmE2E;
        if (mock?.connections) {
          const list = mock.connections.map((connection) => ({ ...connection }));
          setConnections(list);
          setEvents([...(mock.connectionEvents ?? [])]);
          setError(null);
          return list;
        }
      }
      const [list, recent] = await Promise.all([
        invoke<ConnectionView[]>("connections_list"),
        invoke<ConnectionEventItem[]>("connection_events", { limit: 500 }),
      ]);
      setConnections(list);
      setEvents(recent);
      setError(null);
      setSelected((current) =>
        current ? (list.find((entry) => entry.id === current.id) ?? null) : null,
      );
      return list;
    } catch (loadError) {
      setError(errorMessage(loadError));
      return null;
    }
  }, []);

  useEffect(() => {
    void load();
    if (!inTauri()) return;
    const updates = listen("connections://update", () => void load());
    const oauth = listen<{ id: string; ok: boolean; message: string }>(
      "connections://oauth",
      (event) => {
        setOauthBusy(false);
        if (event.payload.ok) setNotice(event.payload.message);
        else setError(event.payload.message);
        void load();
      },
    );
    const whatsapp = listen<{
      kind: string;
      data?: string;
      message?: string;
    }>("connections://whatsapp", (event) => {
      if (event.payload.kind === "qr" && event.payload.data) {
        setWhatsappQr(event.payload.data);
      }
      if (event.payload.kind === "status") {
        setNotice(event.payload.message ?? event.payload.data ?? null);
        void load();
      }
    });
    void invoke<Record<string, string>>("get_settings")
      .then((settings) => {
        if (settings["connections.interval"]) {
          setIntervalValue(settings["connections.interval"]);
        }
      })
      .catch(() => undefined);
    return () => {
      void updates.then((unlisten) => unlisten());
      void oauth.then((unlisten) => unlisten());
      void whatsapp.then((unlisten) => unlisten());
    };
  }, [load]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 5000);
    return () => window.clearTimeout(timer);
  }, [notice]);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return connections.filter((connection) => {
      if (category !== "all" && connection.category !== category) return false;
      if (!needle) return true;
      const label = t(`connections.${connection.id}.label` as MessageKey);
      const description = t(`connections.${connection.id}.description` as MessageKey);
      return (
        label.toLowerCase().includes(needle) ||
        description.toLowerCase().includes(needle) ||
        connection.capabilities.some((entry) => entry.includes(needle))
      );
    });
  }, [connections, category, query, t]);

  const active = connections.filter((connection) => connection.status === "connected").length;

  const activeEvents = useMemo(() => {
    return events.filter((event) => {
      const connection = connections.find((entry) => entry.id === event.connectionId);
      return connection && connection.enabled && connection.status !== "disabled";
    });
  }, [events, connections]);

  const scrollRef = useRef<HTMLDivElement>(null);
  const feedRef = useRef<HTMLUListElement>(null);
  const virtualizeFeed = activeEvents.length > VIRTUALIZE_THRESHOLD;
  const feedScrollMargin = useScrollMargin(
    scrollRef,
    feedRef,
    virtualizeFeed,
    `${activeEvents.length}:${tab}`,
  );
  const feedVirtualizer = useVirtualizer({
    enabled: virtualizeFeed,
    count: activeEvents.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 96,
    overscan: 6,
    scrollMargin: feedScrollMargin,
    getItemKey: (index) => activeEvents[index]?.id ?? index,
    initialRect: { width: 1000, height: 720 },
  });

  function renderFeedEvent(event: ConnectionEventItem) {
    const connection = connections.find((entry) => entry.id === event.connectionId);
    if (!connection) return null;
    return (
      <li key={event.id} className="connection-feed-row">
        <button
          type="button"
          className="connection-feed-item"
          onClick={() => openById(event.connectionId)}
        >
          <span className="connection-feed-head">
            <ConnectorIcon id={event.connectionId} size={14} />
            <strong>{t(`connections.${event.connectionId}.label` as MessageKey)}</strong>
            <span className="connection-feed-kind">{event.kind}</span>
            <time>{new Date(event.createdAt).toLocaleString(locale)}</time>
          </span>
          <span className="connection-feed-title">{event.title}</span>
          <span className="connection-feed-preview">{event.body.slice(0, 240)}</span>
        </button>
      </li>
    );
  }

  const groups = useMemo(() => {
    const visible = category === "all" ? CATEGORIES : [category as ConnectionCategory];
    return visible
      .map((entry) => ({
        category: entry,
        items: filtered.filter((connection) => connection.category === entry),
      }))
      .filter((group) => group.items.length > 0);
  }, [filtered, category]);

  function open(connection: ConnectionView) {
    setSelected(connection);
    setDraft(connection.config);
    setToken("");
    setPassword("");
    setClientSecret("");
    setWhatsappQr(null);
    setError(null);
    setOauthError(null);
  }

  function openById(id: string) {
    const connection = connections.find((entry) => entry.id === id);
    if (connection) open(connection);
  }

  async function reevaluate() {
    if (busy) return;
    setBusy("all");
    setError(null);
    try {
      const count = await invoke<number>("connections_reevaluate");
      setNotice(t("connections.reevaluated", { count }));
      await load();
    } catch (reevaluateError) {
      setError(errorMessage(reevaluateError));
    } finally {
      setBusy(null);
    }
  }

  async function saveConfig() {
    if (!selected) return;
    setBusy("config");
    try {
      const updated = await invoke<ConnectionView>("connection_save_config", {
        id: selected.id,
        config: draft,
      });
      setSelected(updated);
      await load();
      setNotice(t("connections.saved"));
    } catch (saveError) {
      setError(errorMessage(saveError));
    } finally {
      setBusy(null);
    }
  }

  async function connectToken() {
    if (!selected || !token.trim()) return;
    setBusy("token");
    setError(null);
    try {
      const updated = await invoke<ConnectionView>("connection_set_token", {
        id: selected.id,
        token: token.trim(),
      });
      setToken("");
      setSelected(updated);
      await load();
      if (updated.status === "error") {
        setError(errorText(t, updated));
      } else if (updated.status === "connected") {
        setNotice(
          updated.identity
            ? t("connections.connectedAs", { identity: updated.identity })
            : t("connections.tokenSaved"),
        );
      } else {
        setNotice(t("connections.tokenSaved"));
      }
    } catch (connectError) {
      setError(errorMessage(connectError));
      await load();
    } finally {
      setBusy(null);
    }
  }

  async function connectPassword() {
    if (!selected || !draft.username.trim() || !password) return;
    setBusy("password");
    setError(null);
    try {
      await invoke("connection_save_config", {
        id: selected.id,
        config: draft,
      });
      const updated = await invoke<ConnectionView>("connection_set_password", {
        id: selected.id,
        username: draft.username.trim(),
        password,
      });
      setPassword("");
      setSelected(updated);
      await load();
      if (updated.status === "error") {
        setError(errorText(t, updated));
      } else {
        setNotice(t("connections.tokenSaved"));
      }
    } catch (connectError) {
      setError(errorMessage(connectError));
      await load();
    } finally {
      setBusy(null);
    }
  }

  async function startOAuth() {
    if (!selected) return;
    const missing: string[] = [];
    if (!draft.clientId.trim()) missing.push(t("connections.clientId"));
    if (!clientSecret.trim()) missing.push(t("connections.clientSecret"));
    if (missing.length > 0) {
      setOauthError(t("connections.oauthMissing"));
      setError(null);
      return;
    }
    setBusy("oauth");
    setOauthBusy(true);
    setOauthError(null);
    setError(null);
    try {
      // Enregistre la configuration non secrète (Client ID, URLs optionnelles)
      // avant de lancer le navigateur OAuth.
      await invoke("connection_save_config", {
        id: selected.id,
        config: draft,
      });
      await invoke<string>("connection_oauth_start", {
        id: selected.id,
        clientId: draft.clientId.trim(),
        clientSecret: clientSecret.trim(),
      });
      setNotice(t("connections.oauthPending"));
    } catch (oauthError) {
      setOauthBusy(false);
      setOauthError(errorMessage(oauthError));
    } finally {
      setBusy(null);
    }
  }

  async function testConnection(connection: ConnectionView) {
    if (busy) return;
    setBusy(`test:${connection.id}`);
    setError(null);
    try {
      if (!inTauri()) {
        const mock = browserConnectionsMock();
        const index = mock?.connections?.findIndex((entry) => entry.id === connection.id) ?? -1;
        if (mock?.connections && index >= 0) {
          const current = mock.connections[index];
          const outcome = mock.connectionTestSequence?.shift() ?? "connected";
          mock.connectionCalls?.push(`test:${connection.id}:${outcome}`);
          const now = Date.now();
          const updated =
            outcome === "401"
              ? {
                  ...withLog(current, "error", "HTTP 401 Unauthorized (mock)"),
                  status: "error" as const,
                  errorCode: "auth",
                  message: "HTTP 401 Unauthorized",
                  retryCount: current.retryCount + 1,
                  nextRetryAt: now + 30_000,
                  lastTest: now,
                }
              : {
                  ...withLog(current, "info", "Connexion rétablie (mock)"),
                  status: "connected" as const,
                  errorCode: null,
                  message: null,
                  retryCount: 0,
                  nextRetryAt: null,
                  identity: current.identity ?? "@GLMDeskBot",
                  hasSecret: true,
                  lastTest: now,
                };
          mock.connections[index] = updated;
          if (selected?.id === connection.id) setSelected(updated);
          await load();
          setNotice(
            updated.status === "connected" ? t("connections.testOk") : t("connections.testFailed"),
          );
          return;
        }
      }
      const updated = await invoke<ConnectionView>("connection_test", {
        id: connection.id,
      });
      if (selected?.id === connection.id) setSelected(updated);
      await load();
      setNotice(
        updated.status === "connected" ? t("connections.testOk") : t("connections.testFailed"),
      );
    } catch (testError) {
      const list = await load();
      const updated = list?.find((entry) => entry.id === connection.id);
      if (updated && selected?.id === connection.id) setSelected(updated);
      setError(
        updated
          ? `${t("connections.testFailed")} ${errorText(t, updated)}`
          : errorMessage(testError),
      );
    } finally {
      setBusy(null);
    }
  }

  async function toggle(connection: ConnectionView, field: "enabled" | "send") {
    setError(null);
    try {
      const updated = await invoke<ConnectionView>(
        field === "enabled" ? "connection_set_enabled" : "connection_set_send_allowed",
        field === "enabled"
          ? { id: connection.id, enabled: !connection.enabled }
          : { id: connection.id, allowed: !connection.sendAllowed },
      );
      if (selected?.id === connection.id) setSelected(updated);
      await load();
    } catch (toggleError) {
      setError(errorMessage(toggleError));
    }
  }

  async function disconnect(connection: ConnectionView) {
    setError(null);
    try {
      if (!inTauri()) {
        const mock = browserConnectionsMock();
        const index = mock?.connections?.findIndex((entry) => entry.id === connection.id) ?? -1;
        if (mock?.connections && index >= 0) {
          const current = mock.connections[index];
          const now = Date.now();
          const updated: ConnectionView = {
            ...withLog(current, "info", "Déconnecté et secret supprimé (mock)"),
            status: "needs-auth",
            hasSecret: false,
            identity: null,
            errorCode: null,
            message: null,
            retryCount: 0,
            nextRetryAt: null,
            lastTest: null,
          };
          mock.connections[index] = updated;
          mock.connectionEvents = [
            {
              id: `evt-disconnect-${now}`,
              connectionId: current.id,
              kind: "disconnect",
              title: "Déconnexion",
              body: "Secret supprimé du trousseau (mock)",
              createdAt: now,
            },
            ...(mock.connectionEvents ?? []),
          ];
          mock.connectionCalls?.push(`disconnect:${current.id}`);
          await load();
          setNotice(
            t("connections.disconnected", {
              name: t(`connections.${current.id}.label` as MessageKey),
            }),
          );
          return;
        }
      }
      await invoke("connection_disconnect", { id: connection.id });
      await load();
      setNotice(
        t("connections.disconnected", {
          name: t(`connections.${connection.id}.label` as MessageKey),
        }),
      );
    } catch (disconnectError) {
      setError(errorMessage(disconnectError));
    }
  }

  async function purge(connection: ConnectionView) {
    setError(null);
    try {
      const updated = await invoke<ConnectionView>("connection_purge", {
        id: connection.id,
      });
      if (selected?.id === connection.id) setSelected(updated);
      setNotice(t("connections.purged"));
      await load();
    } catch (purgeError) {
      setError(errorMessage(purgeError));
    }
  }

  async function startWhatsapp() {
    if (!selected) return;
    setBusy("whatsapp");
    setError(null);
    try {
      await invoke("connection_whatsapp_start", { id: selected.id });
      setNotice(t("connections.whatsappStarting"));
      await load();
    } catch (whatsappError) {
      setError(errorMessage(whatsappError));
    } finally {
      setBusy(null);
    }
  }

  async function stopWhatsapp() {
    try {
      await invoke("connection_whatsapp_stop");
      setWhatsappQr(null);
      await load();
    } catch (whatsappError) {
      setError(errorMessage(whatsappError));
    }
  }

  async function updateInterval(value: string) {
    setIntervalValue(value);
    try {
      await invoke("set_setting", { key: "connections.interval", value });
    } catch (intervalError) {
      setError(errorMessage(intervalError));
    }
  }

  function logEntries(connection: ConnectionView) {
    return connection.syncLogs.length > 0 ? connection.syncLogs : connection.logs;
  }

  function card(connection: ConnectionView) {
    const name = t(`connections.${connection.id}.label` as MessageKey);
    const testing = busy === `test:${connection.id}`;
    return (
      <article className="connection-card" key={connection.id}>
        <header className="connection-card-head">
          <span className={`connection-status is-${connection.status}`} />
          <div className="connection-card-title">
            <ConnectorIcon id={connection.id} size={16} />
            <span>{name}</span>
          </div>
          <span className={`connection-status-label is-${connection.status}`}>
            {t(statusKey(connection.status))}
          </span>
        </header>
        <p className="connection-description">
          {t(`connections.${connection.id}.description` as MessageKey)}
        </p>
        {connection.status === "error" && (
          <p className="connection-card-error" role="status">
            {errorText(t, connection)}
            {connection.nextRetryAt
              ? ` · ${t("connections.retryAt", {
                  time: new Date(connection.nextRetryAt).toLocaleTimeString(locale, {
                    hour: "2-digit",
                    minute: "2-digit",
                  }),
                })}`
              : ""}
          </p>
        )}
        <div className="connection-card-meta">
          <span>{t(`connections.auth.${connection.auth}` as MessageKey)}</span>
          <span>
            {t("connections.capabilitiesCount", {
              count: connection.capabilities.length,
            })}
          </span>
          <span>
            {connection.sendAllowed ? t("connections.sendOn") : t("connections.readOnly")}
          </span>
        </div>
        <footer className="connection-card-actions">
          <button type="button" className="cta-button cta-primary" onClick={() => open(connection)}>
            {connection.status === "connected" || connection.status === "error"
              ? t("connections.configure")
              : t("connections.connect")}
          </button>
          {(connection.hasSecret || connection.auth === "none") && (
            <button
              type="button"
              className="cta-button"
              onClick={() => void testConnection(connection)}
              disabled={testing}
            >
              <RefreshCw size={13} strokeWidth={1.6} className={testing ? "spin" : undefined} />
              {t("connections.test")}
            </button>
          )}
          {connection.status === "error" && (
            <button
              type="button"
              className="cta-button"
              onClick={() => void testConnection(connection)}
              disabled={testing}
            >
              {t("connections.retry")}
            </button>
          )}
          {connection.hasSecret && (
            <button
              type="button"
              className="cta-button cta-danger"
              onClick={() => setPendingDisconnect(connection)}
            >
              {t("connections.disconnect")}
            </button>
          )}
        </footer>
      </article>
    );
  }

  return (
    <div className="connections-view" ref={scrollRef}>
      <div className="connections-column">
        <header className="connections-header">
          <div>
            <h2 className="connections-title">
              <Cable size={20} strokeWidth={1.5} />
              {t("connections.title")}
              <span className="connections-count">
                {active} / {connections.length}
              </span>
            </h2>
            <p className="connections-subtitle">{t("connections.subtitle")}</p>
          </div>
          <div className="connections-header-actions">
            <div className="connections-tabs" role="tablist" aria-label={t("connections.title")}>
              <button
                type="button"
                role="tab"
                aria-selected={tab === "connectors"}
                className={`connection-tab${tab === "connectors" ? " is-active" : ""}`}
                onClick={() => setTab("connectors")}
              >
                {t("connections.tabConnectors")}
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={tab === "feed"}
                className={`connection-tab${tab === "feed" ? " is-active" : ""}`}
                onClick={() => setTab("feed")}
              >
                {t("connections.feed")}
              </button>
            </div>
            <button
              type="button"
              className="cta-button"
              onClick={() => void reevaluate()}
              disabled={busy === "all"}
            >
              <RefreshCw
                size={14}
                strokeWidth={1.5}
                className={busy === "all" ? "spin" : undefined}
              />
              {t("connections.reevaluate")}
            </button>
          </div>
        </header>

        {tab === "connectors" && (
          <div className="connections-toolbar">
            <div className="connections-search">
              <Search size={15} strokeWidth={1.5} />
              <input
                value={query}
                placeholder={t("connections.search")}
                onChange={(event) => setQuery(event.target.value)}
              />
              {query && (
                <button
                  type="button"
                  className="icon-button"
                  onClick={() => setQuery("")}
                  aria-label={t("connections.search")}
                >
                  <X size={14} strokeWidth={1.5} />
                </button>
              )}
            </div>
            <div className="skills-filters" role="tablist">
              {(["all", ...CATEGORIES] as const).map((entry) => (
                <button
                  key={entry}
                  type="button"
                  role="tab"
                  aria-selected={category === entry}
                  className={`skill-filter ${category === entry ? "is-active" : ""}`}
                  onClick={() => setCategory(entry)}
                >
                  {entry === "all" ? t("connections.filter.all") : t(categoryKey(entry))}
                  <span>
                    {entry === "all"
                      ? connections.length
                      : connections.filter((connection) => connection.category === entry).length}
                  </span>
                </button>
              ))}
            </div>
            <label className="connections-interval">
              <span>{t("connections.interval")}</span>
              <select
                value={interval}
                onChange={(event) => void updateInterval(event.target.value)}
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
            </label>
          </div>
        )}

        {tab === "feed" && (
          <section className="connection-feed">
            <h3>{t("connections.feedTitle")}</h3>
            {activeEvents.length === 0 ? (
              <p>{t("connections.feedEmpty")}</p>
            ) : virtualizeFeed ? (
              <ul
                ref={feedRef}
                className="connection-feed-list connection-feed-list--virtual"
                style={{ height: feedVirtualizer.getTotalSize() }}
              >
                {feedVirtualizer.getVirtualItems().map((item) => {
                  const event = activeEvents[item.index];
                  if (!event) return null;
                  return (
                    <li
                      key={event.id}
                      className="connection-feed-row"
                      data-index={item.index}
                      ref={feedVirtualizer.measureElement}
                      style={{
                        position: "absolute",
                        top: 0,
                        left: 0,
                        width: "100%",
                        transform: `translateY(${item.start - feedScrollMargin}px)`,
                      }}
                    >
                      <button
                        type="button"
                        className="connection-feed-item"
                        onClick={() => openById(event.connectionId)}
                      >
                        <span className="connection-feed-head">
                          <ConnectorIcon id={event.connectionId} size={14} />
                          <strong>
                            {t(`connections.${event.connectionId}.label` as MessageKey)}
                          </strong>
                          <span className="connection-feed-kind">{event.kind}</span>
                          <time>{new Date(event.createdAt).toLocaleString(locale)}</time>
                        </span>
                        <span className="connection-feed-title">{event.title}</span>
                        <span className="connection-feed-preview">{event.body.slice(0, 240)}</span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            ) : (
              <ul ref={feedRef} className="connection-feed-list">
                {activeEvents.map((event) => renderFeedEvent(event))}
              </ul>
            )}
          </section>
        )}

        {error && (
          <p className="mcp-error" role="alert">
            {error}
          </p>
        )}

        {tab === "connectors" &&
          groups.map((group) => (
            <section className="skills-group" key={group.category}>
              <header className="skills-group-head">
                <h3>{t(categoryKey(group.category))}</h3>
                <span>{group.items.length}</span>
              </header>
              <div className="connections-grid">{group.items.map(card)}</div>
            </section>
          ))}

        {tab === "connectors" && groups.length === 0 && connections.length > 0 && (
          <p className="skills-empty">{t("connections.noResults")}</p>
        )}

        {notice && (
          <div className="topbar-toast skills-toast" role="status">
            {notice}
          </div>
        )}
      </div>

      {selected && (
        <div
          className="modal-backdrop"
          role="presentation"
          onClick={(event) => {
            if (event.target === event.currentTarget) {
              setSelected(null);
            }
          }}
        >
          <div
            className="modal modal--connection"
            role="dialog"
            aria-modal="true"
            aria-labelledby="connection-title"
          >
            <header className="modal-header">
              <div className="modal-title">
                <span className={`connection-status is-${selected.status}`} />
                <div>
                  <h2 id="connection-title">
                    <ConnectorIcon id={selected.id} size={17} />
                    {t(`connections.${selected.id}.label` as MessageKey)}
                  </h2>
                  <span className="skill-detail-meta">
                    {t(`connections.auth.${selected.auth}` as MessageKey)}
                    {" · "}
                    {t(categoryKey(selected.category))}
                    {" · "}
                    {t(statusKey(selected.status))}
                    {selected.identity ? ` · ${selected.identity}` : ""}
                  </span>
                </div>
              </div>
              <button
                type="button"
                className="icon-button"
                onClick={() => setSelected(null)}
                aria-label={t("common.close")}
              >
                <X size={17} strokeWidth={1.5} />
              </button>
            </header>

            <div className="modal-body connection-body">
              <p className="connection-description">
                {t(`connections.${selected.id}.description` as MessageKey)}
              </p>
              <div className="connection-capabilities">
                {selected.capabilities.map((capability) => (
                  <span key={capability}>{capability}</span>
                ))}
              </div>
              <p className="settings-footnote">
                {t(`connections.${selected.id}.steps` as MessageKey)}
              </p>

              {selected.status === "error" && (
                <div className="connection-error-box" role="alert">
                  <strong>{t("connections.status.error")}</strong>
                  <p>{errorText(t, selected)}</p>
                  {selected.message && (
                    <code className="connection-error-detail">{selected.message}</code>
                  )}
                  {selected.nextRetryAt && (
                    <p className="field-hint">
                      {t("connections.retryAt", {
                        time: new Date(selected.nextRetryAt).toLocaleString(locale),
                      })}
                    </p>
                  )}
                  <button
                    type="button"
                    className="cta-button"
                    onClick={() => void testConnection(selected)}
                    disabled={busy === `test:${selected.id}`}
                  >
                    <RefreshCw size={13} strokeWidth={1.6} />
                    {t("connections.retry")}
                  </button>
                </div>
              )}

              <div className="connection-toggles">
                <label>
                  <input
                    type="checkbox"
                    checked={selected.enabled}
                    onChange={() => void toggle(selected, "enabled")}
                  />
                  {t("connections.enabled")}
                </label>
                <label>
                  <input
                    type="checkbox"
                    checked={selected.sendAllowed}
                    onChange={() => void toggle(selected, "send")}
                  />
                  {t("connections.sendAllowed")}
                </label>
              </div>

              <div className="connection-grid-fields">
                <label className="field">
                  <span>{t("connections.baseUrl")}</span>
                  <input
                    value={draft.baseUrl}
                    autoFocus
                    placeholder={selected.defaultBaseUrl ?? "https://…"}
                    onChange={(event) =>
                      setDraft((current) => ({
                        ...current,
                        baseUrl: event.target.value,
                      }))
                    }
                  />
                </label>
                {selected.id !== "rss" && (
                  <label className="field">
                    <span>{t("connections.username")}</span>
                    <input
                      value={draft.username}
                      onChange={(event) =>
                        setDraft((current) => ({
                          ...current,
                          username: event.target.value,
                        }))
                      }
                    />
                  </label>
                )}
              </div>

              {selected.id === "imap" && (
                <div className="connection-grid-fields">
                  {[
                    ["imapHost", "IMAP host"],
                    ["imapPort", "IMAP port"],
                    ["smtpHost", "SMTP host"],
                    ["smtpPort", "SMTP port"],
                  ].map(([key, label]) => (
                    <label className="field" key={key}>
                      <span>{label}</span>
                      <input
                        value={draft.extra[key] ?? ""}
                        onChange={(event) =>
                          setDraft((current) => ({
                            ...current,
                            extra: {
                              ...current.extra,
                              [key]: event.target.value,
                            },
                          }))
                        }
                      />
                    </label>
                  ))}
                </div>
              )}

              {selected.id === "rss" && (
                <div className="connection-grid-fields">
                  <label className="field">
                    <span>{t("connections.rss.interval")}</span>
                    <input
                      type="number"
                      min={5}
                      max={1440}
                      value={draft.extra.intervalMinutes ?? "60"}
                      onChange={(event) =>
                        setDraft((current) => ({
                          ...current,
                          extra: {
                            ...current.extra,
                            intervalMinutes: event.target.value,
                          },
                        }))
                      }
                    />
                    <span className="field-hint">{t("connections.rss.intervalHint")}</span>
                  </label>
                  <p className="field-hint connection-rss-url-hint">
                    {t("connections.rss.urlHint")}
                  </p>
                </div>
              )}

              {selected.oauthSupported && (
                <>
                  <label className="field">
                    <span>{t("connections.clientId")}</span>
                    <input
                      value={draft.clientId}
                      onChange={(event) => {
                        setOauthError(null);
                        setDraft((current) => ({
                          ...current,
                          clientId: event.target.value,
                        }));
                      }}
                    />
                  </label>
                  <label className="field">
                    <span>{t("connections.clientSecret")}</span>
                    <input
                      type="password"
                      value={clientSecret}
                      onChange={(event) => {
                        setOauthError(null);
                        setClientSecret(event.target.value);
                      }}
                      placeholder={t("connections.clientSecretPlaceholder")}
                    />
                  </label>
                  {[
                    ["oauthAuthorizeUrl", t("connections.oauthAuthorizeUrl")],
                    ["oauthTokenUrl", t("connections.oauthTokenUrl")],
                  ].map(([key, label]) => (
                    <label className="field" key={key}>
                      <span>{label}</span>
                      <input
                        value={draft.extra[key] ?? ""}
                        placeholder={t("connections.oauthOverrideHint")}
                        onChange={(event) =>
                          setDraft((current) => ({
                            ...current,
                            extra: {
                              ...current.extra,
                              [key]: event.target.value,
                            },
                          }))
                        }
                      />
                    </label>
                  ))}
                  <button
                    type="button"
                    className="cta-button cta-primary"
                    onClick={() => void startOAuth()}
                    disabled={oauthBusy}
                  >
                    <ShieldCheck size={15} strokeWidth={1.5} />
                    {oauthBusy ? t("connections.oauthPending") : t("connections.oauthStart")}
                  </button>
                  <p className="field-hint">{t("connections.oauthFieldsHint")}</p>
                  {oauthError && (
                    <p className="mcp-error connection-oauth-error" role="alert">
                      {oauthError}
                    </p>
                  )}
                </>
              )}

              {(selected.auth === "token" || selected.auth === "password") && (
                <div className="connection-token-row">
                  <input
                    type="password"
                    value={selected.auth === "password" ? password : token}
                    placeholder={
                      selected.auth === "password"
                        ? t("connections.passwordPlaceholder")
                        : t("connections.tokenPlaceholder")
                    }
                    onChange={(event) =>
                      selected.auth === "password"
                        ? setPassword(event.target.value)
                        : setToken(event.target.value)
                    }
                  />
                  <button
                    type="button"
                    className="cta-button cta-primary"
                    onClick={() =>
                      void (selected.auth === "password" ? connectPassword() : connectToken())
                    }
                    disabled={
                      busy === "token" ||
                      busy === "password" ||
                      (selected.auth === "password" ? !password : !token.trim())
                    }
                  >
                    {t("connections.connect")}
                  </button>
                </div>
              )}

              {selected.auth === "gateway" && (
                <div className="connection-whatsapp">
                  <p className="settings-footnote">{t("connections.whatsappHint")}</p>
                  <div className="connection-token-row">
                    <button
                      type="button"
                      className="cta-button cta-primary"
                      onClick={() => void startWhatsapp()}
                      disabled={busy === "whatsapp"}
                    >
                      {t("connections.whatsappStart")}
                    </button>
                    <button
                      type="button"
                      className="cta-button"
                      onClick={() => void stopWhatsapp()}
                    >
                      {t("connections.whatsappStop")}
                    </button>
                  </div>
                  {whatsappQr && (
                    <div className="whatsapp-qr">
                      {whatsappQr.startsWith("data:") ? (
                        <img src={whatsappQr} alt="QR WhatsApp" />
                      ) : (
                        <pre>{whatsappQr}</pre>
                      )}
                    </div>
                  )}
                </div>
              )}

              {selected.id === "telegram" && (
                <div className="connection-conversations">
                  <h4>{t("connections.conversations")}</h4>
                  {selected.conversations.length === 0 ? (
                    <p>{t("connections.noConversations")}</p>
                  ) : (
                    <ul>
                      {selected.conversations.map((conversation) => (
                        <li key={conversation.externalId}>
                          <div>
                            <strong>{conversation.title}</strong>
                            {conversation.lastSender && <span>{conversation.lastSender}</span>}
                          </div>
                          <p>{conversation.lastMessage}</p>
                          <time>{new Date(conversation.lastMessageAt).toLocaleString(locale)}</time>
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              )}

              {error && (
                <p className="mcp-error" role="alert">
                  {error}
                </p>
              )}

              <div className="modal-actions connection-actions">
                <button
                  type="button"
                  className="cta-button"
                  onClick={() => void saveConfig()}
                  disabled={busy === "config"}
                >
                  <Check size={14} strokeWidth={2} />
                  {t("common.save")}
                </button>
                <button
                  type="button"
                  className="cta-button"
                  onClick={() => void testConnection(selected)}
                  disabled={busy === `test:${selected.id}`}
                >
                  <RefreshCw size={14} strokeWidth={1.5} />
                  {t("connections.test")}
                </button>
                <button
                  type="button"
                  className="cta-button cta-danger"
                  onClick={() => setPendingDisconnect(selected)}
                >
                  {t("connections.disconnect")}
                </button>
                <button type="button" className="cta-button" onClick={() => void purge(selected)}>
                  <Trash2 size={14} strokeWidth={1.5} />
                  {t("connections.purge")}
                </button>
              </div>

              <div className="connection-logs">
                <h4>{t("connections.logs")}</h4>
                {logEntries(selected).length === 0 ? (
                  <p>{t("connections.noLogs")}</p>
                ) : (
                  <ul>
                    {logEntries(selected).map((entry, index) => (
                      <li key={`${entry.createdAt}-${index}`}>
                        <span className={`log-level is-${entry.level}`}>{entry.level}</span>
                        <span>{entry.message}</span>
                        {(entry.kind === "sync" || entry.items > 0) && (
                          <span className="connection-log-items">
                            {t("connections.itemsCount", {
                              count: entry.items,
                            })}
                          </span>
                        )}
                        <time>{new Date(entry.createdAt).toLocaleString(locale)}</time>
                      </li>
                    ))}
                  </ul>
                )}
                <p className="settings-footnote">
                  {selected.lastSync
                    ? `${t("connections.lastSync")} ${new Date(selected.lastSync).toLocaleString(locale)} (${t("connections.itemsCount", { count: selected.lastSyncItems })})`
                    : t("connections.neverSynced")}
                  {selected.lastTest
                    ? ` · ${t("connections.lastPing")} ${new Date(selected.lastTest).toLocaleString(locale)}`
                    : ""}
                </p>
              </div>
            </div>
          </div>
        </div>
      )}

      <ConfirmDialog
        open={pendingDisconnect !== null}
        title={t("connections.disconnectTitle")}
        message={translate(locale, "connections.disconnectMessage", {
          name: pendingDisconnect
            ? t(`connections.${pendingDisconnect.id}.label` as MessageKey)
            : "",
        })}
        confirmLabel={t("connections.disconnect")}
        onCancel={() => setPendingDisconnect(null)}
        onConfirm={() => {
          const target = pendingDisconnect;
          setPendingDisconnect(null);
          if (target) void disconnect(target);
        }}
      />
    </div>
  );
}
