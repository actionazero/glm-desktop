import { create } from "zustand";
import type { Locale, ProviderView } from "@glm/shared";

export interface PluginSettingsHost {
  setView: (view: string) => void;
  providers: ProviderView[];
  t: (key: string, vars?: Record<string, string | number>) => string;
  update: (key: string, value: string) => void;
  get: (key: string, fallback?: string) => string;
  imageProviderId: string;
}

export interface PluginHostApi {
  locale: Locale;
  messages: Record<string, Record<string, string>>;
  setView: (view: string) => void;
  attachFile: (path: string) => Promise<unknown>;
  selectedProviderId: string | null;
  selectedModel: string | null;
  settings?: PluginSettingsHost;
}

type HostState = PluginHostApi;

export const usePluginHostStore = create<HostState>()(() => ({
  locale: "fr",
  messages: { fr: {}, en: {} },
  setView: () => undefined,
  attachFile: async () => undefined,
  selectedProviderId: null,
  selectedModel: null,
  settings: undefined,
}));

let currentMessages: Record<string, Record<string, string>> = { fr: {}, en: {} };

export function applyPluginHost(host: PluginHostApi) {
  currentMessages = host.messages;
  usePluginHostStore.setState({
    locale: host.locale,
    messages: host.messages,
    setView: host.setView,
    attachFile: host.attachFile,
    selectedProviderId: host.selectedProviderId,
    selectedModel: host.selectedModel,
    settings: host.settings,
  });
}

export function pluginHostMessages(): Record<string, Record<string, string>> {
  return currentMessages;
}

export function useAppStore<T>(selector: (state: HostState) => T): T {
  return usePluginHostStore(selector);
}

export function useChatStore<T>(selector: (state: HostState) => T): T {
  return usePluginHostStore(selector);
}

export function useSettingsContext(): PluginSettingsHost {
  const settings = usePluginHostStore((state) => state.settings);
  if (!settings) {
    throw new Error("Contexte de réglages du plugin manquant.");
  }
  return settings;
}
