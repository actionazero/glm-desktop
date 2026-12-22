import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { AgentInfo, ProviderView } from "@glm/shared";
import { AgentGallery } from "./AgentGallery";
import { CustomAgentDialog } from "./CustomAgentDialog";
import { MissionDialog } from "./FleetView";
import { useAppStore } from "../store/app";
import { useFleetStore } from "../store/fleet";
import { createDot } from "../lib/dot";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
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
    enabled: true,
    endpoint: null,
    endpointProvider: null,
    endpointModel: null,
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
      id: "crush",
      name: "Crush",
      binary: "crush",
      installed: false,
      version: null,
      outputFormat: "plain",
      avatar: "crush",
      error: "Commande introuvable : crush",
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
  useFleetStore.setState({
    reliability: {},
    replans: [],
    agents: [],
    runs: [],
    tasks: [],
    error: null,
    loading: false,
    missionDraft: "",
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "get_settings") return {};
    if (command === "list_provider_models") return [];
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
      target: { value: "crush" },
    });
    expect(screen.getByText("Crush")).toBeTruthy();
    expect(screen.queryByText("Claude Code")).toBeNull();
  });

  it("sélectionne un agent installé", () => {
    const onToggle = vi.fn();
    render(<AgentGallery agents={catalogue} selected={[]} onToggle={onToggle} />);
    fireEvent.click(screen.getByText("OpenCode"));
    expect(onToggle).toHaveBeenCalledWith("opencode");
  });

  it("affiche les badges Routable / Validé (sonde) / Non testé et filtre par statut", () => {
    const agents = [
      agent({
        id: "opencode",
        name: "OpenCode",
        endpoint: { protocol: "openai", protocols: ["openai"] },
        probe: {
          agentId: "opencode",
          status: "validated",
          validated: true,
          outputShape: "ndjson · 2 ligne(s)",
          checkedAt: 1,
          durationMs: 42,
          error: null,
        },
      }),
      agent({
        id: "codex",
        name: "Codex CLI",
        validated: false,
        endpoint: null,
        probe: null,
      }),
    ];
    render(<AgentGallery agents={agents} />);
    const opencode = cardOf("OpenCode");
    expect(within(opencode).getByText("Routable")).toBeTruthy();
    expect(within(opencode).getByText("Validé (sonde)")).toBeTruthy();
    const codex = cardOf("Codex CLI");
    expect(within(codex).getByText("Non testé")).toBeTruthy();
    expect(within(codex).queryByText("Routable")).toBeNull();

    fireEvent.change(screen.getByRole("combobox", { name: "Filtrer par statut" }), {
      target: { value: "validated" },
    });
    expect(screen.getByText("OpenCode")).toBeTruthy();
    expect(screen.queryByText("Codex CLI")).toBeNull();
    fireEvent.change(screen.getByRole("combobox", { name: "Filtrer par statut" }), {
      target: { value: "routable" },
    });
    expect(screen.getByText("OpenCode")).toBeTruthy();
    expect(screen.queryByText("Codex CLI")).toBeNull();
    fireEvent.change(screen.getByRole("combobox", { name: "Filtrer par statut" }), {
      target: { value: "untested" },
    });
    expect(screen.queryByText("OpenCode")).toBeNull();
    expect(screen.getByText("Codex CLI")).toBeTruthy();
  });

  it("affiche les mini-stats de fiabilité sur les cartes", () => {
    useFleetStore.setState({
      reliability: {
        opencode: {
          agentId: "opencode",
          runs: 10,
          successRate: 0.9,
          avgDurationMs: 1500,
          costUsd: 0.42,
        },
      },
    });
    render(<AgentGallery agents={catalogue} />);
    const card = cardOf("OpenCode");
    expect(within(card).getByText("90 % succès")).toBeTruthy();
    expect(within(card).getByText("1.5 s moy.")).toBeTruthy();
    expect(within(card).getByText("0.42 $")).toBeTruthy();
  });

  it("expose modification et suppression d'un agent personnalisé", () => {
    const onEdit = vi.fn();
    const onDelete = vi.fn();
    render(<AgentGallery agents={catalogue} onEdit={onEdit} onDelete={onDelete} />);
    fireEvent.click(screen.getByLabelText("Modifier l'agent"));
    expect(onEdit).toHaveBeenCalledWith(expect.objectContaining({ id: "custom-1" }));
    fireEvent.click(screen.getByLabelText("Supprimer l'agent"));
    expect(onDelete).toHaveBeenCalledWith(expect.objectContaining({ id: "custom-1" }));
  });
});

