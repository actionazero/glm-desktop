import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ConnectionView } from "@glm/shared";
import { ConnectionsView } from "./ConnectionsView";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

function connection(overrides: Partial<ConnectionView> = {}): ConnectionView {
  return {
    id: "telegram",
    label: "Telegram",
    icon: "send",
    category: "messaging",
    auth: "token",
    capabilities: ["read_messages", "send_message", "list_channels"],
    defaultBaseUrl: "https://api.telegram.org",
    oauthSupported: false,
    enabled: true,
    sendAllowed: false,
    status: "needs-auth",
    message: null,
    errorCode: null,
    retryCount: 0,
    nextRetryAt: null,
    identity: null,
    config: { baseUrl: "", clientId: "", username: "", extra: {} },
    hasSecret: false,
    lastSync: null,
    lastSyncItems: 0,
    lastTest: null,
    logs: [],
    syncLogs: [],
    conversations: [],
    ...overrides,
  };
}

let catalogue: ConnectionView[] = [];

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  catalogue = [
    connection(),
    connection({
      id: "gmail",
      label: "Gmail",
      category: "email-calendar",
      auth: "oauth2",
      oauthSupported: true,
      status: "connected",
      hasSecret: true,
      capabilities: ["read_messages", "send_message"],
    }),
    connection({
      id: "github",
      label: "GitHub",
      category: "productivity",
      status: "connected",
      hasSecret: true,
      capabilities: ["list_repos", "read_issues", "create_issue"],
    }),
  ];
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "connections_list":
        return catalogue;
      case "connection_events":
        return [];
      case "get_settings":
        return { "connections.interval": "120" };
      case "connection_set_token": {
        const input = args as { id: string };
        catalogue = catalogue.map((entry) =>
          entry.id === input.id
            ? { ...entry, hasSecret: true, status: "connected" }
            : entry,
        );
        return catalogue.find((entry) => entry.id === input.id);
      }
      case "connection_test": {
        const input = args as { id: string };
        const found = catalogue.find((entry) => entry.id === input.id);
        return found;
      }
      case "connection_save_config": {
        const input = args as { id: string; config: ConnectionView["config"] };
        catalogue = catalogue.map((entry) =>
          entry.id === input.id ? { ...entry, config: input.config } : entry,
        );
        return catalogue.find((entry) => entry.id === input.id);
      }
      case "connection_set_enabled":
      case "connection_set_send_allowed":
        return catalogue[0];
      case "connection_purge":
        return catalogue[0];
      default:
        throw new Error(`commande inattendue : ${command}`);
    }
  });
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("ConnectionsView", () => {
  it("affiche les positions et les statuts en temps réel", async () => {
    render(<ConnectionsView />);
    await waitFor(() => expect(screen.getByText("Telegram")).toBeTruthy());
    expect(screen.getByText("2 / 3")).toBeTruthy();
    expect(screen.getAllByText("Connecté").length).toBeGreaterThan(0);
    expect(screen.getByText("Connexion requise")).toBeTruthy();
  });

  it("filtre par catégorie et recherche", async () => {
    render(<ConnectionsView />);
    await waitFor(() => expect(screen.getByText("Gmail")).toBeTruthy());
    fireEvent.click(screen.getByRole("tab", { name: /Messageries/ }));
    await waitFor(() => expect(screen.getByText("Telegram")).toBeTruthy());
    expect(screen.queryByText("Gmail")).toBeNull();

    fireEvent.click(screen.getByRole("tab", { name: /Tout/ }));
    fireEvent.change(screen.getByPlaceholderText("Rechercher une connexion…"), {
      target: { value: "github" },
    });
    await waitFor(() => expect(screen.getByText("GitHub")).toBeTruthy());
    expect(screen.queryByText("Telegram")).toBeNull();
  });

  it("ouvre le détail et enregistre un jeton dans le Secret Service", async () => {
    render(<ConnectionsView />);
    await waitFor(() => expect(screen.getByText("Telegram")).toBeTruthy());
    fireEvent.click(screen.getAllByRole("button", { name: "Connecter" })[0]);
    await waitFor(() =>
      expect(screen.getAllByText("Jeton / API key").length).toBeGreaterThan(0),
    );

    fireEvent.change(
      screen.getByPlaceholderText("Collez le jeton du bot / PAT"),
      { target: { value: "123:token" } },
    );
    fireEvent.click(
      screen.getAllByRole("button", { name: "Connecter" }).at(-1) as HTMLElement,
    );
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("connection_set_token", {
        id: "telegram",
        token: "123:token",
      }),
    );
  });

  it("teste, purge et affiche le flux", async () => {
    render(<ConnectionsView />);
    await waitFor(() => expect(screen.getByText("Telegram")).toBeTruthy());
    fireEvent.click(screen.getAllByRole("button", { name: "Connecter" })[0]);
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText("Journal des synchronisations")).toBeTruthy();
    fireEvent.click(within(dialog).getByRole("button", { name: "Tester" }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("connection_test", {
        id: "telegram",
      }),
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "Purger" }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("connection_purge", {
        id: "telegram",
      }),
    );

    fireEvent.click(screen.getByRole("tab", { name: "Flux" }));
    await waitFor(() =>
      expect(screen.getByText("Derniers événements")).toBeTruthy(),
    );
  });
});
