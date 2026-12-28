import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { SettingsDocuments } from "./SettingsDocuments";
import { SettingsContext } from "./context";
import { useAppStore } from "../../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => "/home/azero/Documents/notes"),
}));

const folder = {
  id: "folder-1",
  path: "/home/azero/Documents/notes",
  enabled: true,
  createdAt: 1,
  lastScanAt: 1_700_000_000_000,
  lastAdded: 2,
  lastUpdated: 1,
  lastRemoved: 0,
  lastFailed: 0,
  lastError: null,
};

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "documents_watch_list") return [folder];
    if (command === "documents_watch_scan") {
      return [
        {
          folderId: folder.id,
          path: folder.path,
          added: 2,
          updated: 1,
          removed: 0,
          failed: 0,
          skipped: 3,
          truncated: false,
          error: null,
        },
      ];
    }
    if (command === "documents_watch_set_enabled") return { ...folder, enabled: false };
    if (command === "documents_watch_remove") return undefined;
    return undefined;
  });
});

afterEach(() => cleanup());

describe("Réglages — dossiers surveillés", () => {
  it("liste les dossiers, lance un scan et affiche le résumé", async () => {
    const setNotice = vi.fn();
    const load = vi.fn(async () => undefined);
    render(
      <SettingsContext.Provider
        value={
          {
            locale: "fr",
            documentStats: null,
            providers: [],
            setView: vi.fn(),
            setNotice,
            load,
            t: (key: string, vars?: Record<string, string | number>) =>
              vars ? `${key}:${JSON.stringify(vars)}` : key,
            update: vi.fn(async () => undefined),
            get: (_key: string, fallback?: unknown) => fallback ?? "",
          } as never
        }
      >
        <SettingsDocuments />
      </SettingsContext.Provider>,
    );
    expect(await screen.findByText("notes")).toBeTruthy();
    expect(screen.getByText(/settings\.documents\.watchLastScan/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "settings.documents.watchScan" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("documents_watch_scan", { folderId: "folder-1" }),
    );
    await waitFor(() =>
      expect(setNotice).toHaveBeenCalledWith(
        expect.stringContaining("settings.documents.watchScanDone"),
      ),
    );
    expect(load).toHaveBeenCalled();
  });

  it("désactive et retire un dossier après confirmation", async () => {
    const setNotice = vi.fn();
    render(
      <SettingsContext.Provider
        value={
          {
            locale: "fr",
            documentStats: null,
            providers: [],
            setView: vi.fn(),
            setNotice,
            load: vi.fn(async () => undefined),
            t: (key: string) => key,
            update: vi.fn(async () => undefined),
            get: (_key: string, fallback?: unknown) => fallback ?? "",
          } as never
        }
      >
        <SettingsDocuments />
      </SettingsContext.Provider>,
    );
    const checkbox = await screen.findByRole("checkbox");
    fireEvent.click(checkbox);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("documents_watch_set_enabled", {
        folderId: "folder-1",
        enabled: false,
      }),
    );
    fireEvent.click(screen.getByRole("button", { name: "settings.documents.watchRemove" }));
    const confirm = await screen.findAllByRole("button", {
      name: "settings.documents.watchRemove",
    });
    fireEvent.click(confirm[confirm.length - 1]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("documents_watch_remove", { folderId: "folder-1" }),
    );
  });
});
