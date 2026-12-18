import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ProviderView } from "@glm/shared";
import {
  imageProvider,
  isCloudProvider,
  providersForImageProvider,
  type ImageModelOption,
  type ImageModelsResult,
  type ImageProvider,
  type ImageProviderMatchInput,
} from "../lib/images";
import { errorMessage, inTauri } from "../lib/tauri";

export interface ImageGenerationConfig {
  provider: ImageProvider;
  model: string;
  baseUrl: string;
  providerId: string;
  cloudEnabled: boolean;
}

export interface ImageGenerationConfigController {
  config: ImageGenerationConfig;
  loaded: boolean;
  models: ImageModelOption[];
  modelsLoading: boolean;
  modelsError: string | null;
  configError: string | null;
  cloudProviders: ImageProviderMatchInput[];
  providerInfo: ReturnType<typeof imageProvider>;
  changeProvider: (id: string) => void;
  changeModel: (model: string) => void;
  changeCloudProvider: (providerId: string) => void;
  setCloudEnabled: (enabled: boolean) => void;
  refreshModels: () => Promise<void>;
  waitForWrites: () => Promise<boolean>;
}

function defaultConfig(): ImageGenerationConfig {
  const info = imageProvider("comfyui");
  return {
    provider: info.id,
    model: info.model,
    baseUrl: "",
    providerId: "",
    cloudEnabled: false,
  };
}

/**
 * Configuration de génération d'images (provider, compte cloud, modèle) et
 * détection des modèles disponibles, partagée par la Galerie. Chaque sélection
 * est persistée dans `images.*` avant de lancer une génération.
 */
