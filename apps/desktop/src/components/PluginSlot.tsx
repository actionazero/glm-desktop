import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { dictionaries, translate } from "../i18n";
import { errorMessage } from "../lib/tauri";
import {
  fetchPluginBundle,
  getRegisteredPluginModule,
  type PluginHandle,
  type PluginMountHost,
  type PluginUiModule,
} from "../lib/pluginUi";
import {
  buildHostSnapshot,
  checkPluginInvoke,
  collectAppCss,
  collectAppearance,
  clearPluginStorage,
  isSandboxMessage,
  pluginStorageKey,
  pluginStorageTotal,
  validateStorageKey,
  PLUGIN_STORAGE_TOTAL_LIMIT,
} from "../lib/pluginSandbox";
import { useSettingsContext } from "./settings/context";

function useBasePluginHost(): PluginMountHost {
  const locale = useAppStore((state) => state.locale);
  const setView = useAppStore((state) => state.setView);
  const attachFile = useChatStore((state) => state.attachFile);
  const selectedProviderId = useChatStore((state) => state.selectedProviderId);
  const selectedModel = useChatStore((state) => state.selectedModel);
  return useMemo(
    () => ({
      locale,
      messages: dictionaries,
      setView,
      attachFile,
      selectedProviderId,
      selectedModel,
    }),
    [locale, setView, attachFile, selectedProviderId, selectedModel],
  );
}

interface PluginMountProps {
  plugin: string;
  viewId: string;
  slot: "view" | "settings";
  host: PluginMountHost;
}

function DirectPluginMount({
  plugin,
  viewId,
  slot,
  host,
  module,
}: PluginMountProps & { module: PluginUiModule }) {
  const containerRef = useRef<HTMLDivElement>(null);
  const handleRef = useRef<PluginHandle | null>(null);
  const hostRef = useRef<PluginMountHost>(host);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    hostRef.current = host;
    handleRef.current?.update({ ...host, slot });
  }, [host, slot]);

  useEffect(() => {
    setError(null);
    if (!containerRef.current) return;
    try {
      handleRef.current = module.mount(containerRef.current, {
        ...hostRef.current,
        slot,
      });
    } catch (cause) {
      setError(errorMessage(cause));
    }
    return () => {
      handleRef.current?.unmount();
      handleRef.current = null;
    };
  }, [module, plugin, viewId, slot]);

  return (
    <>
      {error && (
        <p className="settings-warning" role="alert">
          {error}
        </p>
      )}
      <div
        ref={containerRef}
        className={slot === "view" ? "plugin-slot-view" : "plugin-slot-settings"}
        data-plugin={plugin}
        data-plugin-view={viewId}
      />
    </>
  );
}

