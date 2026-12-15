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
import type { SubagentTemplate } from "@glm/shared";
import { SubagentTemplatesDialog } from "./SubagentTemplatesDialog";
import { useAppStore } from "../store/app";
import { useSubagentsStore } from "../store/subagents";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

const PRESET: SubagentTemplate = {
  id: "dev-senior",
  name: "Développeur senior",
  description: "Implémente une évolution",
  systemPrompt: "Tu es développeur senior.",
  tools: ["read_file", "write_file"],
  maxIterations: 20,
  defaultModel: null,
  icon: "code",
  isPreset: true,
  sortOrder: 10,
  createdAt: 1,
  updatedAt: 1,
};

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useSubagentsStore.setState({
    views: [],
    templates: [PRESET],
    maxParallel: 4,
    error: null,
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    if (command === "subagent_templates_list") {
      return useSubagentsStore.getState().templates;
    }
    if (command === "tools_catalog") {
      return [
        { name: "read_file", description: "Lit", requiresApproval: false },
        { name: "write_file", description: "Écrit", requiresApproval: true },
        { name: "run_command", description: "Exécute", requiresApproval: true },
      ];
    }
    if (command === "subagent_template_save") {
      const input = (args as { template: Record<string, unknown> }).template;
      return {
        ...PRESET,
        id: (input.id as string | null) ?? "role-new",
        name: String(input.name),
        description: String(input.description ?? ""),
        systemPrompt: String(input.systemPrompt),
        tools: input.tools as string[],
        maxIterations: Number(input.maxIterations),
        defaultModel: (input.defaultModel as string | null) ?? null,
        icon: String(input.icon ?? "bot"),
        isPreset: Boolean(input.id),
        sortOrder: Number(input.sortOrder ?? 0),
        createdAt: 1,
        updatedAt: 2,
      };
    }
    if (command === "subagent_template_delete") return undefined;
    if (command === "subagent_templates_restore") return 1;
    throw new Error(`commande inattendue : ${command}`);
  });
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("SubagentTemplatesDialog", () => {
  it("affiche les rôles prédéfinis et crée un template personnalisé", async () => {
    render(<SubagentTemplatesDialog onClose={() => undefined} />);
    expect(await screen.findByText("Développeur senior")).toBeTruthy();
    expect(screen.getByText("Prédéfini")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Nouveau rôle/ }));
    fireEvent.change(screen.getByLabelText("Nom"), {
      target: { value: "Mon relecteur" },
    });
    fireEvent.change(screen.getByLabelText("Prompt système"), {
      target: { value: "Tu relis les changements." },
    });
    fireEvent.change(screen.getByLabelText("Budget d'itérations"), {
      target: { value: "6" },
    });
    fireEvent.change(screen.getByLabelText(/Modèle par défaut/), {
      target: { value: "deepseek-chat" },
    });
    fireEvent.click(screen.getByLabelText("read_file"));
    fireEvent.click(screen.getByRole("button", { name: "Créer le rôle" }));

    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith(
        "subagent_template_save",
        expect.objectContaining({
          template: expect.objectContaining({
            id: null,
            name: "Mon relecteur",
            systemPrompt: "Tu relis les changements.",
            maxIterations: 6,
            defaultModel: "deepseek-chat",
            tools: ["read_file"],
            icon: "bot",
          }),
        }),
      ),
    );
  });

  it("refuse un rôle sans nom ou sans prompt", async () => {
    render(<SubagentTemplatesDialog onClose={() => undefined} />);
    fireEvent.click(screen.getByRole("button", { name: /Nouveau rôle/ }));
    const create = screen.getByRole("button", {
      name: "Créer le rôle",
    }) as HTMLButtonElement;
    expect(create.disabled).toBe(true);
    fireEvent.change(screen.getByLabelText("Nom"), {
      target: { value: "Rôle incomplet" },
    });
    expect(create.disabled).toBe(true);
  });

  it("supprime un template puis restaure les prédéfinis", async () => {
    render(<SubagentTemplatesDialog onClose={() => undefined} />);
    await screen.findByText("Développeur senior");
    fireEvent.click(screen.getByRole("button", { name: "Supprimer" }));
    const dialog = screen.getByRole("alertdialog", {
      name: "Supprimer ce rôle ?",
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Supprimer" }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith(
        "subagent_template_delete",
        { id: "dev-senior" },
      ),
    );
    fireEvent.click(
      screen.getByRole("button", { name: /Restaurer les prédéfinis/ }),
    );
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith(
        "subagent_templates_restore",
      ),
    );
  });
});
