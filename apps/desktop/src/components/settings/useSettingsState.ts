import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import type {
  ApprovalsView,
  ConnectionView,
  DocumentStats,
  OllamaModel,
  ProviderCatalogEntry,
  ProviderTestResult,
  ProviderView,
  UpdateInfo,
  VoiceStatus,
} from "@glm/shared";
import { useAppStore } from "../../store/app";
import { useChatStore } from "../../store/chat";
import { useCostStore } from "../../store/costs";
import { errorMessage, inTauri } from "../../lib/tauri";
import { applyAppearance } from "../../lib/appearance";
import { translate, type MessageKey } from "../../i18n";
import { SECTIONS, type DbStats, type SettingsMap } from "./constants";

export function useSettingsState() {
  const locale = useAppStore((state) => state.locale);
  const setLocale = useAppStore((state) => state.setLocale);
  const theme = useAppStore((state) => state.theme);
  const setTheme = useAppStore((state) => state.setTheme);
  const section = useAppStore((state) => state.settingsSection);
  const setSection = useAppStore((state) => state.setSettingsSection);
  const setView = useAppStore((state) => state.setView);
  const setMemoryOpen = useAppStore((state) => state.setMemoryOpen);
  const setDotsMemoryOpen = useAppStore((state) => state.setDotsMemoryOpen);
  const pendingUpdate = useAppStore((state) => state.pendingUpdate);
  const setPendingUpdate = useAppStore((state) => state.setPendingUpdate);
  const setPreferences = useAppStore((state) => state.setPreferences);
  const appInfo = useAppStore((state) => state.appInfo);
  const galleryEnabled = useAppStore((state) => state.galleryEnabled);

  const selectedModel = useChatStore((state) => state.selectedModel);
  const selectedProviderId = useChatStore((state) => state.selectedProviderId);
  const refreshProviders = useChatStore((state) => state.refreshProviders);

  const [settings, setSettings] = useState<SettingsMap>({});
  const [stats, setStats] = useState<DbStats | null>(null);
  const [documentStats, setDocumentStats] = useState<DocumentStats | null>(null);
  const [providers, setProviders] = useState<ProviderView[]>([]);
  const [catalog, setCatalog] = useState<ProviderCatalogEntry[]>([]);
  const [voice, setVoice] = useState<VoiceStatus | null>(null);
  const [mcpCount, setMcpCount] = useState(0);
  const [connections, setConnections] = useState<ConnectionView[]>([]);
  const [approvals, setApprovals] = useState<ApprovalsView | null>(null);
  const [skillCount, setSkillCount] = useState(0);
  const [notice, setNotice] = useState<string | null>(null);
  const [editor, setEditor] = useState<ProviderView | "new" | null>(null);
  const [pendingDelete, setPendingDelete] = useState<ProviderView | null>(null);
  const [testing, setTesting] = useState<Record<string, string>>({});
  const [models, setModels] = useState<Record<string, OllamaModel[]>>({});
  const [doctorOutput, setDoctorOutput] = useState<string | null>(null);
  const [resetOpen, setResetOpen] = useState(false);
  const [purgeOpen, setPurgeOpen] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [updateProgress, setUpdateProgress] = useState<{
    downloaded: number;
    total: number;
  } | null>(null);
  const [updateInstalled, setUpdateInstalled] = useState(false);
  const [fallbackCommand, setFallbackCommand] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [integrationKeys, setIntegrationKeys] = useState<Record<string, string>>({});
  const searchRef = useRef<HTMLInputElement>(null);

  const t = useCallback(
    (key: MessageKey, vars?: Record<string, string | number>) => translate(locale, key, vars),
    [locale],
  );

  const load = useCallback(async () => {
    const results = await Promise.allSettled([
      invoke<SettingsMap>("get_settings"),
      invoke<DbStats>("db_stats"),
      invoke<ProviderView[]>("list_providers"),
      invoke<ProviderCatalogEntry[]>("list_provider_catalog"),
      invoke<VoiceStatus>("voice_status"),
      invoke<Array<unknown>>("list_mcp_servers"),
      invoke<Array<unknown>>("list_skills"),
      invoke<ConnectionView[]>("connections_list"),
      invoke<DocumentStats>("documents_stats"),
    ]);
    const [
      settingsResult,
      statsResult,
      providersResult,
      catalogResult,
      voiceResult,
      mcpResult,
      skillsResult,
    ] = results;
    const connectionsResult = results[7];
    const documentsResult = results[8];

    if (settingsResult.status === "fulfilled") setSettings(settingsResult.value);
    if (statsResult.status === "fulfilled") setStats(statsResult.value);
    if (providersResult.status === "fulfilled") setProviders(providersResult.value);
    if (catalogResult.status === "fulfilled") setCatalog(catalogResult.value);
    if (voiceResult.status === "fulfilled") setVoice(voiceResult.value);
    if (mcpResult.status === "fulfilled") setMcpCount(mcpResult.value.length);
    if (skillsResult.status === "fulfilled") setSkillCount(skillsResult.value.length);
    if (connectionsResult?.status === "fulfilled") {
      setConnections(connectionsResult.value);
    }
    if (documentsResult?.status === "fulfilled") {
      setDocumentStats(documentsResult.value);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const refreshApprovals = useCallback(async () => {
    if (!inTauri()) return;
    try {
      setApprovals(await invoke<ApprovalsView>("approvals_list"));
    } catch {
      setApprovals(null);
    }
  }, []);

  useEffect(() => {
    void refreshApprovals();
  }, [refreshApprovals]);

  useEffect(() => {
    if (pendingUpdate) setUpdateInfo(pendingUpdate);
  }, [pendingUpdate]);

  useEffect(() => {
    if (!inTauri()) return;
    const listener = listen<{ downloaded: number; total: number }>("update://progress", (event) =>
      setUpdateProgress(event.payload),
    );
    return () => {
      void listener.then((unlisten) => unlisten());
    };
  }, []);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
        event.preventDefault();
        searchRef.current?.focus();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const update = useCallback(
    (key: string, value: string) => {
      setSettings((current) => ({ ...current, [key]: value }));
      void invoke("set_setting", { key, value })
        .then(() => {
          if (key.startsWith("appearance.")) {
            applyAppearance({ ...settings, [key]: value });
          }
          if (key === "general.enterToSend") {
            setPreferences({ enterToSend: value !== "false" });
          }
          if (key === "voice.autoRead") {
            setPreferences({ autoRead: value === "true" });
          }
          if (
            key.endsWith(".budgetMonthly") ||
            key === "providers.budgetDaily" ||
            key === "providers.budgetDailyEnabled"
          ) {
            void useCostStore.getState().refresh();
          }
        })
        .catch((error) => setNotice(errorMessage(error)));
    },
    [settings, setPreferences],
  );

  const get = (key: string, fallback = "") => settings[key] ?? fallback;
  const rawImageProvider = get("images.provider", "comfyui");
  const imageProviderId = ["comfyui", "a1111", "openai", "gemini", "openrouter"].includes(
    rawImageProvider,
  )
    ? rawImageProvider
    : "comfyui";

  async function refresh() {
    await Promise.all([load(), refreshProviders()]);
  }

  async function checkUpdates(force: boolean) {
    if (checkingUpdate) return;
    setCheckingUpdate(true);
    setUpdateError(null);
    setFallbackCommand(null);
    try {
      const info = await invoke<UpdateInfo>("check_update", { force });
      setUpdateInfo(info);
      setPendingUpdate(info.available ? info : null);
    } catch (error) {
      setUpdateError(errorMessage(error));
    } finally {
      setCheckingUpdate(false);
    }
  }

  async function downloadAndInstall() {
    const info = updateInfo;
    if (!info?.package || !info.sums || !info.signature || installingUpdate) return;
    setInstallingUpdate(true);
    setUpdateError(null);
    setFallbackCommand(null);
    setUpdateInstalled(false);
    try {
      const path = await invoke<string>("download_update", {
        url: info.package.url,
        name: info.package.name,
        sumsUrl: info.sums.url,
        signatureUrl: info.signature.url,
      });
      const result = await invoke<{
        ok: boolean;
        output: string;
        fallbackCommand: string | null;
      }>("install_update", { path });
      if (result.ok) {
        setUpdateInstalled(true);
      } else if (result.fallbackCommand) {
        setFallbackCommand(result.fallbackCommand);
        setUpdateError(t("settings.updates.noAgent"));
      } else {
        setUpdateError(result.output.trim() || t("settings.updates.failed"));
      }
    } catch (error) {
      setUpdateError(errorMessage(error));
    } finally {
      setInstallingUpdate(false);
      setUpdateProgress(null);
    }
  }

  const visibleSections = useMemo(() => {
    const available = SECTIONS.filter((entry) => entry.id !== "images" || galleryEnabled);
    const needle = search.trim().toLowerCase();
    if (!needle) return available;
    return available.filter((entry) => t(entry.key).toLowerCase().includes(needle));
  }, [search, t, galleryEnabled]);

  async function testProvider(provider: ProviderView) {
    setTesting((current) => ({
      ...current,
      [provider.provider.id]: t("settings.providers.testing"),
    }));
    try {
      const result = await invoke<ProviderTestResult>("test_provider", {
        providerId: provider.provider.id,
      });
      setTesting((current) => ({
        ...current,
        [provider.provider.id]: result.ok
          ? t("settings.providers.testOk", {
              latency: result.latencyMs,
              models: result.models,
            })
          : (result.error ?? t("settings.providers.testError")),
      }));
    } catch (error) {
      setTesting((current) => ({
        ...current,
        [provider.provider.id]: errorMessage(error),
      }));
    }
  }

  async function loadModels(provider: ProviderView) {
    try {
      const list = await invoke<OllamaModel[]>("list_provider_models", {
        providerId: provider.provider.id,
      });
      setModels((current) => ({ ...current, [provider.provider.id]: list }));
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  async function toggleProvider(provider: ProviderView) {
    try {
      await invoke("save_provider", {
        input: {
          id: provider.provider.id,
          name: provider.provider.name,
          protocol: provider.provider.protocol,
          baseUrl: provider.provider.baseUrl,
          enabled: !provider.provider.enabled,
          apiKey: null,
          clearKey: false,
        },
      });
      await refresh();
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  async function purgeAttachments() {
    try {
      const removed = await invoke<number>("purge_attachments");
      setNotice(t("settings.memory.purged", { count: removed }));
      await load();
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  async function exportData() {
    try {
      const path = await save({
        title: t("settings.memory.export"),
        defaultPath: `glm-desktop-export-${new Date().toISOString().slice(0, 10)}.json`,
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      if (!path) return;
      const content = await invoke<string>("export_data");
      const written = await invoke<string>("save_text_file", { path, content });
      setNotice(t("settings.memory.exported", { path: written.split("/").pop() ?? written }));
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  async function saveIntegrationKey(name: string) {
    const value = integrationKeys[name] ?? "";
    try {
      await invoke("set_integration_key", { name, key: value });
      setNotice(t("settings.integrations.saved"));
      setIntegrationKeys((current) => ({ ...current, [name]: "" }));
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  async function clearIntegrationKey(name: string) {
    try {
      await invoke("clear_integration_key", { name });
      setNotice(t("settings.integrations.cleared"));
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  async function resetSettings() {
    const defaults: SettingsMap = {
      "general.enterToSend": "true",
      "appearance.fontScale": "100",
      "appearance.density": "comfortable",
      "appearance.grain": "false",
      "appearance.animations": "true",
      "providers.budgetDaily": "5",
      "providers.budgetDailyEnabled": "true",
      "providers.cloudEnabled": "true",
      "voice.autoRead": "false",
      "voice.vadSensitivity": "0.5",
      "voice.silenceMs": "700",
      "voice.lengthScale": "1",
      "voice.volume": "1",
      "voice.bargeIn": "true",
      "voice.conversationAutostart": "false",
    };
    for (const [key, value] of Object.entries(defaults)) {
      await invoke("set_setting", { key, value }).catch(() => undefined);
    }
    setSettings(defaults);
    applyAppearance(defaults);
    setPreferences({ enterToSend: true, autoRead: false });
    setResetOpen(false);
    setNotice(t("settings.resetDone"));
  }

  return {
    locale,
    setLocale,
    theme,
    setTheme,
    section,
    setSection,
    setView,
    setMemoryOpen,
    setDotsMemoryOpen,
    pendingUpdate,
    setPendingUpdate,
    setPreferences,
    appInfo,
    selectedModel,
    selectedProviderId,
    refreshProviders,
    settings,
    setSettings,
    stats,
    documentStats,
    providers,
    catalog,
    voice,
    mcpCount,
    connections,
    approvals,
    skillCount,
    notice,
    setNotice,
    editor,
    setEditor,
    pendingDelete,
    setPendingDelete,
    testing,
    models,
    doctorOutput,
    setDoctorOutput,
    resetOpen,
    setResetOpen,
    purgeOpen,
    setPurgeOpen,
    updateInfo,
    updateError,
    checkingUpdate,
    installingUpdate,
    updateProgress,
    updateInstalled,
    fallbackCommand,
    search,
    setSearch,
    integrationKeys,
    setIntegrationKeys,
    searchRef,
    t,
    load,
    refresh,
    update,
    get,
    imageProviderId,
    refreshApprovals,
    checkUpdates,
    downloadAndInstall,
    testProvider,
    loadModels,
    toggleProvider,
    purgeAttachments,
    exportData,
    saveIntegrationKey,
    clearIntegrationKey,
    resetSettings,
    visibleSections,
  };
}
