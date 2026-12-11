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
});
