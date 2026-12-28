import { create } from "zustand";
import { persist } from "zustand/middleware";
import { immer } from "zustand/middleware/immer";
import type { AppInfo, Locale, PluginUiViewInfo, ThemeName, UpdateInfo } from "@glm/shared";
import type { Artifact } from "../lib/artifacts";

export type PanelTab = "artifacts" | "fleet" | "tasks" | "preview";
export type EffortLevel = "low" | "medium" | "max";
export type InterfaceMode = "essential" | "advanced";

/** Vues hors du cœur : masquées en mode Essentiel. */
export const EXTENDED_VIEWS: AppView[] = [
  "bots",
  "conversation",
  "connections",
  "automations",
  "images",
];

export function normalizeEffort(value: string | undefined): EffortLevel {
  return value === "low" || value === "max" ? value : "medium";
}
export type AppView =
  | "chat"
  | "bots"
  | "mcp"
  | "skills"
  | "connections"
  | "fleet"
  | "missions"
  | "documents"
  | "images"
  | "costs"
  | "studio"
  | "automations"
  | "conversation"
  | "settings";

interface AppState {
  theme: ThemeName;
  locale: Locale;
  sidebarCollapsed: boolean;
  panelOpen: boolean;
  panelTab: PanelTab;
  doctorOpen: boolean;
  appInfo: AppInfo | null;
  runtime: "tauri" | "browser";
  activeSessionId: string | null;
  view: AppView;
  settingsSection: string;
  memoryOpen: boolean;
  dotsMemoryOpen: boolean;
  webOpen: boolean;
  artifact: Artifact | null;
  enterToSend: boolean;
  autoRead: boolean;
  effort: EffortLevel;
  modelPickerOpen: boolean;
  paletteOpen: boolean;
  compareOpen: boolean;
  homeDashboard: boolean;
  pendingUpdate: UpdateInfo | null;
  pendingComposerDraft: string | null;
  firstMissionGuideDismissed: boolean;
  interfaceMode: InterfaceMode;
  /** Galerie réseaux sociaux : activée par le plugin optionnel `gallery`. */
  galleryEnabled: boolean;
  /** Vues UI fournies par les plugins chargés. */
  pluginViews: PluginUiViewInfo[];

  setTheme: (theme: ThemeName) => void;
  cycleTheme: () => void;
  setLocale: (locale: Locale) => void;
  toggleLocale: () => void;
  toggleSidebar: () => void;
  togglePanel: (tab?: PanelTab) => void;
  closePanel: () => void;
  setPanelTab: (tab: PanelTab) => void;
  setDoctorOpen: (open: boolean) => void;
  setAppInfo: (info: AppInfo | null) => void;
  setRuntime: (runtime: "tauri" | "browser") => void;
  setActiveSession: (id: string | null) => void;
  setView: (view: AppView) => void;
  setSettingsSection: (section: string) => void;
  setMemoryOpen: (open: boolean) => void;
  setDotsMemoryOpen: (open: boolean) => void;
  setWebOpen: (open: boolean) => void;
  setArtifact: (artifact: Artifact | null) => void;
  setPreferences: (preferences: { enterToSend?: boolean; autoRead?: boolean }) => void;
  setModelPickerOpen: (open: boolean) => void;
  setPaletteOpen: (open: boolean) => void;
  setCompareOpen: (open: boolean) => void;
  setHomeDashboard: (enabled: boolean) => void;
  setPendingUpdate: (info: UpdateInfo | null) => void;
  setEffort: (effort: EffortLevel) => void;
  queueComposerDraft: (draft: string) => void;
  clearPendingComposerDraft: () => void;
  dismissFirstMissionGuide: () => void;
  setInterfaceMode: (mode: InterfaceMode) => void;
  toggleInterfaceMode: () => void;
  setGalleryEnabled: (enabled: boolean) => void;
  setPluginViews: (views: PluginUiViewInfo[]) => void;
}

const THEME_ORDER: ThemeName[] = ["dark", "light", "oled"];

