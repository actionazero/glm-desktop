import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { AutomationRecord, AutomationRun, PromptItem } from "@glm/shared";
import { AutomationsView } from "./AutomationsView";
import { useAppStore } from "../store/app";
import { useAutomationsStore } from "../store/automations";
import { useMissionsStore } from "../store/missions";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

function automation(overrides: Partial<AutomationRecord> = {}): AutomationRecord {
  return {
    id: "auto-1",
    name: "Veille quotidienne",
    description: "Résume les changements",
    prompt: "Résume les changements du dépôt.",
    profileId: null,
    triggerKind: "cron",
    triggerConfig: { expression: "0 9 * * *" },
    enabled: true,
    cursor: null,
    nextRunAt: 1_800_000_000_000,
    lastRunAt: null,
    createdAt: 1,
    updatedAt: 2,
    ...overrides,
  };
}

function run(overrides: Partial<AutomationRun> = {}): AutomationRun {
  return {
    id: "run-1",
    automationId: "auto-1",
    automationName: "Veille quotidienne",
    trigger: "manual",
    status: "done",
    summary: "Tout est calme.",
    error: null,
    startedAt: 1_000,
    endedAt: 2_000,
    durationMs: 1_000,
    createdAt: 1_500,
    ...overrides,
  };
}

function prompt(overrides: Partial<PromptItem> = {}): PromptItem {
  return {
    id: "prompt-1",
    title: "Revue de PR",
    content: "Relis cette PR et liste les risques.",
    tags: ["revue"],
    category: "development",
    favorite: true,
    createdAt: 1,
    updatedAt: 2,
    ...overrides,
  };
}

let automations: AutomationRecord[] = [];
let prompts: PromptItem[] = [];
let runs: AutomationRun[] = [];

