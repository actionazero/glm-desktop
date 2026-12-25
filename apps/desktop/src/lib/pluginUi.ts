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

export const PLUGIN_GALLERY_VIEW: PluginUiViewInfo = {
  plugin: "plugin-gallery",
  id: "images",
  title: "Galerie",
  titleEn: "Gallery",
  icon: "images",
  settings: true,
};

const moduleCache = new Map<string, Promise<PluginUiModule>>();
const testModules = new Map<string, PluginUiModule>();
const injectedCss = new Set<string>();

export function registerPluginModuleForTests(plugin: string, view: string, module: PluginUiModule) {
  testModules.set(`${plugin}:${view}`, module);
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

async function fetchBundle(plugin: string, view: string): Promise<PluginUiBundle> {
  if (inTauri()) {
    try {
      const bundle = await invoke<PluginUiBundle | null>("plugin_ui_bundle", { plugin, view });
      if (bundle && typeof bundle.js === "string") return bundle;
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
    return { js: await jsResponse.text(), css };
  }
  throw new Error("Bundle UI du plugin indisponible.");
}

function injectCss(plugin: string, css: string | null) {
  if (!css || injectedCss.has(plugin)) return;
  const style = document.createElement("style");
  style.dataset.plugin = plugin;
  style.textContent = css;
  document.head.appendChild(style);
  injectedCss.add(plugin);
}

export async function loadPluginModule(plugin: string, view: string): Promise<PluginUiModule> {
  const key = `${plugin}:${view}`;
  const registered = testModules.get(key);
  if (registered) return registered;
  const cached = moduleCache.get(key);
  if (cached) return cached;
  const promise = (async () => {
    const bundle = await fetchBundle(plugin, view);
    injectCss(plugin, bundle.css);
    if (import.meta.env.MODE === "test") {
      throw new Error("Module UI du plugin non enregistré pour les tests.");
    }
    const url = URL.createObjectURL(new Blob([bundle.js], { type: "text/javascript" }));
    try {
      const loaded = (await import(/* @vite-ignore */ url)) as PluginUiModule;
      if (typeof loaded.mount !== "function") {
        throw new Error("Bundle UI du plugin invalide.");
      }
      return loaded;
    } finally {
      URL.revokeObjectURL(url);
    }
  })();
  moduleCache.set(key, promise);
  promise.catch(() => moduleCache.delete(key));
  return promise;
}

export function clearPluginUiCacheForTests() {
  moduleCache.clear();
  testModules.clear();
  injectedCss.clear();
}