export const useAppStore = create<AppState>()(
  persist(
    immer((set) => ({
      theme: "dark",
      locale: "fr",
      sidebarCollapsed: false,
      panelOpen: false,
      panelTab: "artifacts",
      doctorOpen: false,
      appInfo: null,
      runtime: "browser",
      activeSessionId: null,
      view: "chat",
      settingsSection: "general",
      memoryOpen: false,
      dotsMemoryOpen: false,
      webOpen: false,
      artifact: null,
      enterToSend: true,
      autoRead: false,
      effort: "medium",
      modelPickerOpen: false,
      paletteOpen: false,
      compareOpen: false,
      homeDashboard: true,
      pendingUpdate: null,
      pendingComposerDraft: null,
      firstMissionGuideDismissed: false,
      interfaceMode: "advanced",
      galleryEnabled: true,
      pluginViews: [],

      setTheme: (theme) =>
        set((state) => {
          state.theme = theme;
        }),
      cycleTheme: () =>
        set((state) => {
          const index = THEME_ORDER.indexOf(state.theme);
          state.theme = THEME_ORDER[(index + 1) % THEME_ORDER.length];
        }),
      setLocale: (locale) =>
        set((state) => {
          state.locale = locale;
        }),
      toggleLocale: () =>
        set((state) => {
          state.locale = state.locale === "fr" ? "en" : "fr";
        }),
      toggleSidebar: () =>
        set((state) => {
          state.sidebarCollapsed = !state.sidebarCollapsed;
        }),
      togglePanel: (tab) =>
        set((state) => {
          if (tab && state.panelTab !== tab) {
            state.panelTab = tab;
            state.panelOpen = true;
            return;
          }
          state.panelOpen = !state.panelOpen;
        }),
      closePanel: () =>
        set((state) => {
          state.panelOpen = false;
        }),
      setPanelTab: (tab) =>
        set((state) => {
          state.panelTab = tab;
          state.panelOpen = true;
        }),
      setDoctorOpen: (open) =>
        set((state) => {
          state.doctorOpen = open;
        }),
      setAppInfo: (info) =>
        set((state) => {
          state.appInfo = info;
        }),
      setRuntime: (runtime) =>
        set((state) => {
          state.runtime = runtime;
        }),
      setActiveSession: (id) =>
        set((state) => {
          state.activeSessionId = id;
        }),
      setView: (view) =>
        set((state) => {
          state.view = view;
        }),
      setSettingsSection: (section) =>
        set((state) => {
          state.settingsSection = section;
        }),
      setMemoryOpen: (open) =>
        set((state) => {
          state.memoryOpen = open;
        }),
      setDotsMemoryOpen: (open) =>
        set((state) => {
          state.dotsMemoryOpen = open;
        }),
      setWebOpen: (open) =>
        set((state) => {
          state.webOpen = open;
        }),
      setArtifact: (artifact) =>
        set((state) => {
          state.artifact = artifact;
        }),
      setPreferences: (preferences) =>
        set((state) => {
          if (preferences.enterToSend !== undefined) {
            state.enterToSend = preferences.enterToSend;
          }
          if (preferences.autoRead !== undefined) {
            state.autoRead = preferences.autoRead;
          }
        }),
      setEffort: (effort) =>
        set((state) => {
          state.effort = effort;
        }),
      setModelPickerOpen: (open) =>
        set((state) => {
          state.modelPickerOpen = open;
        }),
      setPaletteOpen: (open) =>
        set((state) => {
          state.paletteOpen = open;
        }),
      setCompareOpen: (open) =>
        set((state) => {
          state.compareOpen = open;
        }),
      setHomeDashboard: (enabled) =>
        set((state) => {
          state.homeDashboard = enabled;
        }),
      setPendingUpdate: (info) =>
        set((state) => {
          state.pendingUpdate = info;
        }),
      queueComposerDraft: (draft) =>
        set((state) => {
          state.pendingComposerDraft = draft;
        }),
      clearPendingComposerDraft: () =>
        set((state) => {
          state.pendingComposerDraft = null;
        }),
      dismissFirstMissionGuide: () =>
        set((state) => {
          state.firstMissionGuideDismissed = true;
        }),
      setInterfaceMode: (mode) =>
        set((state) => {
          state.interfaceMode = mode;
          if (mode === "essential" && EXTENDED_VIEWS.includes(state.view)) {
            state.view = "chat";
          }
        }),
      toggleInterfaceMode: () =>
        set((state) => {
          const next: InterfaceMode = state.interfaceMode === "advanced" ? "essential" : "advanced";
          state.interfaceMode = next;
          if (next === "essential" && EXTENDED_VIEWS.includes(state.view)) {
            state.view = "chat";
          }
        }),
      setGalleryEnabled: (enabled) =>
        set((state) => {
          state.galleryEnabled = enabled;
          if (!enabled && state.view === "images") {
            state.view = "chat";
          }
          if (!enabled && state.settingsSection === "images") {
            state.settingsSection = "general";
          }
        }),
      setPluginViews: (views) =>
        set((state) => {
          state.pluginViews = views;
          const hasGallery = views.some((view) => view.id === "images");
          if (views.length > 0) {
            state.galleryEnabled = hasGallery;
            if (!hasGallery && state.view === "images") state.view = "chat";
            if (!hasGallery && state.settingsSection === "images") {
              state.settingsSection = "general";
            }
          }
        }),
    })),
    {
      name: "glm-desktop/preferences",
      version: 1,
      partialize: (state) => ({
        theme: state.theme,
        locale: state.locale,
        sidebarCollapsed: state.sidebarCollapsed,
        firstMissionGuideDismissed: state.firstMissionGuideDismissed,
        interfaceMode: state.interfaceMode,
      }),
    },
  ),
);
