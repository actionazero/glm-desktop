import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Bot,
  Cable,
  FileText,
  MessageSquare,
  Search,
  Settings,
  Sparkles,
  UserRound,
  Workflow,
  BookOpen,
  Code2,
  Command,
  CornerDownLeft,
  GitBranch,
  History,
  Play,
  Star,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import type { AutomationRecord, PaletteItem, PaletteGroupKind, PaletteResponse } from "@glm/shared";
import { EXTENDED_VIEWS, useAppStore, type AppView } from "../store/app";
import { useChatStore } from "../store/chat";
import { useStudioStore, type GitPaletteAction } from "../store/studio";
import { useAutomationsStore } from "../store/automations";
import { useLockStore } from "../store/lock";
import { translate, type MessageKey } from "../i18n";
import { searchPalette, PALETTE_GROUPS } from "../lib/palette";
import { errorMessage, inTauri } from "../lib/tauri";
import { trapFocus } from "../lib/focusTrap";
import {
  loadPaletteFavorites,
  loadPaletteRecent,
  recordPaletteRecent,
  togglePaletteFavorite,
} from "../lib/palettePrefs";

const GROUP_LABEL: Record<PaletteGroupKind, MessageKey> = {
  actions: "palette.group.actions",
  sessions: "palette.group.sessions",
  messages: "palette.group.messages",
  documents: "palette.group.documents",
  bots: "palette.group.bots",
  skills: "palette.group.skills",
  connections: "palette.group.connections",
  automations: "palette.group.automations",
  prompts: "palette.group.prompts",
  symbols: "palette.group.symbols",
  git: "palette.group.git",
  settings: "palette.group.settings",
};

const GROUP_ICON: Record<PaletteGroupKind, typeof Search> = {
  actions: Command,
  sessions: MessageSquare,
  messages: Sparkles,
  documents: FileText,
  bots: Bot,
  skills: BookOpen,
  connections: Cable,
  automations: Workflow,
  prompts: UserRound,
  symbols: Code2,
  git: GitBranch,
  settings: Settings,
};

const EXTENDED_PALETTE_GROUPS = new Set<PaletteGroupKind>([
  "bots",
  "connections",
  "automations",
  "symbols",
  "git",
]);

type FlatItem = { item: PaletteItem; index: number };

