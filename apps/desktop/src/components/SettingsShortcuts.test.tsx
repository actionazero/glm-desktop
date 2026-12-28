import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { SettingsView } from "./SettingsView";
import { useAppStore } from "../store/app";
import { useShortcutsStore } from "../store/shortcuts";
import { DEFAULT_SHORTCUT_BINDINGS } from "../lib/shortcuts";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => []),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

beforeEach(() => {
  useAppStore.setState({ locale: "fr", settingsSection: "shortcuts" });
  useShortcutsStore.setState({ bindings: { ...DEFAULT_SHORTCUT_BINDINGS } });
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "get_settings") return {};
    return [];
  });
});

afterEach(() => cleanup());

describe("Réglages — Raccourcis", () => {
  it("liste les raccourcis globaux, terminal et nouvelles actions inclus", async () => {
    render(<SettingsView />);
    const table = await screen.findByRole("table");
    const expected = [
      ["Ctrl + ,", "Ouvrir les réglages"],
      ["Ctrl + K", "Ouvrir la palette Ctrl+K"],
      ["Ctrl + L", "Focus sur le composeur"],
      ["Ctrl + Shift + Entrée", "Reprendre une génération épuisée"],
      ["Ctrl + `", "Afficher/masquer le terminal"],
      ["Ctrl + Shift + P", "Choisir le modèle"],
      ["Ctrl + Shift + D", "Comparer deux modèles"],
      ["Ctrl + Shift + X", "Verrouiller l’application"],
      ["Ctrl + Shift + S", "Rechercher dans les conversations"],
    ];
    for (const [keys, action] of expected) {
      expect(within(table).getByText(keys)).toBeTruthy();
      expect(within(table).getByText(action)).toBeTruthy();
    }
  });

  it("remappe un raccourci, refuse les conflits et réinitialise", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "get_settings") return {};
      if (command === "set_setting") return null;
      void args;
      return [];
    });
    render(<SettingsView />);
    await screen.findByRole("table");
    fireEvent.click(screen.getByTestId("shortcut-edit-palette"));
    const capture = await screen.findByTestId("shortcut-capture");
    // Conflit avec le raccourci Compétences (Ctrl+Shift+K).
    fireEvent.keyDown(capture, { key: "k", ctrlKey: true, shiftKey: true });
    expect((await screen.findByTestId("shortcut-error")).textContent).toContain("déjà utilisé");
    fireEvent.keyDown(screen.getByTestId("shortcut-capture"), {
      key: "j",
      ctrlKey: true,
      shiftKey: true,
    });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "shortcuts.palette",
        value: "Mod+Shift+J",
      }),
    );
    const row = screen.getByTestId("shortcut-row-palette");
    expect(within(row).getByText("Ctrl + Shift + J")).toBeTruthy();
    fireEvent.click(screen.getByTestId("shortcut-reset-palette"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "shortcuts.palette",
        value: "",
      }),
    );
    expect(within(screen.getByTestId("shortcut-row-palette")).getByText("Ctrl + K")).toBeTruthy();
  });
});
