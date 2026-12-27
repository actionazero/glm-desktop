import { describe, expect, it } from "vitest";
import {
  allowedCommandsFor,
  buildHostSnapshot,
  checkPluginInvoke,
  clearPluginStorage,
  declaredCommandFromPermission,
  isSandboxMessage,
  getPluginStorageValue,
  importPluginStorage,
  parsePluginStorageFile,
  pluginStorageKey,
  pluginStorageKeys,
  pluginStorageNamespaces,
  pluginStorageTotal,
  purgeOrphanPluginStorage,
  removePluginStorageKey,
  serializePluginStorage,
  setPluginStorageValue,
  validateStorageKey,
  PLUGIN_STORAGE_TOTAL_LIMIT,
  PLUGIN_STORAGE_VALUE_LIMIT,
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
    expect(pluginStorageNamespaces()).toEqual(["plugin-b"]);
    // Écriture, modification et quotas.
    expect(setPluginStorageValue("plugin-a", "theme", "light")).toEqual({ ok: true });
    expect(pluginStorageNamespaces()).toEqual(["plugin-a", "plugin-b"]);
    expect(getPluginStorageValue("plugin-a", "theme")).toBe("light");
    expect(setPluginStorageValue("plugin-a", "bad key", "x")).toEqual({
      ok: false,
      error: "invalid-key",
    });
    expect(
      setPluginStorageValue("plugin-a", "big", "x".repeat(PLUGIN_STORAGE_VALUE_LIMIT + 1)),
    ).toEqual({ ok: false, error: "value-too-large" });
    for (let index = 0; index < 5; index += 1) {
      expect(
        setPluginStorageValue("quota-plugin", `k${index}`, "x".repeat(PLUGIN_STORAGE_VALUE_LIMIT)),
      ).toEqual({ ok: true });
    }
    expect(pluginStorageTotal("quota-plugin")).toBe(PLUGIN_STORAGE_TOTAL_LIMIT);
    expect(setPluginStorageValue("quota-plugin", "extra", "a")).toEqual({
      ok: false,
      error: "quota",
    });
    // Remplacer une valeur existante libère l'ancienne taille.
    expect(setPluginStorageValue("quota-plugin", "k0", "court")).toEqual({ ok: true });
    expect(setPluginStorageValue("quota-plugin", "extra", "a")).toEqual({ ok: true });
    clearPluginStorage("quota-plugin");
    window.localStorage.setItem(pluginStorageKey("plugin-a", "k1"), "a");
    window.localStorage.setItem(pluginStorageKey("orphan", "k"), "b");
    const purged = purgeOrphanPluginStorage(["plugin-a", "plugin-b"]);
    expect(purged).toEqual({ namespaces: 1, keys: 1 });
    expect(window.localStorage.getItem(pluginStorageKey("orphan", "k"))).toBeNull();
    expect(window.localStorage.getItem(pluginStorageKey("plugin-a", "k1"))).toBe("a");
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

  it("exporte, analyse et importe un stockage plugin en fusion ou remplacement", () => {
    window.localStorage.clear();
    window.localStorage.setItem(pluginStorageKey("plugin-a", "theme"), "dark");
    window.localStorage.setItem(pluginStorageKey("plugin-a", "mode"), "compact");
    const exported = serializePluginStorage("plugin-a");
    const parsed = parsePluginStorageFile(exported);
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    expect(parsed.data.plugin).toBe("plugin-a");
    expect(parsed.data.entries).toEqual({ mode: "compact", theme: "dark" });

    window.localStorage.setItem(pluginStorageKey("plugin-a", "extra"), "x");
    const merged = importPluginStorage("plugin-a", { theme: "light", lang: "fr" }, "merge");
    expect(merged).toEqual({ ok: true, imported: 2 });
    expect(getPluginStorageValue("plugin-a", "theme")).toBe("light");
    expect(getPluginStorageValue("plugin-a", "lang")).toBe("fr");
    expect(getPluginStorageValue("plugin-a", "extra")).toBe("x");

    const replaced = importPluginStorage("plugin-a", { only: "1" }, "replace");
    expect(replaced).toEqual({ ok: true, imported: 1 });
    expect(pluginStorageKeys("plugin-a")).toEqual([{ key: "only", size: 1 }]);

    expect(parsePluginStorageFile("{")).toEqual({ ok: false, error: "invalid-json" });
    expect(parsePluginStorageFile('{"format":"autre","entries":{}}')).toEqual({
      ok: false,
      error: "invalid-format",
    });
    expect(parsePluginStorageFile('{"entries":{"bad key":"x"}}')).toEqual({
      ok: false,
      error: "invalid-key",
    });
    expect(
      parsePluginStorageFile(
        JSON.stringify({ entries: { big: "x".repeat(PLUGIN_STORAGE_VALUE_LIMIT + 1) } }),
      ),
    ).toEqual({ ok: false, error: "value-too-large" });
    // Import atomique : un dépassement de quota ne modifie rien.
    expect(
      importPluginStorage(
        "plugin-a",
        {
          big: "x".repeat(PLUGIN_STORAGE_VALUE_LIMIT),
          big2: "y".repeat(PLUGIN_STORAGE_VALUE_LIMIT),
          big3: "z".repeat(PLUGIN_STORAGE_VALUE_LIMIT),
          big4: "w".repeat(PLUGIN_STORAGE_VALUE_LIMIT),
          big5: "v".repeat(PLUGIN_STORAGE_VALUE_LIMIT),
          extra: "a",
        },
        "merge",
      ),
    ).toEqual({ ok: false, error: "quota" });
    expect(pluginStorageKeys("plugin-a")).toEqual([{ key: "only", size: 1 }]);
    window.localStorage.clear();
  });
});
