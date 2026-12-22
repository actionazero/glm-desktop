import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { AgentInfo, AgentRun, ProviderView } from "@glm/shared";
import { AgentGallery } from "./AgentGallery";
import { CustomAgentDialog } from "./CustomAgentDialog";
import { FleetView } from "./FleetView";
import { useAppStore } from "../store/app";
import { useFleetStore } from "../store/fleet";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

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
  providerView("prov-gw", "Ma passerelle"),
  providerView("prov-local", "Local", { hasKey: false, local: true }),
];

function agent(overrides: Partial<AgentInfo> = {}): AgentInfo {
  return {
    id: "opencode",
    name: "OpenCode",
    binary: "/usr/bin/opencode",
    installed: true,
    version: "2.5.1",
    kind: "builtin",
    outputFormat: "ndjson",
    installHint: "curl -fsSL https://opencode.ai/install | bash",
    docUrl: "https://opencode.ai/docs/",
    avatar: "opencode",
    error: null,
    validated: true,
    enabled: true,
    endpoint: { protocol: "openai", protocols: ["openai", "anthropic", "gemini"] },
    endpointProvider: null,
    endpointModel: null,
    ...overrides,
  };
}

const ALL_PROTOCOLS: AgentInfo["endpoint"] = {
  protocol: "openai",
  protocols: ["openai", "anthropic", "gemini"],
};

const ROUTABLE: Array<[string, string, AgentInfo["endpoint"]]> = [
  ["claude-code", "Claude Code", { protocol: "anthropic", protocols: ["anthropic"] }],
  ["opencode", "OpenCode", ALL_PROTOCOLS],
  ["codex", "Codex CLI", { protocol: "openai", protocols: ["openai"] }],
  ["gemini", "Gemini CLI", { protocol: "gemini", protocols: ["gemini"] }],
  ["aider", "Aider", { protocol: "openai", protocols: ["openai"] }],
  ["goose", "Goose", { protocol: "openai", protocols: ["openai"] }],
  ["qwen", "Qwen Code", { protocol: "openai", protocols: ["openai"] }],
  ["hermes", "Hermes Agent", { protocol: "openai", protocols: ["openai", "anthropic"] }],
  ["dsh", "DSH (DeepSeek Harness)", ALL_PROTOCOLS],
  ["copilot", "GitHub Copilot CLI", { protocol: "openai", protocols: ["openai"] }],
  ["iflow", "iFlow CLI", { protocol: "openai", protocols: ["openai"] }],
  ["kimi", "Kimi Code", { protocol: "openai", protocols: ["openai"] }],
  ["amp", "Amp", ALL_PROTOCOLS],
  ["droid", "Droid", ALL_PROTOCOLS],
  ["crush", "Crush", ALL_PROTOCOLS],
  ["cursor", "Cursor CLI", { protocol: "openai", protocols: ["openai"] }],
  ["cline", "Cline CLI", ALL_PROTOCOLS],
  ["plandex", "Plandex", ALL_PROTOCOLS],
  ["pi", "Pi Coding Agent", ALL_PROTOCOLS],
  ["openclaw", "OpenClaw", ALL_PROTOCOLS],
  ["antigravity", "Antigravity CLI", { protocol: "gemini", protocols: ["gemini"] }],
  ["kiro", "Kiro CLI", { protocol: "openai", protocols: ["openai"] }],
  ["vibe", "Mistral Vibe", ALL_PROTOCOLS],
];

// Le registre intégré n'a plus d'agent « compte uniquement » (Amazon Q a
// migré vers Kiro) ; on garde un cas synthétique pour vérifier le badge.
const NON_ROUTABLE = [["legacy-account", "Agent compte uniquement"]] as const;

