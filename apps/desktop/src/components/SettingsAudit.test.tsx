import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { AuditEventItem, AuditToolCallItem, ConnectionEventItem } from "@glm/shared";
import { SettingsView } from "./SettingsView";
import { useAppStore } from "../store/app";
import { buildJournal, filterJournal } from "./settings/SettingsAudit";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

const events: AuditEventItem[] = [
  {
    id: "evt-1",
    category: "catalog",
    action: "install",
    detail: "mcp : Context7",
    createdAt: 1_000,
  },
  {
    id: "evt-2",
    category: "approval",
    action: "revoke",
    detail: "web_search",
    createdAt: 3_000,
  },
];

const toolCalls: AuditToolCallItem[] = [
  {
    id: "call-1",
    sessionId: "session-1",
    sessionTitle: "Mission auditée",
    name: "run_shell",
    arguments: '{"command":"rm -rf /tmp/x"}',
    result: "",
    status: "denied",
    durationMs: null,
    autoApproved: false,
    security: "destructive",
    errorClass: "denied",
    injectionSeverity: 70,
    createdAt: 2_000,
  },
  {
    id: "call-2",
    sessionId: "session-2",
    sessionTitle: "Lecture",
    name: "read_file",
    arguments: '{"path":"README.md"}',
    result: "ok",
    status: "done",
    durationMs: 4,
    autoApproved: true,
    security: "safe",
    errorClass: null,
    injectionSeverity: null,
    createdAt: 500,
  },
];

const connectionEvents: ConnectionEventItem[] = [
  {
    id: "conn-1",
    connectionId: "github",
    kind: "sync",
    title: "Synchronisation terminée",
    body: "3 éléments",
    createdAt: 4_000,
  },
];

beforeEach(() => {
  useAppStore.setState({ locale: "fr", settingsSection: "audit" });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    switch (command) {
      case "get_settings":
        return {};
      case "audit_events":
        return events;
      case "audit_tool_calls":
        return toolCalls;
      case "connection_events":
        return connectionEvents;
      default:
        return [];
    }
  });
});

afterEach(() => cleanup());

describe("Journal d'audit", () => {
  it("fusionne et trie événements système, outils et connecteurs", () => {
    const journal = buildJournal(events, toolCalls, connectionEvents);
    expect(journal.map((item) => item.timestamp)).toEqual([4_000, 3_000, 2_000, 1_000, 500]);
    expect(journal[0].kind).toBe("connector");
    const shell = journal.find((item) => item.title === "run_shell");
    expect(shell?.securityRelevant).toBe(true);
    expect(shell?.injectionSeverity).toBe(70);
    expect(filterJournal(journal, "security").map((item) => item.title)).toEqual([
      "approval · revoke",
      "run_shell",
    ]);
  });

  it("affiche le journal et filtre les entrées sensibles", async () => {
    render(<SettingsView />);
    expect(await screen.findByRole("heading", { name: "Journal d'audit" })).toBeTruthy();
    expect(await screen.findByText("catalog · install")).toBeTruthy();
    expect(screen.getByText("run_shell")).toBeTruthy();
    expect(screen.getByText("sécurité : destructive")).toBeTruthy();
    expect(screen.getByText("injection 70")).toBeTruthy();
    expect(screen.getByText("5 entrée(s)")).toBeTruthy();

    fireEvent.change(screen.getByRole("combobox"), { target: { value: "security" } });
    await waitFor(() => expect(screen.queryByText("catalog · install")).toBeNull());
    expect(screen.getByText("run_shell")).toBeTruthy();
    expect(screen.getByText("approval · revoke")).toBeTruthy();
    expect(screen.queryByText("read_file")).toBeNull();
    expect(screen.getByText("2 entrée(s)")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Actualiser" }));
    await waitFor(() =>
      expect(
        vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "audit_tool_calls"),
      ).toHaveLength(2),
    );
  });

  it("affiche l'état vide", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "get_settings") return {};
      return [];
    });
    render(<SettingsView />);
    expect(await screen.findByText("Aucune entrée pour ce filtre.")).toBeTruthy();
  });

  it("classe les appels API dans le filtre Sécurité", () => {
    const journal = buildJournal(
      [
        {
          id: "api-1",
          category: "api",
          action: "POST /v1/missions",
          detail: "HTTP 200 · 12 ms · jeton token-1",
          createdAt: 2_000,
        },
      ],
      [],
      [],
    );
    expect(journal[0].securityRelevant).toBe(true);
    expect(filterJournal(journal, "security").map((item) => item.title)).toEqual([
      "api · POST /v1/missions",
    ]);
  });
});
