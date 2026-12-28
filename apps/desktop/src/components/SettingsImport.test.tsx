import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { SettingsImport } from "./SettingsImport";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
  convertFileSrc: (path: string) => path,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => "/tmp/conversations.json"),
  save: vi.fn(async () => null),
}));

function preview(newCount: number) {
  const items = [
    {
      title: "Voyage à Kyoto",
      source: "chatgpt",
      sourceId: "conv-1",
      messageCount: 4,
      createdAt: 1714550400000,
      updatedAt: 1714554000000,
      duplicate: false,
      excerpt: "Deux jours à Kyoto ?",
    },
    {
      title: "Résumé de réunion",
      source: "chatgpt",
      sourceId: "conv-2",
      messageCount: 2,
      createdAt: 1714550400001,
      updatedAt: 1714554000001,
      duplicate: true,
      excerpt: "Résume ceci.",
    },
  ];
  return {
    file: "/tmp/conversations.json",
    format: "chatgpt",
    items,
    total: 2,
    duplicates: 2 - newCount,
    newCount,
  };
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  vi.mocked(invoke).mockReset();
  vi.mocked(open).mockResolvedValue("/tmp/conversations.json");
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    switch (command) {
      case "conversations_preview":
        return preview(1);
      case "conversations_import":
        return {
          imported: 1,
          skipped: 1,
          messages: 4,
          source: "chatgpt",
          sessions: ["s1"],
          items: preview(1).items,
        };
      default:
        return undefined;
    }
  });
});

afterEach(() => cleanup());

describe("Réglages — import de conversations", () => {
  it("affiche l'aperçu, confirme puis importe", async () => {
    const notice = vi.fn();
    render(<SettingsImport onNotice={notice} />);
    fireEvent.click(screen.getByRole("button", { name: /Choisir un fichier/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("conversations_preview", {
        path: "/tmp/conversations.json",
        format: null,
      }),
    );
    expect(await screen.findByText(/2 conversation\(s\).*chatgpt.*1 doublon/)).toBeTruthy();
    expect(screen.getByText("Voyage à Kyoto")).toBeTruthy();
    expect(screen.getByText("déjà importée")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Importer" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(within(dialog).getByText(/1 nouvelle\(s\) conversation\(s\)/)).toBeTruthy();
    fireEvent.click(within(dialog).getByRole("button", { name: "Importer" }));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("conversations_import", {
        path: "/tmp/conversations.json",
        format: null,
      }),
    );
    await waitFor(() =>
      expect(notice).toHaveBeenCalledWith(
        "1 conversation(s) importée(s), 1 ignorée(s), 4 message(s).",
      ),
    );
  });

  it("transmet le format choisi et bloque l'import sans nouveauté", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "conversations_preview") {
        const input = args as { format: string | null };
        expect(input.format).toBe("claude");
        return { ...preview(0), format: "claude" };
      }
      return undefined;
    });
    render(<SettingsImport onNotice={vi.fn()} />);
    fireEvent.change(screen.getByRole("combobox"), { target: { value: "claude" } });
    fireEvent.click(screen.getByRole("button", { name: /Choisir un fichier/ }));
    expect(await screen.findByText(/Toutes ces conversations sont déjà présentes/)).toBeTruthy();
    expect((screen.getByRole("button", { name: "Importer" }) as HTMLButtonElement).disabled).toBe(
      true,
    );
  });

  it("affiche une erreur si l'aperçu échoue", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "conversations_preview") {
        throw new Error("JSON invalide");
      }
      return undefined;
    });
    render(<SettingsImport onNotice={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: /Choisir un fichier/ }));
    expect(await screen.findByRole("alert")).toHaveProperty(
      "textContent",
      expect.stringContaining("JSON invalide"),
    );
  });
  it("prévisualise et importe une archive complète .zip avec gestion des doublons", async () => {
    vi.mocked(open).mockResolvedValueOnce("/tmp/archive.zip");
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "conversation_archive_preview") {
        return {
          file: "/tmp/archive.zip",
          format: "archive v1",
          title: "Archive de test",
          sourceId: "sess-1",
          messageCount: 3,
          attachmentCount: 2,
          toolCallCount: 1,
          duplicate: true,
          createdAt: 1,
          updatedAt: 2,
          excerpt: "Bonjour",
        };
      }
      if (command === "conversation_archive_import") {
        expect(args).toEqual({ path: "/tmp/archive.zip", allowDuplicate: true });
        return {
          imported: true,
          skipped: false,
          sessionId: "new-session",
          messages: 3,
          attachments: 2,
          toolCalls: 1,
        };
      }
      return undefined;
    });
    const notice = vi.fn();
    render(<SettingsImport onNotice={notice} />);
    fireEvent.click(screen.getByRole("button", { name: /Choisir un fichier/ }));
    expect(await screen.findByTestId("archive-preview")).toBeTruthy();
    expect(screen.getByText("Archive de test")).toBeTruthy();
    expect(screen.getByTestId("archive-allow-duplicate")).toBeTruthy();
    fireEvent.click(screen.getByTestId("archive-allow-duplicate"));
    fireEvent.click(screen.getByRole("button", { name: "Importer" }));
    const dialog = await screen.findByRole("alertdialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Importer" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("conversation_archive_import", {
        path: "/tmp/archive.zip",
        allowDuplicate: true,
      }),
    );
    await waitFor(() =>
      expect(notice).toHaveBeenCalledWith(
        "Archive importée : 3 message(s), 2 pièce(s) jointe(s), 1 appel(s) d’outil(s).",
      ),
    );
  });
});
