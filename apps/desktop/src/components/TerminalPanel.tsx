import { useCallback, useEffect, useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Eraser, Plus, TerminalSquare, X } from "lucide-react";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useWorkspaceStore } from "../store/workspace";
import {
  useTerminalStore,
  type TerminalTab,
} from "../store/terminal";
import { translate, type MessageKey } from "../i18n";
import { inTauri } from "../lib/tauri";

interface TerminalView {
  id: string;
  shell: string;
  cwd: string;
}

const terminals = new Map<string, Terminal>();
const fitters = new Map<string, FitAddon>();

function shortCwd(value: string): string {
  return value.replace(/^\/home\/[^/]+/, "~");
}

function decodeBase64(data: string): Uint8Array {
  const binary = atob(data);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

export function clearTerminal(id: string) {
  const term = terminals.get(id);
  if (!term) return;
  term.clear();
  term.write("\x1b[2J\x1b[H");
}

export function focusTerminal(id: string) {
  terminals.get(id)?.focus();
}

function TerminalPane({
  tab,
  active,
}: {
  tab: TerminalTab;
  active: boolean;
}) {
  const containerRef = useRef<HTMLDivElement>(null);
  const titleRef = useRef(tab.title);
  const setStatus = useTerminalStore((state) => state.setStatus);
  const setTitle = useTerminalStore((state) => state.setTitle);

  useEffect(() => {
    titleRef.current = tab.title;
  }, [tab.title]);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;
    const term = new Terminal({
      fontFamily: '"JetBrains Mono", "Fira Code", monospace',
      fontSize: 12,
      lineHeight: 1.25,
      cursorBlink: true,
      scrollback: 8000,
      theme: {
        background: "#0b0e14",
        foreground: "#d6dae4",
        cursor: "#a78bfa",
        selectionBackground: "rgba(124, 107, 255, 0.35)",
        black: "#1a1e29",
        red: "#ff6b6b",
        green: "#5ee08a",
        yellow: "#f5c451",
        blue: "#7aa2ff",
        magenta: "#c9a6ff",
        cyan: "#67d7d0",
        white: "#e6e9f0",
        brightBlack: "#3a4052",
      },
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(container);
    terminals.set(tab.id, term);
    fitters.set(tab.id, fit);

    const resize = () => {
      if (container.offsetWidth === 0 || container.offsetHeight === 0) return;
      try {
        fit.fit();
        void invoke("terminal_resize", {
          id: tab.id,
          cols: term.cols,
          rows: term.rows,
        }).catch(() => undefined);
      } catch {
        // terminal pas encore mesurable
      }
    };
    window.setTimeout(resize, 30);

    const observer = new ResizeObserver(resize);
    observer.observe(container);
    const cwdTimer = window.setInterval(() => {
      void invoke<string | null>("terminal_cwd", { id: tab.id })
        .then((cwd) => {
          if (cwd) {
            setTitle(tab.id, `${titleRef.current.split(" — ")[0]} — ${shortCwd(cwd)}`);
          }
        })
        .catch(() => undefined);
    }, 1500);
    const dataDisposable = term.onData((data) => {
      void invoke("terminal_write", { id: tab.id, data }).catch(() => undefined);
    });
    const outputListener = listen<{ id: string; data: string }>(
      "terminal://output",
      (event) => {
        if (event.payload.id === tab.id) {
          term.write(decodeBase64(event.payload.data));
        }
      },
    );
    const exitListener = listen<{ id: string; exitCode: number | null }>(
      "terminal://exit",
      (event) => {
        if (event.payload.id === tab.id) {
          setStatus(tab.id, "exited", event.payload.exitCode);
          term.write(
            `\r\n\x1b[38;5;244m[processus terminé${
              event.payload.exitCode != null
                ? ` · code ${event.payload.exitCode}`
                : ""
            }]\x1b[0m\r\n`,
          );
        }
      },
    );

    return () => {
      dataDisposable.dispose();
      observer.disconnect();
      window.clearInterval(cwdTimer);
      void outputListener.then((unlisten) => unlisten());
      void exitListener.then((unlisten) => unlisten());
      term.dispose();
      terminals.delete(tab.id);
      fitters.delete(tab.id);
    };
  }, [tab.id, setStatus, setTitle]);

  useEffect(() => {
    if (!active) return;
    const term = terminals.get(tab.id);
    const fit = fitters.get(tab.id);
    window.setTimeout(() => {
      try {
        fit?.fit();
        void invoke("terminal_resize", {
          id: tab.id,
          cols: term?.cols ?? 80,
          rows: term?.rows ?? 24,
        }).catch(() => undefined);
      } catch {
        // ignore
      }
      term?.focus();
    }, 30);
  }, [active, tab.id]);

  return (
    <div
      className={`terminal-pane ${active ? "is-active" : ""}`}
      ref={containerRef}
    />
  );
}

export function TerminalPanel({ hidden = false }: { hidden?: boolean }) {
  const locale = useAppStore((state) => state.locale);
  const workingDir = useWorkspaceStore((state) => state.workingDir);
  const open = useTerminalStore((state) => state.open);
  const collapsed = useTerminalStore((state) => state.collapsed);
  const height = useTerminalStore((state) => state.height);
  const tabs = useTerminalStore((state) => state.tabs);
  const approval = useChatStore((state) => state.approval);
  const activeId = useTerminalStore((state) => state.activeId);
  const setOpen = useTerminalStore((state) => state.setOpen);
  const setCollapsed = useTerminalStore((state) => state.setCollapsed);
  const setHeight = useTerminalStore((state) => state.setHeight);
  const addTab = useTerminalStore((state) => state.addTab);
  const removeTab = useTerminalStore((state) => state.removeTab);
  const setActive = useTerminalStore((state) => state.setActive);
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const bootstrapped = useRef(false);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const createTab = useCallback(async () => {
    if (!inTauri() || creating) return;
    setCreating(true);
    setError(null);
    try {
      const view = await invoke<TerminalView>("terminal_create", {
        cwd: workingDir ?? null,
        cols: 100,
        rows: 30,
      });
      addTab({
        id: view.id,
        title: `${view.shell} — ${shortCwd(view.cwd)}`,
        cwd: view.cwd,
        status: "running",
        exitCode: null,
      });
    } catch (createError) {
      setError(String(createError));
    } finally {
      setCreating(false);
    }
  }, [addTab, creating, workingDir]);

  useEffect(() => {
    if (open && tabs.length === 0 && !creating && !error && !bootstrapped.current) {
      bootstrapped.current = true;
      void createTab();
    }
  }, [open, tabs.length, creating, error, createTab]);

  useEffect(() => {
    if (!open || collapsed) return;
    const id = activeId;
    if (!id) return;
    const timer = window.setTimeout(() => focusTerminal(id), 60);
    return () => window.clearTimeout(timer);
  }, [open, collapsed, activeId]);

  async function closeTab(id: string) {
    await invoke("terminal_close", { id }).catch(() => undefined);
    removeTab(id);
  }

  function startResize(event: ReactPointerEvent<HTMLDivElement>) {
    event.preventDefault();
    const startY = event.clientY;
    const startHeight = height;
    function move(moveEvent: PointerEvent) {
      setHeight(startHeight + (startY - moveEvent.clientY));
    }
    function up() {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    }
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }

  const active = tabs.find((tab) => tab.id === activeId) ?? null;
  const exitLabel =
    active?.status === "exited"
      ? t("terminal.exited", {
          code: active.exitCode ?? "?",
        })
      : t("terminal.running");

  return (
    <section
      className={`terminal-panel ${open ? "is-open" : "is-closed"} ${
        collapsed ? "is-collapsed" : ""
      } ${hidden ? "is-hidden" : ""}`}
      style={{ height: open ? (collapsed ? 38 : height) : 0 }}
      aria-label={t("terminal.title")}
    >
      {open && !collapsed && (
        <div
          className="terminal-resize"
          onPointerDown={startResize}
          role="separator"
          aria-orientation="horizontal"
          aria-label={t("terminal.resize")}
        />
      )}

      {approval?.security === "destructive" && (
        <div className="terminal-security" role="alert">
          {t("terminal.destructiveWarning", { name: approval.name })}
        </div>
      )}

      <header className="terminal-head">
        <span className="terminal-icon">
          <TerminalSquare size={14} strokeWidth={1.6} />
        </span>
        <div className="terminal-tabs">
          {tabs.map((tab) => (
            <div
              key={tab.id}
              className={`terminal-tab ${tab.id === activeId ? "is-active" : ""}`}
              onClick={() => setActive(tab.id)}
              onKeyDown={(event) => {
                if (event.key === "Enter" || event.key === " ") {
                  event.preventDefault();
                  setActive(tab.id);
                }
              }}
              role="tab"
              tabIndex={0}
              aria-selected={tab.id === activeId}
              title={tab.cwd}
            >
              <span className={`terminal-dot is-${tab.status}`} />
              <span className="terminal-tab-title">{tab.title}</span>
              <button
                type="button"
                className="terminal-tab-close"
                aria-label={t("terminal.closeTab")}
                onClick={(event) => {
                  event.stopPropagation();
                  void closeTab(tab.id);
                }}
              >
                <X size={11} />
              </button>
            </div>
          ))}
        </div>

        <div className="terminal-actions">
          <span className="terminal-status">{exitLabel}</span>
          <button
            type="button"
            className="icon-button"
            onClick={() => void createTab()}
            disabled={creating}
            title={t("terminal.newTab")}
            aria-label={t("terminal.newTab")}
          >
            <Plus size={14} />
          </button>
          <button
            type="button"
            className="icon-button"
            onClick={() => active && clearTerminal(active.id)}
            disabled={!active}
            title={t("terminal.clear")}
            aria-label={t("terminal.clear")}
          >
            <Eraser size={14} />
          </button>
          <button
            type="button"
            className="icon-button"
            onClick={() => setCollapsed(!collapsed)}
            title={collapsed ? t("terminal.expand") : t("terminal.collapse")}
            aria-label={collapsed ? t("terminal.expand") : t("terminal.collapse")}
          >
            {collapsed ? "▴" : "▾"}
          </button>
          <button
            type="button"
            className="icon-button"
            onClick={() => setOpen(false)}
            title={t("terminal.hide")}
            aria-label={t("terminal.hide")}
          >
            <X size={14} />
          </button>
        </div>
      </header>

      {!collapsed && (
        <div className="terminal-body">
          {tabs.map((tab) => (
            <TerminalPane key={tab.id} tab={tab} active={tab.id === activeId} />
          ))}
          {tabs.length === 0 && (
            <div className="terminal-empty">
              <button type="button" className="cta-button" onClick={() => void createTab()}>
                <Plus size={14} /> {t("terminal.newTab")}
              </button>
            </div>
          )}
          {error && (
            <p className="terminal-error" role="alert">
              {error}
            </p>
          )}
        </div>
      )}
    </section>
  );
}
