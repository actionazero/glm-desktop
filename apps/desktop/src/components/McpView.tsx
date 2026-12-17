import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  Check,
  Plug,
  Plus,
  RefreshCw,
  Terminal,
  Trash2,
  Wrench,
  X,
  Play,
} from "lucide-react";
import type { McpServerView, McpTool, ToolCallResult } from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";

function ToolCallDialog({
  server,
  tool,
  onClose,
}: {
  server: McpServerView;
  tool: McpTool;
  onClose: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey) => translate(locale, key);
  const [argumentsText, setArgumentsText] = useState("{}");
  const [result, setResult] = useState<ToolCallResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const confirmRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    confirmRef.current?.focus();
  }, []);

  async function call() {
    setError(null);
    let parsed: unknown;
    try {
      parsed = JSON.parse(argumentsText || "{}");
    } catch {
      setError(t("mcp.invalidJson"));
      return;
    }
    setBusy(true);
    try {
      const response = await invoke<ToolCallResult>("call_mcp_tool", {
        serverId: server.server.id,
        toolName: tool.name,
        arguments: parsed,
      });
      setResult(response);
    } catch (callError) {
      setError(errorMessage(callError));
    } finally {
      setBusy(false);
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
        className="modal modal--tool"
        role="dialog"
        aria-modal="true"
        aria-labelledby="tool-call-title"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Wrench size={18} strokeWidth={1.5} />
            </span>
            <h2 id="tool-call-title">{tool.name}</h2>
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

        <div className="modal-body tool-body">
          <p className="tool-server">
            <Plug size={14} /> {server.server.name}
          </p>
          <p className="tool-description">{tool.description}</p>

          <div className="tool-warning">
            <AlertTriangle size={16} strokeWidth={1.6} />
            <p>{t("mcp.confirmWarning")}</p>
          </div>

          <label className="field">
            <span>{t("mcp.arguments")}</span>
            <textarea
              value={argumentsText}
              rows={5}
              spellCheck={false}
              onChange={(event) => setArgumentsText(event.target.value)}
            />
          </label>

          {error && (
            <p className="tool-error" role="alert">
              {error}
            </p>
          )}

          {result && (
            <div className="tool-result">
              <header>
                <span>{result.isError ? t("mcp.toolError") : t("mcp.toolResult")}</span>
                {!result.isError && <Check size={14} />}
              </header>
              <pre>{result.text || t("mcp.emptyResult")}</pre>
            </div>
          )}

          <div className="modal-actions">
            <button type="button" className="cta-button" onClick={onClose}>
              {t("common.close")}
            </button>
            <button
              ref={confirmRef}
              type="button"
              className="cta-button cta-primary"
              onClick={() => void call()}
              disabled={busy}
            >
              <Play size={15} strokeWidth={1.5} />
              {busy ? t("mcp.calling") : t("mcp.confirmCall")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

export function McpView() {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const [servers, setServers] = useState<McpServerView[]>([]);
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [call, setCall] = useState<{ server: McpServerView; tool: McpTool } | null>(
    null,
  );
  const [logsOpen, setLogsOpen] = useState<string | null>(null);
  const [pendingDelete, setPendingDelete] = useState<McpServerView | null>(null);

  const [name, setName] = useState("");
  const [transport, setTransport] = useState<"stdio" | "http" | "sse">("stdio");
  const [command, setCommand] = useState("");
  const [args, setArgs] = useState("");
  const [adding, setAdding] = useState(false);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const result = await invoke<McpServerView[]>("list_mcp_servers");
      setServers(result);
      setError(null);
    } catch (loadError) {
      setError(errorMessage(loadError));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function connect(serverId: string) {
    setBusyId(serverId);
    try {
      const view = await invoke<McpServerView>("connect_mcp_server", { serverId });
      setServers((current) =>
        current.map((item) => (item.server.id === serverId ? view : item)),
      );
    } catch (connectError) {
      setError(errorMessage(connectError));
    } finally {
      setBusyId(null);
    }
  }

  async function disconnect(serverId: string) {
    setBusyId(serverId);
    try {
      await invoke("disconnect_mcp_server", { serverId });
      await refresh();
    } catch (disconnectError) {
      setError(errorMessage(disconnectError));
    } finally {
      setBusyId(null);
    }
  }

  async function removeServer(serverId: string) {
    setBusyId(serverId);
    try {
      await invoke("delete_mcp_server", { serverId });
      setPendingDelete(null);
      await refresh();
    } catch (deleteError) {
      setError(errorMessage(deleteError));
    } finally {
      setBusyId(null);
    }
  }

  async function connectAll() {
    for (const view of servers) {
      if (!view.connected) {
        await connect(view.server.id);
      }
    }
  }

  async function addServer() {
    if (!name.trim() || !command.trim() || adding) return;
    setAdding(true);
    try {
      await invoke("save_mcp_server", {
        serverId: null,
        name: name.trim(),
        command: command.trim(),
        args: transport === "stdio" && args.trim() ? args.trim().split(/\s+/) : [],
        env: {},
        enabled: true,
        transport,
      });
      setName("");
      setCommand("");
      setArgs("");
      await refresh();
    } catch (addError) {
      setError(errorMessage(addError));
    } finally {
      setAdding(false);
    }
  }

  return (
    <div className="mcp-view">
      <div className="mcp-column">
        <header className="mcp-header">
          <div>
            <h2 className="mcp-title">
              <Plug size={20} strokeWidth={1.5} />
              {t("mcp.title")}
            </h2>
            <p className="mcp-subtitle">{t("mcp.subtitle")}</p>
          </div>
          <div className="mcp-header-actions">
            <button
              type="button"
              className="cta-button"
              onClick={() => void connectAll()}
              disabled={busyId !== null}
              autoFocus
            >
              <Plug size={15} strokeWidth={1.5} />
              {t("mcp.connectAll")}
            </button>
            <button
              type="button"
              className="icon-button"
              onClick={() => void refresh()}
              title={t("mcp.refresh")}
              aria-label={t("mcp.refresh")}
            >
              <RefreshCw size={17} className={loading ? "spin" : undefined} />
            </button>
          </div>
        </header>

        {error && (
          <p className="mcp-error" role="alert">
            {error}
          </p>
        )}

        <div className="mcp-grid">
          {servers.map((view) => (
            <article className="mcp-card" key={view.server.id}>
              <header className="mcp-card-head">
                <div>
                  <h3>{view.server.name}</h3>
                  <span className="mcp-card-command">
                    {view.server.command}{" "}
                    {view.server.args.join(" ")}
                  </span>
                </div>
                <span
                  className={`mcp-status ${view.connected ? "is-online" : ""}`}
                >
                  {view.connected ? t("mcp.connected") : t("mcp.disconnected")}
                </span>
              </header>

              {view.error && (
                <p className="mcp-card-error" role="alert">
                  {view.error}
                </p>
              )}

              <div className="mcp-card-logs-toggle">
                <button
                  type="button"
                  className="text-button"
                  onClick={() =>
                    setLogsOpen((current) =>
                      current === view.server.id ? null : view.server.id,
                    )
                  }
                  aria-expanded={logsOpen === view.server.id}
                >
                  <Terminal size={13} strokeWidth={1.5} /> {t("mcp.logs")}
                </button>
              </div>
              {logsOpen === view.server.id && (
                <pre className="mcp-card-logs" aria-label={t("mcp.logs")}>
                  {(view.logs ?? []).length > 0
                    ? (view.logs ?? []).join("\n")
                    : t("mcp.noLogs")}
                </pre>
              )}

              {view.connected ? (
                <>
                  <div className="mcp-card-tools">
                    {view.tools.map((tool) => (
                      <div className="mcp-tool" key={tool.name}>
                        <div>
                          <span className="mcp-tool-name">{tool.name}</span>
                          <span className="mcp-tool-description">
                            {tool.description}
                          </span>
                        </div>
                        <button
                          type="button"
                          className="cta-button mcp-tool-call"
                          onClick={() => setCall({ server: view, tool })}
                        >
                          <Play size={13} strokeWidth={1.6} />
                          {t("mcp.call")}
                        </button>
                      </div>
                    ))}
                    {view.tools.length === 0 && (
                      <p className="mcp-card-empty">{t("mcp.noTools")}</p>
                    )}
                  </div>
                  <footer className="mcp-card-actions">
                    <button
                      type="button"
                      className="text-button"
                      onClick={() => void disconnect(view.server.id)}
                      disabled={busyId === view.server.id}
                    >
                      {t("mcp.disconnect")}
                    </button>
                    <button
                      type="button"
                      className="text-button mcp-card-delete"
                      onClick={() => setPendingDelete(view)}
                      disabled={busyId === view.server.id}
                    >
                      <Trash2 size={13} strokeWidth={1.5} /> {t("mcp.delete")}
                    </button>
                  </footer>
                </>
              ) : (
                <footer className="mcp-card-actions">
                  <button
                    type="button"
                    className="cta-button cta-primary"
                    onClick={() => void connect(view.server.id)}
                    disabled={busyId === view.server.id}
                  >
                    <Plug size={15} strokeWidth={1.5} />
                    {busyId === view.server.id
                      ? t("mcp.connecting")
                      : t("mcp.connect")}
                  </button>
                  <button
                    type="button"
                    className="text-button mcp-card-delete"
                    onClick={() => setPendingDelete(view)}
                    disabled={busyId === view.server.id}
                  >
                    <Trash2 size={13} strokeWidth={1.5} /> {t("mcp.delete")}
                  </button>
                </footer>
              )}
            </article>
          ))}
        </div>

        <section className="mcp-add">
          <h3>
            <Plus size={15} strokeWidth={1.5} />
            {t("mcp.addTitle")}
          </h3>
          <p className="mcp-add-hint">{t("mcp.addHint")}</p>
          <div className="mcp-add-fields">
            <label className="field">
              <span>{t("mcp.name")}</span>
              <input
                value={name}
                placeholder="Mon serveur"
                onChange={(event) => setName(event.target.value)}
              />
            </label>
            <label className="field">
              <span>{t("mcp.transport")}</span>
              <select
                value={transport}
                onChange={(event) =>
                  setTransport(event.target.value as "stdio" | "http" | "sse")
                }
              >
                <option value="stdio">stdio</option>
                <option value="http">HTTP (streamable)</option>
                <option value="sse">SSE</option>
              </select>
            </label>
            <label className="field field--wide">
              <span>{transport === "http" || transport === "sse" ? t("mcp.url") : t("mcp.command")}</span>
              <input
                value={command}
                placeholder={
                transport === "http" || transport === "sse"
                  ? "https://exemple.dev/mcp"
                  : "npx"
              }
                onChange={(event) => setCommand(event.target.value)}
              />
            </label>
            {transport === "stdio" && (
              <label className="field field--wide">
                <span>{t("mcp.args")}</span>
                <input
                  value={args}
                  placeholder="-y @scope/mon-serveur"
                  onChange={(event) => setArgs(event.target.value)}
                />
              </label>
            )}
            <button
              type="button"
              className="cta-button cta-primary"
              onClick={() => void addServer()}
              disabled={!name.trim() || !command.trim() || adding}
            >
              <Terminal size={15} strokeWidth={1.5} />
              {t("mcp.add")}
            </button>
          </div>
        </section>
      </div>

      {call && (
        <ToolCallDialog
          server={call.server}
          tool={call.tool}
          onClose={() => setCall(null)}
        />
      )}

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("mcp.deleteTitle")}
        message={t("mcp.deleteMessage", {
          name: pendingDelete?.server.name ?? "",
        })}
        confirmLabel={t("mcp.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => {
          const target = pendingDelete;
          if (target) void removeServer(target.server.id);
        }}
      />
    </div>
  );
}
