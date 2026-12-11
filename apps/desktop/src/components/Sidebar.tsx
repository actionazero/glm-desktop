import {
  Bot,
  MessageSquarePlus,
  PanelLeftClose,
  PanelLeftOpen,
  Search,
  Settings,
  Stethoscope,
} from "lucide-react";
import { useAppStore } from "../store/app";
import { translate } from "../i18n";
import { DotAvatar } from "./DotAvatar";

export function Sidebar() {
  const collapsed = useAppStore((state) => state.sidebarCollapsed);
  const toggleSidebar = useAppStore((state) => state.toggleSidebar);
  const locale = useAppStore((state) => state.locale);
  const runtime = useAppStore((state) => state.runtime);
  const setDoctorOpen = useAppStore((state) => state.setDoctorOpen);
  const t = (key: Parameters<typeof translate>[1]) => translate(locale, key);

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
        <button type="button" className="new-chat-button" title={t("nav.newChat")}>
          <MessageSquarePlus size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.newChat")}</span>}
        </button>
        <button type="button" className="sidebar-action" title={t("nav.search")}>
          <Search size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.search")}</span>}
        </button>
      </nav>

      <div className="sidebar-sessions">
        {!collapsed && <h2 className="sidebar-heading">{t("sidebar.today")}</h2>}
        <p className="sidebar-empty">
          {collapsed ? "" : t("sidebar.empty")}
        </p>
      </div>

      <footer className="sidebar-footer">
        <button
          type="button"
          className="sidebar-action"
          title={t("nav.bots")}
        >
          <Bot size={18} strokeWidth={1.5} />
          {!collapsed && <span>{t("nav.bots")}</span>}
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
    </aside>
  );
}
