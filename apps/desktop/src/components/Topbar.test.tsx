import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Topbar } from "./Topbar";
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

function setWidth(width: number) {
  Object.defineProperty(window, "innerWidth", {
    value: width,
    configurable: true,
    writable: true,
  });
  window.dispatchEvent(new Event("resize"));
}

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    view: "chat",
    panelOpen: false,
    modelPickerOpen: false,
  });
  useChatStore.setState({
    sessions: [
      {
        id: "s1",
        title: "Conversation test",
        model: "modele-test",
        botId: "glm",
        createdAt: 1,
        updatedAt: 1,
      },
    ],
    activeSessionId: "s1",
    selectedModel: "modele-test",
    selectedProviderId: "ollama-local",
    providers: [
      {
        provider: {
          id: "ollama-local",
          name: "Ollama local",
          protocol: "ollama",
          baseUrl: "http://127.0.0.1:11434",
          enabled: true,
          isBuiltin: true,
          createdAt: 1,
          updatedAt: 1,
        },
        hasKey: false,
        keyHint: null,
        local: true,
      },
    ],
    exportSession: vi.fn(async () => null),
  });
  useWorkspaceStore.setState({ workingDir: "/home/azero/Work", recentDirs: [] });
  setWidth(1600);
});

afterEach(() => cleanup());

describe("Topbar — groupes responsive", () => {
  it("affiche tous les groupes avec séparateurs en mode large", async () => {
    const { container } = render(<Topbar />);
    const header = container.querySelector(".topbar") as HTMLElement;
    await waitFor(() => expect(header.dataset.mode).toBe("full"));
    expect(container.querySelectorAll(".topbar-group")).toHaveLength(6);
    expect(screen.getByLabelText("Exporter")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Exporter"));
    expect(screen.getByText("Exporter en Markdown")).toBeTruthy();
    expect(screen.queryByLabelText("Plus d'actions")).toBeNull();
  });

  it("replie l'apparence et la langue dans le menu ⋯ en mode compact", async () => {
    setWidth(650);
    const { container } = render(<Topbar />);
    const header = container.querySelector(".topbar") as HTMLElement;
    await waitFor(() => expect(header.dataset.mode).toBe("compact"));
    expect(screen.getByLabelText("Exporter")).toBeTruthy();
    const more = screen.getByLabelText("Plus d'actions");
    fireEvent.click(more);
    expect(screen.getByText("Changer de langue")).toBeTruthy();
    expect(screen.getByText("Recherche web")).toBeTruthy();
    expect(screen.queryByLabelText("Thème · Sombre")).toBeNull();
  });

  it("ne garde que le modèle iconique et le menu ⋯ en mode étroit", async () => {
    setWidth(500);
    const { container } = render(<Topbar />);
    const header = container.querySelector(".topbar") as HTMLElement;
    await waitFor(() => expect(header.dataset.mode).toBe("narrow"));
    expect(screen.queryByText("modele-test")).toBeNull();
    expect(screen.queryByLabelText("Exporter")).toBeNull();
    fireEvent.click(screen.getByLabelText("Plus d'actions"));
    expect(screen.getByText("Exporter en HTML")).toBeTruthy();
    expect(screen.getByText("Panneau latéral")).toBeTruthy();
  });
});
