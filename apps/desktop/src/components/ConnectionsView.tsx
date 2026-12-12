import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Cable,
  Check,
  Link2,
  QrCode,
  RefreshCw,
  Search,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import type {
  ConnectorConfigView,
  ConnectionCategory,
  ConnectionEventItem,
  ConnectionView,
} from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage, inTauri } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

const CATEGORIES: ConnectionCategory[] = [
  "messaging",
  "email-calendar",
  "productivity",
];

type ConfigDraft = ConnectorConfigView;

function categoryKey(category: ConnectionCategory): MessageKey {
  return `connections.category.${category}` as MessageKey;
}

function statusKey(status: ConnectionView["status"]): MessageKey {
  return `connections.status.${status}` as MessageKey;
}

export function ConnectionsView() {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const [connections, setConnections] = useState<ConnectionView[]>([]);
  const [events, setEvents] = useState<ConnectionEventItem[]>([]);
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<ConnectionCategory | "all">("all");
  const [selected, setSelected] = useState<ConnectionView | null>(null);
  const [showFeed, setShowFeed] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [oauthBusy, setOauthBusy] = useState(false);
  const [whatsappQr, setWhatsappQr] = useState<string | null>(null);
  const [pendingDisconnect, setPendingDisconnect] =
    useState<ConnectionView | null>(null);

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

  const load = useCallback(async () => {
    try {
      const [list, recent] = await Promise.all([
        invoke<ConnectionView[]>("connections_list"),
        invoke<ConnectionEventItem[]>("connection_events", { limit: 10 }),
      ]);
      setConnections(list);
      setEvents(recent);
      setError(null);
      setSelected((current) =>
        current ? list.find((entry) => entry.id === current.id) ?? null : null,
      );
    } catch (loadError) {
      setError(errorMessage(loadError));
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
        setNotice(event.payload.message);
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
      const description = t(
        `connections.${connection.id}.description` as MessageKey,
      );
      return (
        label.toLowerCase().includes(needle) ||
        description.toLowerCase().includes(needle) ||
        connection.capabilities.some((entry) => entry.includes(needle))
      );
    });
  }, [connections, category, query, t]);

  const active = connections.filter(
    (connection) => connection.status === "connected",
  ).length;

  const groups = useMemo(() => {
    const visible =
      category === "all" ? CATEGORIES : [category as ConnectionCategory];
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
  }

  async function reevaluate() {
    if (busy) return;
    setBusy("all");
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
    try {
      await invoke("connection_set_token", {
        id: selected.id,
        token: token.trim(),
      });
      setToken("");
      setNotice(t("connections.tokenSaved"));
      await load();
    } catch (connectError) {
      setError(errorMessage(connectError));
    } finally {
      setBusy(null);
    }
  }

  async function connectPassword() {
    if (!selected || !draft.username.trim() || !password) return;
    setBusy("password");
    try {
      await invoke("connection_save_config", {
        id: selected.id,
        config: draft,
      });
      await invoke<ConnectionView>("connection_set_password", {
        id: selected.id,
        username: draft.username.trim(),
        password,
      });
      setPassword("");
      setNotice(t("connections.tokenSaved"));
      await load();
    } catch (connectError) {
      setError(errorMessage(connectError));
    } finally {
      setBusy(null);
    }
  }

  async function startOAuth() {
    if (!selected || !draft.clientId.trim() || !clientSecret.trim()) return;
    setBusy("oauth");
    setOauthBusy(true);
    try {
      await invoke<string>("connection_oauth_start", {
        id: selected.id,
        clientId: draft.clientId.trim(),
        clientSecret: clientSecret.trim(),
      });
      setNotice(t("connections.oauthPending"));
    } catch (oauthError) {
      setOauthBusy(false);
      setError(errorMessage(oauthError));
    } finally {
      setBusy(null);
    }
  }

  async function testConnection() {
    if (!selected) return;
    setBusy("test");
    try {
      const updated = await invoke<ConnectionView>("connection_test", {
        id: selected.id,
      });
      setSelected(updated);
      await load();
      setNotice(
        updated.status === "connected"
          ? t("connections.testOk")
          : t("connections.testFailed"),
      );
    } catch (testError) {
      setError(errorMessage(testError));
      await load();
    } finally {
      setBusy(null);
    }
  }

  async function toggle(connection: ConnectionView, field: "enabled" | "send") {
    try {
      const updated = await invoke<ConnectionView>(
        field === "enabled"
          ? "connection_set_enabled"
          : "connection_set_send_allowed",
        field === "enabled"
          ? { id: connection.id, enabled: !connection.enabled }
          : { id: connection.id, allowed: !connection.sendAllowed },
      );
      setSelected(updated);
      await load();
    } catch (toggleError) {
      setError(errorMessage(toggleError));
    }
  }

  async function disconnect(connection: ConnectionView) {
    try {
      await invoke("connection_disconnect", { id: connection.id });
      await load();
      setSelected(null);
    } catch (disconnectError) {
      setError(errorMessage(disconnectError));
    }
  }

  async function purge(connection: ConnectionView) {
    try {
      const updated = await invoke<ConnectionView>("connection_purge", {
        id: connection.id,
      });
      setSelected(updated);
      setNotice(t("connections.purged"));
      await load();
    } catch (purgeError) {
      setError(errorMessage(purgeError));
    }
  }

  async function startWhatsapp() {
    if (!selected) return;
    setBusy("whatsapp");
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

  function card(connection: ConnectionView) {
    return (
      <article className="connection-card" key={connection.id}>
        <header className="connection-card-head">
          <span className={`connection-status is-${connection.status}`} />
          <div className="connection-card-title">
            <Link2 size={16} strokeWidth={1.6} />
            <span>{t(`connections.${connection.id}.label` as MessageKey)}</span>
          </div>
          <span className={`connection-status-label is-${connection.status}`}>
            {t(statusKey(connection.status))}
          </span>
        </header>
        <p className="connection-description">
          {t(`connections.${connection.id}.description` as MessageKey)}
        </p>
        <div className="connection-card-meta">
          <span>{t(`connections.auth.${connection.auth}` as MessageKey)}</span>
          <span>
            {t("connections.capabilitiesCount", {
              count: connection.capabilities.length,
            })}
          </span>
          <span>
            {connection.sendAllowed
              ? t("connections.sendOn")
              : t("connections.readOnly")}
          </span>
        </div>
        <footer className="connection-card-actions">
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={() => open(connection)}
          >
            {connection.status === "connected"
              ? t("connections.configure")
              : t("connections.connect")}
          </button>
        </footer>
      </article>
    );
  }

  return (
    <div className="connections-view">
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
            <button
              type="button"
              className="cta-button"
              onClick={() => setShowFeed((value) => !value)}
            >
              <RefreshCw size={14} strokeWidth={1.5} />
              {t("connections.feed")}
            </button>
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
                {entry === "all"
                  ? t("connections.filter.all")
                  : t(categoryKey(entry))}
                <span>
                  {entry === "all"
                    ? connections.length
                    : connections.filter((connection) => connection.category === entry)
                        .length}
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
                    : t("connections.minutes", { count: Math.round(value / 60) })}
                </option>
              ))}
            </select>
          </label>
        </div>

        {showFeed && (
          <section className="connection-feed">
            <h3>{t("connections.feedTitle")}</h3>
            {events.length === 0 ? (
              <p>{t("connections.feedEmpty")}</p>
            ) : (
              <ul>
                {events.map((event) => (
                  <li key={event.id}>
                    <strong>{event.title}</strong>
                    <span>{new Date(event.createdAt).toLocaleString(locale)}</span>
                    <p>{event.body.slice(0, 240)}</p>
                  </li>
                ))}
              </ul>
            )}
          </section>
        )}

        {error && (
          <p className="mcp-error" role="alert">
            {error}
          </p>
        )}

        {groups.map((group) => (
          <section className="skills-group" key={group.category}>
            <header className="skills-group-head">
              <h3>{t(categoryKey(group.category))}</h3>
              <span>{group.items.length}</span>
            </header>
            <div className="connections-grid">{group.items.map(card)}</div>
          </section>
        ))}

        {notice && (
          <div className="topbar-toast skills-toast" role="status">
            {notice}
          </div>
        )}
      </div>

      {selected && (
        <div className="modal-backdrop" onClick={() => setSelected(null)}>
          <div
            className="modal modal--connection"
            role="dialog"
            aria-modal="true"
            aria-labelledby="connection-title"
            onClick={(event) => event.stopPropagation()}
          >
            <header className="modal-header">
              <div className="modal-title">
                <span className={`connection-status is-${selected.status}`} />
                <div>
                  <h2 id="connection-title">
                    {t(`connections.${selected.id}.label` as MessageKey)}
                  </h2>
                  <span className="skill-detail-meta">
                    {t(`connections.auth.${selected.auth}` as MessageKey)}
                    {" · "}
                    {t(categoryKey(selected.category))}
                    {" · "}
                    {t(statusKey(selected.status))}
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

              {selected.auth === "oauth2" && (
                <>
                  <label className="field">
                    <span>{t("connections.clientId")}</span>
                    <input
                      value={draft.clientId}
                      onChange={(event) =>
                        setDraft((current) => ({
                          ...current,
                          clientId: event.target.value,
                        }))
                      }
                    />
                  </label>
                  <label className="field">
                    <span>{t("connections.clientSecret")}</span>
                    <input
                      type="password"
                      value={clientSecret}
                      onChange={(event) => setClientSecret(event.target.value)}
                      placeholder={t("connections.secretKept")}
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
                            extra: { ...current.extra, [key]: event.target.value },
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
                    {oauthBusy
                      ? t("connections.oauthPending")
                      : t("connections.oauthStart")}
                  </button>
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
                      void (selected.auth === "password"
                        ? connectPassword()
                        : connectToken())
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
                  <p className="settings-footnote">
                    {t("connections.whatsappHint")}
                  </p>
                  <div className="connection-token-row">
                    <button
                      type="button"
                      className="cta-button cta-primary"
                      onClick={() => void startWhatsapp()}
                      disabled={busy === "whatsapp"}
                    >
                      <QrCode size={15} strokeWidth={1.5} />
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
                  onClick={() => void testConnection()}
                  disabled={busy === "test"}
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
                <button
                  type="button"
                  className="cta-button"
                  onClick={() => void purge(selected)}
                >
                  <Trash2 size={14} strokeWidth={1.5} />
                  {t("connections.purge")}
                </button>
              </div>

              <div className="connection-logs">
                <h4>{t("connections.logs")}</h4>
                {selected.logs.length === 0 ? (
                  <p>{t("connections.noLogs")}</p>
                ) : (
                  <ul>
                    {selected.logs.map((entry, index) => (
                      <li key={`${entry.createdAt}-${index}`}>
                        <span className={`log-level is-${entry.level}`}>
                          {entry.level}
                        </span>
                        <span>{entry.message}</span>
                        <time>
                          {new Date(entry.createdAt).toLocaleTimeString(locale)}
                        </time>
                      </li>
                    ))}
                  </ul>
                )}
                <p className="settings-footnote">
                  {selected.lastSync
                    ? `${t("connections.lastSync")} ${new Date(selected.lastSync).toLocaleString(locale)}`
                    : t("connections.neverSynced")}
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