export function Palette() {
  const open = useAppStore((state) => state.paletteOpen);
  const setOpen = useAppStore((state) => state.setPaletteOpen);
  const locale = useAppStore((state) => state.locale);
  const setView = useAppStore((state) => state.setView);
  const setSettingsSection = useAppStore((state) => state.setSettingsSection);
  const interfaceMode = useAppStore((state) => state.interfaceMode);
  const openSession = useChatStore((state) => state.openSession);
  const [query, setQuery] = useState("");
  const [response, setResponse] = useState<PaletteResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [activeIndex, setActiveIndex] = useState(0);
  const [favorites, setFavorites] = useState<string[]>(() => loadPaletteFavorites());
  const [recent, setRecent] = useState<string[]>(() => loadPaletteRecent());
  const [favoritesOnly, setFavoritesOnly] = useState(false);
  const [enabledAutomations, setEnabledAutomations] = useState<Record<string, boolean>>({});
  const [actionMessage, setActionMessage] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const previousFocus = useRef<HTMLElement | null>(null);
  const requestId = useRef(0);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    if (!open) return;
    previousFocus.current = document.activeElement as HTMLElement | null;
    setQuery("");
    setResponse(null);
    setActiveIndex(0);
    setActionMessage(null);
    const focusTimer = window.setTimeout(() => inputRef.current?.focus(), 20);
    return () => {
      window.clearTimeout(focusTimer);
      const previous = previousFocus.current;
      if (previous?.isConnected) previous.focus();
    };
  }, [open]);

  useEffect(() => {
    if (!open || !inTauri()) return;
    let cancelled = false;
    void invoke<AutomationRecord[]>("automations_list")
      .then((list) => {
        if (cancelled) return;
        const map: Record<string, boolean> = {};
        for (const automation of Array.isArray(list) ? list : []) {
          map[automation.id] = automation.enabled;
        }
        setEnabledAutomations(map);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const id = ++requestId.current;
    setLoading(true);
    const timer = window.setTimeout(
      () => {
        void searchPalette(query, locale)
          .then((result) => {
            if (requestId.current !== id) return;
            setResponse(result);
            setActiveIndex(0);
          })
          .catch(() => {
            if (requestId.current !== id) return;
            setResponse({
              query,
              groups: PALETTE_GROUPS.map((kind) => ({ kind, items: [] })),
              total: 0,
              tookMs: 0,
            });
          })
          .finally(() => {
            if (requestId.current === id) setLoading(false);
          });
      },
      query.trim() ? 35 : 0,
    );
    return () => window.clearTimeout(timer);
  }, [open, query, locale]);

  type RenderGroup = {
    key: string;
    kind: PaletteGroupKind;
    labelKey: MessageKey;
    items: PaletteItem[];
  };

  const actionItems = useMemo(
    () => response?.groups.find((group) => group.kind === "actions")?.items ?? [],
    [response],
  );
  const recentItems = useMemo(
    () =>
      recent
        .map((id) => actionItems.find((item) => item.id === id))
        .filter((item): item is PaletteItem => Boolean(item)),
    [recent, actionItems],
  );
  const renderGroups = useMemo<RenderGroup[]>(() => {
    const groups = (response?.groups ?? [])
      .filter(
        (group) =>
          group.items.length > 0 &&
          (interfaceMode === "advanced" || !EXTENDED_PALETTE_GROUPS.has(group.kind)),
      )
      .map((group) => {
        if (group.kind === "actions") {
          const filtered = favoritesOnly
            ? group.items.filter((item) => favorites.includes(item.id))
            : group.items;
          const ordered = [...filtered].sort(
            (left, right) =>
              Number(favorites.includes(right.id)) - Number(favorites.includes(left.id)),
          );
          return { ...group, items: ordered };
        }
        return favoritesOnly
          ? { ...group, items: group.items.filter((item) => favorites.includes(item.id)) }
          : group;
      })
      .filter((group) => group.items.length > 0);
    const list: RenderGroup[] = [];
    if (!favoritesOnly && query.trim() === "" && recentItems.length > 0) {
      list.push({
        key: "recent",
        kind: "actions",
        labelKey: "palette.group.recent",
        items: recentItems,
      });
    }
    for (const group of groups) {
      list.push({
        key: group.kind,
        kind: group.kind,
        labelKey: GROUP_LABEL[group.kind],
        items: group.items,
      });
    }
    return list;
  }, [response, interfaceMode, favoritesOnly, favorites, query, recentItems]);

  const flat = useMemo<FlatItem[]>(() => {
    let index = 0;
    const items: FlatItem[] = [];
    for (const group of renderGroups) {
      for (const item of group.items) {
        items.push({ item, index });
        index += 1;
      }
    }
    return items;
  }, [renderGroups]);

  useEffect(() => {
    setActiveIndex((current) => {
      if (flat.length === 0) return 0;
      return Math.min(current, flat.length - 1);
    });
  }, [flat.length]);

  const activate = useCallback(
    async (item: PaletteItem) => {
      setOpen(false);
      if (item.group === "actions") {
        setRecent((current) => recordPaletteRecent(current, item.id));
      }
      if (item.sessionId) {
        await openSession(item.sessionId).catch(() => undefined);
        if (!inTauri()) {
          useChatStore.setState({ activeSessionId: item.sessionId });
        }
        setView("chat");
        return;
      }
      const target = item.target ?? "";
      if (item.group === "actions") {
        if (item.id === "action:new-chat") {
          await useChatStore
            .getState()
            .newChat()
            .catch(() => undefined);
          setView("chat");
          window.setTimeout(() => document.getElementById("composer-input")?.focus(), 40);
          return;
        }
        if (item.id === "action:run-automation") {
          setView("automations");
          return;
        }
        if (item.id === "action:plan-preview") {
          setView("missions");
          window.setTimeout(() => {
            window.dispatchEvent(new Event("glm:open-mission-plan-preview"));
          }, 60);
          return;
        }
        if (item.id === "action:toggle-theme") {
          useAppStore.getState().cycleTheme();
          return;
        }
        if (item.id === "action:toggle-interface-mode") {
          useAppStore.getState().toggleInterfaceMode();
          return;
        }
        if (item.id === "action:toggle-locale") {
          useAppStore.getState().toggleLocale();
          return;
        }
        if (item.id === "action:mission-requests") {
          setView("missions");
          window.setTimeout(() => {
            window.dispatchEvent(new Event("glm:open-mission-requests"));
          }, 60);
          return;
        }
        if (item.id === "action:lock-app") {
          useLockStore.getState().lock();
          return;
        }
        if (item.id === "action:compare-models") {
          useAppStore.getState().setCompareOpen(true);
          return;
        }
        if (item.id === "action:clear-documents-history") {
          try {
            window.localStorage.removeItem("glm-documents-search-history");
          } catch {
            // stockage indisponible
          }
          window.dispatchEvent(new Event("glm:documents-history-cleared"));
          return;
        }
      }
      if (target.startsWith("settings:")) {
        setSettingsSection(target.slice("settings:".length));
        setView("settings");
        return;
      }
      if (target === "settings") {
        setView("settings");
        return;
      }
      if (item.group === "git") {
        setView("studio");
        const action = item.id.startsWith("git:") ? item.id.slice(4) : "status";
        const gitAction: GitPaletteAction =
          action === "diff" || action === "log" || action === "branches" ? action : "status";
        const studio = useStudioStore.getState();
        if (studio.root) {
          void studio.applyGitAction(gitAction);
        } else {
          useStudioStore.setState({ pendingGitAction: gitAction });
        }
        return;
      }
      if (item.group === "symbols" && item.filePath) {
        setView("studio");
        const studio = useStudioStore.getState();
        const line = item.line ?? null;
        if (studio.root) {
          void studio.selectFile(item.filePath, line);
        } else {
          useStudioStore.setState({ pendingFile: { path: item.filePath, line } });
        }
        return;
      }
      const views: AppView[] = [
        "chat",
        "bots",
        "mcp",
        "skills",
        "connections",
        "fleet",
        "missions",
        "documents",
        "images",
        "studio",
        "automations",
      ];
      if ((views as string[]).includes(target)) {
        if (interfaceMode === "essential" && EXTENDED_VIEWS.includes(target as AppView)) {
          return;
        }
        setView(target as AppView);
      }
    },
    [openSession, setOpen, setSettingsSection, setView, interfaceMode],
  );

  useEffect(() => {
    if (!open) return;
    const node = document.getElementById(`palette-item-${activeIndex}`);
    node?.scrollIntoView({ block: "nearest" });
  }, [activeIndex, open]);

  if (!open) return null;

  const activeItem = flat[activeIndex]?.item;
  const activeDomId = activeItem ? `palette-item-${activeIndex}` : undefined;

  function onKeyDown(event: React.KeyboardEvent<HTMLInputElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      setOpen(false);
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (flat.length > 0) setActiveIndex((activeIndex + 1) % flat.length);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      if (flat.length > 0) {
        setActiveIndex((activeIndex - 1 + flat.length) % flat.length);
      }
      return;
    }
    if (event.key === "Home") {
      event.preventDefault();
      setActiveIndex(0);
      return;
    }
    if (event.key === "End") {
      event.preventDefault();
      setActiveIndex(Math.max(flat.length - 1, 0));
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      if (activeItem) void activate(activeItem);
    }
  }

  function toggleFavorite(id: string) {
    setFavorites((current) => togglePaletteFavorite(current, id));
  }

  async function runAutomation(item: PaletteItem) {
    const automationId = item.id.startsWith("automation:")
      ? item.id.slice("automation:".length)
      : "";
    if (!automationId) return;
    setActionMessage(null);
    try {
      await invoke("automation_run_now", { id: automationId });
      await useAutomationsStore.getState().load();
      setActionMessage(t("palette.automationStarted", { name: item.title }));
    } catch (cause) {
      setActionMessage(t("palette.automationFailed", { message: errorMessage(cause) }));
    }
  }

  const groupOffsets: number[] = [];
  let offset = 0;
  for (const group of renderGroups) {
    groupOffsets.push(offset);
    offset += group.items.length;
  }

  return (
    <div
      className="palette-backdrop"
      role="presentation"
      onClick={(event) => {
        if (event.target === event.currentTarget) {
          setOpen(false);
        }
      }}
    >
      <div
        ref={dialogRef}
        onKeyDownCapture={(event) => {
          if (event.key === "Escape") {
            event.preventDefault();
            setOpen(false);
            return;
          }
          trapFocus(event, dialogRef.current);
        }}
        className="palette"
        role="dialog"
        aria-modal="true"
        aria-labelledby="palette-title"
        data-took-ms={response?.tookMs ?? 0}
      >
        <h2 id="palette-title" className="sr-only">
          {t("palette.title")}
        </h2>
        <div className="palette-input-row">
          <Search size={17} strokeWidth={1.5} aria-hidden="true" />
          <input
            ref={inputRef}
            id="palette-input"
            className="palette-input"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={onKeyDown}
            placeholder={t("palette.placeholder")}
            aria-label={t("palette.placeholder")}
            role="combobox"
            aria-expanded="true"
            aria-controls="palette-listbox"
            aria-activedescendant={activeDomId}
            autoComplete="off"
            spellCheck={false}
          />
          <kbd className="palette-kbd">Échap</kbd>
        </div>
        {actionMessage && (
          <p className="palette-action-message" role="status" data-testid="palette-action-message">
            {actionMessage}
          </p>
        )}

        <div
          className="palette-results"
          id="palette-listbox"
          role="listbox"
          aria-label={t("palette.title")}
          ref={listRef}
        >
          {loading && !response && <p className="palette-empty">{t("palette.loading")}</p>}
          {response && flat.length === 0 && (
            <p className="palette-empty">
              {favoritesOnly ? t("palette.noFavorites") : t("palette.empty")}
            </p>
          )}
          {renderGroups.map((group, groupIndex) => {
            const Icon = group.key === "recent" ? History : GROUP_ICON[group.kind];
            const groupStart = groupOffsets[groupIndex] ?? 0;
            return (
              <div
                className="palette-group"
                key={group.key}
                role="group"
                aria-label={t(group.labelKey)}
                data-group={group.key}
              >
                <div className="palette-group-label">
                  <Icon size={13} strokeWidth={1.5} aria-hidden="true" />
                  <span>{t(group.labelKey)}</span>
                  <span className="palette-group-count">{group.items.length}</span>
                </div>
                {group.items.map((item, itemIndex) => {
                  const runningIndex = groupStart + itemIndex;
                  const domId = `palette-item-${runningIndex}`;
                  const selected = runningIndex === activeIndex;
                  const favorite = favorites.includes(item.id);
                  return (
                    <div
                      className={`palette-item-row ${selected ? "is-active" : ""}`}
                      key={`${group.key}-${item.id}`}
                    >
                      <button
                        id={domId}
                        type="button"
                        role="option"
                        aria-selected={selected}
                        className={`palette-item ${selected ? "is-active" : ""}`}
                        onMouseEnter={() => setActiveIndex(runningIndex)}
                        onClick={() => void activate(item)}
                      >
                        <span className="palette-item-title">{item.title}</span>
                        <span className="palette-item-subtitle">{item.subtitle}</span>
                      </button>
                      {item.group === "automations" &&
                        item.id.startsWith("automation:") &&
                        enabledAutomations[item.id.slice("automation:".length)] === true && (
                          <button
                            type="button"
                            className="icon-button palette-run-automation"
                            aria-label={t("palette.runAutomation")}
                            title={t("palette.runAutomation")}
                            onClick={() => void runAutomation(item)}
                            data-testid={`palette-run-${item.id}`}
                          >
                            <Play size={13} strokeWidth={1.6} />
                          </button>
                        )}
                      {item.group === "actions" && (
                        <button
                          type="button"
                          className={`icon-button palette-favorite ${favorite ? "is-active" : ""}`}
                          aria-label={t(favorite ? "palette.unfavorite" : "palette.favorite")}
                          title={t(favorite ? "palette.unfavorite" : "palette.favorite")}
                          aria-pressed={favorite}
                          onClick={() => toggleFavorite(item.id)}
                          data-testid={`palette-favorite-${item.id}`}
                        >
                          <Star size={13} fill={favorite ? "currentColor" : "none"} />
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>
            );
          })}
        </div>

        <footer className="palette-footer">
          <span>
            <kbd>↑</kbd>
            <kbd>↓</kbd> {t("palette.navigate")}
          </span>
          <span>
            <kbd>
              <CornerDownLeft size={11} />
            </kbd>{" "}
            {t("palette.open")}
          </span>
          <button
            type="button"
            className={`text-button palette-favorites-toggle ${favoritesOnly ? "is-active" : ""}`}
            aria-pressed={favoritesOnly}
            onClick={() => setFavoritesOnly((current) => !current)}
            data-testid="palette-favorites-filter"
          >
            {t("palette.favoritesOnly")}
          </button>
          <span className="palette-footer-meta">
            {response ? t("palette.results", { count: response.total }) : ""}
          </span>
        </footer>
      </div>
    </div>
  );
}
