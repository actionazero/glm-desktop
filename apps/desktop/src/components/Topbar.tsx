import { useEffect, useRef, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import {
  Archive,
  AudioLines,
  CircleDot,
  FileCode,
  FileDown,
  FileText,
  GitCompareArrows,
  Globe,
  Languages,
  Moon,
  MoreHorizontal,
  PanelRight,
  Sparkles,
  Sun,
  TriangleAlert,
} from "lucide-react";
import type { ThemeName } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useCostStore } from "../store/costs";
import { useVoiceStore } from "../store/voice";
import { translate, type MessageKey } from "../i18n";
import { ModelPicker } from "./ModelPicker";
import { WorkingDirMenu } from "./WorkingDirMenu";

const THEME_ICON: Record<ThemeName, typeof Moon> = {
  dark: Moon,
  light: Sun,
  oled: CircleDot,
};

const THEME_KEY: Record<ThemeName, MessageKey> = {
  dark: "topbar.theme.dark",
  light: "topbar.theme.light",
  oled: "topbar.theme.oled",
};

type TopbarMode = "full" | "compact" | "narrow";

const FULL_MIN = 680;
const COMPACT_MIN = 560;

function useDismiss(
  open: boolean,
  setOpen: (open: boolean) => void,
  ref: React.RefObject<HTMLDivElement | null>,
) {
  useEffect(() => {
    if (!open) return;
    function onPointer(event: MouseEvent) {
      if (!ref.current?.contains(event.target as Node)) setOpen(false);
    }
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") setOpen(false);
    }
    document.addEventListener("mousedown", onPointer);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onPointer);
      document.removeEventListener("keydown", onKey);
    };
  }, [open, ref, setOpen]);
}

