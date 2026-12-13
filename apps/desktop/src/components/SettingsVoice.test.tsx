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
  useAppStore.setState({ locale: "fr", settingsSection: "voice" });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    switch (command) {
      case "voice_status":
        return {
          stt: "/usr/bin/superwhisper",
          tts: null,
          recorder: "/usr/bin/pw-record",
          sttReady: true,
          ttsReady: false,
        };
      case "get_settings":
        return {};
      case "set_setting":
        return undefined;
      default:
        return [];
    }
  });
});

afterEach(() => cleanup());

describe("Réglages — Voix Superwhisper", () => {
  it("affiche Superwhisper prêt et permet de le choisir", async () => {
    render(<SettingsView />);
    expect(await screen.findByText("STT : superwhisper")).toBeTruthy();
    const select = screen.getByDisplayValue(
      "Automatique (Superwhisper si disponible)",
    );
    fireEvent.change(select, { target: { value: "superwhisper" } });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "voice.sttProvider",
        value: "superwhisper",
      }),
    );
    expect(screen.getByText("Superwhisper (Omarchy)", { selector: "option" })).toBeTruthy();
  });
});
