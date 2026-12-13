import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { SubagentProfilesDialog } from "./SubagentProfilesDialog";
import { useAppStore } from "../store/app";
import { useAutomationsStore } from "../store/automations";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useAutomationsStore.setState({
    profiles: [],
    tools: [
      {
        name: "read_file",
        description: "Lit un fichier",
        requiresApproval: false,
      },
      {
        name: "write_file",
        description: "Écrit un fichier",
        requiresApproval: true,
      },
    ],
    automations: [],
    prompts: [],
    runs: [],
    error: null,
    notice: null,
    loading: false,
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(
    async (command: string, args?: unknown) => {
      switch (command) {
        case "list_providers":
          return [];
        case "subagent_profiles_list":
          return [];
        case "tools_catalog":
          return useAutomationsStore.getState().tools;
        case "prompts_list":
          return [];
        case "automations_list":
          return [];
        case "automation_runs_list":
          return [];
        case "subagent_profile_save": {
          const input = (args as { profile: Record<string, unknown> }).profile;
          return {
            id: "profil-new",
            name: String(input.name),
            description: "",
            avatarSeed: "subagent",
            providerId: null,
            model: null,
            systemPrompt: "",
            tools: input.tools as string[],
            maxIterations: 12,
            temperature: null,
            active: true,
            sortOrder: 0,
            createdAt: 1,
            updatedAt: 2,
          };
        }
        case "subagent_profile_delete":
          return undefined;
        default:
          throw new Error(`commande inattendue : ${command}`);
      }
    },
  );
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("SubagentProfilesDialog", () => {
  it("crée un profil avec outils, budget et prompt", async () => {
    render(<SubagentProfilesDialog onClose={() => undefined} />);
    await waitFor(() =>
      expect(screen.getByText("Profils de sous-agents")).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole("button", { name: /Nouveau profil/ }));
    fireEvent.change(screen.getByLabelText("Nom"), {
      target: { value: "Relecteur" },
    });
    fireEvent.change(screen.getByLabelText("Prompt système"), {
      target: { value: "Tu relis le code." },
    });
    fireEvent.change(screen.getByLabelText("Budget d'itérations"), {
      target: { value: "6" },
    });
    fireEvent.click(screen.getByLabelText("read_file"));
    fireEvent.click(screen.getByRole("button", { name: "Créer le profil" }));

    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith(
        "subagent_profile_save",
        expect.objectContaining({
          profile: expect.objectContaining({
            name: "Relecteur",
            systemPrompt: "Tu relis le code.",
            maxIterations: 6,
            tools: ["read_file"],
            active: true,
          }),
        }),
      ),
    );
  });

  it("refuse d'enregistrer un profil sans nom", async () => {
    render(<SubagentProfilesDialog onClose={() => undefined} />);
    await waitFor(() =>
      expect(screen.getByText("Profils de sous-agents")).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole("button", { name: /Nouveau profil/ }));
    const create = screen.getByRole("button", {
      name: "Créer le profil",
    }) as HTMLButtonElement;
    expect(create.disabled).toBe(true);
  });
});
