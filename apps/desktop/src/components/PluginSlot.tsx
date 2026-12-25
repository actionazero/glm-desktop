import { useEffect, useMemo, useRef, useState } from "react";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { dictionaries, translate } from "../i18n";
import { errorMessage } from "../lib/tauri";
import { loadPluginModule, type PluginHandle, type PluginMountHost } from "../lib/pluginUi";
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

function PluginMount({
  plugin,
  viewId,
  slot,
  host,
}: {
  plugin: string;
  viewId: string;
  slot: "view" | "settings";
  host: PluginMountHost;
}) {
  const containerRef = useRef<HTMLDivElement>(null);
  const handleRef = useRef<PluginHandle | null>(null);
  const hostRef = useRef<PluginMountHost>(host);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    hostRef.current = host;
    handleRef.current?.update({ ...host, slot });
  }, [host, slot]);

  useEffect(() => {
    let cancelled = false;
    setError(null);
    void loadPluginModule(plugin, viewId)
      .then((module) => {
        if (cancelled || !containerRef.current) return;
        handleRef.current = module.mount(containerRef.current, {
          ...hostRef.current,
          slot,
        });
      })
      .catch((cause) => {
        if (!cancelled) setError(errorMessage(cause));
      });
    return () => {
      cancelled = true;
      handleRef.current?.unmount();
      handleRef.current = null;
    };
  }, [plugin, viewId, slot]);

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
  const { providers, update, get, setView } = useSettingsContext();
  const rawProvider = get("images.provider", "comfyui");
  const imageProviderId = ["comfyui", "a1111", "openai", "gemini", "openrouter"].includes(
    rawProvider,
  )
    ? rawProvider
    : "comfyui";
  const host = useMemo(
    () => ({
      ...base,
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
    [base, providers, update, get, imageProviderId, setView, locale],
  );
  if (!view) return null;
  return <PluginMount plugin={view.plugin} viewId={viewId} slot="settings" host={host} />;
}
