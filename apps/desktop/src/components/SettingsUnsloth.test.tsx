import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type {
  ProviderView,
  UnslothStatus,
} from "@glm/shared";
import { SettingsView } from "./SettingsView";
import { useAppStore } from "../store/app";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

const PROVIDER: ProviderView = {
  provider: {
    id: "unsloth-local",
    name: "Unsloth Studio (local)",
    protocol: "unsloth",
    baseUrl: "http://127.0.0.1:8888/v1",
    enabled: true,
    isBuiltin: false,
    createdAt: 1,
    updatedAt: 1,
  },
  hasKey: true,
  keyHint: "sk-…1234",
  local: true,
};

function status(): UnslothStatus {
  return {
    configured: true,
    providerId: "unsloth-local",
    providerName: "Unsloth Studio (local)",
    baseUrl: "http://127.0.0.1:8888/v1",
    hasKey: true,
    keyHint: "sk-…1234",
    binaryPath: "/home/azero/.local/bin/unsloth",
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
      {
        id: "unsloth/Qwen3-8B-GGUF",
        loaded: false,
        contextLength: null,
        vision: false,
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
      { id: "model", state: "ok", detail: "unsloth/LFM2.5-VL-3B-GGUF" },
      { id: "embeddings", state: "ok", detail: "384 dimensions" },
    ],
  };
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr", settingsSection: "connections" });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    switch (command) {
      case "get_settings":
        return {};
      case "db_stats":
        return {
          databaseBytes: 1,
          sessions: 0,
          messages: 0,
          attachments: 0,
          memories: 0,
          dataDir: "/tmp",
        };
      case "list_providers":
        return [PROVIDER];
      case "list_provider_catalog":
        return [
          {
            name: "Unsloth Studio (local)",
            protocol: "unsloth",
            baseUrl: "http://127.0.0.1:8888/v1",
            keyHint: "sk-unsloth-…",
            local: true,
          },
        ];
      case "voice_status":
        return null;
      case "connections_list":
      case "list_mcp_servers":
      case "list_skills":
        return [];
      case "documents_stats":
        return {
          documents: 0,
          chunks: 0,
          embeddedChunks: 0,
          corpusBytes: 0,
          quotaBytes: 1,
          databaseBytes: 1,
          dataDir: "/tmp",
        };
      case "unsloth_status":
        return status();
      case "test_provider_draft":
        return { ok: true, latencyMs: 12, models: 2, error: null };
      case "save_provider":
        return PROVIDER;
      case "unsloth_open_studio":
        return "Unsloth Studio est déjà lancé : http://127.0.0.1:8888";
      case "documents_embedding_status":
        return status().embedding;
      case "documents_probe_embedding":
        return 384;
      default:
        return [];
    }
  });
});

afterEach(() => cleanup());

describe("Réglages — Unsloth Studio", () => {
  it("affiche l'URL, le statut chargé/disponible et les embeddings", async () => {
    render(<SettingsView />);
    expect(await screen.findByText("Unsloth Studio")).toBeTruthy();
    expect(screen.getByDisplayValue("http://127.0.0.1:8888/v1")).toBeTruthy();
    expect(screen.getByText("sk-…1234", { exact: false })).toBeTruthy();
    expect(screen.getAllByText("unsloth/LFM2.5-VL-3B-GGUF").length).toBeGreaterThan(0);
    expect(screen.getByText("chargé")).toBeTruthy();
    expect(screen.getByText("disponible")).toBeTruthy();
    expect(screen.getByText("384 dimensions", { exact: false })).toBeTruthy();
  });

  it("teste réellement /v1/models via le brouillon puis enregistre la clé", async () => {
    render(<SettingsView />);
    await screen.findByText("Unsloth Studio");

    fireEvent.change(await screen.findByPlaceholderText("sk-…1234"), {
      target: { value: "sk-test-secret" },
    });
    fireEvent.click(screen.getByText("Tester /v1/models"));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("test_provider_draft", {
        input: {
          protocol: "unsloth",
          baseUrl: "http://127.0.0.1:8888/v1",
          apiKey: "sk-test-secret",
          providerId: "unsloth-local",
        },
      }),
    );
    expect(await screen.findByText("Connexion OK · 12 ms · 2 modèle(s)")).toBeTruthy();

    fireEvent.click(screen.getByText("Enregistrer"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("save_provider", {
        input: {
          id: "unsloth-local",
          name: "Unsloth Studio (local)",
          protocol: "unsloth",
          baseUrl: "http://127.0.0.1:8888/v1",
          enabled: true,
          apiKey: "sk-test-secret",
          clearKey: false,
        },
      }),
    );
  });

  it("affiche l'erreur 401 du test sans masquer la cause", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "test_provider_draft") {
        return {
          ok: false,
          latencyMs: 0,
          models: 0,
          error:
            "Clé API Unsloth refusée ou absente (HTTP 401). Reconfigurez la clé dans Réglages → Connexions.",
        };
      }
      if (command === "unsloth_status") return status();
      if (command === "list_providers") return [PROVIDER];
      if (command === "list_provider_catalog") return [];
      if (command === "get_settings") return {};
      if (command === "connections_list") return [];
      if (command === "documents_stats") {
        return {
          documents: 0,
          chunks: 0,
          embeddedChunks: 0,
          corpusBytes: 0,
          quotaBytes: 1,
          databaseBytes: 1,
          dataDir: "/tmp",
        };
      }
      return [];
    });
    render(<SettingsView />);
    await screen.findByText("Unsloth Studio");
    fireEvent.click(screen.getByText("Tester /v1/models"));
    expect(
      await screen.findByText(/Clé API Unsloth refusée/, { exact: false }),
    ).toBeTruthy();
  });

  it("ouvre le studio local depuis le doctor", async () => {
    render(<SettingsView />);
    await screen.findByText("Unsloth Studio");
    fireEvent.click(screen.getByText("Ouvrir Unsloth Studio"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("unsloth_open_studio"),
    );
    expect(
      await screen.findByText(/déjà lancé/, { exact: false }),
    ).toBeTruthy();
  });

  it("teste les embeddings configurés (384 dimensions)", async () => {
    useAppStore.setState({ locale: "fr", settingsSection: "documents" });
    render(<SettingsView />);
    expect(await screen.findByText("État des embeddings")).toBeTruthy();
    fireEvent.click(screen.getByText("Tester les embeddings"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("documents_probe_embedding"),
    );
    expect(await screen.findByText("Embeddings OK · 384 dimensions")).toBeTruthy();
  });

  it("propose le type Unsloth dans le formulaire provider", async () => {
    useAppStore.setState({ locale: "fr", settingsSection: "providers" });
    render(<SettingsView />);
    fireEvent.click(await screen.findByText("Ajouter un provider"));
    const select = await screen.findByDisplayValue("—");
    fireEvent.change(select, { target: { value: "0" } });
    expect(await screen.findByDisplayValue("http://127.0.0.1:8888/v1")).toBeTruthy();
    const protocol = screen
      .getByText("Type de fournisseur")
      .parentElement?.querySelector("select") as HTMLSelectElement;
    expect(protocol.value).toBe("unsloth");
    fireEvent.click(screen.getByText("Tester la connexion"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("test_provider_draft", {
        input: {
          protocol: "unsloth",
          baseUrl: "http://127.0.0.1:8888/v1",
          apiKey: null,
          providerId: "unsloth-local",
        },
      }),
    );
  });
});
