import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Palette } from "./Palette";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => false,
}));

const ACTIONS = [
  {
    id: "action:plan-preview",
    title: "Aperçu de plan de mission",
    subtitle: "Prévisualiser un plan de mission sans lancer d'agents",
    group: "actions",
    sessionId: null,
    messageId: null,
    target: "missions",
  },
  {
    id: "action:settings-plugins",
    title: "Réglages : Plugins",
    subtitle: "Ouvrir la gestion des plugins",
    group: "actions",
    sessionId: null,
    messageId: null,
    target: "settings:plugins",
  },
  {
    id: "action:settings-data",
    title: "Réglages : Données",
    subtitle: "Ouvrir sauvegardes, coffre et base de données",
    group: "actions",
    sessionId: null,
    messageId: null,
    target: "settings:data",
  },
  {
    id: "action:toggle-theme",
    title: "Basculer le thème",
    subtitle: "Parcourir les thèmes sombre, clair et OLED",
    group: "actions",
    sessionId: null,
    messageId: null,
    target: "theme",
  },
];

beforeEach(() => {
  Element.prototype.scrollIntoView = vi.fn();
  (window as unknown as { __glmE2E?: unknown }).__glmE2E = {
    paletteGroups: [{ kind: "actions", items: ACTIONS }],
  };
  useAppStore.setState({
    paletteOpen: true,
    view: "chat",
    settingsSection: "general",
    locale: "fr",
    interfaceMode: "advanced",
    theme: "dark",
  });
});

afterEach(() => {
  cleanup();
  delete (window as unknown as { __glmE2E?: unknown }).__glmE2E;
});

describe("Palette — actions rapides 2.36", () => {
  it("ouvre l'aperçu de plan, les réglages Plugins/Données et bascule le thème", async () => {
    const previewListener = vi.fn();
    window.addEventListener("glm:open-mission-plan-preview", previewListener);
    try {
      render(<Palette />);
      fireEvent.click(await screen.findByRole("option", { name: /Aperçu de plan de mission/ }));
      expect(useAppStore.getState().view).toBe("missions");
      await waitFor(() => expect(previewListener).toHaveBeenCalledTimes(1));

      act(() => useAppStore.setState({ paletteOpen: true }));
      const pluginsOption = await screen.findByRole("option", { name: /Réglages : Plugins/ });
      fireEvent.click(pluginsOption);
      await waitFor(() => expect(useAppStore.getState().view).toBe("settings"));
      expect(useAppStore.getState().settingsSection).toBe("plugins");

      act(() => useAppStore.setState({ paletteOpen: true }));
      fireEvent.click(await screen.findByRole("option", { name: /Réglages : Données/ }));
      await waitFor(() => expect(useAppStore.getState().settingsSection).toBe("data"));

      act(() => useAppStore.setState({ paletteOpen: true }));
      fireEvent.click(await screen.findByRole("option", { name: /Basculer le thème/ }));
      await waitFor(() => expect(useAppStore.getState().theme).toBe("light"));
    } finally {
      window.removeEventListener("glm:open-mission-plan-preview", previewListener);
    }
  });
});