describe("AgentGallery — DSH (DeepSeek Harness)", () => {
  const dshAvailable = agent({
    id: "dsh",
    name: "DSH (DeepSeek Harness)",
    binary: "dsh",
    installed: false,
    version: null,
    outputFormat: "ndjson",
    installHint: "npm install -g @deepseek-ai/dsh",
    docUrl: "https://github.com/deepseek-ai/deepseek-harness",
    avatar: "deepseek-harness",
    validated: true,
    error: "Commande introuvable : dsh",
  });
  const dshInstalled = {
    ...dshAvailable,
    binary: "/usr/bin/dsh",
    installed: true,
    version: "0.3.0-rc.2",
    error: null,
  };

  it("affiche DSH installé avec version, doc, avatar bleu et toggle", () => {
    const onEnabledChange = vi.fn();
    render(<AgentGallery agents={[dshInstalled]} onEnabledChange={onEnabledChange} />);
    expect(screen.getByText("Installés")).toBeTruthy();
    expect(screen.queryByText("Disponibles")).toBeNull();
    const card = cardOf("DSH (DeepSeek Harness)");
    expect(within(card).getByText("/usr/bin/dsh")).toBeTruthy();
    expect(within(card).getByText("installé")).toBeTruthy();
    expect(within(card).getByText("0.3.0-rc.2")).toBeTruthy();
    const doc = within(card).getByRole("link", { name: /Documentation/ });
    expect(doc.getAttribute("href")).toBe("https://github.com/deepseek-ai/deepseek-harness");
    // Avatar procédural au ton DeepSeek (bleu).
    const avatar = card.querySelector("[data-seed]");
    expect(avatar?.getAttribute("data-seed")).toBe("deepseek-harness");
    expect(createDot("deepseek-harness").body).toBe("#61d7ff");

    const toggle = within(card).getByRole("switch");
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(toggle);
    expect(onEnabledChange).toHaveBeenCalledWith("dsh", false);
  });

  it("affiche DSH disponible avec hint copiable et compteur Disponibles", async () => {
    const writeText = vi.fn(async () => undefined);
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText },
      configurable: true,
    });
    render(<AgentGallery agents={[dshAvailable]} searchable />);
    expect(screen.getByText("Disponibles")).toBeTruthy();
    const groupHead = screen.getByText("Disponibles").closest(".agent-group-head") as HTMLElement;
    expect(within(groupHead).getByText("1")).toBeTruthy();
    const card = cardOf("DSH (DeepSeek Harness)");
    expect(within(card).getByText("Disponible")).toBeTruthy();
    expect(within(card).getByText("dsh")).toBeTruthy();
    expect(within(card).getByText("npm install -g @deepseek-ai/dsh")).toBeTruthy();
    const doc = within(card).getByRole("link", { name: /Documentation/ });
    expect(doc.getAttribute("href")).toBe("https://github.com/deepseek-ai/deepseek-harness");
    fireEvent.click(
      within(card).getByRole("button", {
        name: "Copier la commande d'installation",
      }),
    );
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("npm install -g @deepseek-ai/dsh"));
  });
});

