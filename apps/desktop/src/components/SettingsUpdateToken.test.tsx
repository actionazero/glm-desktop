import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { SettingsView } from "./SettingsView";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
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
  useAppStore.setState({
    locale: "fr",
    settingsSection: "updates",
    appInfo: { version: "1.16.1" } as never,
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    switch (command) {
      case "update_token_status":
        return { present: true, hint: "ghp…1234" };
      case "set_update_token":
        return { present: true, hint: "git…4567" };
      case "get_settings":
        return { "update.auto": "true" };
      default:
        return [];
    }
  });
});

afterEach(() => cleanup());

describe("Réglages — jeton GitHub privé", () => {
  it("affiche le jeton mémorisé et permet de le remplacer", async () => {
    render(<SettingsView />);
    expect(await screen.findByText("Jeton GitHub (dépôt privé)")).toBeTruthy();
    expect(await screen.findByText("Jeton enregistré (ghp…1234).")).toBeTruthy();
    const input = screen.getByPlaceholderText("github_pat_…");
    fireEvent.change(input, { target: { value: "github_pat_nouveau" } });
    fireEvent.click(screen.getByText("Enregistrer le jeton"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_update_token", {
        token: "github_pat_nouveau",
      }),
    );
  });
});
