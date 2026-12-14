import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { DoctorDialog } from "./DoctorDialog";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

beforeEach(() => {
  useAppStore.setState({
    locale: "fr",
    doctorOpen: true,
    appInfo: {
      name: "GLM Desktop",
      version: "2.3.0",
      tauriVersion: "2",
      dataDir: "/tmp/glm",
      platform: "linux",
      arch: "x86_64",
      debug: false,
    },
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    if (command === "unsloth_status") {
      return {
        configured: true,
        providerId: "unsloth-local",
        providerName: "Unsloth Studio (local)",
        baseUrl: "http://127.0.0.1:8888/v1",
        hasKey: true,
        keyHint: "sk-…1234",
        binaryPath: "/usr/bin/unsloth",
        version: "unsloth 2026.12.8",
        reachable: true,
        authenticated: true,
        models: [
          {
            id: "unsloth/LFM2.5-VL-3B-GGUF",
            loaded: true,
            contextLength: 128000,
            vision: true,
            tools: true,
          },
        ],
        loadedModels: ["unsloth/LFM2.5-VL-3B-GGUF"],
        error: null,
        embedding: {
          provider: "unsloth",
          model: "sentence-transformers:unsloth/bge-small-en-v1.5",
          baseUrl: "http://127.0.0.1:8888/v1",
          providerId: "unsloth-local",
          dimensions: 384,
          hasKey: true,
          ready: true,
          error: null,
        },
        embeddingDimension: 384,
        embeddingError: null,
        checks: [
          { id: "binary", state: "ok", detail: "unsloth 2026.12.8" },
          { id: "studio", state: "ok", detail: "http://127.0.0.1:8888/v1" },
          { id: "auth", state: "ok", detail: "sk-…1234" },
          {
            id: "model",
            state: "ok",
            detail: "unsloth/LFM2.5-VL-3B-GGUF",
          },
          { id: "embeddings", state: "ok", detail: "384 dimensions" },
        ],
      };
    }
    if (command === "unsloth_open_studio") {
      return "Unsloth Studio est déjà lancé : http://127.0.0.1:8888";
    }
    return undefined;
  });
});

afterEach(() => cleanup());

describe("Doctor — Unsloth Studio", () => {
  it("affiche les cinq contrôles et le modèle chargé", async () => {
    render(<DoctorDialog />);
    expect(await screen.findByText("Binaire installé")).toBeTruthy();
    expect(screen.getByText("Studio joignable")).toBeTruthy();
    expect(screen.getByText("Clé API")).toBeTruthy();
    expect(screen.getByText("Modèle chargé")).toBeTruthy();
    expect(screen.getByText("Embeddings RAG")).toBeTruthy();
    expect(screen.getAllByText("OK").length).toBeGreaterThan(0);
    expect(
      screen.getAllByText("unsloth/LFM2.5-VL-3B-GGUF").length,
    ).toBeGreaterThan(0);
  });

  it("ouvre Unsloth Studio depuis le doctor", async () => {
    render(<DoctorDialog />);
    fireEvent.click(await screen.findByText("Ouvrir Unsloth Studio"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("unsloth_open_studio"),
    );
    expect(await screen.findByText(/déjà lancé/, { exact: false })).toBeTruthy();
  });

  it("affiche une erreur typée quand le studio répond 401", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "unsloth_status") {
        throw new Error("Clé API Unsloth refusée ou absente (HTTP 401)");
      }
      return undefined;
    });
    render(<DoctorDialog />);
    expect(
      await screen.findByText(/Impossible de vérifier Unsloth/, {
        exact: false,
      }),
    ).toBeTruthy();
    expect(screen.getByText(/401/, { exact: false })).toBeTruthy();
  });
});
