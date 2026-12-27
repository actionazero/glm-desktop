import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { SettingsPrivacy } from "./SettingsPrivacy";
import { SettingsContext } from "./context";
import { useAppStore } from "../../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

const counts = {
  sessions: 2,
  messages: 5,
  auditEvents: 3,
  webhookDeliveries: 1,
  missionRequests: 4,
  images: 2,
};

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "retention_preview") return counts;
    if (command === "retention_purge") return counts;
    if (command === "approvals_list") return { approvals: [], tools: [] };
    return undefined;
  });
});

afterEach(() => cleanup());

describe("Réglages — rétention des données", () => {
  it("configure les durées, affiche l'aperçu et purge après confirmation", async () => {
    const update = vi.fn(async () => undefined);
    const refresh = vi.fn(async () => undefined);
    const setNotice = vi.fn();
    render(
      <SettingsContext.Provider
        value={
          {
            locale: "fr",
            stats: { dataDir: "/tmp/glm" },
            providers: [],
            approvals: { approvals: [], tools: [] },
            setNotice,
            t: (key: string) => key,
            refresh,
            update,
            get: (_key: string, fallback?: unknown) => fallback ?? "",
            refreshApprovals: vi.fn(async () => undefined),
          } as never
        }
      >
        <SettingsPrivacy />
      </SettingsContext.Provider>,
    );
    const preview = await screen.findByTestId("retention-preview");
    await waitFor(() =>
      expect(preview.textContent).toContain("settings.privacy.retention.preview"),
    );
    fireEvent.change(screen.getByTestId("retention-sessions"), { target: { value: "30" } });
    await waitFor(() =>
      expect(update).toHaveBeenCalledWith("privacy.retention.sessionsDays", "30"),
    );
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("retention_preview", {
        policy: {
          sessionsDays: 30,
          auditDays: 0,
          webhookDays: 0,
          requestsDays: 0,
          imagesDays: 0,
        },
      }),
    );
    fireEvent.click(screen.getByTestId("retention-purge"));
    const purgeButtons = screen.getAllByRole("button", {
      name: "settings.privacy.retention.purge",
    });
    fireEvent.click(purgeButtons[purgeButtons.length - 1]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("retention_purge", {
        policy: {
          sessionsDays: 30,
          auditDays: 0,
          webhookDays: 0,
          requestsDays: 0,
          imagesDays: 0,
        },
      }),
    );
    expect(setNotice).toHaveBeenCalledWith("settings.privacy.retention.purged");
    expect(refresh).toHaveBeenCalled();
  });
});
