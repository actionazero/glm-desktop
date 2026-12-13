import { useMemo, useState } from "react";
import {
  AudioLines,
  BookOpen,
  Cable,
  Bot,
  Brain,
  FileText,
  FolderTree,
  Image as ImageIcon,
  MessageSquarePlus,
  PanelLeftClose,
  PanelLeftOpen,
  Plug,
  Rocket,
  Search,
  Settings,
  Stethoscope,
  Trash2,
  X,
  Zap,
} from "lucide-react";
import type { Session } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { translate, type MessageKey } from "../i18n";
import { DotAvatar } from "./DotAvatar";
import { ConfirmDialog } from "./ConfirmDialog";

type GroupKey = "today" | "yesterday" | "previous";

function startOfToday(): number {
  const date = new Date();
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

function groupSessions(sessions: Session[]): Array<{ key: GroupKey; items: Session[] }> {
  const today = startOfToday();
  const yesterday = today - 24 * 60 * 60 * 1000;
  const groups: Record<GroupKey, Session[]> = {
    today: [],
    yesterday: [],
    previous: [],
  };

  for (const session of sessions) {
    if (session.updatedAt >= today) groups.today.push(session);
    else if (session.updatedAt >= yesterday) groups.yesterday.push(session);
    else groups.previous.push(session);
  }

  return (["today", "yesterday", "previous"] as const)
    .map((key) => ({ key, items: groups[key] }))
    .filter((group) => group.items.length > 0);
}

function formatSessionTime(session: Session): string {
  const date = new Date(session.updatedAt);
  if (session.updatedAt >= startOfToday()) {
    return date.toLocaleTimeString(undefined, {
      hour: "2-digit",
      minute: "2-digit",
    });
  }
  return date.toLocaleDateString(undefined, { day: "2-digit", month: "short" });
}

export function Sidebar() {
  const collapsed = useAppStore((state) => state.sidebarCollapsed);
  const toggleSidebar = useAppStore((state) => state.toggleSidebar);
  const locale = useAppStore((state) => state.locale);
  const runtime = useAppStore((state) => state.runtime);
  const setDoctorOpen = useAppStore((state) => state.setDoctorOpen);
  const setView = useAppStore((state) => state.setView);
  const setMemoryOpen = useAppStore((state) => state.setMemoryOpen);

  const sessions = useChatStore((state) => state.sessions);
  const activeSessionId = useChatStore((state) => state.activeSessionId);
  const openSession = useChatStore((state) => state.openSession);
  const newChat = useChatStore((state) => state.newChat);
  const deleteSession = useChatStore((state) => state.deleteSession);
  const bots = useChatStore((state) => state.bots);

  const [searchOpen, setSearchOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [pendingDelete, setPendingDelete] = useState<Session | null>(null);

  const t = (key: MessageKey) => translate(locale, key);

  const filtered = useMemo(() => {
    const normalized = query.trim().toLowerCase();
    if (!normalized) return sessions;
    return sessions.filter((session) =>
      session.title.toLowerCase().includes(normalized),
    );
  }, [sessions, query]);

  const groups = useMemo(() => groupSessions(filtered), [filtered]);

  return (
    <aside className="sidebar" data-collapsed={collapsed || undefined}>
      <header className="sidebar-brand">
        <span className="brand-mark" aria-hidden="true">
          <span className="brand-mark-dot" />
          <span className="brand-mark-ring" />
        </span>
        {!collapsed && (
          <span className="brand-name">
            GLM <span className="brand-name-light">Desktop</span>
          </span>
        )}
        <button
          type="button"
          className="icon-button sidebar-collapse"
          onClick={toggleSidebar}
          title={t(collapsed ? "nav.expand" : "nav.collapse")}
          aria-label={t(collapsed ? "nav.expand" : "nav.collapse")}
        >
          {collapsed ? <PanelLeftOpen size={18} /> : <PanelLeftClose size={18} />}
        </button>
      </header>

      <nav className="sidebar-actions" aria-label="Actions principales">
        <button
          type="button"
          className="new-chat-button"
          onClick={() => {
            void newChat();
            setView("chat");
          }}
          title={t("nav.newChat")}
        >
          <MessageSquarePlus size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.newChat")}</span>}
        </button>
        <button
          type="button"
          className={`sidebar-action ${searchOpen ? "is-active" : ""}`}
          title={t("nav.search")}
          onClick={() => {
            setSearchOpen((open) => !open);
            if (searchOpen) setQuery("");
          }}
        >
          <Search size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.search")}</span>}
        </button>
      </nav>

      {!collapsed && searchOpen && (
        <div className="sidebar-search">
          <Search size={14} strokeWidth={1.5} aria-hidden="true" />
          <input
            autoFocus
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder={t("sidebar.searchPlaceholder")}
            aria-label={t("sidebar.searchPlaceholder")}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                setSearchOpen(false);
                setQuery("");
              }
            }}
          />
          {query && (
            <button
              type="button"
              className="icon-button sidebar-search-clear"
              onClick={() => setQuery("")}
              aria-label="Effacer"
            >
              <X size={13} />
            </button>
          )}
        </div>
      )}

      <div className="sidebar-sessions">
        {!collapsed &&
          groups.map((group) => (
            <section key={group.key} aria-labelledby={`group-${group.key}`}>
              <h2 className="sidebar-heading" id={`group-${group.key}`}>
                {t(`sidebar.${group.key}` as MessageKey)}
              </h2>
              <ul className="session-list">
                {group.items.map((session) => (
                  <li
                    key={session.id}
                    className={`session-item ${
                      session.id === activeSessionId ? "is-active" : ""
                    }`}
                  >
                    <button
                      type="button"
                      className="session-button"
                      onClick={() => {
                        void openSession(session.id);
                        setView("chat");
                      }}
                      title={session.title}
                    >
                      <DotAvatar
                        seed={
                          bots.find((bot) => bot.id === session.botId)
                            ?.avatarSeed ?? "glm"
                        }
                        size={18}
                        name={session.botId}
                      />
                      <span className="session-title">{session.title}</span>
                      <span className="session-time">
                        {formatSessionTime(session)}
                      </span>
                    </button>
                    <button
                      type="button"
                      className="session-delete"
                      onClick={() => setPendingDelete(session)}
                      title={t("sidebar.delete")}
                      aria-label={t("sidebar.delete")}
                    >
                      <Trash2 size={13} strokeWidth={1.5} />
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          ))}

        {!collapsed && groups.length === 0 && (
          <p className="sidebar-empty">
            {sessions.length === 0 ? t("sidebar.empty") : t("sidebar.noResults")}
          </p>
        )}
      </div>

      <footer className="sidebar-footer">
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.bots")}
          onClick={() => {
            setView("bots");
            setSearchOpen(false);
          }}
        >
          <Bot size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.bots")}</span>}
        </button>
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.mcp")}
          onClick={() => {
            setView("mcp");
            setSearchOpen(false);
          }}
        >
          <Plug size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.mcp")}</span>}
        </button>
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.skills")}
          onClick={() => {
            setView("skills");
            setSearchOpen(false);
          }}
        >
          <BookOpen size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.skills")}</span>}
        </button>
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.connections")}
          onClick={() => {
            setView("connections");
            setSearchOpen(false);
          }}
        >
          <Cable size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.connections")}</span>}
        </button>
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.fleet")}
          onClick={() => {
            setView("fleet");
            setSearchOpen(false);
          }}
        >
          <Rocket size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.fleet")}</span>}
        </button>
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.studio")}
          onClick={() => {
            setView("studio");
            setSearchOpen(false);
          }}
        >
          <FolderTree size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.studio")}</span>}
        </button>
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.automations")}
          onClick={() => {
            setView("automations");
            setSearchOpen(false);
          }}
        >
          <Zap size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.automations")}</span>}
        </button>
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.documents")}
          onClick={() => {
            setView("documents");
            setSearchOpen(false);
          }}
        >
          <FileText size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.documents")}</span>}
        </button>
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.images")}
          onClick={() => {
            setView("images");
            setSearchOpen(false);
          }}
        >
          <ImageIcon size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.images")}</span>}
        </button>
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.conversation")}
          onClick={() => {
            setView("conversation");
            setSearchOpen(false);
          }}
        >
          <AudioLines size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.conversation")}</span>}
        </button>
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.memory")}
          onClick={() => setMemoryOpen(true)}
        >
          <Brain size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.memory")}</span>}
        </button>
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.doctor")}
          onClick={() => setDoctorOpen(true)}
        >
          <Stethoscope size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.doctor")}</span>}
        </button>
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.settings")}
          onClick={() => {
            setView("settings");
            setSearchOpen(false);
          }}
        >
          <Settings size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.settings")}</span>}
        </button>

        {!collapsed && (
          <div className="sidebar-presence">
            <DotAvatar seed="glm" size={28} name="GLM" />
            <div className="sidebar-presence-text">
              <strong>GLM</strong>
              <span>
                {runtime === "tauri" ? t("topbar.local") : t("status.browser")}
              </span>
            </div>
            <span
              className={`status-dot ${runtime === "tauri" ? "is-online" : ""}`}
              aria-hidden="true"
            />
          </div>
        )}
      </footer>

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("session.delete.title")}
        message={translate(locale, "session.delete.message", {
          title: pendingDelete?.title ?? "",
        })}
        confirmLabel={t("session.delete.confirm")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => {
          const target = pendingDelete;
          setPendingDelete(null);
          if (target) void deleteSession(target.id);
        }}
      />
    </aside>
  );
}
