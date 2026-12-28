import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { AppLockSettings } from "./AppLockSettings";
import { SettingsContext } from "./context";
import { useLockStore } from "../../store/lock";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

beforeEach(() => {
  useLockStore.setState({
    status: null,
    locked: false,
    ready: true,
    busy: false,
    error: null,
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    if (command === "app_lock_status") {
      const enabled = (args as { enabled?: boolean } | undefined)?.enabled ?? false;
      return { enabled, configured: enabled, idleMinutes: 15 };
    }
    if (command === "app_lock_enable") {
      return {
        enabled: true,
        configured: true,
        idleMinutes: (args as { idleMinutes: number }).idleMinutes,
      };
    }
    if (command === "app_lock_disable") {
      return { enabled: false, configured: false, idleMinutes: 15 };
    }
    return undefined;
  });
});

afterEach(() => cleanup());

function renderSettings(setNotice = vi.fn()) {
  render(
    <SettingsContext.Provider
      value={
        {
          t: (key: string) => key,
          setNotice,
        } as never
      }
    >
      <AppLockSettings />
    </SettingsContext.Provider>,
  );
  return setNotice;
}

describe("Réglages — verrouillage de l'application", () => {
  it("active puis désactive le verrouillage avec la phrase secrète", async () => {
    const setNotice = renderSettings();
    const passphrase = await screen.findByTestId("app-lock-passphrase");
    fireEvent.change(passphrase, { target: { value: "phrase-solide" } });
    fireEvent.change(screen.getByTestId("app-lock-confirm"), {
      target: { value: "phrase-solide" },
    });
    fireEvent.change(screen.getByTestId("app-lock-idle"), { target: { value: "30" } });
    fireEvent.click(screen.getByTestId("app-lock-enable"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("app_lock_enable", {
        passphrase: "phrase-solide",
        idleMinutes: 30,
      }),
    );
    expect(await screen.findByText(/settings\.privacy\.lock\.active/)).toBeTruthy();
    expect(setNotice).toHaveBeenCalledWith("settings.privacy.lock.enabled");
    fireEvent.change(screen.getByTestId("app-lock-current"), {
      target: { value: "phrase-solide" },
    });
    fireEvent.click(screen.getByTestId("app-lock-disable"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("app_lock_disable", { passphrase: "phrase-solide" }),
    );
    expect(await screen.findByTestId("app-lock-enable")).toBeTruthy();
  });

  it("refuse une phrase trop courte", async () => {
    renderSettings();
    fireEvent.change(await screen.findByTestId("app-lock-passphrase"), {
      target: { value: "court" },
    });
    fireEvent.change(screen.getByTestId("app-lock-confirm"), { target: { value: "court" } });
    fireEvent.click(screen.getByTestId("app-lock-enable"));
    expect(await screen.findByText("settings.privacy.lock.tooShort")).toBeTruthy();
    expect(invoke).not.toHaveBeenCalledWith("app_lock_enable", expect.anything());
  });
});
