import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ChatMessage, ConnectionEventItem, ConnectionView } from "@glm/shared";
import { ConnectionsView } from "./ConnectionsView";
import { MessageItem } from "./MessageItem";
import { ApprovalDialog } from "./ApprovalDialog";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";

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
    sendAllowed: true,
    status: "connected",
    message: null,
    errorCode: null,
    retryCount: 0,
    nextRetryAt: null,
    identity: "@GLMDeskBot",
    config: { baseUrl: "", clientId: "", username: "GLM", extra: {} },
    hasSecret: true,
    lastSync: 1_700_000_100_000,
    lastSyncItems: 3,
    lastTest: 1_700_000_050_000,
    logs: [],
    syncLogs: [
      {
        level: "success",
        message: "Sync read_messages : 3 élément(s)",
        items: 3,
        kind: "sync",
        createdAt: 1_700_000_100_000,
      },
      {
        level: "success",
        message: "Sync read_messages : 0 élément(s)",
        items: 0,
        kind: "sync",
        createdAt: 1_700_000_090_000,
      },
      {
        level: "error",
        message: "Sync read_messages : réseau indisponible",
        items: 0,
        kind: "sync",
        createdAt: 1_700_000_080_000,
      },
      {
        level: "success",
        message: "Sync read_messages : 1 élément(s)",
        items: 1,
        kind: "sync",
        createdAt: 1_700_000_070_000,
      },
      {
        level: "success",
        message: "Sync read_messages : 0 élément(s)",
        items: 0,
        kind: "sync",
        createdAt: 1_700_000_060_000,
      },
    ],
    conversations: [
      {
        connectionId: "telegram",
        externalId: "42",
        title: "Alice",
        lastSender: "Alice",
        lastMessage: "Bonjour réel",
        lastMessageAt: 1_700_000_000_000,
        updatedAt: 1_700_000_000_000,
      },
    ],
    ...overrides,
  };
}

