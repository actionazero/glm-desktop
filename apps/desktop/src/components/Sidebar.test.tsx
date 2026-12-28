import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { Sidebar } from "./Sidebar";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import type { Session } from "@glm/shared";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

function session(id: string, title: string, extra: Partial<Session> = {}): Session {
  const now = Date.now();
  return {
    id,
    title,
    model: "m",
    botId: "glm",
    createdAt: now,
    updatedAt: now,
    pinnedAt: null,
    archivedAt: null,
    ...extra,
  };
}

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    view: "chat",
    sidebarCollapsed: false,
    interfaceMode: "essential",
    galleryEnabled: false,
    pluginViews: [],
    doctorOpen: false,
    memoryOpen: false,
  });
  useChatStore.setState({
    sessions: [
      session("active", "Conversation active"),
      session("pinned", "Conversation épinglée", { pinnedAt: Date.now() }),
      session("archived", "Conversation archivée", { archivedAt: Date.now() }),
    ],
    activeSessionId: "active",
    sessionsError: null,
    bots: [],
    deleteSession: vi.fn(async () => undefined),
    setSessionPinned: async (id, pinned) => {
      const updated = await invoke<Session>("session_set_pinned", { sessionId: id, pinned });
      useChatStore.setState((state) => ({
        sessions: state.sessions.map((item) => (item.id === id ? updated : item)),
      }));
    },
    setSessionArchived: async (id, archived) => {
      const updated = await invoke<Session>("session_set_archived", { sessionId: id, archived });
      useChatStore.setState((state) => ({
        sessions: state.sessions.map((item) => (item.id === id ? updated : item)),
      }));
    },
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    const record = args as { sessionId: string; pinned?: boolean; archived?: boolean };
    const current = useChatStore.getState().sessions.find((item) => item.id === record.sessionId)!;
    if (command === "session_set_pinned") {
      return { ...current, pinnedAt: record.pinned ? Date.now() : null };
    }
    if (command === "session_set_archived") {
      return { ...current, archivedAt: record.archived ? Date.now() : null };
    }
    return null;
  });
});

afterEach(() => cleanup());

describe("Sidebar — épinglage et archivage", () => {
  it("sépare les conversations épinglées et masque les archivées par défaut", () => {
    render(<Sidebar />);
    const sessionsZone = document.querySelector(".sidebar-sessions") as HTMLElement;
    const pinnedSection = within(sessionsZone).getByText("Épinglées").closest("section")!;
    expect(within(pinnedSection).getByText("Conversation épinglée")).toBeTruthy();
    expect(within(sessionsZone).getByText("Conversation active")).toBeTruthy();
    expect(within(sessionsZone).queryByText("Conversation archivée")).toBeNull();
    expect(within(sessionsZone).getByRole("button", { name: /Archivées/ })).toBeTruthy();
  });

  it("affiche les archivées et permet de les désarchiver", async () => {
    render(<Sidebar />);
    fireEvent.click(screen.getByRole("button", { name: /Archivées/ }));
    expect(await screen.findByText("Conversation archivée")).toBeTruthy();
    expect(screen.queryByText("Conversation active")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Désarchiver la conversation" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("session_set_archived", {
        sessionId: "archived",
        archived: false,
      }),
    );
  });

  it("épingle une conversation active", async () => {
    render(<Sidebar />);
    const activeItem = screen.getByText("Conversation active").closest("li")!;
    fireEvent.click(within(activeItem).getByRole("button", { name: "Épingler la conversation" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("session_set_pinned", {
        sessionId: "active",
        pinned: true,
      }),
    );
    await waitFor(() => expect(screen.getByText("Épinglées")).toBeTruthy());
  });

  it("recherche aussi dans les conversations archivées", async () => {
    const search = vi.fn(async () => undefined);
    const { useMessageSearchStore } = await import("../store/search");
    useMessageSearchStore.setState({ search, results: [], loading: false, clear: vi.fn() });
    render(<Sidebar />);
    fireEvent.click(screen.getByRole("button", { name: "Rechercher" }));
    fireEvent.change(screen.getByPlaceholderText("Rechercher messages et conversations…"), {
      target: { value: "archivée" },
    });
    expect(await screen.findByText("Conversation archivée")).toBeTruthy();
  });
});
