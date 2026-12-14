import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { SetupStatus } from "@glm/shared";
import { SetupBanner } from "./SetupBanner";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

const pendingStatus: SetupStatus = {
  reconfigure: true,
  providerId: "unsloth-local",
  hasKey: true,
  providerReady: true,
  baseUrl: "http://127.0.0.1:8888/v1",
};

beforeEach(() => {
  useAppStore.setState({ locale: "fr", view: "chat", settingsSection: "general" });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "unsloth_setup_status") return pendingStatus;
    if (command === "test_provider") {
      return { ok: true, latencyMs: 12, models: 1, error: null };
    }
    return undefined;
  });
});

afterEach(() => cleanup());

describe("Bannière de reconfiguration Unsloth", () => {
  it("affiche la bannière et ouvre Réglages → Modèles & Providers", async () => {
    render(<SetupBanner />);
    expect(
      await screen.findByText("Connexion locale à reconfigurer (Unsloth Studio)"),
    ).toBeTruthy();
    fireEvent.click(screen.getByText("Ouvrir les réglages"));
    expect(useAppStore.getState().view).toBe("settings");
    expect(useAppStore.getState().settingsSection).toBe("providers");
  });

  it("efface le drapeau après un test réussi et affiche la confirmation", async () => {
    render(<SetupBanner />);
    await screen.findByText("Connexion locale à reconfigurer (Unsloth Studio)");
    fireEvent.click(screen.getByText("Tester la connexion"));
    expect(await screen.findByText("Connexion locale validée")).toBeTruthy();
    expect(screen.getByText(/1 modèle\(s\) disponible/)).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("test_provider", {
      providerId: "unsloth-local",
    });
  });

  it("garde la bannière et le message quand le test échoue", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "unsloth_setup_status") return pendingStatus;
      if (command === "test_provider") {
        return { ok: false, latencyMs: 0, models: 0, error: "studio injoignable" };
      }
      return undefined;
    });
    render(<SetupBanner />);
    await screen.findByText("Connexion locale à reconfigurer (Unsloth Studio)");
    fireEvent.click(screen.getByText("Tester la connexion"));
    await waitFor(() =>
      expect(screen.getByText("Échec : studio injoignable")).toBeTruthy(),
    );
    expect(
      screen.getByText("Connexion locale à reconfigurer (Unsloth Studio)"),
    ).toBeTruthy();
  });

  it("reste masquée quand le drapeau est absent", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "unsloth_setup_status") {
        return { ...pendingStatus, reconfigure: false };
      }
      return undefined;
    });
    render(<SetupBanner />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    expect(screen.queryByTestId("setup-banner")).toBeNull();
  });
});