describe("CustomAgentDialog", () => {
  it("teste un agent et affiche la sortie", async () => {
    render(
      <CustomAgentDialog initial={null} onClose={() => undefined} onSaved={() => undefined} />,
    );
    fireEvent.change(screen.getByPlaceholderText("Mon agent"), {
      target: { value: "Mon agent" },
    });
    fireEvent.change(
      screen.getByPlaceholderText('monagent run --prompt "{{mission}}" --cwd "{{cwd}}"'),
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
      <CustomAgentDialog initial={null} onClose={() => undefined} onSaved={() => undefined} />,
    );
    fireEvent.change(screen.getByPlaceholderText("Mon agent"), {
      target: { value: "Mon agent" },
    });
    fireEvent.change(
      screen.getByPlaceholderText('monagent run --prompt "{{mission}}" --cwd "{{cwd}}"'),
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

/* ---------- Flotte : activation et endpoints ---------- */

function providerView(
  id: string,
  name: string,
  overrides: Partial<ProviderView> = {},
): ProviderView {
  return {
    provider: {
      id,
      name,
      protocol: "openai",
      baseUrl: `https://${id}.local/v1`,
      enabled: true,
      isBuiltin: false,
      createdAt: 1,
      updatedAt: 1,
    },
    hasKey: true,
    keyHint: null,
    local: false,
    ...overrides,
  };
}

const PROVIDERS: ProviderView[] = [
  providerView("prov-gw", "Ma passerelle", { local: true }),
  providerView("prov-local", "Local", { hasKey: false, local: true }),
  providerView("prov-off", "Fournisseur coupé", {
    provider: {
      id: "prov-off",
      name: "Fournisseur coupé",
      protocol: "openai",
      baseUrl: "https://off.local/v1",
      enabled: false,
      isBuiltin: false,
      createdAt: 1,
      updatedAt: 1,
    },
  }),
];

function fleetCatalogue(): AgentInfo[] {
  return [
    agent({ endpoint: { protocol: "openai" } }),
    agent({
      id: "claude-code",
      name: "Claude Code",
      binary: "/home/me/.local/bin/claude",
      avatar: "claude-code",
      endpoint: { protocol: "anthropic" },
      enabled: false,
    }),
    agent({
      id: "gemini",
      name: "Gemini CLI",
      binary: "/home/me/.local/bin/gemini",
      avatar: "gemini",
      endpoint: { protocol: "gemini" },
    }),
    agent({
      id: "copilot",
      name: "GitHub Copilot",
      binary: "/usr/bin/copilot",
      avatar: "copilot",
      endpoint: null,
    }),
  ];
}

/** Carte d'un agent (le nom est unique par carte dans ces fixtures). */
function cardOf(name: string): HTMLElement {
  const card = screen.getByText(name).closest(".agent-card");
  if (!card) throw new Error(`Carte introuvable pour ${name}`);
  return card as HTMLElement;
}

describe("flotte : activation des agents", () => {
  it("compte les agents actifs et bascule l'activation", () => {
    const onEnabledChange = vi.fn();
    render(<AgentGallery agents={fleetCatalogue()} onEnabledChange={onEnabledChange} />);

    expect(screen.getByText("3 activé(s) dans la flotte")).toBeTruthy();
    expect(screen.getAllByText("Hors flotte")).toHaveLength(1);
    expect(screen.getAllByText("Dans la flotte")).toHaveLength(3);

    // Agent désactivé : le libellé invite à l'activer.
    const claudeSwitch = within(cardOf("Claude Code")).getByRole("switch");
    expect(claudeSwitch.getAttribute("aria-checked")).toBe("false");
    expect(claudeSwitch.getAttribute("aria-label")).toBe("Activer dans la flotte");
    expect(cardOf("Claude Code").classList.contains("is-disabled")).toBe(true);

    fireEvent.click(claudeSwitch);
    expect(onEnabledChange).toHaveBeenCalledTimes(1);
    expect(onEnabledChange).toHaveBeenLastCalledWith("claude-code", true);

    // Agent activé : un clic le retire de la flotte.
    const openSwitch = within(cardOf("OpenCode")).getByRole("switch");
    expect(openSwitch.getAttribute("aria-checked")).toBe("true");
    expect(openSwitch.getAttribute("aria-label")).toBe("Désactiver dans la flotte");
    fireEvent.click(openSwitch);
    expect(onEnabledChange).toHaveBeenLastCalledWith("opencode", false);
  });

  it("ne montre ni interrupteur ni compteur sans gestion de flotte", () => {
    render(<AgentGallery agents={fleetCatalogue()} />);
    expect(screen.queryByRole("switch")).toBeNull();
    expect(screen.queryByText(/activé\(s\) dans la flotte/)).toBeNull();
  });
});

describe("flotte : endpoints par agent", () => {
  it("distingue les agents à endpoint de ceux liés au compte", () => {
    render(
      <AgentGallery
        agents={fleetCatalogue()}
        onEndpointChange={() => undefined}
        providers={PROVIDERS}
      />,
    );

    const openCard = cardOf("OpenCode");
    expect(
      within(openCard).getByRole("combobox", {
        name: "OpenCode — Fournisseur",
      }),
    ).toBeTruthy();
    expect(within(openCard).getByText("Compatible OpenAI")).toBeTruthy();
    expect(within(cardOf("Claude Code")).getByText("Anthropic")).toBeTruthy();
    expect(within(cardOf("Gemini CLI")).getByText("Gemini")).toBeTruthy();
    // Aucun fournisseur choisi : le sélecteur modèle est présent mais désactivé.
    const modelSelect = within(openCard).getByRole("combobox", {
      name: "Modèle",
    }) as HTMLSelectElement;
    expect(modelSelect.disabled).toBe(true);

    // Agent lié à son compte : badge explicite et tooltip, aucune liaison.
    const copilotCard = cardOf("GitHub Copilot");
    expect(within(copilotCard).getByText("Routage non supporté par cet agent")).toBeTruthy();
    expect(
      within(copilotCard).getByTitle(
        "Cet agent ne permet pas de choisir un fournisseur arbitraire : il utilise son propre compte ou sa configuration locale.",
      ),
    ).toBeTruthy();
    expect(within(copilotCard).queryByRole("combobox")).toBeNull();
    expect(within(copilotCard).queryByPlaceholderText("Modèle")).toBeNull();
  });

  it("liste les fournisseurs actifs et transmet le choix", () => {
    const onEndpointChange = vi.fn();
    render(
      <AgentGallery
        agents={fleetCatalogue()}
        onEndpointChange={onEndpointChange}
        providers={PROVIDERS}
      />,
    );

    const select = within(cardOf("OpenCode")).getByRole("combobox", {
      name: "OpenCode — Fournisseur",
    }) as HTMLSelectElement;
    const options = Array.from(select.options).map((option) => option.value);
    // Le fournisseur désactivé est exclu ; l'option vide = config par défaut.
    expect(options).toEqual(["", "prov-gw", "prov-local"]);
    const labels = Array.from(select.options).map((o) => o.textContent);
    expect(labels).toEqual([
      "Configuration par défaut de l'agent",
      "Ma passerelle",
      "Local (sans clé)",
    ]);

    fireEvent.change(select, { target: { value: "prov-gw" } });
    expect(onEndpointChange).toHaveBeenCalledWith("opencode", "prov-gw", null);
  });

  it("retire la liaison quand on revient à la configuration par défaut", () => {
    const onEndpointChange = vi.fn();
    const agents = fleetCatalogue();
    agents[0] = {
      ...agents[0],
      endpointProvider: "prov-gw",
      endpointModel: "gpt-4o-mini",
    };
    render(
      <AgentGallery agents={agents} onEndpointChange={onEndpointChange} providers={PROVIDERS} />,
    );

    const select = within(cardOf("OpenCode")).getByRole("combobox", {
      name: "OpenCode — Fournisseur",
    }) as HTMLSelectElement;
    expect(select.value).toBe("prov-gw");
    fireEvent.change(select, { target: { value: "" } });
    expect(onEndpointChange).toHaveBeenCalledWith("opencode", null, "gpt-4o-mini");
  });

  it("engage le modèle au blur et l'efface s'il est vidé", async () => {
    const onEndpointChange = vi.fn();
    const agents = fleetCatalogue();
    agents[0] = {
      ...agents[0],
      endpointProvider: "prov-gw",
      endpointModel: "gpt-4o-mini",
    };
    const { rerender } = render(
      <AgentGallery agents={agents} onEndpointChange={onEndpointChange} providers={PROVIDERS} />,
    );

    // Aucun modèle détecté : le champ reste en saisie libre.
    const input = (await within(cardOf("OpenCode")).findByPlaceholderText(
      "Modèle",
    )) as HTMLInputElement;
    expect(input.value).toBe("gpt-4o-mini");
    expect(
      within(cardOf("OpenCode")).getByText("Aucun modèle détecté — saisie libre du nom"),
    ).toBeTruthy();

    // La frappe seule n'appelle pas le backend.
    fireEvent.change(input, { target: { value: "qwen3-coder" } });
    await waitFor(() => expect(input.value).toBe("qwen3-coder"));
    expect(onEndpointChange).not.toHaveBeenCalled();

    fireEvent.blur(input);
    expect(onEndpointChange).toHaveBeenCalledTimes(1);
    expect(onEndpointChange).toHaveBeenLastCalledWith("opencode", "prov-gw", "qwen3-coder");

    // Retour du parent : la prop reflète le modèle enregistré, un blur
    // supplémentaire ne redéclenche rien.
    const saved = fleetCatalogue();
    saved[0] = {
      ...saved[0],
      endpointProvider: "prov-gw",
      endpointModel: "qwen3-coder",
    };
    rerender(
      <AgentGallery agents={saved} onEndpointChange={onEndpointChange} providers={PROVIDERS} />,
    );
    const synced = (await within(cardOf("OpenCode")).findByPlaceholderText(
      "Modèle",
    )) as HTMLInputElement;
    expect(synced.value).toBe("qwen3-coder");
    fireEvent.blur(synced);
    expect(onEndpointChange).toHaveBeenCalledTimes(1);

    // Champ vidé : le modèle est retiré (null).
    fireEvent.change(synced, { target: { value: "   " } });
    fireEvent.blur(synced);
    expect(onEndpointChange).toHaveBeenLastCalledWith("opencode", "prov-gw", null);
  });
  it("détecte les modèles du fournisseur choisi et propose la liste", async () => {
    const onEndpointChange = vi.fn();
    const agents = fleetCatalogue();
    agents[0] = {
      ...agents[0],
      endpointProvider: "prov-gw",
      endpointModel: null,
    };
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "list_provider_models") {
        return [{ name: "glm-4.6" }, { name: "gpt-4o-mini" }];
      }
      return {};
    });

    render(
      <AgentGallery agents={agents} onEndpointChange={onEndpointChange} providers={PROVIDERS} />,
    );

    const select = (await within(cardOf("OpenCode")).findByRole("combobox", {
      name: "Modèle",
    })) as HTMLSelectElement;
    // La détection part toute seule dès qu'un fournisseur est associé.
    expect(invoke).toHaveBeenCalledWith("list_provider_models", {
      providerId: "prov-gw",
    });
    const options = Array.from(select.options).map((option) => option.value);
    expect(options).toEqual(["", "glm-4.6", "gpt-4o-mini"]);
    const labels = Array.from(select.options).map((o) => o.textContent);
    expect(labels[0]).toBe("Modèle par défaut du fournisseur");

    // Choisir dans la liste enregistre le modèle immédiatement.
    fireEvent.change(select, { target: { value: "glm-4.6" } });
    expect(onEndpointChange).toHaveBeenCalledWith("opencode", "prov-gw", "glm-4.6");
  });

  it("garde la valeur enregistrée hors liste et revient au défaut", async () => {
    const onEndpointChange = vi.fn();
    const agents = fleetCatalogue();
    agents[0] = {
      ...agents[0],
      endpointProvider: "prov-gw",
      endpointModel: "modele-maison",
    };
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "list_provider_models") {
        return [{ name: "glm-4.6" }];
      }
      return {};
    });

    render(
      <AgentGallery agents={agents} onEndpointChange={onEndpointChange} providers={PROVIDERS} />,
    );

    const select = (await within(cardOf("OpenCode")).findByRole("combobox", {
      name: "Modèle",
    })) as HTMLSelectElement;
    expect(select.value).toBe("modele-maison");
    const options = Array.from(select.options).map((option) => option.value);
    // Le modèle enregistré reste sélectionnable même s'il n'est plus détecté.
    expect(options).toEqual(["", "modele-maison", "glm-4.6"]);

    fireEvent.change(select, { target: { value: "" } });
    expect(onEndpointChange).toHaveBeenCalledWith("opencode", "prov-gw", null);
  });

  it("retombe sur la saisie libre si la détection échoue", async () => {
    const agents = fleetCatalogue();
    agents[0] = {
      ...agents[0],
      endpointProvider: "prov-gw",
      endpointModel: "gpt-4o-mini",
    };
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "list_provider_models") throw new Error("401");
      return {};
    });

    render(
      <AgentGallery agents={agents} onEndpointChange={() => undefined} providers={PROVIDERS} />,
    );

    const input = (await within(cardOf("OpenCode")).findByPlaceholderText(
      "Modèle",
    )) as HTMLInputElement;
    expect(input.value).toBe("gpt-4o-mini");
    expect(
      within(cardOf("OpenCode")).getByText("Aucun modèle détecté — saisie libre du nom"),
    ).toBeTruthy();
  });
});

