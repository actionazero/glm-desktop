import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { AgentInfo } from "@glm/shared";
import { useFleetStore } from "./fleet";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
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
    enabled: true,
    endpoint: { protocol: "openai" },
    endpointProvider: null,
    endpointModel: null,
    ...overrides,
  };
}

beforeEach(() => {
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockResolvedValue(undefined);
  useFleetStore.setState({
    agents: [
      agent(),
      agent({ id: "copilot", name: "GitHub Copilot", endpoint: null }),
    ],
    runs: [],
    loading: false,
    error: null,
    missionOpen: false,
    missionDraft: "",
  });
});

describe("useFleetStore — activation", () => {
  it("met à jour l'agent de façon optimiste puis persiste", async () => {
    await useFleetStore.getState().setEnabled("opencode", false);

    const agents = useFleetStore.getState().agents;
    expect(agents.find((a) => a.id === "opencode")?.enabled).toBe(false);
    // Les autres agents ne bougent pas.
    expect(agents.find((a) => a.id === "copilot")?.enabled).toBe(true);
    expect(invoke).toHaveBeenCalledWith("set_agent_enabled", {
      id: "opencode",
      enabled: false,
    });
    expect(useFleetStore.getState().error).toBeNull();
  });

  it("restaure l'état et remonte l'erreur si la commande échoue", async () => {
    vi.mocked(invoke).mockRejectedValueOnce(new Error("réglage refusé"));

    await useFleetStore.getState().setEnabled("opencode", false);

    const agents = useFleetStore.getState().agents;
    expect(agents.find((a) => a.id === "opencode")?.enabled).toBe(true);
    expect(useFleetStore.getState().error).toContain("réglage refusé");
  });

  it("réactive un agent désactivé", async () => {
    useFleetStore.setState({
      agents: [agent({ enabled: false })],
    });

    await useFleetStore.getState().setEnabled("opencode", true);

    expect(useFleetStore.getState().agents[0].enabled).toBe(true);
    expect(invoke).toHaveBeenCalledWith("set_agent_enabled", {
      id: "opencode",
      enabled: true,
    });
  });
});

describe("useFleetStore — endpoint", () => {
  it("associe un fournisseur et un modèle à l'agent", async () => {
    await useFleetStore.getState().setEndpoint("opencode", "prov-gw", "gpt-4o-mini");

    const opencode = useFleetStore.getState().agents.find((a) => a.id === "opencode");
    expect(opencode?.endpointProvider).toBe("prov-gw");
    expect(opencode?.endpointModel).toBe("gpt-4o-mini");
    expect(invoke).toHaveBeenCalledWith("set_agent_endpoint", {
      id: "opencode",
      providerId: "prov-gw",
      model: "gpt-4o-mini",
    });
  });

  it("efface le modèle quand on revient à la configuration par défaut", async () => {
    useFleetStore.setState({
      agents: [
        agent({ endpointProvider: "prov-gw", endpointModel: "gpt-4o-mini" }),
      ],
    });

    await useFleetStore.getState().setEndpoint("opencode", null, "gpt-4o-mini");

    const opencode = useFleetStore.getState().agents[0];
    expect(opencode.endpointProvider).toBeNull();
    expect(opencode.endpointModel).toBeNull();
    expect(invoke).toHaveBeenCalledWith("set_agent_endpoint", {
      id: "opencode",
      providerId: null,
      model: "gpt-4o-mini",
    });
  });

  it("restaure l'état et remonte l'erreur si la commande échoue", async () => {
    vi.mocked(invoke).mockRejectedValueOnce(new Error("agent lié au compte"));

    await useFleetStore.getState().setEndpoint("copilot", "prov-gw", "gpt-4o-mini");

    const copilot = useFleetStore.getState().agents.find((a) => a.id === "copilot");
    expect(copilot?.endpointProvider).toBeNull();
    expect(copilot?.endpointModel).toBeNull();
    expect(useFleetStore.getState().error).toContain("agent lié au compte");
  });
});
