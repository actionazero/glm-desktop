import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ToolApproval } from "@glm/shared";
import { ApprovalDialog } from "./ApprovalDialog";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
  isTauri: () => true,
}));

function approval(overrides: Partial<ToolApproval> = {}): ToolApproval {
  return {
    sessionId: "session-1",
    messageId: "message-1",
    callId: "call-1",
    name: "web_search",
    arguments: { query: "hyprland" },
    requiresApproval: true,
    autoApprovable: true,
    alwaysAllowEnabled: true,
    security: null,
    securityReason: null,
    ...overrides,
  };
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useChatStore.setState({ approval: approval() });
  vi.mocked(invoke).mockClear();
});

afterEach(() => {
  cleanup();
  useChatStore.setState({ approval: null });
});

describe("ApprovalDialog — Toujours autoriser", () => {
  it("affiche les trois actions et la conséquence de l'auto-approbation", () => {
    render(<ApprovalDialog />);
    expect(screen.getByRole("button", { name: "Refuser" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Autoriser" })).toBeTruthy();
    expect(screen.getByRole("button", { name: /Toujours autoriser/ })).toBeTruthy();
    expect(screen.getByText(/« web_search » sera exécuté automatiquement/)).toBeTruthy();
  });

  it("un clic simple sur Toujours autoriser enregistre une portée persistante", () => {
    render(<ApprovalDialog />);
    fireEvent.click(screen.getByRole("button", { name: /Toujours autoriser/ }));
    expect(invoke).toHaveBeenCalledWith("resolve_tool_approval", {
      callId: "call-1",
      approved: true,
      scope: "persistent",
    });
  });

  it("le menu offre les portées session et persistante", () => {
    render(<ApprovalDialog />);
    fireEvent.click(screen.getByRole("button", { name: "Choisir la portée" }));
    expect(screen.getByRole("menuitem", { name: /Cette session/ })).toBeTruthy();
    expect(screen.getByRole("menuitem", { name: /Pour toujours/ })).toBeTruthy();
    fireEvent.click(screen.getByRole("menuitem", { name: /Cette session/ }));
    expect(invoke).toHaveBeenCalledWith("resolve_tool_approval", {
      callId: "call-1",
      approved: true,
      scope: "session",
    });
  });

  it("Maj+Entrée autorise pour toujours, Entrée une seule fois, Échap refuse", () => {
    const { unmount } = render(<ApprovalDialog />);
    fireEvent.keyDown(window, { key: "Enter", shiftKey: true });
    expect(invoke).toHaveBeenLastCalledWith("resolve_tool_approval", {
      callId: "call-1",
      approved: true,
      scope: "persistent",
    });
    unmount();

    useChatStore.setState({ approval: approval() });
    const second = render(<ApprovalDialog />);
    fireEvent.keyDown(window, { key: "Enter" });
    expect(invoke).toHaveBeenLastCalledWith("resolve_tool_approval", {
      callId: "call-1",
      approved: true,
      scope: null,
    });
    second.unmount();

    useChatStore.setState({ approval: approval() });
    render(<ApprovalDialog />);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(invoke).toHaveBeenLastCalledWith("resolve_tool_approval", {
      callId: "call-1",
      approved: false,
      scope: null,
    });
  });

  it("grise Toujours autoriser pour un outil de la liste noire", () => {
    useChatStore.setState({
      approval: approval({ name: "run_shell", autoApprovable: false }),
    });
    render(<ApprovalDialog />);
    const button = screen.getByRole("button", {
      name: /Toujours autoriser/,
    }) as HTMLButtonElement;
    expect(button.disabled).toBe(true);
    expect(button.title).toBe(
      "Cet outil ne peut pas être auto-approuvé pour des raisons de sécurité.",
    );
    expect(screen.getByText(/la confirmation reste obligatoire/)).toBeTruthy();
  });

  it("affiche la classe réelle et la raison d'une commande escaladée", () => {
    useChatStore.setState({
      approval: approval({
        name: "run_command",
        security: "write",
        securityReason: "escalade : interpréteur avec script non lu : python",
      }),
    });
    render(<ApprovalDialog />);
    expect(screen.getByText("Commande classée WRITE")).toBeTruthy();
    expect(
      screen.getByText("Classe WRITE : escalade : interpréteur avec script non lu : python"),
    ).toBeTruthy();
  });

  it("regroupe plusieurs appels et propose le dossier pour cette session", () => {
    useChatStore.setState({
      approval: approval({
        callId: "group-1",
        name: "2 outils",
        calls: [
          {
            callId: "c1",
            name: "write_file",
            arguments: { path: "src/a.ts", content: "x" },
            security: null,
            securityReason: null,
          },
          {
            callId: "c2",
            name: "edit_file",
            arguments: { path: "src/b.ts", old_string: "a", new_string: "b" },
            security: null,
            securityReason: null,
          },
        ],
        workspaceApprovable: true,
        workspaceRoot: "/home/azero/Projet",
      }),
    });
    render(<ApprovalDialog />);
    expect(screen.getByTestId("approval-group")).toBeTruthy();
    expect(screen.getByText("2 outils à approuver")).toBeTruthy();
    expect(screen.getByText("write_file")).toBeTruthy();
    expect(screen.getByText("edit_file")).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: /Modifications du dossier pour cette session/ }),
    );
    expect(invoke).toHaveBeenCalledWith("resolve_tool_approval", {
      callId: "group-1",
      approved: true,
      scope: "workspace",
    });
  });

  it("masque le bouton quand l'option est désactivée", () => {
    useChatStore.setState({
      approval: approval({ alwaysAllowEnabled: false }),
    });
    render(<ApprovalDialog />);
    expect(screen.queryByText("Toujours autoriser")).toBeNull();
    expect(screen.getByRole("button", { name: "Autoriser" })).toBeTruthy();
  });
});