let catalogue: ConnectionView[] = [];
let events: ConnectionEventItem[] = [];

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useChatStore.setState({ status: "idle", voice: null, toolCalls: [], approval: null });
  catalogue = [
    connection(),
    connection({
      id: "whatsapp",
      label: "WhatsApp",
      category: "messaging",
      auth: "gateway",
      capabilities: ["read_messages", "send_message"],
      status: "error",
      errorCode: "auth",
      message: "Session révoquée",
      retryCount: 2,
      nextRetryAt: Date.now() + 120_000,
      identity: null,
      hasSecret: false,
    }),
    connection({
      id: "discord",
      label: "Discord",
      category: "messaging",
      capabilities: ["read_messages", "send_message"],
      status: "needs-auth",
      hasSecret: false,
      identity: null,
    }),
  ];
  events = [
    {
      id: "evt-1",
      connectionId: "telegram",
      kind: "read_messages",
      title: "Telegram — message de Alice",
      body: "Bonjour réel",
      createdAt: 1_700_000_000_000,
    },
    {
      id: "evt-2",
      connectionId: "discord",
      kind: "read_messages",
      title: "Discord — ancien",
      body: "Ne doit pas apparaître (connexion requise)",
      createdAt: 1_700_000_010_000,
    },
  ];
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "connections_list":
        return catalogue;
      case "connection_events":
        return events;
      case "get_settings":
        return { "connections.interval": "120" };
      case "connection_test": {
        const input = args as { id: string };
        const found = catalogue.find((entry) => entry.id === input.id);
        if (found?.status === "error") {
          throw new Error("authentification requise");
        }
        return found;
      }
      case "connection_disconnect": {
        const input = args as { id: string };
        catalogue = catalogue.map((entry) =>
          entry.id === input.id
            ? { ...entry, status: "needs-auth", hasSecret: false, identity: null }
            : entry,
        );
        return catalogue.find((entry) => entry.id === input.id);
      }
      default:
        return undefined;
    }
  });
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("Connexions — états vérifiés et actions", () => {
  it("rend les 3 états réels avec causes i18n", async () => {
    render(<ConnectionsView />);
    await screen.findByText("Telegram");
    expect(screen.getByText("Connecté")).toBeTruthy();
    expect(screen.getByText("Erreur")).toBeTruthy();
    expect(screen.getByText("Connexion requise")).toBeTruthy();
    expect(
      screen.getByText(/Jeton expiré ou révoqué — régénérez-le dans WhatsApp/),
    ).toBeTruthy();
    const telegramCard = screen.getByText("Telegram").closest(".connection-card") as HTMLElement;
    fireEvent.click(within(telegramCard).getByRole("button", { name: "Configurer" }));
    const dialog = await screen.findByRole("dialog", { name: /Telegram/ });
    expect(within(dialog).getByText(/@GLMDeskBot/)).toBeTruthy();
  });

  it("Tester vérifie en direct et Réessayer relance un connecteur en erreur", async () => {
    render(<ConnectionsView />);
    await screen.findByText("Telegram");
    const telegramCard = screen.getByText("Telegram").closest(".connection-card") as HTMLElement;
    fireEvent.click(within(telegramCard).getByRole("button", { name: "Tester" }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("connection_test", {
        id: "telegram",
      }),
    );
    const whatsappCard = screen.getByText("WhatsApp").closest(".connection-card") as HTMLElement;
    fireEvent.click(within(whatsappCard).getByRole("button", { name: "Réessayer" }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("connection_test", {
        id: "whatsapp",
      }),
    );
    expect(await screen.findByText(/La connexion a échoué/)).toBeTruthy();
  });

  it("Déconnecter demande confirmation puis révoque le secret", async () => {
    render(<ConnectionsView />);
    await screen.findByText("Telegram");
    const telegramCard = screen.getByText("Telegram").closest(".connection-card") as HTMLElement;
    fireEvent.click(within(telegramCard).getByRole("button", { name: "Déconnecter" }));
    const confirm = await screen.findByRole("alertdialog", {
      name: "Déconnecter ce service ?",
    });
    fireEvent.click(within(confirm).getByRole("button", { name: "Déconnecter" }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("connection_disconnect", {
        id: "telegram",
      }),
    );
    expect(await screen.findByText(/Telegram déconnecté et secret supprimé/)).toBeTruthy();
  });

  it("affiche le journal des 5 dernières syncs, compteurs, erreur et conversations", async () => {
    render(<ConnectionsView />);
    await screen.findByText("Telegram");
    const telegramCard = screen.getByText("Telegram").closest(".connection-card") as HTMLElement;
    fireEvent.click(within(telegramCard).getByRole("button", { name: "Configurer" }));
    const dialog = await screen.findByRole("dialog", { name: /Telegram/ });
    expect(within(dialog).getByText("Journal des synchronisations")).toBeTruthy();
    const entries = dialog.querySelectorAll(".connection-logs li");
    expect(entries).toHaveLength(5);
    expect(entries[0].textContent).toContain("3 élément(s)");
    expect(entries[2].textContent).toContain("réseau indisponible");
    expect(within(dialog).getByText("Conversations")).toBeTruthy();
    expect(within(dialog).getByText("Bonjour réel")).toBeTruthy();
    expect(within(dialog).getAllByText("Alice").length).toBeGreaterThan(0);
  });

  it("affiche les 10 derniers événements actifs dans l'onglet Flux et ouvre le détail", async () => {
    events = Array.from({ length: 12 }, (_, index) => ({
      id: `evt-${index}`,
      connectionId: "telegram",
      kind: "read_messages",
      title: `Telegram — événement ${index}`,
      body: `Aperçu ${index}`,
      createdAt: 1_700_000_000_000 + index,
    }));
    render(<ConnectionsView />);
    await screen.findByText("Telegram");
    fireEvent.click(screen.getByRole("tab", { name: "Flux" }));
    expect(await screen.findByText("Derniers événements")).toBeTruthy();
    const items = document.querySelectorAll(".connection-feed-item");
    expect(items).toHaveLength(10);
    expect(items[0].textContent).toContain("Telegram");
    expect(items[0].textContent).toContain("read_messages");
    expect(items[0].textContent).toContain("Aperçu 0");
    fireEvent.click(items[0] as HTMLButtonElement);
    expect(await screen.findByRole("dialog", { name: /Telegram/ })).toBeTruthy();
  });

  it("passe en Erreur avec cause i18n quand la vérification du jeton échoue", async () => {
    catalogue = [
      connection({
        status: "needs-auth",
        hasSecret: false,
        identity: null,
      }),
    ];
    const original = vi.mocked(invoke).getMockImplementation();
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "connection_set_token") {
        const updated = connection({
          status: "error",
          hasSecret: true,
          identity: null,
          errorCode: "auth",
          message: "authentification requise",
          retryCount: 1,
          nextRetryAt: Date.now() + 30_000,
        });
        catalogue = [updated];
        return updated;
      }
      if (original) return (original as (cmd: string, a?: unknown) => Promise<unknown>)(command, args);
      return undefined;
    });
    render(<ConnectionsView />);
    await screen.findByText("Telegram");
    const card = screen.getByText("Telegram").closest(".connection-card") as HTMLElement;
    fireEvent.click(within(card).getByRole("button", { name: "Connecter" }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.change(within(dialog).getByPlaceholderText("Collez le jeton du bot / PAT"), {
      target: { value: "123:invalid" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Connecter" }));
    expect(
      (await screen.findAllByText(/Jeton expiré ou révoqué — régénérez-le dans Telegram/)).length,
    ).toBeGreaterThan(0);
    expect(screen.getAllByText("Erreur").length).toBeGreaterThan(0);
  });

  it("expose le flux OAuth et le jeton pour GitHub", async () => {
    catalogue = [
      connection({
        id: "github",
        label: "GitHub",
        category: "productivity",
        auth: "token",
        oauthSupported: true,
        status: "needs-auth",
        hasSecret: false,
        identity: null,
        capabilities: ["list_repos", "read_issues", "create_issue"],
      }),
    ];
    render(<ConnectionsView />);
    await screen.findByText("GitHub");
    const card = screen.getByText("GitHub").closest(".connection-card") as HTMLElement;
    fireEvent.click(within(card).getByRole("button", { name: "Connecter" }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText("Connecter avec OAuth")).toBeTruthy();
    expect(
      within(dialog).getByPlaceholderText("Collez le jeton du bot / PAT"),
    ).toBeTruthy();
  });

  it("OAuth signale les champs manquants puis lance la connexion", async () => {
    catalogue = [
      connection({
        id: "github",
        label: "GitHub",
        category: "productivity",
        auth: "token",
        oauthSupported: true,
        status: "needs-auth",
        hasSecret: false,
        identity: null,
        capabilities: ["list_repos", "read_issues", "create_issue"],
      }),
    ];
    const original = vi.mocked(invoke).getMockImplementation();
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      if (command === "connection_save_config") {
        return catalogue[0];
      }
      if (command === "connection_oauth_start") {
        return "Connexion OAuth démarrée : le navigateur va s'ouvrir.";
      }
      if (original) return (original as (cmd: string, a?: unknown) => Promise<unknown>)(command, args);
      return undefined;
    });
    render(<ConnectionsView />);
    await screen.findByText("GitHub");
    const card = screen.getByText("GitHub").closest(".connection-card") as HTMLElement;
    fireEvent.click(within(card).getByRole("button", { name: "Connecter" }));
    const dialog = await screen.findByRole("dialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Connecter avec OAuth" }));
    expect(await within(dialog).findByText("Client ID et Client secret OAuth requis pour lancer la connexion.")).toBeTruthy();
    expect(vi.mocked(invoke)).not.toHaveBeenCalledWith(
      "connection_oauth_start",
      expect.anything(),
    );
    fireEvent.change(within(dialog).getByLabelText("Client ID OAuth"), {
      target: { value: "client-123" },
    });
    fireEvent.change(within(dialog).getByLabelText("Client secret OAuth"), {
      target: { value: "secret-456" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Connecter avec OAuth" }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("connection_oauth_start", {
        id: "github",
        clientId: "client-123",
        clientSecret: "secret-456",
      }),
    );
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("connection_save_config", {
      id: "github",
      config: expect.objectContaining({ clientId: "client-123" }),
    });
  });

  it("affiche le badge de source du chat avec l'icône du service", () => {
    useChatStore.setState({
      status: "idle",
      voice: null,
      toolCalls: [
        {
          id: "call-tg",
          messageId: "assistant-tg",
          name: "connection_telegram_read_messages",
          arguments: "{}",
          result: "[]",
          status: "done",
          durationMs: 5,
          autoApproved: false,
          security: null,
          createdAt: 1,
        },
      ],
    });
    const message: ChatMessage = {
      id: "assistant-tg",
      sessionId: "s1",
      role: "assistant",
      content: "Tu as reçu : Bonjour réel",
      reasoning: null,
      model: "deepseek-flash",
      tokensIn: 10,
      tokensOut: 5,
      providerId: "deepseek",
      costUsd: null,
      createdAt: 1,
      seq: 2,
      skills: [],
    };
    render(<MessageItem message={message} />);
    const badge = screen.getByText(/Source : Telegram/);
    expect(badge.closest(".message-source")?.querySelector("svg")).toBeTruthy();
  });
});

describe("Approbation des envois de connecteur", () => {
  it("affiche l'aperçu du message, sans mémorisation possible", () => {
    const resolveApproval = vi.fn(async () => undefined);
    useChatStore.setState({
      approval: {
        sessionId: "s1",
        messageId: "m1",
        callId: "call-send",
        name: "connection_telegram_send_message",
        arguments: { channel: "42", text: "Réponse réelle de test" },
        requiresApproval: true,
        autoApprovable: false,
        alwaysAllowEnabled: false,
        security: null,
        securityReason: null,
      },
      resolveApproval,
    });
    render(<ApprovalDialog />);
    const dialog = screen.getByRole("alertdialog");
    expect(within(dialog).getByText("Envoi via connecteur")).toBeTruthy();
    expect(within(dialog).getByText("42")).toBeTruthy();
    expect(within(dialog).getByText("Réponse réelle de test")).toBeTruthy();
    expect(
      within(dialog).getByText(/Une approbation explicite est demandée à chaque envoi/),
    ).toBeTruthy();
    expect(within(dialog).queryByText("Toujours autoriser")).toBeNull();
    fireEvent.click(within(dialog).getByRole("button", { name: "Autoriser" }));
    expect(resolveApproval).toHaveBeenCalledWith(true);
  });
});
