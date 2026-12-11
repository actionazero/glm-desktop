import { create } from "zustand";
import { persist } from "zustand/middleware";
import { immer } from "zustand/middleware/immer";
import type { AppInfo, Locale, ThemeName } from "@glm/shared";
import type { Artifact } from "../lib/artifacts";

export type PanelTab = "artifacts" | "fleet";
export type AppView = "chat" | "bots" | "mcp" | "skills" | "fleet";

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
  memoryOpen: boolean;
  webOpen: boolean;
  artifact: Artifact | null;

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
  setMemoryOpen: (open: boolean) => void;
  setWebOpen: (open: boolean) => void;
  setArtifact: (artifact: Artifact | null) => void;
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
      memoryOpen: false,
      webOpen: false,
      artifact: null,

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
      setMemoryOpen: (open) =>
        set((state) => {
          state.memoryOpen = open;
        }),
      setWebOpen: (open) =>
        set((state) => {
          state.webOpen = open;
        }),
      setArtifact: (artifact) =>
        set((state) => {
          state.artifact = artifact;
        }),
    })),
    {
      name: "glm-desktop/preferences",
      version: 1,
      partialize: (state) => ({
        theme: state.theme,
        locale: state.locale,
        sidebarCollapsed: state.sidebarCollapsed,
      }),
    },
  ),
);
