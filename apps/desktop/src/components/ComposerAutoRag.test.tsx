import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { Composer } from "./Composer";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useWorkspaceStore } from "../store/workspace";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    runtime: "tauri",
    enterToSend: true,
    effort: "medium",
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
  vi.mocked(invoke).mockReset();
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("Composer — icône rapide auto-RAG", () => {
  it("reflète le réglage et bascule documents.autoRag", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "get_settings") return { "documents.autoRag": "true" };
      if (command === "list_skills") return [];
      return undefined;
    });
    render(<Composer />);
    const button = await screen.findByRole("button", {
      name: "Auto-RAG activé (documents)",
    });
    expect(button.getAttribute("aria-pressed")).toBe("true");
    expect(button.classList.contains("is-active")).toBe(true);
    fireEvent.click(button);
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("set_setting", {
        key: "documents.autoRag",
        value: "false",
      }),
    );
    expect(
      screen.getByRole("button", { name: "Auto-RAG désactivé" }).getAttribute("aria-pressed"),
    ).toBe("false");
  });

  it("est désactivé par défaut et active le réglage au clic", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "get_settings") return {};
      if (command === "list_skills") return [];
      return undefined;
    });
    render(<Composer />);
    const button = await screen.findByRole("button", { name: "Auto-RAG désactivé" });
    expect(button.getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(button);
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("set_setting", {
        key: "documents.autoRag",
        value: "true",
      }),
    );
  });
});