export function useImageGenerationConfig(): ImageGenerationConfigController {
  const [config, setConfig] = useState<ImageGenerationConfig>(defaultConfig);
  const [loaded, setLoaded] = useState(() => !inTauri());
  const [providers, setProviders] = useState<ProviderView[]>([]);
  const [models, setModels] = useState<ImageModelOption[]>([]);
  const [modelsLoading, setModelsLoading] = useState(() => inTauri());
  const [modelsError, setModelsError] = useState<string | null>(null);
  const [configError, setConfigError] = useState<string | null>(null);
  const requestSeq = useRef(0);
  const pendingWrite = useRef<Promise<void>>(Promise.resolve());
  const writeFailed = useRef(false);

  useEffect(() => {
    if (!inTauri()) return;
    let cancelled = false;
    void (async () => {
      try {
        const [settingsRaw, providersRaw] = await Promise.all([
          invoke<Record<string, string>>("get_settings").catch(() => null),
          invoke<ProviderView[]>("list_providers").catch(() => null),
        ]);
        if (cancelled) return;
        const settings = settingsRaw && typeof settingsRaw === "object" ? settingsRaw : {};
        const provider = imageProvider(settings["images.provider"] ?? "comfyui");
        const providerRows = Array.isArray(providersRaw) ? providersRaw : [];
        let providerId =
          typeof settings["images.providerId"] === "string" ? settings["images.providerId"] : "";
        if (isCloudProvider(provider.id) && !providerId.trim()) {
          const matches = providersForImageProvider(provider.id, providerRows);
          const match =
            matches.find((entry) => entry.provider.enabled && entry.hasKey) ?? matches[0];
          providerId = match?.provider.id ?? "";
          if (providerId) {
            void invoke("set_setting", {
              key: "images.providerId",
              value: providerId,
            }).catch(() => undefined);
          }
        }
        setProviders(providerRows);
        setConfig({
          provider: provider.id,
          model:
            typeof settings["images.model"] === "string" && settings["images.model"].trim()
              ? settings["images.model"]
              : provider.model,
          baseUrl: typeof settings["images.baseUrl"] === "string" ? settings["images.baseUrl"] : "",
          providerId,
          cloudEnabled: settings["images.cloudEnabled"] === "true",
        });
      } finally {
        if (!cancelled) setLoaded(true);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const enqueuePersist = useCallback((patch: Record<string, string>) => {
    const run = async () => {
      try {
        await Promise.all(
          Object.entries(patch).map(([key, value]) => invoke("set_setting", { key, value })),
        );
        writeFailed.current = false;
        setConfigError(null);
      } catch (error) {
        writeFailed.current = true;
        setConfigError(errorMessage(error));
      }
    };
    pendingWrite.current = pendingWrite.current.then(run, run);
  }, []);

  const fetchModels = useCallback(
    async (provider: ImageProvider, baseUrl: string, providerId: string) => {
      if (!inTauri()) return;
      if (isCloudProvider(provider) && !providerId.trim()) {
        requestSeq.current += 1;
        setModels([]);
        setModelsError(null);
        setModelsLoading(false);
        return;
      }
      const seq = ++requestSeq.current;
      setModelsLoading(true);
      setModelsError(null);
      try {
        const result = await invoke<ImageModelsResult>("images_models", {
          provider,
          baseUrl,
          providerId,
        });
        if (seq !== requestSeq.current) return;
        const list = Array.isArray(result?.models) ? [...result.models] : [];
        list.sort((left, right) =>
          (left.name || left.id).localeCompare(right.name || right.id, undefined, {
            sensitivity: "base",
          }),
        );
        setModels(list);
        setModelsError(result?.error ?? null);
      } catch (error) {
        if (seq !== requestSeq.current) return;
        setModels([]);
        setModelsError(errorMessage(error));
      } finally {
        if (seq === requestSeq.current) setModelsLoading(false);
      }
    },
    [],
  );

  const activeProvider = config.provider;
  const activeBaseUrl = config.baseUrl;
  const activeProviderId = config.providerId;

  useEffect(() => {
    if (!loaded || !inTauri()) return;
    if (isCloudProvider(activeProvider) && !activeProviderId.trim()) {
      requestSeq.current += 1;
      setModels([]);
      setModelsError(null);
      setModelsLoading(false);
      return;
    }
    setModelsLoading(true);
    setModelsError(null);
    const timer = window.setTimeout(() => {
      void fetchModels(activeProvider, activeBaseUrl, activeProviderId);
    }, 250);
    return () => window.clearTimeout(timer);
  }, [loaded, activeProvider, activeBaseUrl, activeProviderId, fetchModels]);

  const cloudProviders = useMemo(
    () => providersForImageProvider(activeProvider, providers),
    [activeProvider, providers],
  );

  const changeProvider = useCallback(
    (rawId: string) => {
      const next = imageProvider(rawId);
      const matches = providersForImageProvider(next.id, providers);
      const match = matches.find((entry) => entry.provider.enabled && entry.hasKey) ?? matches[0];
      const providerId = next.cloud ? (match?.provider.id ?? "") : "";
      const cloudEnabled = next.cloud ? config.cloudEnabled : false;
      const nextConfig: ImageGenerationConfig = {
        provider: next.id,
        model: next.model,
        baseUrl: "",
        providerId,
        cloudEnabled,
      };
      setConfig(nextConfig);
      setModels([]);
      setModelsError(null);
      enqueuePersist({
        "images.provider": next.id,
        "images.baseUrl": "",
        "images.model": next.model,
        "images.cloudEnabled": cloudEnabled ? "true" : "false",
        "images.providerId": providerId,
      });
    },
    [config.cloudEnabled, enqueuePersist, providers],
  );

  const changeModel = useCallback(
    (model: string) => {
      setConfig((current) => ({ ...current, model }));
      enqueuePersist({ "images.model": model });
    },
    [enqueuePersist],
  );

  const changeCloudProvider = useCallback(
    (providerId: string) => {
      setConfig((current) => ({ ...current, providerId }));
      setModels([]);
      setModelsError(null);
      enqueuePersist({ "images.providerId": providerId });
    },
    [enqueuePersist],
  );

  const setCloudEnabled = useCallback(
    (enabled: boolean) => {
      setConfig((current) => ({ ...current, cloudEnabled: enabled }));
      enqueuePersist({ "images.cloudEnabled": enabled ? "true" : "false" });
    },
    [enqueuePersist],
  );

  const refreshModels = useCallback(async () => {
    await fetchModels(config.provider, config.baseUrl, config.providerId);
  }, [config.baseUrl, config.provider, config.providerId, fetchModels]);

  const waitForWrites = useCallback(async () => {
    await pendingWrite.current;
    return !writeFailed.current;
  }, []);

  return {
    config,
    loaded,
    models,
    modelsLoading,
    modelsError,
    configError,
    cloudProviders,
    providerInfo: imageProvider(config.provider),
    changeProvider,
    changeModel,
    changeCloudProvider,
    setCloudEnabled,
    refreshModels,
    waitForWrites,
  };
}
