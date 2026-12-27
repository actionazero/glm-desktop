import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { SettingsPlugins } from "./settings/SettingsPlugins";
import { SettingsContext } from "./settings/context";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  isTauri: () => true,
  convertFileSrc: (path: string) => path,
}));

const plugin = {
  name: "plugin-gallery",
  version: "1.0.0",
  description: "Galerie réseaux sociaux",
  source: "utilisateur",
  root: "/tmp/plugins/plugin-gallery",
  installed: true,
  permissions: ["skills", "gallery"],
  skills: ["galerie-reseaux-sociaux"],
  mcpServers: [],
  uiViews: ["images"],
};

describe("SettingsPlugins", () => {
  afterEach(() => cleanup());

  it("liste, installe et désinstalle un plugin", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "plugins_list") return [plugin];
      if (command === "plugin_install") return { ...plugin, name: "plugin-example" };
      if (command === "plugin_ui_views") return [];
      return undefined;
    });
    render(
      <SettingsContext.Provider value={{ t: (key: string) => key, locale: "fr" } as never}>
        <SettingsPlugins />
      </SettingsContext.Provider>,
    );
    expect(await screen.findByText("plugin-gallery")).toBeTruthy();
    expect(screen.getByText(/galerie-reseaux-sociaux/)).toBeTruthy();
    const path = screen.getByLabelText("settings.plugins.pathLabel");
    fireEvent.change(path, { target: { value: "/tmp/plugin-example" } });
    fireEvent.click(screen.getByRole("button", { name: "settings.plugins.install" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("plugin_install", { path: "/tmp/plugin-example" }),
    );
    window.localStorage.setItem("glm-plugin-storage:plugin-gallery:theme", "dark");
    fireEvent.click(screen.getByRole("button", { name: "settings.plugins.remove" }));
    const buttons = screen.getAllByRole("button", { name: "settings.plugins.remove" });
    fireEvent.click(buttons[buttons.length - 1]);
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("plugin_remove", { name: "plugin-gallery" }),
    );
    await waitFor(() =>
      expect(window.localStorage.getItem("glm-plugin-storage:plugin-gallery:theme")).toBeNull(),
    );
  });

  it("affiche l'occupation du stockage et permet de la vider", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "plugins_list") return [plugin];
      if (command === "plugin_ui_views") return [];
      return undefined;
    });
    window.localStorage.setItem("glm-plugin-storage:plugin-gallery:theme", "dark");
    window.localStorage.setItem("glm-plugin-storage:plugin-gallery:mode", "compact");
    render(
      <SettingsContext.Provider value={{ t: (key: string) => key, locale: "fr" } as never}>
        <SettingsPlugins />
      </SettingsContext.Provider>,
    );
    const row = await screen.findByTestId("plugin-storage-plugin-gallery");
    expect(row.textContent).toContain("settings.plugins.storageUsage");
    const keys = await screen.findByTestId("plugin-storage-keys-plugin-gallery");
    expect(keys.textContent).toContain("theme");
    expect(keys.textContent).toContain("mode");
    fireEvent.click(screen.getByTestId("plugin-delete-key-plugin-gallery-mode"));
    await waitFor(() =>
      expect(window.localStorage.getItem("glm-plugin-storage:plugin-gallery:mode")).toBeNull(),
    );
    expect(window.localStorage.getItem("glm-plugin-storage:plugin-gallery:theme")).toBe("dark");
    fireEvent.click(screen.getByTestId("plugin-clear-storage-plugin-gallery"));
    expect(window.localStorage.getItem("glm-plugin-storage:plugin-gallery:theme")).toBeNull();
    await waitFor(() => expect(screen.getByText(/settings\.plugins\.storageCleared/)).toBeTruthy());
  });

  it("modifie, ajoute des clés et purge les stockages orphelins", async () => {
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "plugins_list") return [plugin];
      if (command === "plugin_ui_views") return [];
      return undefined;
    });
    window.localStorage.setItem("glm-plugin-storage:plugin-gallery:theme", "dark");
    window.localStorage.setItem("glm-plugin-storage:plugin-gallery:mode", "compact");
    window.localStorage.setItem("glm-plugin-storage:plugin-old:legacy", "x");
    render(
      <SettingsContext.Provider value={{ t: (key: string) => key, locale: "fr" } as never}>
        <SettingsPlugins />
      </SettingsContext.Provider>,
    );
    await screen.findByTestId("plugin-storage-keys-plugin-gallery");
    fireEvent.click(screen.getByTestId("plugin-edit-key-plugin-gallery-mode"));
    fireEvent.change(screen.getByTestId("plugin-edit-value-plugin-gallery-mode"), {
      target: { value: "full" },
    });
    fireEvent.click(screen.getByTestId("plugin-save-key-plugin-gallery-mode"));
    expect(window.localStorage.getItem("glm-plugin-storage:plugin-gallery:mode")).toBe("full");
    await waitFor(() =>
      expect(screen.getByText(/settings\.plugins\.storageKeySaved/)).toBeTruthy(),
    );

    fireEvent.change(screen.getByTestId("plugin-new-key-plugin-gallery"), {
      target: { value: "lang" },
    });
    fireEvent.change(screen.getByTestId("plugin-new-value-plugin-gallery"), {
      target: { value: "fr" },
    });
    fireEvent.click(screen.getByTestId("plugin-add-key-plugin-gallery"));
    expect(window.localStorage.getItem("glm-plugin-storage:plugin-gallery:lang")).toBe("fr");

    const purge = screen.getByTestId("plugin-purge-orphans");
    expect(purge.hasAttribute("disabled")).toBe(false);
    fireEvent.click(purge);
    expect(window.localStorage.getItem("glm-plugin-storage:plugin-old:legacy")).toBeNull();
    expect(window.localStorage.getItem("glm-plugin-storage:plugin-gallery:theme")).toBe("dark");
    await waitFor(() => expect(screen.getByText(/settings\.plugins\.orphansPurged/)).toBeTruthy());
    window.localStorage.clear();
  });

  it("exporte et importe le stockage d'un plugin en JSON", async () => {
    window.localStorage.clear();
    vi.mocked(invoke).mockImplementation(async (command: string) => {
      if (command === "plugins_list") return [plugin];
      if (command === "plugin_ui_views") return [];
      return undefined;
    });
    window.localStorage.setItem("glm-plugin-storage:plugin-gallery:theme", "dark");
    const writeText = vi.fn(async (_text: string) => undefined);
    Object.defineProperty(URL, "createObjectURL", { value: undefined, configurable: true });
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    render(
      <SettingsContext.Provider value={{ t: (key: string) => key, locale: "fr" } as never}>
        <SettingsPlugins />
      </SettingsContext.Provider>,
    );
    await screen.findByTestId("plugin-storage-keys-plugin-gallery");
    fireEvent.click(screen.getByTestId("plugin-export-storage-plugin-gallery"));
    await waitFor(() =>
      expect(writeText).toHaveBeenCalledWith(expect.stringContaining('"glm-plugin-storage"')),
    );
    await waitFor(() =>
      expect(screen.getByText(/settings\.plugins\.storageExported/)).toBeTruthy(),
    );
    const file = {
      text: async () =>
        JSON.stringify({
          format: "glm-plugin-storage",
          version: 1,
          plugin: "plugin-gallery",
          entries: { lang: "fr", theme: "light" },
        }),
    };
    fireEvent.change(screen.getByTestId("plugin-import-storage-plugin-gallery"), {
      target: { files: [file] },
    });
    await waitFor(() =>
      expect(window.localStorage.getItem("glm-plugin-storage:plugin-gallery:lang")).toBe("fr"),
    );
    expect(window.localStorage.getItem("glm-plugin-storage:plugin-gallery:theme")).toBe("light");
    await waitFor(() =>
      expect(screen.getByText(/settings\.plugins\.storageImported/)).toBeTruthy(),
    );
    window.localStorage.clear();
  });
});
