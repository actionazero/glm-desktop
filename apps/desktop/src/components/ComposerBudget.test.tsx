import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { AgentBudget } from "@glm/shared";
import { Composer } from "./Composer";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useWorkspaceStore } from "../store/workspace";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

function budget(overrides: Partial<AgentBudget> = {}): AgentBudget {
  return {
    sessionId: "s1",
    messageId: "m1",
    used: 30,
    total: 30,
    mode: "code",
    exhausted: false,
    checkpoint: null,
    ...overrides,
  };
}

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    runtime: "tauri",
    enterToSend: true,
    effort: "medium",
  });
  useChatStore.setState({
    status: "idle",
    selectedModel: "qwen4:latest",
    models: [],
    modelsError: null,
    attachments: [],
    bots: [],
    voice: null,
    budget: null,
    checkpoint: null,
  });
  useWorkspaceStore.setState({ workingDir: "/home/azero/Work" });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("Composer et témoin de budget", () => {
  it("rend la reprise comme témoin de la ligne méta, pas comme pilule sous le composer", () => {
    useChatStore.setState({
      budget: budget({ exhausted: true, checkpoint: "Bilan et prochaine étape." }),
    });
    const { container } = render(<Composer />);

    expect(container.querySelector(".budget-resume")).toBeNull();
    expect(container.querySelector(".cta-button")).toBeNull();

    const witness = container.querySelector(".composer-budget.is-action");
    expect(witness).not.toBeNull();
    expect(witness?.tagName).toBe("BUTTON");
    expect(witness?.closest(".composer-meta")).not.toBeNull();
    // Le libellé complet reste accessible (title + aria), le texte visible est court.
    expect(witness?.getAttribute("aria-label")).toBe(
      "Continuer l'exécution (Réinitialiser le budget)",
    );
    expect(witness?.getAttribute("title")).toContain("Continuer l'exécution");
    expect(witness?.textContent).toContain("Continuer");
    expect(witness?.textContent).toContain("30/30");
  });

  it("reprend l'exécution au clic sur le témoin", () => {
    useChatStore.setState({
      budget: budget({ exhausted: true, checkpoint: "Bilan et prochaine étape." }),
    });
    const { container } = render(<Composer />);
    fireEvent.click(
      container.querySelector(".composer-budget.is-action") as HTMLButtonElement,
    );
    expect(vi.mocked(invoke)).toHaveBeenCalledWith(
      "resume_generation",
      expect.objectContaining({ sessionId: "s1", messageId: "m1" }),
    );
  });

  it("reste un simple témoin quand le budget n'est pas épuisé", () => {
    useChatStore.setState({ budget: budget({ used: 4, total: 30, exhausted: false }) });
    const { container } = render(<Composer />);
    const witness = container.querySelector(".composer-budget");
    expect(witness?.tagName).toBe("SPAN");
    expect(witness?.classList.contains("is-action")).toBe(false);
    expect(witness?.textContent).toContain("4/30");
  });

  it("reste un simple témoin si le budget est épuisé sans bilan", () => {
    useChatStore.setState({ budget: budget({ exhausted: true, checkpoint: null }) });
    const { container } = render(<Composer />);
    const witness = container.querySelector(".composer-budget");
    expect(witness?.tagName).toBe("SPAN");
    expect(witness?.classList.contains("is-exhausted")).toBe(true);
    expect(container.querySelector(".composer-budget.is-action")).toBeNull();
  });

  it("n'affiche pas d'action de reprise pendant le streaming", () => {
    useChatStore.setState({
      status: "streaming",
      budget: budget({ exhausted: true, checkpoint: "Bilan et prochaine étape." }),
    });
    const { container } = render(<Composer />);
    expect(container.querySelector(".composer-budget.is-action")).toBeNull();
  });
});
