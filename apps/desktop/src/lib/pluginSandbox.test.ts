import { describe, expect, it } from "vitest";
import {
  allowedCommandsFor,
  buildHostSnapshot,
  checkPluginInvoke,
  clearPluginStorage,
  declaredCommandFromPermission,
  isSandboxMessage,
  pluginStorageKey,
  pluginStorageKeys,
  pluginStorageTotal,
  removePluginStorageKey,
  validateStorageKey,
  PLUGIN_STORAGE_TOTAL_LIMIT,
} from "./pluginSandbox";

describe("plugin sandbox allowlist", () => {
  it("autorise les commandes de la Galerie et refuse le reste", () => {
    const permissions = ["skills", "gallery"];
    expect(allowedCommandsFor(permissions)).toContain("images_list");
    expect(allowedCommandsFor(permissions)).toContain("get_settings");
    expect(checkPluginInvoke("images_list", {}, permissions)).toBeNull();
    expect(checkPluginInvoke("images_generate", { prompt: "x" }, permissions)).toBeNull();
    expect(checkPluginInvoke("get_settings", {}, permissions)).toBeNull();
    expect(checkPluginInvoke("run_shell", { command: "rm -rf /" }, permissions)).toContain(
      "non autorisée",
    );
    expect(
      checkPluginInvoke("set_setting", { key: "images.provider", value: "openai" }, permissions),
    ).toBeNull();
    expect(
      checkPluginInvoke("set_setting", { key: "vision.model", value: "x" }, permissions),
    ).toBeNull();
    expect(
      checkPluginInvoke("set_setting", { key: "general.apiKey", value: "x" }, permissions),
    ).toContain("Réglage non autorisé");
    expect(
      checkPluginInvoke("set_setting", { key: "images.provider", value: 12 }, permissions),
    ).toContain("invalide");
    expect(checkPluginInvoke("plugin:dialog|save", { options: {} }, permissions)).toBeNull();
    expect(checkPluginInvoke("plugin:dialog|open", {}, permissions)).toContain("non autorisée");
    expect(checkPluginInvoke("images_list", {}, [])).toContain("non autorisée");
    expect(checkPluginInvoke("images_list", {}, ["read"])).toContain("non autorisée");
    expect(checkPluginInvoke("get_settings", {}, ["read"])).toBeNull();
    expect(checkPluginInvoke("", {}, permissions)).toBe("Commande Tauri invalide.");
    expect(checkPluginInvoke("custom_action", {}, ["commands:custom_action"])).toBeNull();
    expect(checkPluginInvoke("custom_action", {}, ["commands:Custom!"])).toContain("non autorisée");
    expect(checkPluginInvoke("plugin_ui_views", {}, ["commands:plugin_ui_views"])).toContain(
      "non autorisée",
    );
    expect(declaredCommandFromPermission("commands:images_list")).toBe("images_list");
    expect(declaredCommandFromPermission("commands:-mauvais")).toBeNull();
    expect(declaredCommandFromPermission("gallery")).toBeNull();
    expect(validateStorageKey("theme.mode")).toBeNull();
    expect(validateStorageKey("../secret")).toContain("invalide");
    expect(pluginStorageKey("plugin-a", "k")).toBe("glm-plugin-storage:plugin-a:k");
  });

  it("purge uniquement le stockage namespacé du plugin désinstallé", () => {
    window.localStorage.clear();
    window.localStorage.setItem(pluginStorageKey("plugin-a", "theme"), "dark");
    window.localStorage.setItem(pluginStorageKey("plugin-a", "mode"), "compact");
    window.localStorage.setItem(pluginStorageKey("plugin-b", "theme"), "light");
    window.localStorage.setItem("autre-reglage", "x");
    expect(pluginStorageTotal("plugin-a")).toBe(11);
    expect(pluginStorageKeys("plugin-a")).toEqual([
      { key: "mode", size: 7 },
      { key: "theme", size: 4 },
    ]);
    expect(PLUGIN_STORAGE_TOTAL_LIMIT).toBe(50_000);
    expect(removePluginStorageKey("plugin-a", "mode")).toBe(true);
    expect(window.localStorage.getItem(pluginStorageKey("plugin-a", "mode"))).toBeNull();
    expect(pluginStorageTotal("plugin-a")).toBe(4);
    window.localStorage.setItem(pluginStorageKey("plugin-a", "mode"), "compact");
    expect(clearPluginStorage("plugin-a")).toBe(2);
    expect(pluginStorageTotal("plugin-a")).toBe(0);
    expect(window.localStorage.getItem(pluginStorageKey("plugin-a", "theme"))).toBeNull();
    expect(window.localStorage.getItem(pluginStorageKey("plugin-b", "theme"))).toBe("light");
    expect(window.localStorage.getItem("autre-reglage")).toBe("x");
    window.localStorage.clear();
  });

  it("construit un snapshot sérialisable sans fonctions de l'hôte", () => {
    const snapshot = buildHostSnapshot({
      locale: "fr",
      messages: { fr: { "settings.images.intro": "Intro" }, en: {} },
      selectedProviderId: "deepseek",
      selectedModel: "glm",
      slot: "settings",
      hasSettings: true,
      settingsProviders: [],
      imageProviderId: "comfyui",
      settingsValues: { "images.provider": "comfyui" },
    });
    expect(snapshot.slot).toBe("settings");
    expect(snapshot.settings?.values["images.provider"]).toBe("comfyui");
    expect(snapshot.messages.fr["settings.images.intro"]).toBe("Intro");
    expect(JSON.parse(JSON.stringify(snapshot))).toEqual(snapshot);
    const view = buildHostSnapshot({
      locale: "en",
      messages: { fr: {}, en: {} },
      selectedProviderId: null,
      selectedModel: null,
      slot: "view",
      hasSettings: false,
    });
    expect(view.settings).toBeUndefined();
    expect(view.locale).toBe("en");
  });

  it("reconnaît uniquement les messages du protocole sandbox", () => {
    expect(isSandboxMessage({ type: "glm-rpc", id: 1 })).toBe(true);
    expect(isSandboxMessage({ type: "glm-sandbox-ready" })).toBe(true);
    expect(isSandboxMessage({ type: "autre" })).toBe(false);
    expect(isSandboxMessage(null)).toBe(false);
    expect(isSandboxMessage("glm-rpc")).toBe(false);
  });
});