function cardOf(name: string): HTMLElement {
  const card = screen.getByText(name).closest(".agent-card");
  if (!card) throw new Error(`Carte introuvable pour ${name}`);
  return card as HTMLElement;
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr" });
  useFleetStore.setState({
    agents: [],
    runs: [],
    error: null,
    loading: false,
    missionDraft: "",
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "list_provider_models") return [];
    if (command === "custom_agent_save") {
      return {
        id: "custom-new",
        name: "Mon agent",
        avatarSeed: "mon-agent",
        detectionCommand: "monagent --version",
        commandTemplate: 'monagent "{{mission}}"',
        outputFormat: "plain",
        env: "{}",
        docUrl: "",
        createdAt: 1,
        updatedAt: 1,
      };
    }
    if (command === "detect_agents") return [];
    if (command === "list_agent_runs") return [];
    if (command === "list_providers") return PROVIDERS;
    return undefined;
  });
});

afterEach(() => {
  cleanup();
});

describe("routage provider/modèle de la Flotte", () => {
  it("expose fournisseur ET modèle sur chaque agent routable, et un badge explicite sinon", () => {
    const agents: AgentInfo[] = [
      ...ROUTABLE.map(([id, name, endpoint]) =>
        agent({ id, name, binary: `/usr/bin/${id}`, endpoint }),
      ),
      ...NON_ROUTABLE.map(([id, name]) =>
        agent({
          id,
          name,
          binary: `/usr/bin/${id}`,
          endpoint: null,
        }),
      ),
      agent({
        id: "custom-1",
        name: "Mon agent personnalisé",
        kind: "custom",
        binary: "/home/me/bin/mon-agent",
        endpoint: { protocol: "openai", protocols: ["openai", "anthropic"] },
      }),
    ];
    render(
      <AgentGallery agents={agents} onEndpointChange={() => undefined} providers={PROVIDERS} />,
    );

    for (const [, name, endpoint] of ROUTABLE) {
      const card = cardOf(name);
      expect(within(card).getByRole("combobox", { name: `${name} — Fournisseur` })).toBeTruthy();
      const model = within(card).getByRole("combobox", { name: "Modèle" });
      expect(model).toBeTruthy();
      if (endpoint?.protocols && endpoint.protocols.length > 1) {
        expect(within(card).getByText(/Compatible OpenAI \/ Anthropic/)).toBeTruthy();
      }
    }

    const customCard = cardOf("Mon agent personnalisé");
    expect(within(customCard).getByText("Compatible OpenAI / Anthropic")).toBeTruthy();
    expect(
      within(customCard).getByRole("combobox", { name: "Mon agent personnalisé — Fournisseur" }),
    ).toBeTruthy();

    for (const [, name] of NON_ROUTABLE) {
      const card = cardOf(name);
      const badge = within(card).getByText("Routage non supporté par cet agent");
      expect(badge.getAttribute("title")).toBe(
        "Cet agent ne permet pas de choisir un fournisseur arbitraire : il utilise son propre compte ou sa configuration locale.",
      );
      expect(within(card).queryByRole("combobox")).toBeNull();
    }
  });

  it("ne propose à chaque agent que les fournisseurs au protocole compatible", () => {
    const providers = [
      providerView("prov-openai", "Fournisseur OpenAI"),
      providerView("prov-anthropic", "Fournisseur Anthropic", {
        provider: {
          ...providerView("prov-anthropic", "Fournisseur Anthropic").provider,
          protocol: "anthropic",
          baseUrl: "https://anthropic.local",
        },
      }),
      providerView("prov-gemini", "Fournisseur Gemini", {
        provider: {
          ...providerView("prov-gemini", "Fournisseur Gemini").provider,
          protocol: "google",
          baseUrl: "https://gemini.local",
        },
      }),
    ];
    const agents: AgentInfo[] = [
      agent({
        id: "claude-code",
        name: "Claude Code",
        endpoint: { protocol: "anthropic", protocols: ["anthropic"] },
      }),
      agent({
        id: "codex",
        name: "Codex CLI",
        endpoint: { protocol: "openai", protocols: ["openai"] },
      }),
      agent({
        id: "antigravity",
        name: "Antigravity CLI",
        endpoint: { protocol: "gemini", protocols: ["gemini"] },
      }),
      agent({
        id: "opencode",
        name: "OpenCode",
        endpoint: ALL_PROTOCOLS,
      }),
    ];
    render(
      <AgentGallery agents={agents} onEndpointChange={() => undefined} providers={providers} />,
    );

    const optionsOf = (name: string): string[] => {
      const select = within(cardOf(name)).getByRole("combobox", {
        name: `${name} — Fournisseur`,
      }) as HTMLSelectElement;
      return Array.from(select.options).map((option) => option.textContent ?? "");
    };
    const automatic = "Configuration par défaut de l'agent";
    expect(optionsOf("Claude Code")).toEqual([automatic, "Fournisseur Anthropic"]);
    expect(optionsOf("Codex CLI")).toEqual([automatic, "Fournisseur OpenAI"]);
    expect(optionsOf("Antigravity CLI")).toEqual([automatic, "Fournisseur Gemini"]);
    expect(optionsOf("OpenCode")).toEqual([
      automatic,
      "Fournisseur OpenAI",
      "Fournisseur Anthropic",
      "Fournisseur Gemini",
    ]);
  });

  it("configure un agent personnalisé avec fournisseur et modèle optionnels", async () => {
    render(
      <CustomAgentDialog
        initial={null}
        providers={PROVIDERS}
        onClose={() => undefined}
        onSaved={async () => undefined}
      />,
    );
    fireEvent.change(screen.getByPlaceholderText("Mon agent"), {
      target: { value: "Mon agent" },
    });
    fireEvent.change(
      screen.getByPlaceholderText('monagent run --prompt "{{mission}}" --cwd "{{cwd}}"'),
      { target: { value: 'monagent "{{mission}}"' } },
    );
    const providerSelect = screen.getByRole("combobox", {
      name: "Mon agent — Fournisseur",
    }) as HTMLSelectElement;
    expect(screen.getByRole("combobox", { name: "Modèle" })).toBeTruthy();
    fireEvent.change(providerSelect, { target: { value: "prov-gw" } });
    const modelInput = (await screen.findByPlaceholderText("Modèle")) as HTMLInputElement;
    fireEvent.change(modelInput, { target: { value: "glm-4.6" } });
    fireEvent.blur(modelInput);
    const saveButton = screen.getByRole("button", {
      name: /Enregistrer/,
    }) as HTMLButtonElement;
    await waitFor(() => expect(saveButton.disabled).toBe(false));
    fireEvent.click(saveButton);
    await waitFor(
      () =>
        expect(invoke).toHaveBeenCalledWith("custom_agent_save", {
          input: expect.objectContaining({
            name: "Mon agent",
            endpointProvider: "prov-gw",
            endpointModel: "glm-4.6",
          }),
        }),
      { timeout: 5000 },
    );
    await waitFor(
      () =>
        expect(invoke).toHaveBeenCalledWith("set_agent_endpoint", {
          id: "custom-new",
          providerId: "prov-gw",
          model: "glm-4.6",
        }),
      { timeout: 5000 },
    );
  });

  it("affiche le badge fournisseur/modèle effectif sur chaque carte de run", async () => {
    const baseRun: AgentRun = {
      id: "run-provider",
      repo: "/tmp/projet",
      agent: "codex",
      task: "Mission routée",
      worktree: "",
      branch: "",
      mode: "direct",
      status: "done",
      exitCode: 0,
      output: "OK",
      diff: "",
      filesChanged: 0,
      insertions: 0,
      deletions: 0,
      providerId: "prov-gw",
      providerName: "Ma passerelle",
      model: "glm-4.6",
      createdAt: 1,
      updatedAt: 2,
    };
    const defaultRun: AgentRun = {
      ...baseRun,
      id: "run-default",
      agent: "aider",
      task: "Mission par défaut",
      providerId: null,
      providerName: null,
      model: null,
    };
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "detect_agents") {
        return [agent({ id: "codex", name: "Codex CLI" }), agent({ id: "aider", name: "Aider" })];
      }
      if (command === "list_agent_runs") return [baseRun, defaultRun];
      if (command === "list_providers") return PROVIDERS;
      return null;
    });
    render(<FleetView />);
    const providerBadge = await screen.findByText("Ma passerelle · glm-4.6");
    expect(providerBadge.getAttribute("title")).toBe("Fournisseur et modèle effectifs de ce run");
    expect(await screen.findByText("Configuration par défaut de l'agent")).toBeTruthy();
  });
});