function SandboxPluginMount({ plugin, viewId, slot, host }: PluginMountProps) {
  const iframeRef = useRef<HTMLIFrameElement>(null);
  const hostRef = useRef<PluginMountHost>(host);
  const permissionsRef = useRef<string[]>([]);
  const initializedRef = useRef(false);
  const [error, setError] = useState<string | null>(null);
  const [frameLoaded, setFrameLoaded] = useState(false);

  useEffect(() => {
    hostRef.current = host;
  }, [host]);

  const locale = typeof host.locale === "string" ? host.locale : "fr";
  const messages = useMemo(
    () =>
      (host.messages && typeof host.messages === "object"
        ? host.messages
        : { fr: {}, en: {} }) as Record<string, Record<string, string>>,
    [host.messages],
  );
  const selectedProviderId =
    typeof host.selectedProviderId === "string" ? host.selectedProviderId : null;
  const selectedModel = typeof host.selectedModel === "string" ? host.selectedModel : null;
  const settings = host.settings as { providers?: unknown[]; imageProviderId?: string } | undefined;
  const hasSettings = Boolean(settings);
  const settingsProviders = settings?.providers;
  const imageProviderId = settings?.imageProviderId;
  const settingsValues = host.settingsValues as Record<string, string> | undefined;
  const snapshot = useMemo(
    () =>
      buildHostSnapshot({
        locale,
        messages,
        selectedProviderId,
        selectedModel,
        slot,
        hasSettings,
        settingsProviders,
        imageProviderId,
        settingsValues,
      }),
    [
      locale,
      messages,
      selectedProviderId,
      selectedModel,
      slot,
      hasSettings,
      settingsProviders,
      imageProviderId,
      settingsValues,
    ],
  );
  const snapshotRef = useRef(snapshot);
  useEffect(() => {
    snapshotRef.current = snapshot;
  }, [snapshot]);

  useEffect(() => {
    initializedRef.current = false;
    permissionsRef.current = [];
    setFrameLoaded(false);
    setError(null);
  }, [plugin, viewId, slot]);

  useEffect(() => {
    if (!frameLoaded) return;
    let cancelled = false;
    void fetchPluginBundle(plugin, viewId)
      .then((bundle) => {
        if (cancelled || initializedRef.current) return;
        const iframe = iframeRef.current;
        if (!iframe?.contentWindow) return;
        permissionsRef.current = bundle.permissions;
        initializedRef.current = true;
        iframe.contentWindow.postMessage(
          {
            type: "glm-sandbox-init",
            bundleJs: bundle.js,
            bundleCss: bundle.css,
            appCss: collectAppCss(),
            appearance: collectAppearance(),
            host: snapshotRef.current,
          },
          "*",
        );
      })
      .catch((cause) => {
        if (!cancelled) setError(errorMessage(cause));
      });
    return () => {
      cancelled = true;
    };
  }, [frameLoaded, plugin, viewId, slot]);

  useEffect(() => {
    if (!initializedRef.current) return;
    iframeRef.current?.contentWindow?.postMessage({ type: "glm-host-update", host: snapshot }, "*");
  }, [snapshot]);

  useEffect(() => {
    async function onMessage(event: MessageEvent) {
      const iframe = iframeRef.current;
      if (!iframe || event.source !== iframe.contentWindow) return;
      if (!isSandboxMessage(event.data)) return;
      const data = event.data;
      const reply = (message: Record<string, unknown>) => {
        iframe.contentWindow?.postMessage(message, "*");
      };
      const type = data.type as string;
      if (type === "glm-sandbox-ready") {
        setFrameLoaded(true);
        return;
      }
      if (type === "glm-sandbox-mounted") {
        setError(null);
        return;
      }
      if (type === "glm-sandbox-error") {
        setError(typeof data.message === "string" ? data.message : "Erreur du plugin.");
        return;
      }
      if (type === "glm-sandbox-resize") {
        if (
          slot === "settings" &&
          typeof data.height === "number" &&
          Number.isFinite(data.height)
        ) {
          const height = Math.max(0, Math.min(20000, Math.ceil(data.height)));
          if (iframe.style.height !== `${height}px`) iframe.style.height = `${height}px`;
        }
        return;
      }
      if (type !== "glm-rpc") return;
      const id = data.id;
      const method = data.method;
      if (typeof id !== "number" || typeof method !== "string") return;
      try {
        let result: unknown = null;
        if (method === "invoke") {
          const params =
            data.params && typeof data.params === "object"
              ? (data.params as Record<string, unknown>)
              : {};
          const command = typeof params.command === "string" ? params.command : "";
          const args =
            params.args && typeof params.args === "object" && !Array.isArray(params.args)
              ? (params.args as Record<string, unknown>)
              : {};
          const denial = checkPluginInvoke(command, args, permissionsRef.current);
          if (denial) throw new Error(denial);
          result = await invoke(command, args);
        } else if (method === "hostCall") {
          const params =
            data.params && typeof data.params === "object"
              ? (data.params as Record<string, unknown>)
              : {};
          const callMethod = typeof params.method === "string" ? params.method : "";
          const args = Array.isArray(params.args) ? params.args : [];
          const first = typeof args[0] === "string" ? args[0] : "";
          const liveHost = hostRef.current;
          if (callMethod === "setView") {
            if (typeof liveHost.setView === "function") {
              (liveHost.setView as (view: string) => void)(first);
            }
          } else if (callMethod === "attachFile") {
            if (typeof liveHost.attachFile !== "function") {
              throw new Error("Action hôte indisponible : attachFile");
            }
            result =
              (await (liveHost.attachFile as (path: string) => Promise<unknown>)(first)) ?? null;
          } else if (callMethod === "settings.setView") {
            const liveSettings = liveHost.settings as
              { setView?: (view: string) => void } | undefined;
            liveSettings?.setView?.(first);
          } else if (callMethod === "settings.update") {
            const value = typeof args[1] === "string" ? args[1] : String(args[1] ?? "");
            const liveSettings = liveHost.settings as
              { update?: (key: string, value: string) => void } | undefined;
            liveSettings?.update?.(first, value);
          } else if (callMethod.startsWith("storage.")) {
            if (!permissionsRef.current.includes("storage")) {
              throw new Error("Permission « storage » requise pour le stockage du plugin.");
            }
            if (callMethod === "storage.clear") {
              result = clearPluginStorage(plugin);
            } else {
              const keyError = validateStorageKey(first);
              if (keyError) throw new Error(keyError);
              const storageKey = pluginStorageKey(plugin, first);
              if (callMethod === "storage.get") {
                try {
                  result = window.localStorage.getItem(storageKey);
                } catch {
                  result = null;
                }
              } else if (callMethod === "storage.set") {
                const value = typeof args[1] === "string" ? args[1] : String(args[1] ?? "");
                if (value.length > 10_000) {
                  throw new Error("Valeur de stockage trop volumineuse (10000 caractères max).");
                }
                const previous = window.localStorage.getItem(storageKey)?.length ?? 0;
                if (
                  pluginStorageTotal(plugin) - previous + value.length >
                  PLUGIN_STORAGE_TOTAL_LIMIT
                ) {
                  throw new Error(
                    "Quota de stockage du plugin dépassé (50000 caractères au total).",
                  );
                }
                window.localStorage.setItem(storageKey, value);
                result = null;
              } else if (callMethod === "storage.delete") {
                window.localStorage.removeItem(storageKey);
                result = null;
              } else {
                throw new Error(`Action de stockage inconnue : ${callMethod}`);
              }
            }
          } else {
            throw new Error(`Action hôte non autorisée : ${callMethod}`);
          }
        } else {
          throw new Error(`Méthode sandbox inconnue : ${method}`);
        }
        reply({ type: "glm-rpc-result", id, ok: true, result });
      } catch (cause) {
        reply({ type: "glm-rpc-result", id, ok: false, error: errorMessage(cause) });
      }
    }
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, [plugin, slot]);

  return (
    <>
      {error && (
        <p className="settings-warning" role="alert">
          {error}
        </p>
      )}
      <iframe
        key={`${plugin}:${viewId}:${slot}`}
        ref={iframeRef}
        title={`Plugin ${plugin} — ${viewId}`}
        className={`plugin-sandbox-frame plugin-sandbox-${slot}`}
        sandbox="allow-scripts allow-forms"
        referrerPolicy="no-referrer"
        src="/plugin-sandbox.html"
        onLoad={() => setFrameLoaded(true)}
        data-plugin={plugin}
        data-plugin-view={viewId}
        data-plugin-sandbox="true"
      />
    </>
  );
}

function PluginMount(props: PluginMountProps) {
  const testModule = getRegisteredPluginModule(props.plugin, props.viewId);
  if (testModule) {
    return <DirectPluginMount {...props} module={testModule} />;
  }
  return <SandboxPluginMount {...props} />;
}

export function PluginViewSlot({ viewId }: { viewId: string }) {
  const view = useAppStore((state) => state.pluginViews.find((entry) => entry.id === viewId));
  const host = useBasePluginHost();
  if (!view) return null;
  return <PluginMount plugin={view.plugin} viewId={viewId} slot="view" host={host} />;
}

export function PluginSettingsSlot({ viewId }: { viewId: string }) {
  const view = useAppStore((state) =>
    state.pluginViews.find((entry) => entry.id === viewId && entry.settings),
  );
  const base = useBasePluginHost();
  const locale = useAppStore((state) => state.locale);
  const { providers, update, get, setView, settings } = useSettingsContext();
  const rawProvider = get("images.provider", "comfyui");
  const imageProviderId = ["comfyui", "a1111", "openai", "gemini", "openrouter"].includes(
    rawProvider,
  )
    ? rawProvider
    : "comfyui";
  const host = useMemo(
    () => ({
      ...base,
      settingsValues: settings,
      settings: {
        setView,
        providers,
        update,
        get,
        imageProviderId,
        t: (key: string, vars?: Record<string, string | number>) =>
          translate(locale, key as never, vars),
      },
    }),
    [base, providers, update, get, imageProviderId, setView, locale, settings],
  );
  if (!view) return null;
  return <PluginMount plugin={view.plugin} viewId={viewId} slot="settings" host={host} />;
}
