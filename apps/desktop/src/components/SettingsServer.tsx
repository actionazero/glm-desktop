import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, Copy, KeyRound, Play, RefreshCw, ShieldAlert, Square, Trash2 } from "lucide-react";
import type { ServerStatus, ServerToolEntry } from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";

export function SettingsServer({ onNotice }: { onNotice: (text: string) => void }) {
  const locale = useAppStore((state) => state.locale);
  const [status, setStatus] = useState<ServerStatus | null>(null);
  const [port, setPort] = useState("8765");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [token, setToken] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [tools, setTools] = useState<ServerToolEntry[]>([]);
  const [allowlist, setAllowlist] = useState<string[]>([]);
  const [savedAllowlist, setSavedAllowlist] = useState<string[]>([]);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const refresh = useCallback(async () => {
    try {
      const next = await invoke<ServerStatus>("server_status");
      setStatus(next);
      setPort(String(next.port));
    } catch (cause) {
      setError(errorMessage(cause));
    }
    try {
      const [catalog, saved] = await Promise.all([
        invoke<ServerToolEntry[] | null>("server_tools_catalog"),
        invoke<string[] | null>("server_tool_allowlist_get"),
      ]);
      setTools(Array.isArray(catalog) ? catalog : []);
      const current = Array.isArray(saved) ? saved : [];
      setAllowlist(current);
      setSavedAllowlist(current);
    } catch {
      // Le registre d'outils peut être vide (aucun MCP, aucun skill).
      setTools([]);
      setAllowlist([]);
      setSavedAllowlist([]);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await action();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  };

  const toggle = () =>
    run(async () => {
      if (status?.running) {
        await invoke("server_stop");
        onNotice(t("settings.server.stopped"));
      } else {
        const next = await invoke<ServerStatus>("server_start");
        setStatus(next);
        onNotice(t("settings.server.started", { url: next.url }));
      }
      await refresh();
    });

  const applyPort = () =>
    run(async () => {
      await invoke("server_set_port", { port: Number(port) });
      await refresh();
      onNotice(t("settings.server.portSaved", { port }));
    });

  const generate = () =>
    run(async () => {
      const generated = await invoke<string>("server_generate_token");
      setToken(generated);
      setCopied(false);
      await refresh();
      onNotice(t("settings.server.tokenGenerated"));
    });

  const clearToken = () =>
    run(async () => {
      await invoke("server_clear_token");
      setToken(null);
      await refresh();
      onNotice(t("settings.server.tokenCleared"));
    });

  const copy = async () => {
    if (!token) return;
    try {
      await navigator.clipboard.writeText(token);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  };

  const toggleTool = (name: string) => {
    setAllowlist((previous) =>
      previous.includes(name)
        ? previous.filter((entry) => entry !== name)
        : [...previous, name],
    );
  };

  const toolsDirty = JSON.stringify(allowlist) !== JSON.stringify(savedAllowlist);

  const saveTools = () =>
    run(async () => {
      const saved = await invoke<string[]>("server_tool_allowlist_set", {
        tools: allowlist,
      });
      const next = Array.isArray(saved) ? saved : [];
      setAllowlist(next);
      setSavedAllowlist(next);
      onNotice(t("settings.server.toolsSaved"));
    });

  return (
    <>
      <h3>{t("settings.section.server")}</h3>
      <p className="settings-footnote">{t("settings.server.intro")}</p>

      <div className="settings-subsection">
        <div className="setting-row">
          <div>
            <strong>{t("settings.server.state")}</strong>
            <p>
              {status?.running
                ? t("settings.server.runningOn", { url: status.url })
                : t("settings.server.stoppedHint")}
            </p>
          </div>
          <button
            type="button"
            className={`cta-button ${status?.running ? "cta-danger" : ""}`}
            disabled={busy}
            onClick={() => void toggle()}
          >
            {status?.running ? <Square size={13} /> : <Play size={13} />}
            {status?.running ? t("settings.server.stop") : t("settings.server.start")}
          </button>
        </div>

        <div className="setting-row">
          <div>
            <strong>{t("settings.server.port")}</strong>
            <p>{t("settings.server.portHint")}</p>
          </div>
          <div className="integration-key">
            <input
              className="setting-number"
              type="number"
              min={1024}
              max={65535}
              value={port}
              disabled={status?.running || busy}
              onChange={(event) => setPort(event.target.value)}
            />
            <button
              type="button"
              className="cta-button"
              disabled={status?.running || busy}
              onClick={() => void applyPort()}
            >
              {t("common.save")}
            </button>
          </div>
        </div>
        {status?.running && (
          <p className="settings-footnote">{t("settings.server.portLocked")}</p>
        )}

        <div className="setting-row">
          <div>
            <strong>{t("settings.server.auth")}</strong>
            <p>
              {status?.authRequired
                ? t("settings.server.authOn", { hint: status.tokenHint ?? "…" })
                : t("settings.server.authOff")}
            </p>
          </div>
          <div className="integration-key">
            <button
              type="button"
              className="cta-button"
              disabled={busy || status?.running}
              onClick={() => void generate()}
            >
              <KeyRound size={13} />
              {status?.authRequired
                ? t("settings.server.rotateToken")
                : t("settings.server.generateToken")}
            </button>
            {status?.authRequired && (
              <button
                type="button"
                className="text-button"
                disabled={busy || status?.running}
                onClick={() => void clearToken()}
              >
                <Trash2 size={13} />
                {t("settings.server.clearToken")}
              </button>
            )}
          </div>
        </div>

        {status?.running && (
          <p className="settings-footnote">{t("settings.server.tokenLocked")}</p>
        )}

        {token && (
          <div className="settings-subsection">
            <p className="settings-warning">{t("settings.server.tokenOnce")}</p>
            <div className="integration-key">
              <code className="settings-mono">{token}</code>
              <button type="button" className="cta-button" onClick={() => void copy()}>
                {copied ? <Check size={13} /> : <Copy size={13} />}
                {copied ? t("settings.server.copied") : t("settings.server.copy")}
              </button>
            </div>
          </div>
        )}

        <div className="settings-subsection">
          <h4>{t("settings.server.tools")}</h4>
          <p className="settings-footnote">{t("settings.server.toolsHint")}</p>
          <p className="settings-warning settings-warning--inline">
            <ShieldAlert size={15} aria-hidden />
            <span>{t("settings.server.toolsSecurity")}</span>
          </p>
          {tools.length === 0 ? (
            <p className="settings-footnote">{t("settings.server.toolsEmpty")}</p>
          ) : (
            <div
              className="settings-tool-list"
              role="group"
              aria-label={t("settings.server.tools")}
            >
              {tools.map((tool) => {
                const checked = allowlist.includes(tool.name);
                return (
                  <label key={tool.name} className="settings-tool-row">
                    <input
                      type="checkbox"
                      checked={checked}
                      disabled={busy}
                      onChange={() => toggleTool(tool.name)}
                    />
                    <span className="settings-tool-main">
                      <strong>{tool.name}</strong>
                      <small>{tool.description}</small>
                    </span>
                    {tool.requiresApproval && (
                      <span className="settings-tool-badge">
                        {t("settings.server.toolsApproval")}
                      </span>
                    )}
                  </label>
                );
              })}
            </div>
          )}
          <div className="settings-tool-actions">
            <button
              type="button"
              className="cta-button"
              disabled={busy || !toolsDirty}
              onClick={() => void saveTools()}
            >
              {t("settings.server.toolsSave")}
            </button>
            <span className="settings-footnote">
              {t("settings.server.toolsCount", { count: allowlist.length })}
            </span>
          </div>
          <p className="settings-footnote">{t("settings.server.toolsRestart")}</p>
          {allowlist.length === 0 && (
            <p className="settings-footnote">{t("settings.server.toolsNone")}</p>
          )}
        </div>

        <details className="settings-advanced">
          <summary>{t("settings.server.curlTitle")}</summary>
          <p className="settings-footnote">{t("settings.server.curlHint")}</p>
          <pre className="settings-mono">
            {`curl ${status?.url ?? "http://127.0.0.1:8765"}/v1/models \\
  -H "Authorization: Bearer $GLM_TOKEN"`}
          </pre>
          <pre className="settings-mono">
            {`curl ${status?.url ?? "http://127.0.0.1:8765"}/v1/chat/completions \\
  -H "Authorization: Bearer $GLM_TOKEN" \\
  -H "Content-Type: application/json" \\
  -d '{"model":"unsloth-local/unsloth/LFM2.5-VL-3B-GGUF","messages":[{"role":"user","content":"Bonjour"}]}'`}
          </pre>
          <pre className="settings-mono">
            {`curl ${status?.url ?? "http://127.0.0.1:8765"}/v1/chat/completions \\
  -H "Authorization: Bearer $GLM_TOKEN" \\
  -H "Content-Type: application/json" \\
  -d '{"model":"unsloth-local/unsloth/LFM2.5-VL-3B-GGUF","messages":[{"role":"user","content":"Lis notes.txt"}],"tools":[{"type":"function","function":{"name":"read_file","description":"Lit un fichier","parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}}}]}'`}
          </pre>
        </details>
        <p className="settings-footnote">{t("settings.server.privacy")}</p>
      </div>

      {error && (
        <p className="settings-warning" role="alert">
          {error}
        </p>
      )}
      <button type="button" className="text-button" onClick={() => void refresh()}>
        <RefreshCw size={13} />
        {t("settings.server.refresh")}
      </button>
    </>
  );
}
