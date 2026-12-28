import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { StorageCenter } from "./StorageCenter";
import { SettingsContext } from "./context";
import { useAppStore } from "../../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

let entries = [
  { id: "database", label: "Base", bytes: 3_000_000, items: 1, purgeable: false },
  { id: "embeddingCache", label: "Cache", bytes: 2_000_000, items: 12, purgeable: true },
  { id: "codeIndex", label: "Code", bytes: 500_000, items: 40, purgeable: true },
];

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    if (command === "storage_report") {
      return {
        generatedAt: 1_700_000_000_000,
        dataDir: "/tmp/glm",
        totalBytes: entries.reduce((sum, entry) => sum + entry.bytes, 0),
        freeBytes: 50_000_000_000,
        entries,
      };
    }
    if (command === "storage_purge") {
      const kind = (args as { kind: string }).kind;
      if (kind === "embeddings") {
        entries = entries.map((entry) =>
          entry.id === "embeddingCache" ? { ...entry, bytes: 0, items: 0 } : entry,
        );
      }
      if (kind === "code_index") {
        entries = entries.map((entry) =>
          entry.id === "codeIndex" ? { ...entry, bytes: 0, items: 0 } : entry,
        );
      }
      return { kind, removedFiles: 0, removedRows: 12, freedBytes: 2_000_000 };
    }
    return undefined;
  });
});

afterEach(() => cleanup());

function renderCenter(onNotice = vi.fn()) {
  render(
    <SettingsContext.Provider value={{ locale: "fr", t: (key: string) => key } as never}>
      <StorageCenter onNotice={onNotice} />
    </SettingsContext.Provider>,
  );
  return onNotice;
}

describe("Centre de stockage", () => {
  it("affiche la répartition, purge un cache et copie le rapport", async () => {
    const writeText = vi.fn(async (_text: string) => undefined);
    Object.assign(navigator, { clipboard: { writeText } });
    const onNotice = renderCenter();
    expect(await screen.findByTestId("storage-list")).toBeTruthy();
    expect(screen.getByTestId("storage-entry-embeddingCache").textContent).toContain("2.0 Mo");
    fireEvent.click(screen.getByTestId("storage-purge-embeddingCache"));
    const confirm = await screen.findAllByRole("button", { name: "storage.purgeAction" });
    fireEvent.click(confirm[confirm.length - 1]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("storage_purge", { kind: "embeddings" }),
    );
    await waitFor(() =>
      expect(screen.getByTestId("storage-entry-embeddingCache").textContent).toContain("0 o"),
    );
    expect(onNotice).toHaveBeenCalledWith(expect.stringContaining("storage.purged"));
    fireEvent.click(screen.getByTestId("storage-copy"));
    await waitFor(() => expect(writeText).toHaveBeenCalled());
    expect(writeText.mock.calls[0]?.[0]).toContain("GLM Desktop");
  });

  it("nettoie les pièces jointes orphelines et l'historique local", async () => {
    const onNotice = renderCenter();
    await screen.findByTestId("storage-list");
    fireEvent.click(screen.getByTestId("storage-purge-orphans"));
    const confirm = await screen.findAllByRole("button", { name: "storage.purgeAction" });
    fireEvent.click(confirm[confirm.length - 1]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("storage_purge", { kind: "orphan_attachments" }),
    );
    fireEvent.click(screen.getByTestId("storage-clear-history"));
    expect(onNotice).toHaveBeenCalledWith("storage.historyCleared");
  });
});
