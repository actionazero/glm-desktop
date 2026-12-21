import { beforeEach, describe, expect, it } from "vitest";
import { useAppStore } from "./app";

beforeEach(() => {
  useAppStore.setState({
    theme: "dark",
    locale: "fr",
    sidebarCollapsed: false,
    panelOpen: false,
    panelTab: "artifacts",
    doctorOpen: false,
    pendingComposerDraft: null,
    firstMissionGuideDismissed: false,
    interfaceMode: "advanced",
  });
});

describe("useAppStore", () => {
  it("cycle entre sombre, clair et OLED", () => {
    const { cycleTheme } = useAppStore.getState();
    cycleTheme();
    expect(useAppStore.getState().theme).toBe("light");
    cycleTheme();
    expect(useAppStore.getState().theme).toBe("oled");
    cycleTheme();
    expect(useAppStore.getState().theme).toBe("dark");
  });

  it("bascule la langue fr/en", () => {
    useAppStore.getState().toggleLocale();
    expect(useAppStore.getState().locale).toBe("en");
    useAppStore.getState().toggleLocale();
    expect(useAppStore.getState().locale).toBe("fr");
  });

  it("ouvre le panneau sur un onglet précis", () => {
    useAppStore.getState().togglePanel("fleet");
    const state = useAppStore.getState();
    expect(state.panelOpen).toBe(true);
    expect(state.panelTab).toBe("fleet");
  });

  it("replie la barre latérale", () => {
    useAppStore.getState().toggleSidebar();
    expect(useAppStore.getState().sidebarCollapsed).toBe(true);
  });

  it("met en file puis consomme un brouillon de composeur", () => {
    useAppStore.getState().queueComposerDraft("Prépare une mission");
    expect(useAppStore.getState().pendingComposerDraft).toBe("Prépare une mission");
    useAppStore.getState().clearPendingComposerDraft();
    expect(useAppStore.getState().pendingComposerDraft).toBeNull();
  });

  it("masque le guide de première mission", () => {
    useAppStore.getState().dismissFirstMissionGuide();
    expect(useAppStore.getState().firstMissionGuideDismissed).toBe(true);
  });

  it("bascule en mode Essentiel et ramène les vues étendues vers le chat", () => {
    useAppStore.setState({ view: "images" });
    useAppStore.getState().setInterfaceMode("essential");
    expect(useAppStore.getState().interfaceMode).toBe("essential");
    expect(useAppStore.getState().view).toBe("chat");
  });
});
