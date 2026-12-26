import { describe, expect, it } from "vitest";
import {
  allowedCommandsFor,
  buildHostSnapshot,
  checkPluginInvoke,
  isSandboxMessage,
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
