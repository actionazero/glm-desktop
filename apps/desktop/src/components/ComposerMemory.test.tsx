import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { UserMemory } from "@glm/shared";
import { Composer } from "./Composer";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useWorkspaceStore } from "../store/workspace";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

function memory(id: string, content: string): UserMemory {
  return {
    id,
    content,
    category: "fact",
    importance: 3,
    pinned: false,
    source: "auto",
    createdAt: 1,
    updatedAt: 1,
    lastUsedAt: null,
  };
}

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    runtime: "tauri",
    enterToSend: true,
    effort: "medium",
    memoryOpen: false,
  });
  useChatStore.setState({
    status: "idle",
    selectedModel: "qwen",
    models: [],
    modelsError: null,
    attachments: [],
    bots: [],
    voice: null,
    budget: null,
    checkpoint: null,
    injectedMemories: [],
  });
  useWorkspaceStore.setState({ workingDir: "/home/azero/Work" });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("Composer — bouton souvenirs injectés", () => {
  it("remplace les puces par un bouton compact avec compteur et ouvre la mémoire", () => {
    useChatStore.setState({
      injectedMemories: [
        memory("m1", "Préfère les réponses courtes"),
        memory("m2", "Travaille sur GLM Desktop"),
      ],
    });
    const { container } = render(<Composer />);

    expect(container.querySelector(".composer-memories")).toBeNull();
    expect(container.querySelector(".injected-memory-chip")).toBeNull();
    expect(screen.queryByText("Préfère les réponses courtes")).toBeNull();

    const button = screen.getByRole("button", {
      name: "Souvenirs utilisés : 2 — ouvrir",
    });
    expect(button.classList.contains("composer-memory-button")).toBe(true);
    expect(button.classList.contains("is-active")).toBe(true);
    expect(button.querySelector(".composer-memory-count")?.textContent).toBe("2");
    expect(button.getAttribute("title")).toContain("Préfère les réponses courtes");

    fireEvent.click(button);
    expect(useAppStore.getState().memoryOpen).toBe(true);
  });

  it("reste disponible sans souvenir injecté", () => {
    render(<Composer />);
    const button = screen.getByRole("button", { name: "Ouvrir les souvenirs" });
    expect(button.classList.contains("is-active")).toBe(false);
    expect(button.querySelector(".composer-memory-count")).toBeNull();
    fireEvent.click(button);
    expect(useAppStore.getState().memoryOpen).toBe(true);
  });
});
