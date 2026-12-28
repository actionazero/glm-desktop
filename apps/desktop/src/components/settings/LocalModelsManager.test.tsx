import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { LocalModelsManager } from "./LocalModelsManager";
import { SettingsContext } from "./context";
import { useChatStore } from "../../store/chat";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(),
}));

const status = {
  baseUrl: "http://127.0.0.1:11434",
  reachable: true,
  models: [
    {
      name: "gemma4:e2b",
      size: 4_600_000_000,
      parameterSize: "2.3B",
      quantization: "Q4_K_M",
      family: "gemma4",
      contextLength: 32768,
      vision: false,
      tools: true,
      modifiedAt: "2026-01-02T10:00:00Z",
    },
  ],
  totalBytes: 4_600_000_000,
  error: null,
};

let pullHandler: ((event: { payload: Record<string, unknown> }) => void) | null = null;

beforeEach(() => {
  vi.mocked(listen).mockReset();
  vi.mocked(listen).mockImplementation(async (_event, handler) => {
    pullHandler = handler as typeof pullHandler;
    return () => undefined;
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, _args?: unknown) => {
    switch (command) {
      case "ollama_manager_status":
        return status;
      case "ollama_pull_start":
        return undefined;
      case "ollama_pull_cancel":
        return true;
      case "ollama_model_delete":
        return undefined;
      case "ollama_model_test":
        return { ok: true, latencyMs: 42, response: "OK", error: null };
      default:
        return undefined;
    }
  });
  useChatStore.setState({
    hardware: { gpu: null, ramTotalMib: 16384, ramAvailableMib: 8192 },
    loadAllModels: vi.fn(async () => undefined),
    refreshHardware: vi.fn(async () => undefined),
  });
});

afterEach(() => cleanup());

function renderManager(setNotice = vi.fn()) {
  render(
    <SettingsContext.Provider
      value={
        {
          locale: "fr",
          t: (key: string, vars?: Record<string, string | number>) =>
            vars ? `${key}:${JSON.stringify(vars)}` : key,
          setNotice,
        } as never
      }
    >
      <LocalModelsManager />
    </SettingsContext.Provider>,
  );
  return setNotice;
}

describe("Gestionnaire de modèles Ollama", () => {
  it("liste les modèles installés, les teste et les supprime après confirmation", async () => {
    const setNotice = renderManager();
    expect(await screen.findByText("gemma4:e2b")).toBeTruthy();
    expect(screen.getAllByText(/4[.,]6 Go/).length).toBeGreaterThan(0);
    fireEvent.click(screen.getByRole("button", { name: "settings.models.test" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("ollama_model_test", { model: "gemma4:e2b" }),
    );
    expect(await screen.findByText(/settings\.models\.testOk/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "settings.models.delete" }));
    const confirm = await screen.findAllByRole("button", { name: "settings.models.delete" });
    fireEvent.click(confirm[confirm.length - 1]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("ollama_model_delete", { model: "gemma4:e2b" }),
    );
    expect(setNotice).toHaveBeenCalledWith(expect.stringContaining("settings.models.deleted"));
  });

  it("télécharge un modèle et suit la progression jusqu'à la fin", async () => {
    const setNotice = renderManager();
    await screen.findByText("gemma4:e2b");
    fireEvent.change(screen.getByLabelText("settings.models.pullPlaceholder"), {
      target: { value: "qwen2.5-coder:7b" },
    });
    fireEvent.click(screen.getAllByRole("button", { name: "settings.models.pull" })[0]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("ollama_pull_start", { model: "qwen2.5-coder:7b" }),
    );
    await waitFor(() => expect(pullHandler).not.toBeNull());
    pullHandler?.({
      payload: {
        model: "qwen2.5-coder:7b",
        status: "downloading",
        completed: 500,
        total: 1000,
        digest: "sha256:x",
        done: false,
        error: null,
      },
    });
    expect(await screen.findByTestId("model-pull-progress")).toBeTruthy();
    expect(screen.getByText(/50 %/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "settings.models.pullCancel" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("ollama_pull_cancel"));
    pullHandler?.({
      payload: {
        model: "qwen2.5-coder:7b",
        status: "success",
        completed: 1000,
        total: 1000,
        digest: "sha256:x",
        done: true,
        error: null,
      },
    });
    await waitFor(() =>
      expect(setNotice).toHaveBeenCalledWith(expect.stringContaining("settings.models.pullDone")),
    );
  });
});
