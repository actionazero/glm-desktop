import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { UserMemory } from "@glm/shared";
import { UserMemoryPanel } from "./UserMemoryPanel";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

function memory(overrides: Partial<UserMemory> = {}): UserMemory {
  return {
    id: "mem-1",
    content: "Je préfère les réponses en français.",
    category: "preference",
    importance: 4,
    pinned: false,
    source: "manual",
    createdAt: 1_700_000_000_000,
    updatedAt: 1_700_000_000_000,
    lastUsedAt: null,
    ...overrides,
  };
}

let items: UserMemory[] = [];

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  items = [memory()];
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "user_memory_list":
        return items;
      case "user_memory_upsert": {
        const input = args as {
          content: string;
          category: UserMemory["category"];
          importance: number;
        };
        const created = memory({
          id: `mem-${items.length + 1}`,
          content: input.content,
          category: input.category,
          importance: input.importance,
        });
        items = [created, ...items];
        return created;
      }
      case "user_memory_toggle_pin": {
        const input = args as { memoryId: string };
        items = items.map((item) =>
          item.id === input.memoryId ? { ...item, pinned: !item.pinned } : item,
        );
        return items.find((item) => item.id === input.memoryId)?.pinned ?? false;
      }
      case "user_memory_delete": {
        const input = args as { memoryId: string };
        items = items.filter((item) => item.id !== input.memoryId);
        return undefined;
      }
      case "user_memory_clear":
        items = [];
        return 1;
      default:
        throw new Error(`commande inattendue : ${command}`);
    }
  });
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("UserMemoryPanel", () => {
  it("affiche l'état vide quand aucun souvenir n'existe", async () => {
    items = [];
    render(<UserMemoryPanel open onClose={() => undefined} />);
    await waitFor(() =>
      expect(screen.getByText("Aucun souvenir pour l'instant. Ajoutez-en un ou discutez pour en extraire.")).toBeTruthy(),
    );
    expect(screen.getByText("0 souvenir(s)")).toBeTruthy();
  });

  it("liste les souvenirs et permet de les épingler", async () => {
    render(<UserMemoryPanel open onClose={() => undefined} />);
    await waitFor(() =>
      expect(screen.getByText("Je préfère les réponses en français.")).toBeTruthy(),
    );
    const pin = screen.getByLabelText("Épingler");
    fireEvent.click(pin);
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("user_memory_toggle_pin", {
        memoryId: "mem-1",
      }),
    );
  });

  it("ajoute un souvenir manuel", async () => {
    render(<UserMemoryPanel open onClose={() => undefined} />);
    const field = screen.getByPlaceholderText(
      "Ex. Je préfère les réponses courtes et concrètes.",
    );
    fireEvent.change(field, { target: { value: "Mon projet s'appelle Aurora." } });
    fireEvent.click(screen.getByRole("button", { name: /Mémoriser/ }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith(
        "user_memory_upsert",
        expect.objectContaining({
          content: "Mon projet s'appelle Aurora.",
          source: "manual",
        }),
      ),
    );
  });

  it("modifie un souvenir en ligne", async () => {
    render(<UserMemoryPanel open onClose={() => undefined} />);
    await waitFor(() =>
      expect(screen.getByText("Je préfère les réponses en français.")).toBeTruthy(),
    );
    fireEvent.click(screen.getByLabelText("Modifier"));
    const editor = screen.getByDisplayValue(
      "Je préfère les réponses en français.",
    );
    fireEvent.change(editor, { target: { value: "Je préfère les réponses courtes." } });
    fireEvent.click(screen.getByRole("button", { name: /Enregistrer/ }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith(
        "user_memory_upsert",
        expect.objectContaining({ content: "Je préfère les réponses courtes." }),
      ),
    );
  });

  it("supprime un souvenir après confirmation", async () => {
    render(<UserMemoryPanel open onClose={() => undefined} />);
    await waitFor(() =>
      expect(screen.getByText("Je préfère les réponses en français.")).toBeTruthy(),
    );
    fireEvent.click(screen.getByLabelText("Effacer"));
    const dialog = await screen.findByRole("alertdialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Effacer" }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("user_memory_delete", {
        memoryId: "mem-1",
      }),
    );
  });

  it("vide toute la mémoire après confirmation", async () => {
    render(<UserMemoryPanel open onClose={() => undefined} />);
    await waitFor(() =>
      expect(screen.getByText("Je préfère les réponses en français.")).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole("button", { name: "Vider la mémoire" }));
    const dialog = await screen.findByRole("alertdialog");
    fireEvent.click(
      within(dialog).getByRole("button", { name: "Vider la mémoire" }),
    );
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("user_memory_clear"),
    );
  });
});
