import { useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import {
  CircleDot,
  FileCode,
  FileDown,
  FileText,
  Globe,
  Languages,
  Moon,
  PanelRight,
  Sparkles,
  Sun,
} from "lucide-react";
import type { ThemeName } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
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

export function Topbar() {
  const theme = useAppStore((state) => state.theme);
  const cycleTheme = useAppStore((state) => state.cycleTheme);
  const locale = useAppStore((state) => state.locale);
  const toggleLocale = useAppStore((state) => state.toggleLocale);
  const panelOpen = useAppStore((state) => state.panelOpen);
  const setWebOpen = useAppStore((state) => state.setWebOpen);
  const view = useAppStore((state) => state.view);
  const togglePanel = useAppStore((state) => state.togglePanel);

  const sessions = useChatStore((state) => state.sessions);
  const activeSessionId = useChatStore((state) => state.activeSessionId);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const selectedProviderId = useChatStore((state) => state.selectedProviderId);
  const providers = useChatStore((state) => state.providers);
  const pickerOpen = useAppStore((state) => state.modelPickerOpen);
  const setPickerOpen = useAppStore((state) => state.setModelPickerOpen);
  const exportSession = useChatStore((state) => state.exportSession);

  const [notice, setNotice] = useState<string | null>(null);

  function notify(message: string) {
    setNotice(message);
    window.setTimeout(() => setNotice(null), 4500);
  }

  const t = (key: MessageKey) => translate(locale, key);
  const ThemeIcon = THEME_ICON[theme];
  const activeSession = sessions.find((session) => session.id === activeSessionId);

  async function handlePdf() {
    if (!activeSessionId) return;
    const slug = (activeSession?.title ?? "conversation")
      .toLowerCase()
      .replace(/[^a-z0-9àâçéèêëîïôûùüÿñæœ]+/gi, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 60);
    const path = await save({
      title: "Exporter en PDF",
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

  async function handleExport(format: "md" | "html") {
    const path = await exportSession(format);
    if (!path) return;
    setNotice(
      translate(locale, "export.done", {
        path: path.split("/").pop() ?? path,
      }),
    );
    window.setTimeout(() => setNotice(null), 4500);
  }

  return (
    <header className="topbar">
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
                  : view === "settings"
                    ? t("settings.title")
                    : activeSession?.title ?? t("nav.newChat")}
        </h1>
        <span className="topbar-badge">M8</span>
      </div>

      <div className="topbar-actions">
        <button
          type="button"
          className="model-pill"
          title={t("topbar.model")}
          onClick={() => setPickerOpen(!pickerOpen)}
          aria-haspopup="dialog"
          aria-expanded={pickerOpen}
        >
          <Sparkles size={15} strokeWidth={1.5} />
          <span>{selectedModel ?? "—"}</span>
          <span className="pill-tag">
            {providers.find((entry) => entry.provider.id === selectedProviderId)
              ?.local
              ? t("topbar.local")
              : t("topbar.cloud")}
          </span>
        </button>

        {pickerOpen && <ModelPicker onClose={() => setPickerOpen(false)} />}

        <WorkingDirMenu onNotice={notify} />

        {view === "chat" && activeSession && (
          <div className="topbar-export">
            <button
              type="button"
              className="icon-button"
              onClick={() => void handleExport("md")}
              title={t("export.md")}
              aria-label={t("export.md")}
            >
              <FileText size={18} strokeWidth={1.5} />
            </button>
            <button
              type="button"
              className="icon-button"
              onClick={() => void handleExport("html")}
              title={t("export.html")}
              aria-label={t("export.html")}
            >
              <FileCode size={18} strokeWidth={1.5} />
            </button>
            <button
              type="button"
              className="icon-button"
              onClick={() => void handlePdf()}
              title={t("export.pdf")}
              aria-label={t("export.pdf")}
            >
              <FileDown size={18} strokeWidth={1.5} />
            </button>
          </div>
        )}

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
          aria-label={t("lang.toggle")}
        >
          <Languages size={18} strokeWidth={1.5} />
          <span className="lang-code">{locale.toUpperCase()}</span>
        </button>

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

      {notice && (
        <div className="topbar-toast" role="status">
          {notice}
        </div>
      )}

    </header>
  );
}
