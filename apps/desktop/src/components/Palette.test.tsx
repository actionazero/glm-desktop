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
  {
    id: "action:toggle-interface-mode",
    title: "Basculer le mode Essentiel / Avancé",
    subtitle: "Passer de l'interface allégée à l'interface complète",
    group: "actions",
    sessionId: null,
    messageId: null,
    target: "interface-mode",
  },
  {
    id: "action:settings-voice",
    title: "Réglages : Voix",
    subtitle: "Ouvrir les réglages voix, dictée et synthèse Piper",
    group: "actions",
    sessionId: null,
    messageId: null,
    target: "settings:voice",
  },
  {
    id: "action:toggle-locale",
    title: "Basculer la langue (FR / EN)",
    subtitle: "Passer l'interface et l'assistant en français ou anglais",
    group: "actions",
    sessionId: null,
    messageId: null,
    target: "locale",
  },
  {
    id: "action:mission-requests",
    title: "File headless : 0 en file, 0 en échec",
    subtitle: "Ouvrir le panneau Demandes API dans Missions",
    group: "actions",
    sessionId: null,
    messageId: null,
    target: "missions-requests",
  },
  {
    id: "action:clear-documents-history",
    title: "Effacer l'historique des recherches Documents",
    subtitle: "Supprimer les recherches récentes de documents stockées localement",
    group: "actions",
    sessionId: null,
    messageId: null,
    target: "clear-documents-history",
  },
];

beforeEach(() => {
  window.localStorage.clear();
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

describe("Palette — actions rapides", () => {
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

      act(() => useAppStore.setState({ paletteOpen: true }));
      fireEvent.click(await screen.findByRole("option", { name: /Basculer le mode Essentiel/ }));
      await waitFor(() => expect(useAppStore.getState().interfaceMode).toBe("essential"));
      act(() => useAppStore.setState({ paletteOpen: true }));
      fireEvent.click(await screen.findByRole("option", { name: /Basculer la langue/ }));
      await waitFor(() => expect(useAppStore.getState().locale).toBe("en"));

      act(() => useAppStore.setState({ paletteOpen: true, locale: "fr" }));
      fireEvent.click(await screen.findByRole("option", { name: /Réglages : Voix/ }));
      await waitFor(() => expect(useAppStore.getState().view).toBe("settings"));
      expect(useAppStore.getState().settingsSection).toBe("voice");
    } finally {
      window.removeEventListener("glm:open-mission-plan-preview", previewListener);
    }
  });

  it("épingle un favori, filtre les favoris et affiche la section Récents", async () => {
    render(<Palette />);
    fireEvent.click(await screen.findByRole("option", { name: /Basculer le thème/ }));
    await waitFor(() => expect(useAppStore.getState().theme).toBe("light"));

    act(() => useAppStore.setState({ paletteOpen: true }));
    await waitFor(() =>
      expect(document.querySelector('.palette-group[data-group="recent"]')).toBeTruthy(),
    );
    expect(document.querySelector('.palette-group[data-group="recent"]')?.textContent).toContain(
      "Basculer le thème",
    );

    fireEvent.click(await screen.findByTestId("palette-favorite-action:settings-plugins"));
    expect(useAppStore.getState().paletteOpen).toBe(true);
    expect(window.localStorage.getItem("glm-palette-favorites")).toContain(
      "action:settings-plugins",
    );
    fireEvent.click(screen.getByTestId("palette-favorites-filter"));
    const favoriteOption = await screen.findByRole("option", { name: /Réglages : Plugins/ });
    expect(favoriteOption).toBeTruthy();
    expect(screen.queryByRole("option", { name: /Aperçu de plan de mission/ })).toBeNull();
    fireEvent.click(favoriteOption);
    await waitFor(() => expect(useAppStore.getState().view).toBe("settings"));
    expect(useAppStore.getState().settingsSection).toBe("plugins");
  });

  it("déclenche les actions directes file headless et effacement de l'historique", async () => {
    window.localStorage.setItem("glm-documents-search-history", JSON.stringify(["marsupial"]));
    const requestsListener = vi.fn();
    const historyListener = vi.fn();
    window.addEventListener("glm:open-mission-requests", requestsListener);
    window.addEventListener("glm:documents-history-cleared", historyListener);
    try {
      render(<Palette />);
      fireEvent.click(await screen.findByRole("option", { name: /File headless/ }));
      await waitFor(() => expect(useAppStore.getState().view).toBe("missions"));
      await waitFor(() => expect(requestsListener).toHaveBeenCalledTimes(1));

      act(() => useAppStore.setState({ paletteOpen: true }));
      fireEvent.click(
        await screen.findByRole("option", { name: /Effacer l'historique des recherches/ }),
      );
      expect(window.localStorage.getItem("glm-documents-search-history")).toBeNull();
      expect(historyListener).toHaveBeenCalledTimes(1);
    } finally {
      window.removeEventListener("glm:open-mission-requests", requestsListener);
      window.removeEventListener("glm:documents-history-cleared", historyListener);
    }
  });
});
