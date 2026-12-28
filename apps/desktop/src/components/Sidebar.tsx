import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Archive,
  AudioLines,
  BarChart3,
  BookOpen,
  Cable,
  Bot,
  Brain,
  FileText,
  FolderTree,
  Image as ImageIcon,
  Lock,
  MessageSquarePlus,
  PanelLeftClose,
  PanelLeftOpen,
  Pin,
  Plug,
  Rocket,
  RotateCcw,
  Search,
  Settings,
  Stethoscope,
  Trash2,
  Workflow,
  X,
  Zap,
} from "lucide-react";
import type { ChatMessage, Session } from "@glm/shared";
import { useAppStore, type AppView } from "../store/app";
import { useChatStore } from "../store/chat";
import { useMessageSearchStore } from "../store/search";
import { useLockStore } from "../store/lock";
import { translate, type MessageKey } from "../i18n";
import { DotAvatar } from "./DotAvatar";
import { ConfirmDialog } from "./ConfirmDialog";

type GroupKey = "today" | "yesterday" | "week" | "previous";

function startOfToday(): number {
  const date = new Date();
  date.setHours(0, 0, 0, 0);
  return date.getTime();
}

function groupSessions(sessions: Session[]): Array<{ key: GroupKey; items: Session[] }> {
  const today = startOfToday();
  const yesterday = today - 24 * 60 * 60 * 1000;
  const week = today - 6 * 24 * 60 * 60 * 1000;
  const groups: Record<GroupKey, Session[]> = {
    today: [],
    yesterday: [],
    week: [],
    previous: [],
  };

  for (const session of sessions) {
    if (session.updatedAt >= today) groups.today.push(session);
    else if (session.updatedAt >= yesterday) groups.yesterday.push(session);
    else if (session.updatedAt >= week) groups.week.push(session);
    else groups.previous.push(session);
  }

  return (["today", "yesterday", "week", "previous"] as const)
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

type NavItem = {
  key: string;
  labelKey: MessageKey;
  icon: typeof Bot;
  view?: AppView;
  modal?: "memory" | "doctor";
  tier?: "extended";
};

type NavSection = {
  key: string;
  labelKey: MessageKey;
  items: NavItem[];
};

const NAV_SECTIONS: NavSection[] = [
  {
    key: "assistant",
    labelKey: "nav.section.assistant",
    items: [
      { key: "bots", labelKey: "nav.bots", icon: Bot, view: "bots", tier: "extended" },
      { key: "memory", labelKey: "nav.memory", icon: Brain, modal: "memory" },
      {
        key: "conversation",
        labelKey: "nav.conversation",
        icon: AudioLines,
        view: "conversation",
        tier: "extended",
      },
    ],
  },
  {
    key: "tools",
    labelKey: "nav.section.tools",
    items: [
      { key: "mcp", labelKey: "nav.mcp", icon: Plug, view: "mcp" },
      { key: "skills", labelKey: "nav.skills", icon: BookOpen, view: "skills" },
      {
        key: "connections",
        labelKey: "nav.connections",
        icon: Cable,
        view: "connections",
        tier: "extended",
      },
      { key: "studio", labelKey: "nav.studio", icon: FolderTree, view: "studio" },
    ],
  },
  {
    key: "work",
    labelKey: "nav.section.work",
    items: [
      { key: "missions", labelKey: "nav.missions", icon: Workflow, view: "missions" },
      { key: "fleet", labelKey: "nav.fleet", icon: Rocket, view: "fleet" },
      {
        key: "automations",
        labelKey: "nav.automations",
        icon: Zap,
        view: "automations",
        tier: "extended",
      },
    ],
  },
  {
    key: "data",
    labelKey: "nav.section.data",
    items: [
      {
        key: "documents",
        labelKey: "nav.documents",
        icon: FileText,
        view: "documents",
      },
      {
        key: "images",
        labelKey: "nav.images",
        icon: ImageIcon,
        view: "images",
        tier: "extended",
      },
      {
        key: "costs",
        labelKey: "nav.costs",
        icon: BarChart3,
        view: "costs",
      },
    ],
  },
  {
    key: "system",
    labelKey: "nav.section.system",
    items: [
      { key: "doctor", labelKey: "nav.doctor", icon: Stethoscope, modal: "doctor" },
      { key: "settings", labelKey: "nav.settings", icon: Settings, view: "settings" },
    ],
  },
];

export function Sidebar() {
  const collapsed = useAppStore((state) => state.sidebarCollapsed);
  const toggleSidebar = useAppStore((state) => state.toggleSidebar);
  const locale = useAppStore((state) => state.locale);
  const runtime = useAppStore((state) => state.runtime);
  const view = useAppStore((state) => state.view);
  const interfaceMode = useAppStore((state) => state.interfaceMode);
  const galleryEnabled = useAppStore((state) => state.galleryEnabled);
  const pluginViews = useAppStore((state) => state.pluginViews);
  const doctorOpen = useAppStore((state) => state.doctorOpen);
  const memoryOpen = useAppStore((state) => state.memoryOpen);
  const setDoctorOpen = useAppStore((state) => state.setDoctorOpen);
  const setView = useAppStore((state) => state.setView);
  const setMemoryOpen = useAppStore((state) => state.setMemoryOpen);

  const sessions = useChatStore((state) => state.sessions);
  const sessionsError = useChatStore((state) => state.sessionsError);
  const activeSessionId = useChatStore((state) => state.activeSessionId);
  const openSession = useChatStore((state) => state.openSession);
  const jumpToMessage = useChatStore((state) => state.jumpToMessage);
  const newChat = useChatStore((state) => state.newChat);
  const deleteSession = useChatStore((state) => state.deleteSession);
  const setSessionPinned = useChatStore((state) => state.setSessionPinned);
  const setSessionArchived = useChatStore((state) => state.setSessionArchived);
  const bots = useChatStore((state) => state.bots);
  const lockEnabled = useLockStore((state) => Boolean(state.status?.enabled));

  const [searchOpen, setSearchOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [searchRange, setSearchRange] = useState<"all" | "7d" | "30d">(() => {
    try {
      const stored = window.localStorage.getItem("glm.sidebar.searchRange");
      return stored === "7d" || stored === "30d" ? stored : "all";
    } catch {
      return "all";
    }
  });
  const [currentSessionOnly, setCurrentSessionOnly] = useState(() => {
    try {
      return window.localStorage.getItem("glm.sidebar.searchCurrentSession") === "true";
    } catch {
      return false;
    }
  });
  const searchInputRef = useRef<HTMLInputElement>(null);
  const [activeHitIndex, setActiveHitIndex] = useState(0);
  const [pendingDelete, setPendingDelete] = useState<Session | null>(null);
  const [showArchived, setShowArchived] = useState(false);
  const [navOverflow, setNavOverflow] = useState(false);
  const navRef = useRef<HTMLElement>(null);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const itemLabel = (item: { view?: string; labelKey: MessageKey }) => {
    const pluginView = item.view ? pluginViews.find((entry) => entry.id === item.view) : undefined;
    if (pluginView) {
      return locale === "en" ? (pluginView.titleEn ?? pluginView.title) : pluginView.title;
    }
    return t(item.labelKey);
  };
  const visibleSections = useMemo(
    () =>
      NAV_SECTIONS.map((section) => ({
        ...section,
        items: section.items.filter(
          (item) =>
            (interfaceMode === "advanced" || item.tier !== "extended") &&
            (item.key !== "images" || galleryEnabled),
        ),
      })).filter((section) => section.items.length > 0),
    [interfaceMode, galleryEnabled],
  );

  useEffect(() => {
    const element = navRef.current;
    if (!element) return;
    function update() {
      if (!element) return;
      setNavOverflow(element.scrollHeight > element.clientHeight + 1);
    }
    update();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(update);
    observer.observe(element);
    return () => observer.disconnect();
  }, [collapsed]);

  const search = useMessageSearchStore((state) => state.search);
  const results = useMessageSearchStore((state) => state.results);
  const searching = useMessageSearchStore((state) => state.loading);
  const clearSearch = useMessageSearchStore((state) => state.clear);

  const searchFilters = useMemo(
    () => ({
      sessionId: currentSessionOnly ? activeSessionId : null,
      rangeDays: searchRange === "all" ? null : searchRange === "7d" ? 7 : 30,
    }),
    [currentSessionOnly, activeSessionId, searchRange],
  );

  useEffect(() => {
    search(query, searchFilters);
  }, [query, searchFilters, search]);

  useEffect(() => {
    try {
      window.localStorage.setItem("glm.sidebar.searchRange", searchRange);
      window.localStorage.setItem(
        "glm.sidebar.searchCurrentSession",
        currentSessionOnly ? "true" : "false",
      );
    } catch {
      // Stockage indisponible : les filtres restent valables pour la session.
    }
  }, [searchRange, currentSessionOnly]);

  useEffect(() => {
    function onFocusSearch() {
      setSearchOpen(true);
      window.setTimeout(() => searchInputRef.current?.focus(), 30);
    }
    window.addEventListener("glm:focus-search", onFocusSearch);
    return () => window.removeEventListener("glm:focus-search", onFocusSearch);
  }, []);

  useEffect(() => () => clearSearch(), [clearSearch]);

  const normalizedQuery = query.trim().toLowerCase();
  const hitsBySession = useMemo(() => {
    const map = new Map<string, ChatMessage[]>();
    if (!normalizedQuery) return map;
    for (const message of results) {
      const list = map.get(message.sessionId) ?? [];
      list.push(message);
      map.set(message.sessionId, list);
    }
    return map;
  }, [results, normalizedQuery]);

  const activeCount = useMemo(
    () => sessions.filter((session) => !session.archivedAt).length,
    [sessions],
  );
  const archivedCount = sessions.length - activeCount;

  const filtered = useMemo(() => {
    if (normalizedQuery) {
      // La recherche couvre toujours les conversations actives et archivées.
      return sessions.filter(
        (session) =>
          session.title.toLowerCase().includes(normalizedQuery) || hitsBySession.has(session.id),
      );
    }
    return sessions.filter((session) =>
      showArchived ? Boolean(session.archivedAt) : !session.archivedAt,
    );
  }, [sessions, normalizedQuery, hitsBySession, showArchived]);

  const pinnedSessions = useMemo(
    () =>
      normalizedQuery || showArchived
        ? []
        : filtered.filter((session) => session.pinnedAt != null && !session.archivedAt),
    [filtered, normalizedQuery, showArchived],
  );
  const pinnedIds = useMemo(
    () => new Set(pinnedSessions.map((session) => session.id)),
    [pinnedSessions],
  );
  const groups = useMemo(
    () => groupSessions(filtered.filter((session) => !pinnedIds.has(session.id))),
    [filtered, pinnedIds],
  );
  const flatHits = useMemo(
    () =>
      groups.flatMap((group) =>
        group.items.flatMap((session) =>
          (hitsBySession.get(session.id) ?? []).slice(0, 3).map((message) => ({
            sessionId: session.id,
            message,
          })),
        ),
      ),
    [groups, hitsBySession],
  );
  const hitIndexById = useMemo(
    () => new Map(flatHits.map((entry, index) => [entry.message.id, index])),
    [flatHits],
  );

  useEffect(() => {
    setActiveHitIndex(0);
  }, [normalizedQuery, results]);

  useEffect(() => {
    setActiveHitIndex((current) =>
      flatHits.length === 0 ? 0 : Math.min(current, flatHits.length - 1),
    );
  }, [flatHits.length]);

  useEffect(() => {
    if (!searchOpen || !normalizedQuery) return;
    const node = document.querySelector(
      `.session-hit[data-hit-index="${activeHitIndex}"]`,
    ) as HTMLElement | null;
    node?.scrollIntoView?.({ block: "nearest" });
  }, [activeHitIndex, searchOpen, normalizedQuery]);

  function openHit(sessionId: string, messageId: string) {
    void jumpToMessage(sessionId, messageId);
    setView("chat");
  }

  const searchTerms = useMemo(
    () => normalizedQuery.split(/\s+/).filter(Boolean),
    [normalizedQuery],
  );

  function highlighted(text: string) {
    if (searchTerms.length === 0) return text;
    const escaped = searchTerms.map((term) => term.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
    const pattern = new RegExp(`(${escaped.join("|")})`, "gi");
    const parts = text.split(pattern);
    return parts.map((part, index) => (index % 2 === 1 ? <mark key={index}>{part}</mark> : part));
  }

  function messageSnippet(content: string) {
    const flat = content.replace(/\s+/g, " ").trim();
    const index = flat.toLowerCase().indexOf(normalizedQuery);
    if (index < 0 || flat.length <= 120) {
      return flat.length > 120 ? `${flat.slice(0, 120)}…` : flat;
    }
    const start = Math.max(0, index - 35);
    const end = Math.min(flat.length, index + normalizedQuery.length + 70);
    return `${start > 0 ? "…" : ""}${flat.slice(start, end)}${end < flat.length ? "…" : ""}`;
  }

  function renderSession(session: Session) {
    const pinned = session.pinnedAt != null;
    const archived = session.archivedAt != null;
    return (
      <li
        key={session.id}
        className={`session-item ${session.id === activeSessionId ? "is-active" : ""} ${
          pinned ? "is-pinned" : ""
        } ${archived ? "is-archived" : ""}`}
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
            seed={bots.find((bot) => bot.id === session.botId)?.avatarSeed ?? "glm"}
            size={18}
            name={session.botId}
          />
          <span className="session-title">{session.title}</span>
          <span className="session-time">{formatSessionTime(session)}</span>
        </button>
        {hitsBySession.get(session.id) && (
          <ul className="session-hits">
            {(hitsBySession.get(session.id) ?? []).slice(0, 3).map((hit) => {
              const hitIndex = hitIndexById.get(hit.id) ?? -1;
              return (
                <li key={hit.id}>
                  <button
                    type="button"
                    className={`session-hit ${hitIndex === activeHitIndex ? "is-active" : ""}`}
                    data-hit-index={hitIndex}
                    onMouseEnter={() => setActiveHitIndex(hitIndex)}
                    onClick={() => openHit(session.id, hit.id)}
                  >
                    {highlighted(messageSnippet(hit.content))}
                  </button>
                </li>
              );
            })}
          </ul>
        )}
        <button
          type="button"
          className={`session-pin ${pinned ? "is-on" : ""}`}
          onClick={() => void setSessionPinned(session.id, !pinned)}
          title={t(pinned ? "sidebar.unpin" : "sidebar.pin")}
          aria-label={t(pinned ? "sidebar.unpin" : "sidebar.pin")}
          aria-pressed={pinned}
        >
          <Pin size={13} strokeWidth={1.5} fill={pinned ? "currentColor" : "none"} />
        </button>
        <button
          type="button"
          className={`session-archive ${archived ? "is-on" : ""}`}
          onClick={() => void setSessionArchived(session.id, !archived)}
          title={t(archived ? "sidebar.unarchive" : "sidebar.archive")}
          aria-label={t(archived ? "sidebar.unarchive" : "sidebar.archive")}
        >
          {archived ? (
            <RotateCcw size={13} strokeWidth={1.5} />
          ) : (
            <Archive size={13} strokeWidth={1.5} />
          )}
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
    );
  }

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
        {lockEnabled && (
          <button
            type="button"
            className="sidebar-action"
            title={t("nav.lock")}
            onClick={() => useLockStore.getState().lock()}
            data-testid="sidebar-lock"
          >
            <Lock size={18} strokeWidth={1.5} />
            {!collapsed && <span>{t("nav.lock")}</span>}
          </button>
        )}
      </nav>

      {!collapsed && searchOpen && (
        <>
          <div className="sidebar-search">
            <Search size={14} strokeWidth={1.5} aria-hidden="true" />
            <input
              ref={searchInputRef}
              autoFocus
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={t("sidebar.searchPlaceholder")}
              aria-label={t("sidebar.searchPlaceholder")}
              onKeyDown={(event) => {
                if (event.key === "Escape") {
                  setSearchOpen(false);
                  setQuery("");
                  return;
                }
                if (!normalizedQuery || flatHits.length === 0) return;
                if (event.key === "ArrowDown") {
                  event.preventDefault();
                  setActiveHitIndex((current) => (current + 1) % flatHits.length);
                } else if (event.key === "ArrowUp") {
                  event.preventDefault();
                  setActiveHitIndex((current) => (current - 1 + flatHits.length) % flatHits.length);
                } else if (event.key === "Enter") {
                  const hit = flatHits[activeHitIndex];
                  if (hit) {
                    event.preventDefault();
                    openHit(hit.sessionId, hit.message.id);
                  }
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
          {normalizedQuery && (
            <p
              className="sidebar-search-count"
              role="status"
              aria-live="polite"
              data-testid="sidebar-search-count"
            >
              {searching
                ? t("sidebar.searching")
                : t("sidebar.searchCount", { count: flatHits.length })}
            </p>
          )}
          <div className="sidebar-search-filters">
            <select
              aria-label={t("sidebar.searchPeriod")}
              value={searchRange}
              onChange={(event) => setSearchRange(event.target.value as "all" | "7d" | "30d")}
            >
              <option value="all">{t("sidebar.searchPeriodAll")}</option>
              <option value="7d">{t("sidebar.searchPeriod7d")}</option>
              <option value="30d">{t("sidebar.searchPeriod30d")}</option>
            </select>
            <label>
              <input
                type="checkbox"
                checked={currentSessionOnly}
                onChange={(event) => setCurrentSessionOnly(event.target.checked)}
              />
              {t("sidebar.searchCurrentSession")}
            </label>
            {(searchRange !== "all" || currentSessionOnly) && (
              <button
                type="button"
                className="text-button sidebar-search-reset"
                onClick={() => {
                  setSearchRange("all");
                  setCurrentSessionOnly(false);
                }}
              >
                {t("sidebar.searchResetFilters")}
              </button>
            )}
          </div>
        </>
      )}

      <div className="sidebar-sessions">
        {!collapsed && sessionsError && (
          <div className="sidebar-sessions-error" role="alert">
            <AlertTriangle size={14} strokeWidth={1.6} aria-hidden="true" />
            <div className="sidebar-sessions-error-body">
              <p>{translate(locale, "sidebar.loadError", { cause: sessionsError })}</p>
              <button
                type="button"
                className="sidebar-sessions-error-action"
                onClick={() => setDoctorOpen(true)}
              >
                {t("sidebar.openDoctor")}
              </button>
            </div>
          </div>
        )}
        {!collapsed && !normalizedQuery && (
          <div
            className="sidebar-session-filter"
            role="group"
            aria-label={t("sidebar.filterLabel")}
          >
            <button
              type="button"
              className={`sidebar-session-filter-btn ${!showArchived ? "is-active" : ""}`}
              aria-pressed={!showArchived}
              onClick={() => setShowArchived(false)}
            >
              {t("sidebar.active")}
              <span>{activeCount}</span>
            </button>
            <button
              type="button"
              className={`sidebar-session-filter-btn ${showArchived ? "is-active" : ""}`}
              aria-pressed={showArchived}
              onClick={() => setShowArchived(true)}
            >
              {t("sidebar.archived")}
              <span>{archivedCount}</span>
            </button>
          </div>
        )}
        {!collapsed && pinnedSessions.length > 0 && (
          <section key="pinned" aria-labelledby="group-pinned">
            <h2 className="sidebar-heading" id="group-pinned">
              {t("sidebar.pinned")}
            </h2>
            <ul className="session-list">{pinnedSessions.map(renderSession)}</ul>
          </section>
        )}
        {!collapsed &&
          groups.map((group) => (
            <section key={group.key} aria-labelledby={`group-${group.key}`}>
              <h2 className="sidebar-heading" id={`group-${group.key}`}>
                {t(`sidebar.${group.key}` as MessageKey)}
              </h2>
              <ul className="session-list">{group.items.map(renderSession)}</ul>
            </section>
          ))}

        {!collapsed && groups.length === 0 && pinnedSessions.length === 0 && (
          <p className="sidebar-empty">
            {searching
              ? t("sidebar.searching")
              : sessions.length === 0
                ? t("sidebar.empty")
                : showArchived && !normalizedQuery
                  ? t("sidebar.noArchived")
                  : t("sidebar.noResults")}
          </p>
        )}
      </div>

      <nav
        ref={navRef}
        className="sidebar-nav"
        data-overflow={navOverflow || undefined}
        aria-label={t("nav.sections")}
      >
        {visibleSections.map((section) => (
          <section
            key={section.key}
            className="sidebar-nav-section"
            aria-labelledby={`nav-section-${section.key}`}
          >
            {!collapsed && (
              <h2 className="sidebar-nav-heading" id={`nav-section-${section.key}`}>
                {t(section.labelKey)}
              </h2>
            )}
            {section.items.map((item) => {
              const Icon = item.icon;
              const active = item.view
                ? view === item.view
                : item.modal === "doctor"
                  ? doctorOpen
                  : memoryOpen;
              const showTier = !collapsed && item.tier === "extended";
              return (
                <div className="sidebar-nav-entry" key={item.key}>
                  <button
                    type="button"
                    className={`sidebar-action sidebar-nav-item ${active ? "is-active" : ""} ${
                      showTier ? "has-tier" : ""
                    }`}
                    title={itemLabel(item)}
                    aria-label={itemLabel(item)}
                    aria-current={active ? "page" : undefined}
                    onClick={() => {
                      if (item.view) setView(item.view);
                      else if (item.modal === "memory") setMemoryOpen(true);
                      else setDoctorOpen(true);
                      setSearchOpen(false);
                    }}
                  >
                    <Icon size={collapsed ? 18 : 16} strokeWidth={1.5} />
                    {!collapsed && <span>{itemLabel(item)}</span>}
                  </button>
                  {showTier && (
                    <span className="sidebar-nav-tier" aria-hidden="true">
                      {t("nav.tier.extended")}
                    </span>
                  )}
                </div>
              );
            })}
          </section>
        ))}
      </nav>

      <footer className="sidebar-footer">
        {!collapsed && (
          <div className="sidebar-presence">
            <DotAvatar seed="glm" size={28} name="GLM" />
            <div className="sidebar-presence-text">
              <strong>GLM</strong>
              <span>{runtime === "tauri" ? t("topbar.local") : t("status.browser")}</span>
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
