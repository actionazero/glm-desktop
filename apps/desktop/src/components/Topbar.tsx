import {
  CircleDot,
  Languages,
  Moon,
  PanelRight,
  Sparkles,
  Sun,
} from "lucide-react";
import type { ThemeName } from "@glm/shared";
import { useAppStore } from "../store/app";
import { translate } from "../i18n";

const THEME_ICON: Record<ThemeName, typeof Moon> = {
  dark: Moon,
  light: Sun,
  oled: CircleDot,
};

const THEME_KEY = {
  dark: "topbar.theme.dark",
  light: "topbar.theme.light",
  oled: "topbar.theme.oled",
} as const;

export function Topbar() {
  const theme = useAppStore((state) => state.theme);
  const cycleTheme = useAppStore((state) => state.cycleTheme);
  const locale = useAppStore((state) => state.locale);
  const toggleLocale = useAppStore((state) => state.toggleLocale);
  const panelOpen = useAppStore((state) => state.panelOpen);
  const togglePanel = useAppStore((state) => state.togglePanel);
  const t = (key: Parameters<typeof translate>[1]) => translate(locale, key);

  const ThemeIcon = THEME_ICON[theme];

  return (
    <header className="topbar">
      <div className="topbar-title">
        <h1>Nouveau chat</h1>
        <span className="topbar-badge">M0</span>
      </div>

      <div className="topbar-actions">
        <button
          type="button"
          className="model-pill"
          title={t("topbar.model")}
        >
          <Sparkles size={15} strokeWidth={1.5} />
          <span>qwen3:8b</span>
          <span className="pill-tag">{t("topbar.local")}</span>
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
    </header>
  );
}
