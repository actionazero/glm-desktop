import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ApprovalsView } from "@glm/shared";
import { SettingsView } from "./SettingsView";
import { useAppStore } from "../store/app";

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

function approvalsView(overrides: Partial<ApprovalsView> = {}): ApprovalsView {
  return {
    approvals: [
      {
        toolName: "web_search",
        scope: "persistent",
        createdAt: 1_700_000_000_000,
        timesUsed: 3,
        lastUsedAt: 1_700_000_100_000,
      },
    ],
    tools: [
      {
        name: "run_shell",
        requiresApproval: true,
        blacklisted: true,
        defaultBlacklisted: true,
        reason: "shell",
      },
      {
        name: "web_search",
        requiresApproval: true,
        blacklisted: false,
        defaultBlacklisted: false,
        reason: "allowed",
      },
    ],
    alwaysAllow: true,
    trustMode: false,
    ...overrides,
  };
}

let current: ApprovalsView;

beforeEach(() => {
  useAppStore.setState({ locale: "fr", settingsSection: "privacy" });
  current = approvalsView();
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "get_settings":
        return {
          "tools.alwaysAllow": "true",
          "tools.trustMode": "false",
          "providers.cloudEnabled": "true",
        };
      case "db_stats":
        return {
          databaseBytes: 0,
          sessions: 0,
          messages: 0,
          attachments: 0,
          memories: 0,
          dataDir: "/tmp",
        };
      case "approvals_list":
        return current;
      case "approvals_revoke":
        current = { ...current, approvals: [] };
        return undefined;
      case "approvals_revoke_all":
        current = { ...current, approvals: [] };
        return undefined;
      case "approvals_set_blacklist": {
        const input = args as { tool: string; blacklisted: boolean };
        current = {
          ...current,
          tools: current.tools.map((tool) =>
            tool.name === input.tool
              ? { ...tool, blacklisted: input.blacklisted }
              : tool,
          ),
        };
        return undefined;
      }
      case "set_setting":
        return undefined;
      default:
        return [];
    }
  });
});

afterEach(() => {
  cleanup();
});

describe("Réglages — Outils & approbations", () => {
  it("liste les approbations et révoque un outil", async () => {
    render(<SettingsView />);
    expect(await screen.findByText("Outils & approbations")).toBeTruthy();
    expect((await screen.findAllByText("web_search")).length).toBeGreaterThan(0);
    expect(screen.getByText(/Persistant · 3 utilisation/)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Révoquer" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("approvals_revoke", {
        tool: "web_search",
      }),
    );
    expect(
      await screen.findByText(/Aucune approbation : chaque outil confirmé/),
    ).toBeTruthy();
  });

  it("révoque toutes les approbations", async () => {
    render(<SettingsView />);
    const button = await screen.findByRole("button", { name: /Tout révoquer/ });
    fireEvent.click(button);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("approvals_revoke_all"),
    );
  });

  it("gère la liste noire de sécurité", async () => {
    render(<SettingsView />);
    await screen.findByText("Outils & approbations");
    fireEvent.click(screen.getByText("Liste noire de sécurité (avancé)"));
    const shell = (await screen.findByRole("checkbox", {
      name: /run_shell/,
    })) as HTMLInputElement;
    expect(shell.checked).toBe(true);
    fireEvent.click(shell);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("approvals_set_blacklist", {
        tool: "run_shell",
        blacklisted: false,
      }),
    );
  });
});
