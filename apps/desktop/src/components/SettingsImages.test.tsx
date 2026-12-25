import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ProviderView } from "@glm/shared";
import { SettingsView } from "./SettingsView";
import { useAppStore } from "../store/app";
import {
  clearPluginUiCacheForTests,
  PLUGIN_GALLERY_VIEW,
  registerPluginModuleForTests,
} from "../lib/pluginUi";
import { mount as mountGalleryPlugin } from "../../../../plugins-ui/gallery/src/mount";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
  convertFileSrc: (path: string) => path,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => undefined),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null),
}));

function provider(id: string, name: string, protocol: string): ProviderView {
  return {
    provider: {
      id,
      name,
      protocol,
      baseUrl: "https://api.example.test",
      enabled: true,
      isBuiltin: false,
      createdAt: 0,
      updatedAt: 0,
    },
    hasKey: true,
    keyHint: "sk-…1234",
    local: false,
  };
}

let settings: Record<string, string>;

beforeEach(() => {
  settings = {};
  clearPluginUiCacheForTests();
  registerPluginModuleForTests("plugin-gallery", "images", {
    mount: mountGalleryPlugin as never,
  });
  useAppStore.setState({
    locale: "fr",
    settingsSection: "images",
    pluginViews: [PLUGIN_GALLERY_VIEW],
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "get_settings":
        return settings;
      case "set_setting": {
        const input = args as { key: string; value: string };
        settings = { ...settings, [input.key]: input.value };
        return undefined;
      }
      case "list_providers":
        return [
          provider("openai-perso", "OpenAI perso", "openai"),
          provider("google-perso", "Gemini perso", "google"),
          {
            ...provider("openrouter", "OpenRouter", "openai"),
            provider: {
              ...provider("openrouter", "OpenRouter", "openai").provider,
              baseUrl: "https://openrouter.ai/api/v1",
            },
          },
        ];
      case "images_models": {
        const input = args as { provider?: string };
        return {
          provider: input.provider ?? "",
          models:
            input.provider === "openrouter"
              ? [
                  { id: "google/gemini-nano-banana-3", name: "Gemini Nano Banana 3" },
                  { id: "bytedance-seed/seedream-5-0-flash", name: "Seedream 5 Flash" },
                ]
              : [{ id: "sd_xl_base_1.0.safetensors", name: "sd_xl_base_1.0.safetensors" }],
          error: null,
          defaultModel: "",
        };
      }
      case "list_provider_catalog":
        return [];
      case "voice_status":
        return { stt: null, tts: null, recorder: null, sttReady: false, ttsReady: false };
      case "db_stats":
        return {
          databaseBytes: 0,
          sessions: 0,
          messages: 0,
          attachments: 0,
          memories: 0,
          dataDir: "",
        };
      case "documents_stats":
        return {
          documents: 0,
          chunks: 0,
          embeddedChunks: 0,
          corpusBytes: 0,
          quotaBytes: 512_000_000,
          databaseBytes: 0,
        };
      default:
        return [];
    }
  });
});

afterEach(() => cleanup());

describe("Réglages — Images", () => {
  it("enregistre le provider local et ses valeurs par défaut", async () => {
    render(<SettingsView />);
    const select = await screen.findByDisplayValue("ComfyUI (local)");
    fireEvent.change(select, { target: { value: "a1111" } });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "images.provider",
        value: "a1111",
      }),
    );
    expect(invoke).toHaveBeenCalledWith("set_setting", {
      key: "images.baseUrl",
      value: "",
    });
  });

  it("n'affiche l'opt-in cloud que pour OpenAI et Gemini", async () => {
    settings = { "images.provider": "comfyui" };
    render(<SettingsView />);
    const select = await screen.findByDisplayValue("ComfyUI (local)");
    expect(screen.queryByText("Autoriser la génération cloud")).toBeNull();

    fireEvent.change(select, { target: { value: "openai" } });
    expect(await screen.findByText("Autoriser la génération cloud")).toBeTruthy();

    fireEvent.click(screen.getByRole("switch"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "images.cloudEnabled",
        value: "true",
      }),
    );
  });

  it("propose OpenRouter et charge dynamiquement ses modèles d'image", async () => {
    settings = { "images.provider": "comfyui" };
    render(<SettingsView />);
    const select = await screen.findByDisplayValue("ComfyUI (local)");
    fireEvent.change(select, { target: { value: "openrouter" } });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "images.provider",
        value: "openrouter",
      }),
    );
    expect(invoke).toHaveBeenCalledWith("set_setting", {
      key: "images.providerId",
      value: "openrouter",
    });
    expect(invoke).toHaveBeenCalledWith("set_setting", {
      key: "images.model",
      value: "google/gemini-nano-banana-3",
    });
    expect(await screen.findByText("Autoriser la génération cloud")).toBeTruthy();
    const modelSelect = await screen.findByRole("combobox", {
      name: "Modèle / checkpoint",
    });
    await waitFor(() =>
      expect((modelSelect as HTMLSelectElement).value).toBe("google/gemini-nano-banana-3"),
    );
    expect(within(modelSelect).getByRole("option", { name: /Gemini Nano Banana 3/ })).toBeTruthy();
    expect(within(modelSelect).getByRole("option", { name: /Seedream 5 Flash/ })).toBeTruthy();
    fireEvent.change(modelSelect, {
      target: { value: "bytedance-seed/seedream-5-0-flash" },
    });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "images.model",
        value: "bytedance-seed/seedream-5-0-flash",
      }),
    );
    expect((modelSelect as HTMLSelectElement).value).toBe("bytedance-seed/seedream-5-0-flash");
    expect(await screen.findByText("2 modèle(s) détecté(s) sur le provider.")).toBeTruthy();
  });

  it("configure le provider et le modèle de vision de secours", async () => {
    settings = { "images.provider": "comfyui" };
    render(<SettingsView />);
    await screen.findByDisplayValue("ComfyUI (local)");
    await screen.findByRole("option", { name: "OpenAI perso" });

    const visionProvider = screen.getByDisplayValue("—");
    fireEvent.change(visionProvider, { target: { value: "openai-perso" } });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "vision.provider",
        value: "openai-perso",
      }),
    );

    fireEvent.change(screen.getByPlaceholderText("qwen2.5-vl:7b"), {
      target: { value: "gpt-4o" },
    });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "vision.model",
        value: "gpt-4o",
      }),
    );
  });
});