describe("mission : seuls les agents de la flotte sont proposés", () => {
  beforeEach(() => {
    useFleetStore.setState({
      agents: fleetCatalogue(),
      runs: [],
      error: null,
      loading: false,
      missionDraft: "",
    });
  });

  it("masque les agents désactivés et le signale", async () => {
    render(<MissionDialog onClose={() => undefined} />);

    // Trois agents actifs et installés : OpenCode, Gemini CLI, GitHub Copilot.
    expect(await screen.findByText("OpenCode")).toBeTruthy();
    expect(screen.getByText("Gemini CLI")).toBeTruthy();
    expect(screen.getByText("GitHub Copilot")).toBeTruthy();
    // Claude Code est désactivé : absent de la mission.
    expect(screen.queryByText("Claude Code")).toBeNull();

    expect(
      screen.getByText("1 agent(s) désactivé(s) — activez-les dans « Gérer les agents »."),
    ).toBeTruthy();
  });

  it("laisse choisir un agent actif pour la mission", async () => {
    render(<MissionDialog onClose={() => undefined} />);
    const card = await waitFor(() => cardOf("GitHub Copilot"));
    expect(card.getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(card);
    await waitFor(() => expect(cardOf("GitHub Copilot").getAttribute("aria-pressed")).toBe("true"));
  });

  it("suggère l'agent le plus fiable seulement avec au moins 5 runs", async () => {
    useFleetStore.setState({
      reliability: {
        opencode: {
          agentId: "opencode",
          runs: 6,
          successRate: 0.83,
          avgDurationMs: 2000,
          costUsd: 0.5,
        },
        gemini: {
          agentId: "gemini",
          runs: 4,
          successRate: 1,
          avgDurationMs: 1000,
          costUsd: 0.1,
        },
      },
    });
    const { unmount } = render(<MissionDialog onClose={() => undefined} />);
    const chip = await screen.findByRole("button", {
      name: /Recommandé : OpenCode \(83 % sur 6 runs\)/,
    });
    const before = chip.getAttribute("aria-pressed");
    fireEvent.click(chip);
    expect(chip.getAttribute("aria-pressed")).not.toBe(before);
    unmount();

    useFleetStore.setState({
      reliability: {
        opencode: {
          agentId: "opencode",
          runs: 4,
          successRate: 0.8,
          avgDurationMs: 2000,
          costUsd: 0.5,
        },
      },
    });
    render(<MissionDialog onClose={() => undefined} />);
    expect(await screen.findByText("OpenCode")).toBeTruthy();
    expect(screen.queryByText(/Recommandé/)).toBeNull();
  });
});