export function Topbar() {
  const theme = useAppStore((state) => state.theme);
  const cycleTheme = useAppStore((state) => state.cycleTheme);
  const locale = useAppStore((state) => state.locale);
  const toggleLocale = useAppStore((state) => state.toggleLocale);
  const panelOpen = useAppStore((state) => state.panelOpen);
  const setWebOpen = useAppStore((state) => state.setWebOpen);
  const view = useAppStore((state) => state.view);
  const setView = useAppStore((state) => state.setView);
  const togglePanel = useAppStore((state) => state.togglePanel);

  const sessions = useChatStore((state) => state.sessions);
  const activeSessionId = useChatStore((state) => state.activeSessionId);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const selectedProviderId = useChatStore((state) => state.selectedProviderId);
  const providers = useChatStore((state) => state.providers);
  const pickerOpen = useAppStore((state) => state.modelPickerOpen);
  const setPickerOpen = useAppStore((state) => state.setModelPickerOpen);
  const exportSession = useChatStore((state) => state.exportSession);
  const voiceActive = useVoiceStore((state) => state.active);
  const voiceMode = useVoiceStore((state) => state.mode);
  const costReport = useCostStore((state) => state.report);
  const dailyBudget = useCostStore((state) => state.dailyBudget);
  const budgetAlerts = (costReport?.monthByProvider ?? []).filter(
    (entry) => entry.level === "warning" || entry.level === "exceeded",
  );
  const topBudgetAlert =
    budgetAlerts.find((entry) => entry.level === "exceeded") ?? budgetAlerts[0] ?? null;
  const dailyAlert =
    dailyBudget?.enabled && (dailyBudget.level === "warning" || dailyBudget.level === "exceeded")
      ? dailyBudget
      : null;
  const showDailyAlert =
    dailyAlert !== null &&
    (!topBudgetAlert || dailyAlert.level === "exceeded" || topBudgetAlert.level !== "exceeded");
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const activeAlert = (() => {
    if (dailyAlert && showDailyAlert) {
      return {
        level: dailyAlert.level,
        title: t(dailyAlert.level === "exceeded" ? "cost.daily.exceeded" : "cost.daily.warning", {
          spent: dailyAlert.spentTodayUsd.toFixed(2),
          budget: (dailyAlert.budgetUsd ?? 0).toFixed(2),
          percent: Math.round(dailyAlert.ratio * 100),
        }),
      };
    }
    if (topBudgetAlert) {
      return {
        level: topBudgetAlert.level,
        title: t(
          topBudgetAlert.level === "exceeded" ? "cost.banner.exceeded" : "cost.banner.warning",
          {
            name: topBudgetAlert.providerName,
            spent: topBudgetAlert.spentUsd.toFixed(2),
            budget: (topBudgetAlert.budgetUsd ?? 0).toFixed(2),
            percent: Math.round(topBudgetAlert.ratio * 100),
          },
        ),
      };
    }
    return null;
  })();

  const [notice, setNotice] = useState<string | null>(null);
  const [mode, setMode] = useState<TopbarMode>("full");
  const [exportOpen, setExportOpen] = useState(false);
  const [moreOpen, setMoreOpen] = useState(false);
  const rootRef = useRef<HTMLElement>(null);
  const exportRef = useRef<HTMLDivElement>(null);
  const moreRef = useRef<HTMLDivElement>(null);

  useDismiss(exportOpen, setExportOpen, exportRef);
  useDismiss(moreOpen, setMoreOpen, moreRef);

  useEffect(() => {
    const root = rootRef.current;
    function update() {
      const width = root?.clientWidth || window.innerWidth;
      setMode(width >= FULL_MIN ? "full" : width >= COMPACT_MIN ? "compact" : "narrow");
    }
    update();
    const observer =
      typeof ResizeObserver !== "undefined" && root ? new ResizeObserver(update) : null;
    if (root && observer) observer.observe(root);
    window.addEventListener("resize", update);
    return () => {
      observer?.disconnect();
      window.removeEventListener("resize", update);
    };
  }, []);

  function notify(message: string) {
    setNotice(message);
    window.setTimeout(() => setNotice(null), 4500);
  }

  const ThemeIcon = THEME_ICON[theme];
  const activeSession = sessions.find((session) => session.id === activeSessionId);
  const exportAvailable = view === "chat" && Boolean(activeSession);

  async function handlePdf() {
    if (!activeSessionId) return;
    setExportOpen(false);
    setMoreOpen(false);
    const slug = (activeSession?.title ?? "conversation")
      .toLowerCase()
      .replace(/[^a-z0-9àâçéèêëîïôûùüÿñæœ]+/gi, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 60);
    const path = await save({
      title: t("export.pdf"),
      defaultPath: `${slug || "conversation"}.pdf`,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    if (!path) return;
    try {
      const written = await invoke<string>("export_conversation_pdf", {
        sessionId: activeSessionId,
        path,
      });
      setNotice(
        translate(locale, "export.done", {
          path: written.split("/").pop() ?? written,
        }),
      );
      window.setTimeout(() => setNotice(null), 4500);
    } catch (error) {
      setNotice(error instanceof Error ? error.message : String(error));
    }
  }

  async function handleExport(format: "md" | "html" | "zip") {
    setExportOpen(false);
    setMoreOpen(false);
    const path = await exportSession(format);
    if (!path) return;
    setNotice(
      translate(locale, "export.done", {
        path: path.split("/").pop() ?? path,
      }),
    );
    window.setTimeout(() => setNotice(null), 4500);
  }

  function appearanceItems() {
    return (
      <>
        <button
          type="button"
          role="menuitem"
          className="topbar-menu-item"
          onClick={() => useAppStore.getState().setCompareOpen(true)}
        >
          <GitCompareArrows size={15} strokeWidth={1.5} />
          <span>{t("compare.title")}</span>
        </button>
        <button
          type="button"
          role="menuitem"
          className="topbar-menu-item"
          onClick={() => setWebOpen(true)}
        >
          <Globe size={15} strokeWidth={1.5} />
          <span>{t("web.title")}</span>
        </button>
        <button type="button" role="menuitem" className="topbar-menu-item" onClick={cycleTheme}>
          <ThemeIcon size={15} strokeWidth={1.5} />
          <span>{`${t("topbar.theme")} · ${t(THEME_KEY[theme])}`}</span>
        </button>
        <button type="button" role="menuitem" className="topbar-menu-item" onClick={toggleLocale}>
          <Languages size={15} strokeWidth={1.5} />
          <span>{t("lang.toggle")}</span>
        </button>
        <button
          type="button"
          role="menuitem"
          className="topbar-menu-item"
          onClick={() => togglePanel()}
        >
          <PanelRight size={15} strokeWidth={1.5} />
          <span>{t("topbar.panel")}</span>
        </button>
      </>
    );
  }

  return (
    <header className="topbar" ref={rootRef} data-mode={mode}>
      <div className="topbar-title">
        <h1>
          {view === "bots"
            ? t("bots.title")
            : view === "mcp"
              ? t("mcp.title")
              : view === "skills"
                ? t("skills.title")
                : view === "connections"
                  ? t("connections.title")
                  : view === "fleet"
                    ? t("fleet.title")
                    : view === "costs"
                      ? t("costs.title")
                      : view === "conversation"
                        ? t("conversation.title")
                        : view === "settings"
                          ? t("settings.title")
                          : (activeSession?.title ?? t("nav.newChat"))}
        </h1>
        <span className="topbar-badge">M11</span>
      </div>

      {activeAlert && (
        <button
          type="button"
          className={`cost-banner is-${activeAlert.level}`}
          onClick={() => setView("costs")}
          title={
            dailyAlert
              ? activeAlert.title
              : budgetAlerts
                  .map(
                    (entry) =>
                      `${entry.providerName} : $${entry.spentUsd.toFixed(2)} / $${(
                        entry.budgetUsd ?? 0
                      ).toFixed(2)}`,
                  )
                  .join(" · ")
          }
          aria-label={t("costs.title")}
        >
          <TriangleAlert size={14} strokeWidth={1.7} />
          <span>{activeAlert.title}</span>
        </button>
      )}

      <div className="topbar-actions">
        <div className="topbar-group">
          {(() => {
            const voiceState = t(
              voiceMode === "listening"
                ? "conversation.state.listening"
                : voiceMode === "thinking"
                  ? "conversation.state.thinking"
                  : voiceMode === "speaking"
                    ? "conversation.state.speaking"
                    : "conversation.state.idle",
            );
            return (
              <button
                type="button"
                className={`voice-badge ${voiceActive ? "is-live" : ""} is-${voiceMode}`}
                onClick={() => useAppStore.getState().setView("conversation")}
                title={t("conversation.title")}
                aria-label={`${t("conversation.title")} · ${voiceState}`}
              >
                <AudioLines size={15} strokeWidth={1.6} />
                {mode !== "narrow" && <span>{voiceState}</span>}
              </button>
            );
          })()}
        </div>
        <div className="topbar-group">
          <button
            type="button"
            className="model-pill"
            title={selectedModel ? `${t("topbar.model")} · ${selectedModel}` : t("topbar.model")}
            onClick={() => setPickerOpen(!pickerOpen)}
            aria-haspopup="dialog"
            aria-expanded={pickerOpen}
          >
            <Sparkles size={15} strokeWidth={1.5} />
            {mode !== "narrow" && <span className="pill-name">{selectedModel ?? "—"}</span>}
            {mode === "full" && (
              <span className="pill-tag">
                {providers.find((entry) => entry.provider.id === selectedProviderId)?.local
                  ? t("topbar.local")
                  : t("topbar.cloud")}
              </span>
            )}
          </button>
        </div>

        {pickerOpen && <ModelPicker onClose={() => setPickerOpen(false)} />}

        <div className="topbar-group">
          <WorkingDirMenu onNotice={notify} />
        </div>

        {mode !== "narrow" && exportAvailable && (
          <div className="topbar-group" ref={exportRef}>
            <div className="topbar-menu-wrap">
              <button
                type="button"
                className="icon-button"
                onClick={() => setExportOpen(!exportOpen)}
                title={t("topbar.export")}
                aria-label={t("topbar.export")}
                aria-haspopup="menu"
                aria-expanded={exportOpen}
              >
                <FileDown size={18} strokeWidth={1.5} />
              </button>
              {exportOpen && (
                <div className="topbar-menu" role="menu" aria-label={t("topbar.export")}>
                  <button
                    type="button"
                    role="menuitem"
                    className="topbar-menu-item"
                    onClick={() => void handleExport("md")}
                  >
                    <FileText size={15} strokeWidth={1.5} />
                    <span>{t("export.md")}</span>
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    className="topbar-menu-item"
                    onClick={() => void handleExport("zip")}
                  >
                    <Archive size={15} strokeWidth={1.5} />
                    <span>{t("export.zip")}</span>
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    className="topbar-menu-item"
                    onClick={() => void handleExport("html")}
                  >
                    <FileCode size={15} strokeWidth={1.5} />
                    <span>{t("export.html")}</span>
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    className="topbar-menu-item"
                    onClick={() => void handlePdf()}
                  >
                    <FileDown size={15} strokeWidth={1.5} />
                    <span>{t("export.pdf")}</span>
                  </button>
                </div>
              )}
            </div>
          </div>
        )}

        {mode === "full" && (
          <div className="topbar-group">
            <button
              type="button"
              className="icon-button"
              onClick={() => useAppStore.getState().setCompareOpen(true)}
              title={t("compare.title")}
              aria-label={t("compare.title")}
              data-testid="topbar-compare"
            >
              <GitCompareArrows size={18} strokeWidth={1.5} />
            </button>
            <button
              type="button"
              className="icon-button"
              onClick={() => setWebOpen(true)}
              title={t("web.title")}
              aria-label={t("web.title")}
            >
              <Globe size={18} strokeWidth={1.5} />
            </button>
            <button
              type="button"
              className="icon-button"
              onClick={cycleTheme}
              title={`${t("topbar.theme")} · ${t(THEME_KEY[theme])}`}
              aria-label={`${t("topbar.theme")} · ${t(THEME_KEY[theme])}`}
            >
              <ThemeIcon size={18} strokeWidth={1.5} />
            </button>
            <button
              type="button"
              className="icon-button"
              onClick={toggleLocale}
              title={t("lang.toggle")}
            >
              <Languages size={18} strokeWidth={1.5} aria-hidden="true" />
              <span className="lang-code">{locale.toUpperCase()}</span>
              <span className="sr-only">{t("lang.toggle")}</span>
            </button>
          </div>
        )}

        {mode === "full" && (
          <div className="topbar-group">
            <button
              type="button"
              className={`icon-button ${panelOpen ? "is-active" : ""}`}
              onClick={() => togglePanel()}
              title={t("topbar.panel")}
              aria-label={t("topbar.panel")}
              aria-pressed={panelOpen}
            >
              <PanelRight size={18} strokeWidth={1.5} />
            </button>
          </div>
        )}

        {mode !== "full" && (
          <div className="topbar-group" ref={moreRef}>
            <div className="topbar-menu-wrap">
              <button
                type="button"
                className="icon-button"
                onClick={() => setMoreOpen(!moreOpen)}
                title={t("topbar.more")}
                aria-label={t("topbar.more")}
                aria-haspopup="menu"
                aria-expanded={moreOpen}
              >
                <MoreHorizontal size={18} strokeWidth={1.5} />
              </button>
              {moreOpen && (
                <div className="topbar-menu" role="menu" aria-label={t("topbar.more")}>
                  {mode === "narrow" && exportAvailable && (
                    <>
                      <button
                        type="button"
                        role="menuitem"
                        className="topbar-menu-item"
                        onClick={() => void handleExport("md")}
                      >
                        <FileText size={15} strokeWidth={1.5} />
                        <span>{t("export.md")}</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        className="topbar-menu-item"
                        onClick={() => void handleExport("html")}
                      >
                        <FileCode size={15} strokeWidth={1.5} />
                        <span>{t("export.html")}</span>
                      </button>
                      <button
                        type="button"
                        role="menuitem"
                        className="topbar-menu-item"
                        onClick={() => void handlePdf()}
                      >
                        <FileDown size={15} strokeWidth={1.5} />
                        <span>{t("export.pdf")}</span>
                      </button>
                      <div className="topbar-menu-separator" role="separator" />
                    </>
                  )}
                  {appearanceItems()}
                </div>
              )}
            </div>
          </div>
        )}
      </div>

      {notice && (
        <div className="topbar-toast" role="status">
          {notice}
        </div>
      )}
    </header>
  );
}
