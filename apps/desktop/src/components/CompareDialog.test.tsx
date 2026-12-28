import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { CompareDialog } from "./CompareDialog";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(),
}));

const MODELS = [
  {
    providerId: "ollama-local",
    providerName: "Ollama local",
    protocol: "ollama",
    local: true,
    models: [
      { name: "gemma4:e2b", size: 4_600_000_000, parameterSize: "2.3B" },
      { name: "lfm3:1.7b", size: 1_100_000_000, parameterSize: "1.7B" },
    ],
    error: null,
  },
];

const handlers = new Map<string, (event: { payload: unknown }) => void>();

beforeEach(() => {
  handlers.clear();
  vi.mocked(listen).mockReset();
  vi.mocked(listen).mockImplementation(async (event, handler) => {
    handlers.set(String(event), handler as (event: { payload: unknown }) => void);
    return () => undefined;
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    if (command === "list_all_models") return MODELS;
    if (command === "model_compare_start") return "cmp-1";
    if (command === "model_compare_cancel") return true;
    if (command === "model_compare_save_session") {
      return {
        id: "session-cmp",
        title: "Comparaison",
        model: (args as { model: string }).model,
        botId: "glm",
        createdAt: 1,
        updatedAt: 1,
        pinnedAt: null,
        archivedAt: null,
      };
    }
    return undefined;
  });
  useAppStore.setState({
    locale: "fr",
    compareOpen: true,
    view: "chat",
  });
  useChatStore.setState({
    modelGroups: MODELS as never,
    selectedModel: "gemma4:e2b",
    selectedProviderId: "ollama-local",
    loadAllModels: vi.fn(async () => {
      useChatStore.setState({ modelGroups: MODELS as never });
    }),
    openSession: vi.fn(async () => undefined),
  });
});

afterEach(() => cleanup());

describe("Comparateur de modèles", () => {
  it("streame deux réponses, affiche les statistiques et poursuit en conversation", async () => {
    render(<CompareDialog />);
    const prompt = await screen.findByTestId("compare-prompt");
    fireEvent.change(prompt, { target: { value: "Explique le RAG local" } });
    await waitFor(() =>
      expect((screen.getByTestId("compare-target-a") as HTMLSelectElement).value).not.toBe(""),
    );
    fireEvent.click(screen.getByTestId("compare-start"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("model_compare_start", {
        prompt: "Explique le RAG local",
        targetA: { providerId: "ollama-local", model: "gemma4:e2b" },
        targetB: { providerId: "ollama-local", model: "lfm3:1.7b" },
      }),
    );
    const delta = handlers.get("compare://delta");
    const done = handlers.get("compare://done");
    await waitFor(() => expect(delta).toBeTruthy());
    delta!({ payload: { comparisonId: "cmp-1", side: "a", delta: "Réponse A", thinking: false } });
    delta!({ payload: { comparisonId: "cmp-1", side: "b", delta: "Réponse B", thinking: false } });
    done!({
      payload: {
        comparisonId: "cmp-1",
        side: "a",
        providerId: "ollama-local",
        model: "gemma4:e2b",
        content: "Réponse A",
        reasoning: "",
        usage: { promptTokens: 6, evalTokens: 4 },
        latencyMs: 120,
        firstTokenMs: 30,
        stopped: false,
        costUsd: 0,
        error: null,
      },
    });
    done!({
      payload: {
        comparisonId: "cmp-1",
        side: "b",
        providerId: "ollama-local",
        model: "lfm3:1.7b",
        content: "Réponse B",
        reasoning: "",
        usage: { promptTokens: 6, evalTokens: 5 },
        latencyMs: 140,
        firstTokenMs: 40,
        stopped: false,
        costUsd: 0,
        error: null,
      },
    });
    expect(await screen.findByText("Réponse A")).toBeTruthy();
    expect(await screen.findByText("Réponse B")).toBeTruthy();
    expect(screen.getByTestId("compare-pane-a").textContent).toContain("Latence 120 ms");
    fireEvent.click(screen.getByTestId("compare-continue-a"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("model_compare_save_session", {
        prompt: "Explique le RAG local",
        providerId: "ollama-local",
        model: "gemma4:e2b",
        content: "Réponse A",
        reasoning: null,
        promptTokens: 6,
        evalTokens: 4,
        costUsd: 0,
      }),
    );
    await waitFor(() => expect(useAppStore.getState().compareOpen).toBe(false));
    expect(useAppStore.getState().view).toBe("chat");
  });

  it("annule une comparaison en cours", async () => {
    render(<CompareDialog />);
    fireEvent.change(await screen.findByTestId("compare-prompt"), {
      target: { value: "Test annulation" },
    });
    await waitFor(() =>
      expect((screen.getByTestId("compare-target-b") as HTMLSelectElement).value).not.toBe(""),
    );
    fireEvent.click(screen.getByTestId("compare-start"));
    const cancel = await screen.findByTestId("compare-cancel");
    fireEvent.click(cancel);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("model_compare_cancel", { comparisonId: "cmp-1" }),
    );
  });
});
