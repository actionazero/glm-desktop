import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { AgentInfo } from "@glm/shared";
import { AgentGallery } from "./AgentGallery";
import { CustomAgentDialog } from "./CustomAgentDialog";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

function agent(overrides: Partial<AgentInfo> = {}): AgentInfo {
  return {
    id: "opencode",
    name: "OpenCode",
    binary: "/usr/bin/opencode",
    installed: true,
    version: "0.5.0",
    kind: "builtin",
    outputFormat: "ndjson",
    installHint: "curl -fsSL https://opencode.ai/install | bash",
    docUrl: "https://opencode.ai/docs/",
    avatar: "opencode",
    error: null,
    validated: true,
    ...overrides,
  };
}

let catalogue: AgentInfo[] = [];

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  catalogue = [
    agent(),
    agent({
      id: "claude-code",
      name: "Claude Code",
      binary: "/home/me/.local/bin/claude",
      version: "2.0.0",
      avatar: "claude-code",
    }),
    agent({
      id: "aider",
      name: "Aider",
      binary: "aider",
      installed: false,
      version: null,
      outputFormat: "plain",
      avatar: "aider",
      error: "Commande introuvable : aider",
      validated: false,
    }),
    agent({
      id: "custom-1",
      name: "Mon wrapper",
      binary: "/home/me/bin/wrapper",
      kind: "custom",
      outputFormat: "plain",
      avatar: "custom-1",
      installHint: "",
      docUrl: "",
      validated: false,
    }),
  ];
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "test_custom_agent") {
      return {
        success: true,
        output: "fichier cree\n",
        exitCode: 0,
        durationMs: 12,
        fileCreated: true,
        directory: "/tmp/test",
      };
    }
    if (command === "custom_agent_save") {
      return {
        id: "custom-1",
        name: "Mon agent",
        avatarSeed: "mon-agent",
        detectionCommand: "monagent --version",
        commandTemplate: "monagent run --prompt {{mission}}",
        outputFormat: "plain",
        env: "{}",
        docUrl: "",
        createdAt: 1,
        updatedAt: 1,
      };
    }
    return undefined;
  });
});

afterEach(() => {
  cleanup();
});

describe("AgentGallery", () => {
  it("groupe installés, disponibles et personnalisés", () => {
    render(<AgentGallery agents={catalogue} searchable />);
    expect(screen.getByText("Installés")).toBeTruthy();
    expect(screen.getByText("Disponibles")).toBeTruthy();
    expect(screen.getByText("Personnalisés")).toBeTruthy();
    expect(screen.getByText("Mon wrapper")).toBeTruthy();
    expect(screen.getAllByText("Personnalisé").length).toBeGreaterThan(0);
    expect(screen.getByText("Disponible")).toBeTruthy();
    expect(screen.queryByText(/Commande introuvable/)).toBeNull();
  });

  it("filtre instantanément par nom", () => {
    render(<AgentGallery agents={catalogue} searchable />);
    fireEvent.change(screen.getByPlaceholderText("Rechercher un agent…"), {
      target: { value: "aider" },
    });
    expect(screen.getByText("Aider")).toBeTruthy();
    expect(screen.queryByText("Claude Code")).toBeNull();
  });

  it("sélectionne un agent installé", () => {
    const onToggle = vi.fn();
    render(
      <AgentGallery
        agents={catalogue}
        selected={[]}
        onToggle={onToggle}
      />,
    );
    fireEvent.click(screen.getByText("OpenCode"));
    expect(onToggle).toHaveBeenCalledWith("opencode");
  });

  it("expose modification et suppression d'un agent personnalisé", () => {
    const onEdit = vi.fn();
    const onDelete = vi.fn();
    render(
      <AgentGallery
        agents={catalogue}
        onEdit={onEdit}
        onDelete={onDelete}
      />,
    );
    fireEvent.click(screen.getByLabelText("Modifier l'agent"));
    expect(onEdit).toHaveBeenCalledWith(
      expect.objectContaining({ id: "custom-1" }),
    );
    fireEvent.click(screen.getByLabelText("Supprimer l'agent"));
    expect(onDelete).toHaveBeenCalledWith(
      expect.objectContaining({ id: "custom-1" }),
    );
  });
});

describe("CustomAgentDialog", () => {
  it("teste un agent et affiche la sortie", async () => {
    render(
      <CustomAgentDialog
        initial={null}
        onClose={() => undefined}
        onSaved={() => undefined}
      />,
    );
    fireEvent.change(screen.getByPlaceholderText("Mon agent"), {
      target: { value: "Mon agent" },
    });
    fireEvent.change(
      screen.getByPlaceholderText(
        'monagent run --prompt "{{mission}}" --cwd "{{cwd}}"',
      ),
      { target: { value: 'monagent run "{{mission}}"' } },
    );
    fireEvent.click(screen.getByRole("button", { name: /Tester/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("test_custom_agent", {
        input: expect.objectContaining({
          commandTemplate: 'monagent run "{{mission}}"',
        }),
      }),
    );
    expect(await screen.findByText("Test réussi")).toBeTruthy();
    expect(screen.getByText(/fichier cree/)).toBeTruthy();
  });

  it("enregistre l'agent personnalisé", async () => {
    render(
      <CustomAgentDialog
        initial={null}
        onClose={() => undefined}
        onSaved={() => undefined}
      />,
    );
    fireEvent.change(screen.getByPlaceholderText("Mon agent"), {
      target: { value: "Mon agent" },
    });
    fireEvent.change(
      screen.getByPlaceholderText(
        'monagent run --prompt "{{mission}}" --cwd "{{cwd}}"',
      ),
      { target: { value: 'monagent run "{{mission}}"' } },
    );
    fireEvent.click(screen.getByRole("button", { name: /Enregistrer/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("custom_agent_save", {
        input: expect.objectContaining({ name: "Mon agent" }),
      }),
    );
  });
});
