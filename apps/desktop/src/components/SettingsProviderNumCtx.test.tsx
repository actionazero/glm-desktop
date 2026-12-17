import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ProviderView } from "@glm/shared";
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

function ollamaProvider(): ProviderView {
  return {
    provider: {
      id: "ollama-local",
      name: "Ollama local",
      protocol: "ollama",
      baseUrl: "http://127.0.0.1:11434",
      enabled: true,
      isBuiltin: true,
      createdAt: 1,
      updatedAt: 1,
    },
    hasKey: false,
    keyHint: null,
    local: true,
  };
}

beforeEach(() => {
  useAppStore.setState({ locale: "fr", settingsSection: "providers" });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string) => {
    switch (command) {
      case "list_providers":
        return [ollamaProvider()];
      case "list_provider_catalog":
        return [];
      case "get_settings":
        return {
          "providers.cloudEnabled": "true",
          "ollama.numCtx.ollama-local": "65536",
        };
      case "save_provider":
        return ollamaProvider();
      case "set_setting":
        return undefined;
      default:
        return [];
    }
  });
});

afterEach(() => cleanup());

describe("Réglages — contexte Ollama", () => {
  it("affiche et enregistre la taille du contexte du fournisseur", async () => {
    render(<SettingsView />);
    fireEvent.click(await screen.findByText("Modifier le provider"));
    expect(await screen.findByText("Taille du contexte (tokens)")).toBeTruthy();
    const input = await screen.findByDisplayValue("65536");
    fireEvent.change(input, { target: { value: "131072" } });
    fireEvent.click(screen.getByText("Enregistrer"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_setting", {
        key: "ollama.numCtx.ollama-local",
        value: "131072",
      }),
    );
  });
});