beforeEach(() => {
  useAppStore.setState({ locale: "fr", view: "automations" });
  useAutomationsStore.setState({
    automations: [],
    prompts: [],
    profiles: [
      {
        id: "profil-1",
        name: "Relecteur",
        description: "",
        avatarSeed: "reviewer",
        providerId: null,
        model: null,
        systemPrompt: "Relis.",
        tools: ["read_file"],
        maxIterations: 6,
        temperature: null,
        active: true,
        sortOrder: 0,
        createdAt: 1,
        updatedAt: 1,
      },
    ],
    tools: [
      {
        name: "read_file",
        description: "Lit un fichier",
        requiresApproval: false,
      },
    ],
    runs: [],
    loading: false,
    error: null,
    notice: null,
  });
  automations = [automation()];
  prompts = [prompt()];
  runs = [run()];
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "automations_list":
        return automations;
      case "prompts_list":
        return prompts;
      case "subagent_profiles_list":
        return useAutomationsStore.getState().profiles;
      case "tools_catalog":
        return useAutomationsStore.getState().tools;
      case "automation_runs_list":
        return runs;
      case "automation_preview_cron":
        return 1_800_000_000_000;
      case "automation_run_now":
        return run({ id: "run-now", status: "running" });
      case "automation_set_enabled":
        return undefined;
      case "automation_delete":
        return undefined;
      case "automation_save": {
        const input = (args as { automation: Record<string, unknown> }).automation;
        return automation({
          id: "auto-new",
          name: String(input.name),
          prompt: String(input.prompt),
          triggerKind: input.triggerKind as AutomationRecord["triggerKind"],
          triggerConfig: input.triggerConfig as AutomationRecord["triggerConfig"],
        });
      }
      case "prompt_save": {
        const input = (args as { prompt: Record<string, unknown> }).prompt;
        return prompt({
          id: "prompt-new",
          title: String(input.title),
          content: String(input.content),
        });
      }
      case "prompt_delete":
      case "prompt_duplicate":
        return prompt({ id: "prompt-copy", title: "Revue de PR (copie)" });
      case "automation_webhook_status":
        return { configuredPort: 38761, activePort: 38761, running: true, error: null };
      case "automation_webhook_deliveries":
        return [];
      case "connections_list":
        return [];
      case "list_providers":
        return [];
      default:
        throw new Error(`commande inattendue : ${command}`);
    }
  });
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("AutomationsView", () => {
  it("liste les automatisations et lance une exécution manuelle", async () => {
    render(<AutomationsView />);
    await waitFor(() => expect(screen.getByText("Veille quotidienne")).toBeTruthy());
    expect(screen.getByText(/cron · 0 9 \* \* \*/)).toBeTruthy();
    expect(screen.getByText("Active")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Exécuter" }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("automation_run_now", {
        id: "auto-1",
      }),
    );
  });

  it("crée une automatisation cron avec aperçu de la prochaine exécution", async () => {
    render(<AutomationsView />);
    await waitFor(() => expect(screen.getByText("Veille quotidienne")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: /Nouvelle automatisation/ }));
    fireEvent.change(screen.getByLabelText("Nom"), {
      target: { value: "Audit nocturne" },
    });
    fireEvent.change(screen.getByLabelText("Prompt"), {
      target: { value: "Audite le dépôt." },
    });
    await waitFor(() => expect(screen.getByText(/Prochaine exécution/)).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));

    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith(
        "automation_save",
        expect.objectContaining({
          automation: expect.objectContaining({
            name: "Audit nocturne",
            triggerKind: "cron",
            triggerConfig: { expression: "*/15 * * * *" },
          }),
        }),
      ),
    );
  });

  it("affiche l'historique et annule une exécution en cours", async () => {
    runs = [run({ status: "running", id: "run-live" })];
    render(<AutomationsView />);
    await waitFor(() => expect(screen.getByText("Veille quotidienne")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: /Historique/ }));
    await waitFor(() => expect(screen.getByText("En cours")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: /Annuler/ }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("automation_cancel_run", {
        runId: "run-live",
      }),
    );
  });

  it("insère un prompt de la bibliothèque dans le composer", async () => {
    const drafts: string[] = [];
    const onDraft = (event: Event) => drafts.push((event as CustomEvent<string>).detail);
    window.addEventListener("glm:composer-draft", onDraft);
    render(<AutomationsView />);
    await waitFor(() => expect(screen.getByText("Veille quotidienne")).toBeTruthy());
    fireEvent.click(screen.getByRole("tab", { name: /Prompts/ }));
    await waitFor(() => expect(screen.getByText("Revue de PR")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "Insérer" }));
    await waitFor(() => expect(drafts.length).toBe(1));
    expect(drafts[0]).toContain("Relis cette PR");
    expect(useAppStore.getState().view).toBe("chat");
    window.removeEventListener("glm:composer-draft", onDraft);
  });

  it("crée un prompt depuis la bibliothèque", async () => {
    render(<AutomationsView />);
    await waitFor(() => expect(screen.getByText("Veille quotidienne")).toBeTruthy());
    fireEvent.click(screen.getByRole("tab", { name: /Prompts/ }));
    fireEvent.click(screen.getByRole("button", { name: /Nouveau prompt/ }));
    fireEvent.change(screen.getByLabelText("Titre"), {
      target: { value: "Résumé de réunion" },
    });
    fireEvent.change(screen.getByLabelText("Contenu"), {
      target: { value: "Résume la réunion en 5 points." },
    });
    fireEvent.click(screen.getByRole("button", { name: "Créer le prompt" }));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith(
        "prompt_save",
        expect.objectContaining({
          prompt: expect.objectContaining({ title: "Résumé de réunion" }),
        }),
      ),
    );
  });

  it("affiche le statut du webhook local et applique un nouveau port à chaud", async () => {
    automations = [
      automation({
        id: "auto-webhook",
        name: "Hook local",
        triggerKind: "webhook",
        triggerConfig: {},
        actionKind: "mission",
        actionConfig: { repo: "/repo", goal: "Vérifier", verifyCommand: "cargo test" },
      }),
    ];
    let currentPort = 38761;
    vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
      switch (command) {
        case "automations_list":
          return automations;
        case "automation_webhook_status":
          return {
            configuredPort: currentPort,
            activePort: currentPort,
            running: true,
            error: null,
          };
        case "automation_webhook_info":
          return {
            url: `http://127.0.0.1:${currentPort}/webhook/auto-webhook`,
            configured: true,
            port: currentPort,
            running: true,
            activePort: currentPort,
            error: null,
            token: null,
          };
        case "automation_webhook_restart": {
          currentPort = Number((args as { port?: number }).port ?? currentPort);
          return {
            configuredPort: currentPort,
            activePort: currentPort,
            running: true,
            error: null,
          };
        }
        case "automation_webhook_test":
          return { statusCode: 202, ok: true, durationMs: 8, body: "{}" };
        case "automation_webhook_delivery_replay":
          return { statusCode: 202, ok: true, durationMs: 6, body: "{}" };
        case "automation_webhook_replay_failures":
          return { attempted: 2, succeeded: 1, failed: 1 };
        case "automation_webhook_deliveries_prune":
          return 3;
        case "automation_webhook_token_reset":
          return {
            url: `http://127.0.0.1:${currentPort}/webhook/auto-webhook`,
            configured: true,
            port: currentPort,
            running: true,
            activePort: currentPort,
            error: null,
            token: "sk-glm-test",
          };
        case "automation_webhook_deliveries":
          return [
            {
              id: 9,
              automationId: "auto-webhook",
              statusCode: 202,
              ok: true,
              runId: "run-e2e-1",
              error: null,
              durationMs: 12,
              payloadBytes: 18,
              payload: '{"event":"push"}',
              createdAt: 1_800_000_000_000,
            },
            {
              id: 10,
              automationId: "auto-webhook",
              statusCode: 202,
              ok: true,
              runId: null,
              error: null,
              skippedReason: "ignoré par condition : event equals pull_request",
              durationMs: 2,
              payloadBytes: 18,
              payload: '{"event":"pull_request"}',
              createdAt: 1_800_000_000_000,
            },
          ];
        case "automation_save": {
          const input = (args as { automation?: AutomationRecord }).automation;
          return { ...(input ?? automation()), id: "auto-webhook" };
        }
        case "automation_runs_list":
          return [];
        default:
          return [];
      }
    });
    const { container } = render(<AutomationsView />);
    await waitFor(() =>
      expect(screen.getByTestId("webhook-server-status").textContent).toContain("38761"),
    );
    const editButtons = container.querySelectorAll(".automation-card-actions .icon-button");
    // Le bouton Modifier est l'avant-dernier icône de la carte.
    fireEvent.click(editButtons[editButtons.length - 2]);
    await waitFor(() =>
      expect(screen.getByTestId("webhook-runtime-status").textContent).toContain("actif"),
    );
    const portInput = screen.getByTestId("webhook-port");
    fireEvent.change(portInput, { target: { value: "39000" } });
    fireEvent.click(screen.getByTestId("webhook-apply-port"));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("automation_webhook_restart", {
        port: 39000,
      }),
    );
    await waitFor(() =>
      expect(screen.getByTestId("webhook-runtime-status").textContent).toContain("39000"),
    );
    expect(screen.getByTestId("webhook-deliveries").textContent).toContain("HTTP 202");
    expect(screen.getByTestId("webhook-deliveries").textContent).toContain("run-e2e-1");
    fireEvent.click(screen.getByTestId("webhook-test"));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("automation_webhook_test", {
        id: "auto-webhook",
      }),
    );
    await waitFor(() =>
      expect(screen.getByTestId("webhook-test-result").textContent).toContain("HTTP 202"),
    );
    expect(screen.getByTestId("webhook-deliveries").textContent).toContain("Payload JSON");
    fireEvent.click(screen.getByTestId("webhook-replay-9"));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("automation_webhook_delivery_replay", {
        id: "auto-webhook",
        deliveryId: 9,
      }),
    );
    // Filtres statut/période.
    fireEvent.change(screen.getByTestId("webhook-filter-status"), {
      target: { value: "errors" },
    });
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("automation_webhook_deliveries", {
        id: "auto-webhook",
        limit: 50,
        ok: false,
        sinceMs: null,
      }),
    );
    fireEvent.change(screen.getByTestId("webhook-filter-period"), {
      target: { value: "7d" },
    });
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("automation_webhook_deliveries", {
        id: "auto-webhook",
        limit: 50,
        ok: false,
        sinceMs: expect.any(Number),
      }),
    );
    // Rejeu groupé des échecs, purge et copie de l'identifiant.
    fireEvent.click(screen.getByTestId("webhook-replay-failures"));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("automation_webhook_replay_failures", {
        id: "auto-webhook",
      }),
    );
    await waitFor(() =>
      expect(screen.getByTestId("webhook-test-result").textContent).toContain("1/2 réussis"),
    );
    fireEvent.click(screen.getByTestId("webhook-prune"));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("automation_webhook_deliveries_prune", {
        id: "auto-webhook",
        olderThanDays: 30,
      }),
    );
    await waitFor(() =>
      expect(screen.getByTestId("webhook-notice").textContent).toContain(
        "3 livraison(s) purgée(s)",
      ),
    );
    const writeText = vi.fn(async () => undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    fireEvent.click(screen.getByTestId("webhook-copy-id-9"));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("9"));
    expect(screen.getByTestId("webhook-copy-id-9").textContent).toContain("Copié");
    // Motif d'ignorance par condition affiché, sans bouton Rejouer.
    expect(screen.getByTestId("webhook-skipped-10").textContent).toContain("ignoré par condition");
    expect(screen.queryByTestId("webhook-replay-10")).toBeNull();
    // Éditeur de conditions de déclenchement puis enregistrement.
    fireEvent.click(screen.getByTestId("webhook-condition-add"));
    fireEvent.change(screen.getByTestId("webhook-condition-path-0"), {
      target: { value: "event" },
    });
    fireEvent.change(screen.getByTestId("webhook-condition-op-0"), {
      target: { value: "contains" },
    });
    fireEvent.change(screen.getByTestId("webhook-condition-value-0"), {
      target: { value: "push" },
    });
    fireEvent.click(screen.getByTestId("automation-form-save"));
    await waitFor(() =>
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("automation_save", {
        automation: expect.objectContaining({
          triggerConfig: {
            conditions: [{ path: "event", op: "contains", value: "push" }],
          },
        }),
      }),
    );
  });

  it("ouvre la mission liée depuis l'historique d'une action mission", async () => {
    const missionId = "12345678-1234-1234-1234-123456789abc";
    automations = [
      automation({
        id: "auto-mission",
        actionKind: "mission",
        actionConfig: { repo: "/repo", goal: "Corriger" },
      }),
    ];
    runs = [
      run({
        id: "run-mission",
        automationId: "auto-mission",
        summary: `Mission ${missionId} lancée : Corriger`,
      }),
    ];
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      switch (command) {
        case "automations_list":
          return automations;
        case "automation_runs_list":
          return runs;
        case "automation_webhook_status":
          return { configuredPort: 38761, activePort: 38761, running: true, error: null };
        case "missions_list":
          return [{ id: missionId }];
        case "mission_detail":
          return null;
        default:
          return [];
      }
    });
    render(<AutomationsView />);
    await waitFor(() => expect(screen.getByText("Veille quotidienne")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: /Historique/ }));
    const link = await screen.findByTestId("run-open-mission-run-mission");
    fireEvent.click(link);
    await waitFor(() => expect(useAppStore.getState().view).toBe("missions"));
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("missions_list");
    expect(useMissionsStore.getState().selectedId).toBe(missionId);
  });
});
