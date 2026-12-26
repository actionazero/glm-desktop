import { invoke } from "@tauri-apps/api/core";
import type { PluginUiBundle, PluginUiViewInfo } from "@glm/shared";
import { inTauri } from "./tauri";

export interface PluginMountHost {
  slot?: "view" | "settings";
  [key: string]: unknown;
}

export interface PluginHandle {
  update(host: PluginMountHost): void;
  unmount(): void;
}

export interface PluginUiModule {
  mount(container: HTMLElement, host: PluginMountHost): PluginHandle;
}

export interface PluginBundleData {
  js: string;
  css: string | null;
  permissions: string[];
}

export const PLUGIN_GALLERY_VIEW: PluginUiViewInfo = {
  plugin: "plugin-gallery",
  id: "images",
  title: "Galerie",
  titleEn: "Gallery",
  icon: "images",
  settings: true,
};

const testModules = new Map<string, PluginUiModule>();

export function registerPluginModuleForTests(plugin: string, view: string, module: PluginUiModule) {
  testModules.set(`${plugin}:${view}`, module);
}

export function getRegisteredPluginModule(plugin: string, view: string): PluginUiModule | null {
  return testModules.get(`${plugin}:${view}`) ?? null;
}

export async function loadPluginViews(): Promise<PluginUiViewInfo[]> {
  if (inTauri()) {
    try {
      const views = await invoke<PluginUiViewInfo[] | null>("plugin_ui_views");
      if (Array.isArray(views)) return views;
    } catch {
      // Repli de développement uniquement ci-dessous.
    }
  }
  if (import.meta.env.DEV || import.meta.env.MODE === "test") {
    return [PLUGIN_GALLERY_VIEW];
  }
  return [];
}

/** Récupère le bundle signé d'une vue de plugin et ses permissions déclarées. */
export async function fetchPluginBundle(plugin: string, view: string): Promise<PluginBundleData> {
  if (inTauri()) {
    try {
      const bundle = await invoke<PluginUiBundle | null>("plugin_ui_bundle", { plugin, view });
      if (bundle && typeof bundle.js === "string") {
        return {
          js: bundle.js,
          css: bundle.css ?? null,
          permissions: Array.isArray(bundle.permissions) ? bundle.permissions : [],
        };
      }
    } catch (error) {
      if (!(import.meta.env.DEV || import.meta.env.MODE === "test")) throw error;
    }
  }
  if (import.meta.env.DEV || import.meta.env.MODE === "test") {
    const [jsResponse, cssResponse] = await Promise.all([
      fetch("/@glm-plugin/gallery.js"),
      fetch("/@glm-plugin/gallery.css").catch(() => null),
    ]);
    if (!jsResponse.ok) throw new Error("Bundle UI du plugin indisponible.");
    const css = cssResponse?.ok ? await cssResponse.text() : null;
    return {
      js: await jsResponse.text(),
      css,
      permissions: view === "images" ? ["skills", "gallery"] : [],
    };
  }
  throw new Error("Bundle UI du plugin indisponible.");
}

export function clearPluginUiCacheForTests() {
  testModules.clear();
}
