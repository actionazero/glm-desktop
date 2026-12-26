import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { SettingsView } from "./SettingsView";
import { useAppStore } from "../store/app";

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
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "get_settings") return {};
    return [];
  });
});

afterEach(() => cleanup());

describe("Réglages — Raccourcis", () => {
  it("liste tous les raccourcis globaux, terminal inclus", async () => {
    render(<SettingsView />);
    const expected = [
      ["Ctrl + ,", "Réglages"],
      ["Ctrl + L", "Composer"],
      ["Ctrl + Shift + Entrée", "Continuer l'exécution (Réinitialiser le budget)"],
      ["Ctrl + `", "Terminal"],
      ["Ctrl + Shift + P", "Modèle"],
      ["Ctrl + B", "Botothèque"],
      ["Ctrl + M", "Mémoire"],
      ["Ctrl + Shift + M", "MCP"],
      ["Ctrl + Shift + K", "Compétences"],
      ["Ctrl + Shift + W", "Recherche web"],
      ["Ctrl + Shift + C", "Connexions"],
      ["Ctrl + Shift + F", "Flotte"],
      ["Ctrl + Shift + T", "Tâches"],
      ["Ctrl + Shift + U", "Aperçu"],
      ["Ctrl + Shift + N", "Nouvelle conversation (ou mission en Flotte)"],
      ["Ctrl + Shift + S", "Rechercher"],
      ["Entrée / Maj + Entrée", "Envoyer / nouvelle ligne"],
    ];
    const table = await screen.findByRole("table");
    for (const [keys, action] of expected) {
      expect(within(table).getByText(keys)).toBeTruthy();
      expect(within(table).getByText(action)).toBeTruthy();
    }
  });
});
