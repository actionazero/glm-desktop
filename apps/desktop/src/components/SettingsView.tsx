import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import {
  Activity,
  BookOpen,
  Cable,
  Cpu,
  Database,
  Download,
  FileText,
  Image as ImageIcon,
  Import,
  Info,
  Keyboard,
  Mic,
  Palette,
  Plug,
  RefreshCw,
  Rocket,
  Search,
  Server,
  Settings2,
  Shield,
  Trash2,
  X,
} from "lucide-react";
import type {
  ApprovalsView,
  DocumentStats,
  EmbeddingStatusView,
  OllamaModel,
  ProviderCatalogEntry,
  ProviderTestResult,
  ConnectionView,
  ProviderView,
  UpdateInfo,
  VoiceStatus,
} from "@glm/shared";
import type { ThemeName } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { errorMessage, inTauri } from "../lib/tauri";
import {
  IMAGE_PROVIDERS,
  IMAGE_SIZE_PRESETS,
  clampImageSize,
  imageProvider,
  isCloudProvider,
} from "../lib/images";
import { applyAppearance } from "../lib/appearance";
import { translate, type MessageKey } from "../i18n";
import { ConfirmDialog } from "./ConfirmDialog";
import { SettingsImport } from "./SettingsImport";
import { SettingsServer } from "./SettingsServer";
import { UnslothPanel } from "./UnslothPanel";

type SettingsMap = Record<string, string>;

interface DbStats {
  databaseBytes: number;
  sessions: number;
  messages: number;
  attachments: number;
  memories: number;
  dataDir: string;
}

const SECTIONS: Array<{ id: string; key: MessageKey; icon: typeof Settings2 }> = [
  { id: "general", key: "settings.section.general", icon: Settings2 },
  { id: "appearance", key: "settings.section.appearance", icon: Palette },
  { id: "providers", key: "settings.section.providers", icon: Cpu },
  { id: "voice", key: "settings.section.voice", icon: Mic },
  { id: "memory", key: "settings.section.memory", icon: Database },
  { id: "documents", key: "settings.section.documents", icon: FileText },
  { id: "images", key: "settings.section.images", icon: ImageIcon },
  { id: "server", key: "settings.section.server", icon: Server },
  { id: "import", key: "settings.section.import", icon: Import },
  { id: "privacy", key: "settings.section.privacy", icon: Shield },
  { id: "integrations", key: "settings.section.integrations", icon: Plug },
  { id: "fleet", key: "settings.section.fleet", icon: Rocket },
  { id: "connections", key: "settings.section.connections", icon: Cable },
  { id: "shortcuts", key: "settings.section.shortcuts", icon: Keyboard },
  { id: "updates", key: "settings.section.updates", icon: Download },
  { id: "about", key: "settings.section.about", icon: Info },
];

function bytes(value: number): string {
  if (value > 1_000_000) return `${(value / 1_000_000).toFixed(1)} Mo`;
  if (value > 1_000) return `${Math.round(value / 1_000)} ko`;
  return `${value} o`;
}

function Toggle({
  checked,
  onChange,
  label,
  hint,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label: string;
  hint?: string;
}) {
  return (
    <label className="setting-toggle">
      <span>
        <strong>{label}</strong>
        {hint && <span>{hint}</span>}
      </span>
      <button
        type="button"
        className={`switch ${checked ? "is-on" : ""}`}
        role="switch"
        aria-checked={checked}
        onClick={() => onChange(!checked)}
      >
        <span />
      </button>
    </label>
  );
}

function ProviderEditor({
  provider,
  catalog,
  onClose,
  onSaved,
}: {
  provider: ProviderView | null;
  catalog: ProviderCatalogEntry[];
  onClose: () => void;
  onSaved: () => Promise<void>;
}) {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const [name, setName] = useState(provider?.provider.name ?? "");
  const [protocol, setProtocol] = useState(provider?.provider.protocol ?? "openai");
  const [baseUrl, setBaseUrl] = useState(provider?.provider.baseUrl ?? "");
  const [apiKey, setApiKey] = useState("");
  const [numCtx, setNumCtx] = useState("32768");
  const [enabled, setEnabled] = useState(provider?.provider.enabled ?? true);
  const [clearKey, setClearKey] = useState(false);
  const [catalogId, setCatalogId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [testFeedback, setTestFeedback] = useState<{
    state: "ok" | "error";
    text: string;
  } | null>(null);
  const [testing, setTesting] = useState(false);

  useEffect(() => {
    if (protocol !== "ollama") return;
    let cancelled = false;
    void invoke<Record<string, string>>("get_settings")
      .then((settings) => {
        if (cancelled) return;
        const id = provider?.provider.id;
        const specific = id ? settings[`ollama.numCtx.${id}`] : undefined;
        setNumCtx(specific ?? settings["ollama.numCtx"] ?? "32768");
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [protocol, provider?.provider.id]);

  async function testDraft() {
    if (!baseUrl.trim() || testing) return;
    setTesting(true);
    setTestFeedback(null);
    try {
      const result = await invoke<ProviderTestResult>("test_provider_draft", {
        input: {
          protocol,
          baseUrl: baseUrl.trim(),
          apiKey: apiKey.trim() ? apiKey.trim() : null,
          providerId: provider?.provider.id ?? catalogId,
        },
      });
      setTestFeedback(
        result.ok
          ? {
              state: "ok",
              text: t("settings.providers.testOk", {
                latency: result.latencyMs,
                models: result.models,
              }),
            }
          : {
              state: "error",
              text: result.error ?? t("settings.providers.testError"),
            },
      );
    } catch (testError) {
      setTestFeedback({ state: "error", text: errorMessage(testError) });
    } finally {
      setTesting(false);
    }
  }

  async function submit() {
    if (!name.trim() || !baseUrl.trim() || busy) return;
    setBusy(true);
    setError(null);
    try {
      const saved = await invoke<ProviderView>("save_provider", {
        input: {
          id: provider?.provider.id ?? catalogId,
          name: name.trim(),
          protocol,
          baseUrl: baseUrl.trim(),
          enabled,
          apiKey: apiKey.trim() ? apiKey.trim() : null,
          clearKey,
        },
      });
      if (protocol === "ollama") {
        const parsed = Math.round(Number(numCtx));
        const value =
          Number.isFinite(parsed) && parsed >= 512
            ? Math.min(parsed, 262144)
            : 32768;
        await invoke("set_setting", {
          key: `ollama.numCtx.${saved.provider.id}`,
          value: String(value),
        }).catch(() => undefined);
      }
      await onSaved();
      onClose();
    } catch (saveError) {
      setError(errorMessage(saveError));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal modal--editor"
        role="dialog"
        aria-modal="true"
        aria-labelledby="provider-editor-title"
        onClick={(event) => event.stopPropagation()}
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Cpu size={18} strokeWidth={1.5} />
            </span>
            <h2 id="provider-editor-title">
              {provider ? t("settings.providers.edit") : t("settings.providers.add")}
            </h2>
          </div>
          <button type="button" className="icon-button" onClick={onClose} aria-label={t("common.close")}>
            <X size={17} />
          </button>
        </header>

        <div className="modal-body setting-editor">
          {!provider && (
            <label className="field">
              <span>{t("settings.providers.catalog")}</span>
              <select
                value=""
                onChange={(event) => {
                  const entry = catalog[Number(event.target.value)];
                  if (!entry) return;
                  setName(entry.name);
                  setProtocol(entry.protocol);
                  setBaseUrl(entry.baseUrl);
                  setCatalogId(
                    entry.protocol === "unsloth"
                      ? "unsloth-local"
                      : entry.name
                          .toLowerCase()
                          .normalize("NFD")
                          .replace(/[\u0300-\u036f]/g, "")
                          .replace(/[^a-z0-9]+/g, "-")
                          .replace(/^-+|-+$/g, ""),
                  );
                }}
              >
                <option value="">—</option>
                {catalog.map((entry, index) => (
                  <option key={entry.name} value={index}>
                    {entry.name} · {entry.baseUrl}
                  </option>
                ))}
              </select>
            </label>
          )}

          <label className="field">
            <span>{t("settings.providers.name")}</span>
            <input value={name} onChange={(event) => setName(event.target.value)} autoFocus />
          </label>

          <label className="field">
            <span>{t("settings.providers.protocol")}</span>
            <select value={protocol} onChange={(event) => setProtocol(event.target.value)}>
              <option value="openai">OpenAI-compatible</option>
              <option value="unsloth">{t("settings.providers.protocolUnsloth")}</option>
              <option value="anthropic">Anthropic</option>
              <option value="google">Google Gemini</option>
              <option value="ollama">{t("settings.providers.protocolOllama")}</option>
            </select>
          </label>

          <label className="field">
            <span>{t("settings.providers.baseUrl")}</span>
            <input
              value={baseUrl}
              placeholder="https://api.example.com/v1"
              onChange={(event) => setBaseUrl(event.target.value)}
            />
          </label>

          {protocol === "ollama" && (
            <label className="field">
              <span>{t("settings.providers.numCtx")}</span>
              <input
                type="number"
                min={512}
                max={262144}
                step={1024}
                value={numCtx}
                onChange={(event) => setNumCtx(event.target.value)}
              />
              <span className="field-hint">{t("settings.providers.numCtxHint")}</span>
            </label>
          )}

          {protocol !== "ollama" && (
            <label className="field">
              <span>{t("settings.providers.apiKey")}</span>
              <input
                type="password"
                value={apiKey}
                placeholder={provider?.keyHint ?? t("settings.providers.apiKeyHint")}
                onChange={(event) => setApiKey(event.target.value)}
                autoComplete="off"
              />
              <span className="field-hint">{t("settings.providers.apiKeyHint")}</span>
            </label>
          )}

          <div className="provider-test-row">
            <button
              type="button"
              className="cta-button"
              onClick={() => void testDraft()}
              disabled={testing || !baseUrl.trim()}
            >
              {testing && <RefreshCw size={14} className="spin" />}
              {testing
                ? t("settings.providers.testing")
                : t("settings.providers.testConnection")}
            </button>
            {testFeedback && (
              <p
                className={`provider-test-result is-${testFeedback.state}`}
                role={testFeedback.state === "error" ? "alert" : "status"}
              >
                {testFeedback.text}
              </p>
            )}
          </div>

          <Toggle
            checked={enabled}
            onChange={setEnabled}
            label={t("settings.providers.enabled")}
          />
          {provider?.hasKey && (
            <Toggle
              checked={clearKey}
              onChange={setClearKey}
              label={t("settings.providers.clearKey")}
            />
          )}

          {error && (
            <p className="setting-error" role="alert">
              {error}
            </p>
          )}
        </div>

        <div className="modal-body">
          <div className="modal-actions">
            <button type="button" className="cta-button" onClick={onClose}>
              {t("common.cancel")}
            </button>
            <button
              type="button"
              className="cta-button cta-primary"
              onClick={() => void submit()}
              disabled={!name.trim() || !baseUrl.trim() || busy}
            >
              {t("common.save")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

export function SettingsView() {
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

  const selectedModel = useChatStore((state) => state.selectedModel);
  const selectedProviderId = useChatStore((state) => state.selectedProviderId);
  const refreshProviders = useChatStore((state) => state.refreshProviders);

  const [settings, setSettings] = useState<SettingsMap>({});
  const [stats, setStats] = useState<DbStats | null>(null);
  const [documentStats, setDocumentStats] = useState<DocumentStats | null>(null);
  const [embeddingStatus, setEmbeddingStatus] =
    useState<EmbeddingStatusView | null>(null);
  const [embeddingTesting, setEmbeddingTesting] = useState(false);
  const [embeddingMessage, setEmbeddingMessage] = useState<{
    state: "ok" | "error";
    text: string;
  } | null>(null);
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

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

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
    const [settingsResult, statsResult, providersResult, catalogResult, voiceResult, mcpResult, skillsResult] =
      results;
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
    const listener = listen<{ downloaded: number; total: number }>(
      "update://progress",
      (event) => setUpdateProgress(event.payload),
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
        })
        .catch((error) => setNotice(errorMessage(error)));
    },
    [settings, setPreferences],
  );

  const get = (key: string, fallback = "") => settings[key] ?? fallback;
  const imageProviderId = imageProvider(get("images.provider", "comfyui")).id;
  const embedProvider = get("documents.embedProvider", "ollama");
  const embedModelDefault =
    embedProvider === "unsloth"
      ? "sentence-transformers:unsloth/bge-small-en-v1.5"
      : embedProvider === "openai"
        ? "text-embedding-3-small"
        : "nomic-embed-text";
  const embedBaseDefault =
    embedProvider === "unsloth"
      ? "http://127.0.0.1:8888/v1"
      : embedProvider === "openai"
        ? "https://api.openai.com/v1"
        : "http://127.0.0.1:11434";

  useEffect(() => {
    if (section !== "documents" || !inTauri()) return;
    void invoke<EmbeddingStatusView>("documents_embedding_status")
      .then(setEmbeddingStatus)
      .catch(() => setEmbeddingStatus(null));
  }, [
    section,
    settings["documents.embedProvider"],
    settings["documents.embedModel"],
    settings["documents.embedProviderId"],
    settings["documents.embedBaseUrl"],
  ]);

  async function testEmbeddings() {
    if (embeddingTesting) return;
    setEmbeddingTesting(true);
    setEmbeddingMessage(null);
    try {
      const dimension = await invoke<number>("documents_probe_embedding");
      setEmbeddingMessage({
        state: "ok",
        text: t("settings.documents.testEmbeddingOk", { dim: dimension }),
      });
    } catch (error) {
      setEmbeddingMessage({
        state: "error",
        text: t("settings.documents.testEmbeddingError", {
          error: errorMessage(error),
        }),
      });
    } finally {
      setEmbeddingTesting(false);
    }
  }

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
    if (!info?.package || !info.sums || installingUpdate) return;
    setInstallingUpdate(true);
    setUpdateError(null);
    setFallbackCommand(null);
    setUpdateInstalled(false);
    try {
      const path = await invoke<string>("download_update", {
        url: info.package.url,
        name: info.package.name,
        sumsUrl: info.sums.url,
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
        setUpdateError(
          result.output.trim() || t("settings.updates.failed"),
        );
      }
    } catch (error) {
      setUpdateError(errorMessage(error));
    } finally {
      setInstallingUpdate(false);
      setUpdateProgress(null);
    }
  }

  const visibleSections = useMemo(() => {
    const needle = search.trim().toLowerCase();
    if (!needle) return SECTIONS;
    return SECTIONS.filter((entry) =>
      t(entry.key).toLowerCase().includes(needle),
    );
  }, [search, locale, t]);

  async function testProvider(provider: ProviderView) {
    setTesting((current) => ({ ...current, [provider.provider.id]: t("settings.providers.testing") }));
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
          : result.error ?? t("settings.providers.testError"),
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

  return (
    <div className="settings-view">
      <aside className="settings-nav">
        <div className="settings-nav-head">
          <h2>{t("settings.title")}</h2>
          <div className="settings-search">
            <Search size={14} strokeWidth={1.5} />
            <input
              ref={searchRef}
              value={search}
              placeholder={t("settings.search")}
              onChange={(event) => setSearch(event.target.value)}
            />
          </div>
        </div>
        <nav>
          {visibleSections.map((entry) => {
            const Icon = entry.icon;
            return (
              <button
                key={entry.id}
                type="button"
                className={`settings-nav-item ${section === entry.id ? "is-active" : ""}`}
                onClick={() => setSection(entry.id)}
              >
                <Icon size={16} strokeWidth={1.5} />
                {t(entry.key)}
              </button>
            );
          })}
        </nav>
      </aside>

      <section className="settings-content">
        {notice && (
          <div className="settings-notice" role="status">
            <span>{notice}</span>
            <button type="button" className="text-button" onClick={() => setNotice(null)}>
              {t("common.dismiss")}
            </button>
          </div>
        )}

        {section === "general" && (
          <>
            <h3>{t("settings.section.general")}</h3>
            <div className="setting-row">
              <div>
                <strong>{t("settings.general.language")}</strong>
                <p>{t("settings.general.languageHint")}</p>
              </div>
              <div className="segmented">
                <button
                  type="button"
                  className={locale === "fr" ? "is-active" : ""}
                  onClick={() => setLocale("fr")}
                >
                  Français
                </button>
                <button
                  type="button"
                  className={locale === "en" ? "is-active" : ""}
                  onClick={() => setLocale("en")}
                >
                  English
                </button>
              </div>
            </div>
            <Toggle
              checked={get("general.enterToSend", "true") !== "false"}
              onChange={(value) => update("general.enterToSend", value ? "true" : "false")}
              label={t("settings.general.enterToSend")}
              hint={t("settings.general.enterToSendHint")}
            />
            <div className="settings-subsection">
              <h4>{t("settings.general.budgetTitle")}</h4>
              <p className="settings-footnote">{t("settings.general.budgetHint")}</p>
              <div className="budget-fields">
                {(
                  [
                    ["chat", "settings.general.budgetChat", "10"],
                    ["research", "settings.general.budgetResearch", "30"],
                    ["code", "settings.general.budgetCode", "50"],
                  ] as const
                ).map(([mode, key, fallback]) => (
                  <label className="field" key={mode}>
                    <span>{t(key)}</span>
                    <input
                      type="number"
                      min={1}
                      max={200}
                      value={get(`agent.budget.${mode}`, fallback)}
                      onChange={(event) => {
                        const parsed = Number.parseInt(event.target.value, 10);
                        if (Number.isFinite(parsed)) {
                          update(
                            `agent.budget.${mode}`,
                            String(Math.min(200, Math.max(1, parsed))),
                          );
                        }
                      }}
                    />
                  </label>
                ))}
              </div>
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.general.reset")}</strong>
                <p>{t("settings.general.resetHint")}</p>
              </div>
              <button type="button" className="cta-button" onClick={() => setResetOpen(true)}>
                {t("settings.general.reset")}
              </button>
            </div>
            <p className="settings-footnote">{t("settings.general.confirmations")}</p>
          </>
        )}

        {section === "appearance" && (
          <>
            <h3>{t("settings.section.appearance")}</h3>
            <div className="setting-row">
              <div>
                <strong>{t("settings.appearance.theme")}</strong>
              </div>
              <div className="segmented">
                {(["dark", "light", "oled"] as ThemeName[]).map((value) => (
                  <button
                    key={value}
                    type="button"
                    className={theme === value ? "is-active" : ""}
                    onClick={() => setTheme(value)}
                  >
                    {value === "dark" ? "Sombre" : value === "light" ? "Clair" : "OLED"}
                  </button>
                ))}
              </div>
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.appearance.fontScale")}</strong>
              </div>
              <select
                value={get("appearance.fontScale", "100")}
                onChange={(event) => {
                  update("appearance.fontScale", event.target.value);
                  applyAppearance({ ...settings, "appearance.fontScale": event.target.value });
                }}
              >
                {[90, 100, 110, 120].map((value) => (
                  <option key={value} value={value}>
                    {value} %
                  </option>
                ))}
              </select>
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.appearance.density")}</strong>
              </div>
              <select
                value={get("appearance.density", "comfortable")}
                onChange={(event) => update("appearance.density", event.target.value)}
              >
                <option value="comfortable">{t("settings.appearance.comfortable")}</option>
                <option value="compact">{t("settings.appearance.compact")}</option>
              </select>
            </div>
            <Toggle
              checked={get("appearance.grain", "false") === "true"}
              onChange={(value) => update("appearance.grain", value ? "true" : "false")}
              label={t("settings.appearance.grain")}
            />
            <Toggle
              checked={get("appearance.animations", "true") !== "false"}
              onChange={(value) => update("appearance.animations", value ? "true" : "false")}
              label={t("settings.appearance.animations")}
            />
          </>
        )}

        {section === "providers" && (
          <>
            <h3>{t("settings.section.providers")}</h3>
            <Toggle
              checked={get("providers.cloudEnabled", "true") !== "false"}
              onChange={(value) => update("providers.cloudEnabled", value ? "true" : "false")}
              label={t("settings.providers.cloudEnabled")}
              hint={t("settings.providers.cloudHint")}
            />
            <div className="setting-row">
              <div>
                <strong>{t("settings.providers.budget")}</strong>
                <p>{t("settings.providers.budgetHint")}</p>
              </div>
              <input
                className="setting-number"
                type="number"
                min={0}
                step={1}
                value={get("providers.budgetDaily", "5")}
                onChange={(event) => update("providers.budgetDaily", event.target.value)}
              />
            </div>

            <div className="settings-provider-head">
              <h4>{t("settings.providers.configured")}</h4>
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => setEditor("new")}
              >
                {t("settings.providers.add")}
              </button>
            </div>

            <div className="provider-list">
              {providers.map((entry) => (
                <article className="provider-card" key={entry.provider.id}>
                  <header>
                    <div>
                      <strong>{entry.provider.name}</strong>
                      <span className="provider-meta">
                        {entry.provider.protocol} · {entry.provider.baseUrl}
                      </span>
                    </div>
                    <span className={`model-badge ${entry.local ? "is-local" : "is-cloud"}`}>
                      {entry.local ? t("settings.providers.local") : t("settings.providers.cloud")}
                    </span>
                  </header>
                  <div className="provider-flags">
                    <span className={entry.provider.enabled ? "is-on" : ""}>
                      {entry.provider.enabled ? t("settings.providers.enabled") : t("settings.providers.disabled")}
                    </span>
                    <span>
                      {entry.provider.protocol === "ollama"
                        ? t("settings.providers.noKey")
                        : entry.hasKey
                          ? t("settings.providers.keyStored", { hint: entry.keyHint ?? "" })
                          : t("settings.providers.noKey")}
                    </span>
                  </div>
                  {testing[entry.provider.id] && (
                    <p className="provider-test">{testing[entry.provider.id]}</p>
                  )}
                  {models[entry.provider.id] && (
                    <p className="provider-test">
                      {t("settings.providers.modelsCount", { count: models[entry.provider.id].length })}
                      {models[entry.provider.id].length > 0 &&
                        ` — ${models[entry.provider.id]
                          .slice(0, 4)
                          .map((model) => model.name)
                          .join(", ")}`}
                    </p>
                  )}
                  <footer className="provider-actions">
                    <button type="button" className="text-button" onClick={() => void testProvider(entry)}>
                      {t("settings.providers.test")}
                    </button>
                    <button type="button" className="text-button" onClick={() => void loadModels(entry)}>
                      {t("settings.providers.models")}
                    </button>
                    <button type="button" className="text-button" onClick={() => void toggleProvider(entry)}>
                      {entry.provider.enabled
                        ? t("settings.providers.disable")
                        : t("settings.providers.enable")}
                    </button>
                    <span className="run-actions-spacer" />
                    <button type="button" className="text-button" onClick={() => setEditor(entry)}>
                      {t("settings.providers.edit")}
                    </button>
                    {!entry.provider.isBuiltin && (
                      <button
                        type="button"
                        className="text-button run-delete"
                        onClick={() => setPendingDelete(entry)}
                      >
                        {t("settings.providers.delete")}
                      </button>
                    )}
                  </footer>
                </article>
              ))}
            </div>

            <h4 className="settings-subtitle">{t("settings.providers.defaults")}</h4>
            {(["chat", "code", "vision"] as const).map((usage) => {
              const raw = get(`models.default.${usage}`, "");
              let label = t("settings.providers.none");
              try {
                const parsed = JSON.parse(raw) as { providerId?: string; model?: string };
                if (parsed.providerId && parsed.model) label = `${parsed.providerId} / ${parsed.model}`;
              } catch {
                // ignore
              }
              return (
                <div className="setting-row" key={usage}>
                  <div>
                    <strong>{t(`settings.providers.default.${usage}` as MessageKey)}</strong>
                    <p className="settings-mono">{label}</p>
                  </div>
                  <button
                    type="button"
                    className="cta-button"
                    disabled={!selectedModel}
                    onClick={() =>
                      update(
                        `models.default.${usage}`,
                        JSON.stringify({
                          providerId: selectedProviderId,
                          model: selectedModel,
                        }),
                      )
                    }
                  >
                    {t("settings.providers.useCurrent")}
                  </button>
                </div>
              );
            })}
          </>
        )}

        {section === "voice" && (
          <>
            <h3>{t("settings.section.voice")}</h3>
            <div className="voice-status">
              <span className={voice?.sttReady ? "is-on" : ""}>
                STT : {voice?.sttReady ? voice.stt?.split("/").pop() : t("settings.voice.notReady")}
              </span>
              <span className={voice?.ttsReady ? "is-on" : ""}>
                TTS : {voice?.ttsReady ? voice.tts?.split("/").pop() : t("settings.voice.notReady")}
              </span>
            </div>
            <label className="field">
              <span>{t("settings.voice.engine")}</span>
              <select
                value={get("voice.sttProvider", "auto")}
                onChange={(event) => update("voice.sttProvider", event.target.value)}
              >
                <option value="auto">{t("settings.voice.engineAuto")}</option>
                <option value="superwhisper">
                  {t("settings.voice.engineSuperwhisper")}
                </option>
                <option value="whisper">{t("settings.voice.engineWhisper")}</option>
                <option value="custom">{t("settings.voice.engineCustom")}</option>
              </select>
              <span className="field-hint">{t("settings.voice.superwhisperHint")}</span>
            </label>
            {get("voice.sttProvider", "auto") !== "superwhisper" && (
              <label className="field">
                <span>{t("settings.voice.whisperModel")}</span>
                <input
                  value={get("voice.whisperModel", "")}
                  placeholder="/chemin/ggml-base.bin"
                  onChange={(event) => update("voice.whisperModel", event.target.value)}
                />
              </label>
            )}
            {get("voice.sttProvider", "auto") === "auto" ||
            get("voice.sttProvider", "auto") === "custom" ? (
              <label className="field">
                <span>{t("settings.voice.sttCommand")}</span>
                <input
                  value={get("voice.sttCommand", "")}
                  placeholder="mon-outil {input}"
                  onChange={(event) => update("voice.sttCommand", event.target.value)}
                />
              </label>
            ) : null}
            <label className="field">
              <span>{t("settings.voice.piperVoice")}</span>
              <input
                value={get("voice.piperVoice", "")}
                placeholder="/chemin/voix.onnx"
                onChange={(event) => update("voice.piperVoice", event.target.value)}
              />
            </label>

            <div className="field field-range">
              <div className="field-range-head">
                <span>{t("settings.voice.vadSensitivity")}</span>
                <strong>
                  {Math.round(
                    Number(get("voice.vadSensitivity", "0.5")) * 100,
                  )}{" "}
                  %
                </strong>
              </div>
              <input
                type="range"
                min={0}
                max={1}
                step={0.05}
                value={get("voice.vadSensitivity", "0.5")}
                onChange={(event) =>
                  update("voice.vadSensitivity", event.target.value)
                }
              />
              <span className="field-hint">{t("settings.voice.vadHint")}</span>
            </div>

            <div className="field field-range">
              <div className="field-range-head">
                <span>{t("settings.voice.silence")}</span>
                <strong>{get("voice.silenceMs", "700")} ms</strong>
              </div>
              <input
                type="range"
                min={300}
                max={2000}
                step={50}
                value={get("voice.silenceMs", "700")}
                onChange={(event) =>
                  update("voice.silenceMs", event.target.value)
                }
              />
              <span className="field-hint">
                {t("settings.voice.silenceHint")}
              </span>
            </div>

            <div className="field field-range">
              <div className="field-range-head">
                <span>{t("settings.voice.speed")}</span>
                <strong>{Number(get("voice.lengthScale", "1")).toFixed(2)}×</strong>
              </div>
              <input
                type="range"
                min={0.5}
                max={2}
                step={0.05}
                value={get("voice.lengthScale", "1")}
                onChange={(event) =>
                  update("voice.lengthScale", event.target.value)
                }
              />
              <span className="field-hint">{t("settings.voice.speedHint")}</span>
            </div>

            <div className="field field-range">
              <div className="field-range-head">
                <span>{t("settings.voice.volume")}</span>
                <strong>{Number(get("voice.volume", "1")).toFixed(2)}</strong>
              </div>
              <input
                type="range"
                min={0.1}
                max={2}
                step={0.05}
                value={get("voice.volume", "1")}
                onChange={(event) => update("voice.volume", event.target.value)}
              />
              <span className="field-hint">{t("settings.voice.volumeHint")}</span>
            </div>

            <Toggle
              checked={get("voice.bargeIn", "true") !== "false"}
              onChange={(value) => update("voice.bargeIn", value ? "true" : "false")}
              label={t("settings.voice.bargeIn")}
            />
            <Toggle
              checked={get("voice.autoRead", "false") === "true"}
              onChange={(value) => update("voice.autoRead", value ? "true" : "false")}
              label={t("settings.voice.autoRead")}
            />
            <Toggle
              checked={get("voice.conversationAutostart", "false") === "true"}
              onChange={(value) =>
                update("voice.conversationAutostart", value ? "true" : "false")
              }
              label={t("settings.voice.conversationAutostart")}
            />
            <p className="settings-footnote">
              {t("settings.voice.conversationHint")}
            </p>
            <button
              type="button"
              className="cta-button"
              onClick={() => setView("conversation")}
            >
              {t("settings.voice.openConversation")}
            </button>
            <button
              type="button"
              className="cta-button"
              disabled={!voice?.sttReady}
              onClick={async () => {
                try {
                  setNotice(t("settings.voice.listening"));
                  const text = await invoke<string>("dictate", { seconds: 5 });
                  setNotice(
                    text.trim()
                      ? t("settings.voice.result", { text })
                      : t("settings.voice.noSpeech"),
                  );
                } catch (error) {
                  setNotice(errorMessage(error));
                }
              }}
            >
              {t("settings.voice.test")}
            </button>
            <button
              type="button"
              className="cta-button"
              style={{ marginLeft: "var(--space-2)" }}
              disabled={!voice?.ttsReady}
              onClick={async () => {
                try {
                  await invoke("speak", {
                    text: t("settings.voice.ttsSample"),
                  });
                  setNotice(t("settings.voice.ttsPlayed"));
                } catch (error) {
                  setNotice(errorMessage(error));
                }
              }}
            >
              {t("settings.voice.ttsTest")}
            </button>
            <p className="settings-footnote">{t("settings.voice.hint")}</p>
          </>
        )}

        {section === "memory" && (
          <>
            <h3>{t("settings.section.memory")}</h3>
            <div className="stats-grid">
              <div><span>{t("settings.memory.db")}</span><strong>{stats ? bytes(stats.databaseBytes) : "—"}</strong></div>
              <div><span>{t("settings.memory.sessions")}</span><strong>{stats?.sessions ?? "—"}</strong></div>
              <div><span>{t("settings.memory.messages")}</span><strong>{stats?.messages ?? "—"}</strong></div>
              <div><span>{t("settings.memory.attachments")}</span><strong>{stats?.attachments ?? "—"}</strong></div>
              <div><span>{t("settings.memory.memories")}</span><strong>{stats?.memories ?? "—"}</strong></div>
            </div>
            <Toggle
              checked={get("memory.autoExtract", "true") !== "false"}
              onChange={(value) =>
                update("memory.autoExtract", value ? "true" : "false")
              }
              label={t("settings.memory.auto")}
              hint={t("settings.memory.autoHint")}
            />
            <Toggle
              checked={get("memory.inject", "true") !== "false"}
              onChange={(value) =>
                update("memory.inject", value ? "true" : "false")
              }
              label={t("settings.memory.inject")}
              hint={t("settings.memory.injectHint")}
            />
            <div className="setting-row">
              <div>
                <strong>{t("settings.memory.agentManage")}</strong>
                <p>{t("settings.memory.agentManageHint")}</p>
              </div>
              <button type="button" className="cta-button" onClick={() => setMemoryOpen(true)}>
                {t("settings.memory.agentOpen")}
              </button>
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.memory.dotsManage")}</strong>
                <p>{t("settings.memory.dotsManageHint")}</p>
              </div>
              <button type="button" className="cta-button" onClick={() => setDotsMemoryOpen(true)}>
                {t("settings.memory.openDots")}
              </button>
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.memory.export")}</strong>
                <p>{t("settings.memory.exportHint")}</p>
              </div>
              <button type="button" className="cta-button" onClick={() => void exportData()}>
                {t("settings.memory.export")}
              </button>
            </div>
            <div className="settings-subsection">
              <h4>{t("settings.memory.agentTitle")}</h4>
              <p className="settings-footnote">{t("settings.memory.agentHint")}</p>
              <div className="setting-row">
                <div>
                  <strong>{t("settings.memory.agentManage")}</strong>
                  <p>{t("settings.memory.agentManageHint")}</p>
                </div>
                <button
                  type="button"
                  className="cta-button"
                  onClick={() => setMemoryOpen(true)}
                >
                  {t("settings.memory.agentOpen")}
                </button>
              </div>
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.memory.purge")}</strong>
                <p>{t("settings.memory.purgeHint")}</p>
              </div>
              <button type="button" className="cta-button cta-danger" onClick={() => setPurgeOpen(true)}>
                {t("settings.memory.purge")}
              </button>
            </div>
            <p className="settings-mono">{stats?.dataDir}</p>
          </>
        )}

        {section === "documents" && (
          <>
            <h3>{t("settings.section.documents")}</h3>
            <p className="settings-footnote">{t("settings.documents.providerHint")}</p>
            <div className="setting-row">
              <div>
                <strong>{t("settings.documents.provider")}</strong>
                <p>{t("settings.documents.providerHint")}</p>
              </div>
              <select
                value={embedProvider}
                onChange={(event) => update("documents.embedProvider", event.target.value)}
              >
                <option value="unsloth">
                  {t("settings.documents.providerUnsloth")}
                </option>
                <option value="ollama">Ollama (local)</option>
                <option value="openai">OpenAI-compatible</option>
                <option value="local">{t("settings.documents.local")}</option>
              </select>
            </div>
            {embedProvider !== "local" && (
              <div className="setting-row">
                <div>
                  <strong>{t("settings.documents.model")}</strong>
                  <p>{t("settings.documents.modelHint")}</p>
                </div>
                <input
                  type="text"
                  value={get("documents.embedModel", embedModelDefault)}
                  placeholder={embedModelDefault}
                  onChange={(event) => update("documents.embedModel", event.target.value)}
                />
              </div>
            )}
            {(embedProvider === "openai" || embedProvider === "unsloth") && (
              <div className="setting-row">
                <div>
                  <strong>{t("settings.documents.providerId")}</strong>
                  <p>{t("settings.documents.providerIdHint")}</p>
                </div>
                <select
                  value={get("documents.embedProviderId", "")}
                  onChange={(event) =>
                    update("documents.embedProviderId", event.target.value)
                  }
                >
                  <option value="">—</option>
                  {providers
                    .filter((entry) =>
                      embedProvider === "unsloth"
                        ? entry.provider.protocol === "unsloth"
                        : entry.provider.protocol !== "ollama" &&
                          entry.provider.protocol !== "unsloth",
                    )
                    .map((entry) => (
                      <option key={entry.provider.id} value={entry.provider.id}>
                        {entry.provider.name}
                      </option>
                    ))}
                </select>
              </div>
            )}
            {embedProvider !== "local" && (
              <div className="setting-row">
                <div>
                  <strong>{t("settings.documents.baseUrl")}</strong>
                  <p>{t("settings.documents.baseUrlHint")}</p>
                </div>
                <input
                  type="text"
                  value={get("documents.embedBaseUrl", "")}
                  placeholder={embedBaseDefault}
                  onChange={(event) =>
                    update("documents.embedBaseUrl", event.target.value)
                  }
                />
              </div>
            )}
            <div className="setting-row">
              <div>
                <strong>{t("settings.documents.embeddingStatus")}</strong>
                <p>
                  {embeddingStatus
                    ? embeddingStatus.ready
                      ? t("settings.documents.embeddingReady", {
                          model: embeddingStatus.model,
                          dim: embeddingStatus.dimensions ?? "—",
                        })
                      : t("settings.documents.embeddingMissing", {
                          error:
                            embeddingStatus.error ??
                            t("settings.documents.embeddingUnknown"),
                        })
                    : t("documents.loading")}
                </p>
                {embeddingMessage && (
                  <p
                    className={`provider-test-result is-${embeddingMessage.state}`}
                    role={embeddingMessage.state === "error" ? "alert" : "status"}
                  >
                    {embeddingMessage.text}
                  </p>
                )}
              </div>
              <button
                type="button"
                className="cta-button"
                onClick={() => void testEmbeddings()}
                disabled={embeddingTesting || embedProvider === "local"}
              >
                {embeddingTesting
                  ? t("settings.documents.testingEmbedding")
                  : t("settings.documents.testEmbedding")}
              </button>
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.documents.topK")}</strong>
                <p>{t("settings.documents.topKHint")}</p>
              </div>
              <input
                type="number"
                min={1}
                max={50}
                value={get("documents.topK", "8")}
                onChange={(event) => update("documents.topK", event.target.value)}
              />
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.documents.quota")}</strong>
                <p>{t("settings.documents.quotaHint")}</p>
              </div>
              <input
                type="number"
                min={16}
                max={8192}
                value={get("documents.quotaMb", "512")}
                onChange={(event) =>
                  update("documents.quotaMb", event.target.value)
                }
              />
            </div>
            <Toggle
              checked={get("documents.inject", "false") === "true"}
              onChange={(value) =>
                update("documents.inject", value ? "true" : "false")
              }
              label={t("documents.inject")}
              hint={t("documents.injectHint")}
            />
            <div className="setting-row">
              <div>
                <strong>{t("documents.title")}</strong>
                <p>
                  {documentStats
                    ? t("settings.documents.stats", {
                        documents: documentStats.documents,
                        chunks: documentStats.chunks,
                        size: bytes(documentStats.corpusBytes),
                      })
                    : t("documents.empty")}
                </p>
              </div>
              <button
                type="button"
                className="cta-button"
                onClick={() => setView("documents")}
              >
                {t("settings.documents.openView")}
              </button>
            </div>
          </>
        )}

        {section === "images" && (
          <>
            <h3>{t("settings.section.images")}</h3>
            <p className="settings-footnote">{t("settings.images.intro")}</p>
            <div className="setting-row">
              <div>
                <strong>{t("settings.images.provider")}</strong>
                <p>{t("settings.images.providerHint")}</p>
              </div>
              <select
                value={imageProviderId}
                onChange={(event) => {
                  const id = imageProvider(event.target.value).id;
                  update("images.provider", id);
                  // Vide = URL du provider sélectionné, sinon défaut backend.
                  update("images.baseUrl", "");
                  update("images.model", imageProvider(id).model);
                  update(
                    "images.cloudEnabled",
                    isCloudProvider(id) ? get("images.cloudEnabled", "false") : "false",
                  );
                }}
              >
                {IMAGE_PROVIDERS.map((provider) => (
                  <option key={provider.id} value={provider.id}>
                    {t(`images.provider.${provider.id}` as MessageKey)}
                  </option>
                ))}
              </select>
            </div>
            {isCloudProvider(imageProviderId) && (
              <>
                <Toggle
                  checked={get("images.cloudEnabled", "false") === "true"}
                  onChange={(value) =>
                    update("images.cloudEnabled", value ? "true" : "false")
                  }
                  label={t("settings.images.cloud")}
                  hint={t("settings.images.cloudHint")}
                />
                <div className="setting-row">
                  <div>
                    <strong>{t("settings.images.providerId")}</strong>
                    <p>{t("settings.images.providerIdHint")}</p>
                  </div>
                  <select
                    value={get("images.providerId", "")}
                    onChange={(event) =>
                      update("images.providerId", event.target.value)
                    }
                  >
                    <option value="">—</option>
                    {providers
                      .filter(
                        (entry) =>
                          entry.provider.protocol ===
                          (imageProviderId === "gemini" ? "google" : "openai"),
                      )
                      .map((entry) => (
                        <option key={entry.provider.id} value={entry.provider.id}>
                          {entry.provider.name}
                        </option>
                      ))}
                  </select>
                </div>
              </>
            )}
            <div className="setting-row">
              <div>
                <strong>{t("settings.images.baseUrl")}</strong>
                <p>{t("settings.images.baseUrlHint")}</p>
              </div>
              <input
                type="text"
                value={get("images.baseUrl", imageProvider(imageProviderId).baseUrl)}
                placeholder={imageProvider(imageProviderId).baseUrl}
                onChange={(event) => update("images.baseUrl", event.target.value)}
              />
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.images.model")}</strong>
                <p>{t("settings.images.modelHint")}</p>
              </div>
              <input
                type="text"
                value={get("images.model", imageProvider(imageProviderId).model)}
                placeholder={imageProvider(imageProviderId).model}
                onChange={(event) => update("images.model", event.target.value)}
              />
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.images.size")}</strong>
                <p>{t("settings.images.sizeHint")}</p>
              </div>
              <div className="settings-inline-fields">
                <select
                  value={String(clampImageSize(Number(get("images.width", "1024"))))}
                  onChange={(event) =>
                    update("images.width", event.target.value)
                  }
                >
                  {IMAGE_SIZE_PRESETS.map((value) => (
                    <option key={value} value={String(value)}>
                      {value}
                    </option>
                  ))}
                </select>
                <span>×</span>
                <select
                  value={String(clampImageSize(Number(get("images.height", "1024"))))}
                  onChange={(event) =>
                    update("images.height", event.target.value)
                  }
                >
                  {IMAGE_SIZE_PRESETS.map((value) => (
                    <option key={value} value={String(value)}>
                      {value}
                    </option>
                  ))}
                </select>
              </div>
            </div>
            {!isCloudProvider(imageProviderId) && (
              <>
                <div className="setting-row">
                  <div>
                    <strong>{t("settings.images.steps")}</strong>
                    <p>{t("settings.images.stepsHint")}</p>
                  </div>
                  <input
                    type="number"
                    min={1}
                    max={80}
                    value={get("images.steps", "25")}
                    onChange={(event) =>
                      update("images.steps", event.target.value)
                    }
                  />
                </div>
                <div className="setting-row">
                  <div>
                    <strong>{t("settings.images.negative")}</strong>
                    <p>{t("settings.images.negativeHint")}</p>
                  </div>
                  <input
                    type="text"
                    value={get("images.negativePrompt", "")}
                    onChange={(event) =>
                      update("images.negativePrompt", event.target.value)
                    }
                  />
                </div>
              </>
            )}
            <div className="setting-row">
              <div>
                <strong>{t("settings.images.timeout")}</strong>
                <p>{t("settings.images.timeoutHint")}</p>
              </div>
              <input
                type="number"
                min={5}
                max={600}
                value={get("images.timeoutSec", "180")}
                onChange={(event) =>
                  update("images.timeoutSec", event.target.value)
                }
              />
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("images.title")}</strong>
                <p>{t("images.emptyHint")}</p>
              </div>
              <button
                type="button"
                className="cta-button"
                onClick={() => setView("images")}
              >
                {t("settings.images.openGallery")}
              </button>
            </div>
            <h4 className="settings-subtitle">
              {t("settings.images.visionTitle")}
            </h4>
            <p className="settings-footnote">
              {t("settings.images.visionProviderHint")}
            </p>
            <div className="setting-row">
              <div>
                <strong>{t("settings.images.visionProvider")}</strong>
                <p>{t("settings.images.visionProviderHint")}</p>
              </div>
              <select
                value={get("vision.provider", "")}
                onChange={(event) =>
                  update("vision.provider", event.target.value)
                }
              >
                <option value="">—</option>
                {providers.map((entry) => (
                  <option key={entry.provider.id} value={entry.provider.id}>
                    {entry.provider.name}
                  </option>
                ))}
              </select>
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.images.visionModel")}</strong>
                <p>{t("settings.images.visionModelHint")}</p>
              </div>
              <input
                type="text"
                value={get("vision.model", "")}
                placeholder="qwen2.5-vl:7b"
                onChange={(event) => update("vision.model", event.target.value)}
              />
            </div>
          </>
        )}

        {section === "server" && <SettingsServer onNotice={setNotice} />}

        {section === "import" && <SettingsImport onNotice={setNotice} />}

        {section === "privacy" && (
          <>
            <h3>{t("settings.section.privacy")}</h3>
            <p className="settings-footnote">{t("settings.privacy.intro")}</p>
            <Toggle
              checked={get("providers.cloudEnabled", "true") !== "false"}
              onChange={(value) => update("providers.cloudEnabled", value ? "true" : "false")}
              label={t("settings.privacy.cloud")}
              hint={t("settings.privacy.cloudHint")}
            />

            <div className="settings-subsection settings-subsection--tools">
              <h4>{t("settings.tools.title")}</h4>
              <p className="settings-footnote">{t("settings.tools.intro")}</p>
              <Toggle
                checked={get("tools.alwaysAllow", "true") !== "false"}
                onChange={(value) => {
                  update("tools.alwaysAllow", value ? "true" : "false");
                  void refreshApprovals();
                }}
                label={t("settings.tools.alwaysAllow")}
                hint={t("settings.tools.alwaysAllowHint")}
              />
              <Toggle
                checked={get("tools.trustMode", "false") === "true"}
                onChange={(value) => {
                  update("tools.trustMode", value ? "true" : "false");
                  void refreshApprovals();
                }}
                label={t("settings.tools.trust")}
                hint={t("settings.tools.trustHint")}
              />
              {get("tools.trustMode", "false") === "true" && (
                <p className="settings-warning">{t("settings.tools.trustWarning")}</p>
              )}

              <div className="setting-row">
                <div>
                  <strong>{t("settings.tools.approvals")}</strong>
                  <p>{t("settings.tools.approvalsHint")}</p>
                </div>
                <button
                  type="button"
                  className="cta-button"
                  disabled={!approvals || approvals.approvals.length === 0}
                  onClick={async () => {
                    await invoke("approvals_revoke_all").catch(() => undefined);
                    await refreshApprovals();
                    setNotice(t("settings.tools.revokedAll"));
                  }}
                >
                  <Trash2 size={13} />
                  {t("settings.tools.revokeAll")}
                </button>
              </div>
              {approvals && approvals.approvals.length > 0 ? (
                <div className="approval-list">
                  {approvals.approvals.map((entry) => (
                    <div className="approval-row" key={`${entry.scope}-${entry.toolName}`}>
                      <div>
                        <strong>{entry.toolName}</strong>
                        <span>
                          {t(
                            `settings.tools.scope.${entry.scope}` as MessageKey,
                          )}
                          {" · "}
                          {t("settings.tools.uses", {
                            count: entry.timesUsed,
                          })}
                        </span>
                        <span>
                          {entry.lastUsedAt
                            ? t("settings.tools.lastUsed", {
                                date: new Date(entry.lastUsedAt).toLocaleString(
                                  locale,
                                  { dateStyle: "short", timeStyle: "short" },
                                ),
                              })
                            : t("settings.tools.never")}
                        </span>
                      </div>
                      <button
                        type="button"
                        className="text-button"
                        onClick={async () => {
                          await invoke("approvals_revoke", {
                            tool: entry.toolName,
                          }).catch(() => undefined);
                          await refreshApprovals();
                          setNotice(t("settings.tools.revoked", { name: entry.toolName }));
                        }}
                      >
                        {t("settings.tools.revoke")}
                      </button>
                    </div>
                  ))}
                </div>
              ) : (
                <p className="settings-footnote">{t("settings.tools.empty")}</p>
              )}

              <details className="settings-advanced">
                <summary>{t("settings.tools.blacklist")}</summary>
                <p className="settings-footnote">{t("settings.tools.blacklistHint")}</p>
                {approvals?.tools.map((tool) => (
                  <label className="connection-settings-toggle" key={tool.name}>
                    <input
                      type="checkbox"
                      checked={tool.blacklisted}
                      onChange={async () => {
                        await invoke("approvals_set_blacklist", {
                          tool: tool.name,
                          blacklisted: !tool.blacklisted,
                        }).catch(() => undefined);
                        await refreshApprovals();
                      }}
                    />
                    <span>
                      <strong>{tool.name}</strong>
                      {" — "}
                      {t(`settings.tools.reason.${tool.reason}` as MessageKey)}
                    </span>
                  </label>
                ))}
              </details>
            </div>

            <div className="setting-row">
              <div>
                <strong>{t("settings.privacy.keys")}</strong>
                <p>{t("settings.privacy.keysHint")}</p>
              </div>
              <button
                type="button"
                className="cta-button"
                onClick={async () => {
                  for (const entry of providers) {
                    if (!entry.hasKey) continue;
                    await invoke("save_provider", {
                      input: {
                        id: entry.provider.id,
                        name: entry.provider.name,
                        protocol: entry.provider.protocol,
                        baseUrl: entry.provider.baseUrl,
                        enabled: entry.provider.enabled,
                        apiKey: null,
                        clearKey: true,
                      },
                    }).catch(() => undefined);
                  }
                  setNotice(t("settings.privacy.keysCleared"));
                  await refresh();
                }}
              >
                {t("settings.privacy.clearKeys")}
              </button>
            </div>
            <p className="settings-mono">{stats?.dataDir}</p>
            <p className="settings-footnote">{t("settings.privacy.local")}</p>
          </>
        )}

        {section === "integrations" && (
          <>
            <h3>{t("settings.section.integrations")}</h3>
            <label className="field">
              <span>{t("settings.integrations.searxng")}</span>
              <input
                value={get("integrations.searxngUrl", "")}
                placeholder="http://127.0.0.1:8888"
                onChange={(event) => update("integrations.searxngUrl", event.target.value)}
              />
            </label>
            {(["tavily", "brave"] as const).map((name) => (
              <div className="setting-row" key={name}>
                <div>
                  <strong>{name === "tavily" ? "Tavily API" : "Brave Search API"}</strong>
                  <p>{t("settings.integrations.keyHint")}</p>
                </div>
                <div className="integration-key">
                  <input
                    type="password"
                    value={integrationKeys[name] ?? ""}
                    placeholder="sk-…"
                    onChange={(event) =>
                      setIntegrationKeys((current) => ({ ...current, [name]: event.target.value }))
                    }
                  />
                  <button type="button" className="cta-button" onClick={() => void saveIntegrationKey(name)}>
                    {t("common.save")}
                  </button>
                  <button type="button" className="text-button" onClick={() => void clearIntegrationKey(name)}>
                    {t("settings.integrations.clear")}
                  </button>
                </div>
              </div>
            ))}
            <Toggle
              checked={get("skills.autoMatch", "true") !== "false"}
              onChange={(value) =>
                update("skills.autoMatch", value ? "true" : "false")
              }
              label={t("settings.integrations.skillsAuto")}
              hint={t("settings.integrations.skillsAutoHint")}
            />
            <Toggle
              checked={get("notifications.enabled", "false") === "true"}
              onChange={(value) => update("notifications.enabled", value ? "true" : "false")}
              label={t("settings.integrations.notifications")}
              hint={t("settings.integrations.notificationsHint")}
            />
            <div className="setting-row">
              <div>
                <strong>{t("settings.integrations.mcp")}</strong>
                <p>{t("settings.integrations.mcpHint", { count: mcpCount })}</p>
              </div>
              <button type="button" className="cta-button" onClick={() => setView("mcp")}>
                {t("settings.integrations.open")}
              </button>
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.integrations.mcpTimeout")}</strong>
                <p>{t("settings.integrations.mcpTimeoutHint")}</p>
              </div>
              <input
                className="setting-number"
                type="number"
                min={1}
                max={600}
                value={get("integrations.mcpTimeoutSec", "30")}
                onChange={(event) =>
                  update("integrations.mcpTimeoutSec", event.target.value)
                }
              />
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.integrations.skills")}</strong>
                <p>{t("settings.integrations.skillsHint", { count: skillCount })}</p>
              </div>
              <button type="button" className="cta-button" onClick={() => setView("skills")}>
                {t("settings.integrations.open")}
              </button>
            </div>
          </>
        )}

        {section === "fleet" && (
          <>
            <h3>{t("settings.section.fleet")}</h3>
            <div className="setting-row">
              <div>
                <strong>{t("settings.fleet.maxParallel")}</strong>
                <p>{t("settings.fleet.maxParallelHint")}</p>
              </div>
              <input
                className="setting-number"
                type="number"
                min={1}
                max={8}
                value={get("fleet.maxParallel", "4")}
                onChange={(event) => update("fleet.maxParallel", event.target.value)}
              />
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.fleet.testCommand")}</strong>
                <p>{t("settings.fleet.testCommandHint")}</p>
              </div>
              <input
                className="setting-input"
                value={get("fleet.testCommand", "")}
                placeholder="pnpm test"
                onChange={(event) => update("fleet.testCommand", event.target.value)}
              />
            </div>
            <div className="setting-row">
              <div>
                <strong>{t("settings.fleet.cleanup")}</strong>
                <p>{t("settings.fleet.cleanupHint")}</p>
              </div>
              <button
                type="button"
                className="cta-button cta-danger"
                onClick={async () => {
                  try {
                    const cleaned = await invoke<number>("cleanup_fleet_worktrees");
                    setNotice(t("settings.fleet.cleaned", { count: cleaned }));
                  } catch (error) {
                    setNotice(errorMessage(error));
                  }
                }}
              >
                {t("settings.fleet.cleanup")}
              </button>
            </div>
            <p className="settings-footnote">{t("settings.fleet.budgetHint")}</p>
          </>
        )}

        {section === "shortcuts" && (
          <>
            <h3>{t("settings.section.shortcuts")}</h3>
            <p className="settings-footnote">{t("settings.shortcuts.intro")}</p>
            <table className="shortcut-table">
              <tbody>
                {[
                  ["Ctrl + ,", t("settings.title")],
                  ["Ctrl + L", t("settings.shortcuts.composer")],
                  ["Entrée / Maj + Entrée", t("settings.shortcuts.enter")],
                  ["Ctrl + Shift + Entrée", t("agent.resume")],
                  ["Ctrl + `", t("terminal.title")],
                  ["Ctrl + Shift + P", t("topbar.model")],
                  ["Ctrl + B", t("nav.bots")],
                  ["Ctrl + M", t("nav.memory")],
                  ["Ctrl + Shift + M", t("nav.mcp")],
                  ["Ctrl + Shift + K", t("nav.skills")],
                  ["Ctrl + Shift + W", t("web.title")],
                  ["Ctrl + Shift + C", t("nav.connections")],
                  ["Ctrl + Shift + F", t("nav.fleet")],
                  ["Ctrl + Shift + T", t("panel.tasks")],
                  ["Ctrl + Shift + U", t("panel.preview")],
                  ["Ctrl + Shift + N", t("settings.shortcuts.newChat")],
                ].map(([keys, action]) => (
                  <tr key={keys}>
                    <td><kbd>{keys}</kbd></td>
                    <td>{action}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p className="settings-footnote">{t("settings.shortcuts.rebind")}</p>
          </>
        )}

        {section === "connections" && (
          <>
            <h3>{t("settings.section.connections")}</h3>
            <p className="settings-footnote">
              {t("settings.connections.intro")}
            </p>
            <UnslothPanel onSaved={() => void load()} />
            <div className="setting-row">
              <div>
                <strong>{t("settings.connections.open")}</strong>
              </div>
              <button
                type="button"
                className="cta-button"
                onClick={() => setView("connections")}
              >
                <Cable size={14} />
                {t("nav.connections")}
              </button>
            </div>
            <label className="field">
              <span>{t("settings.connections.interval")}</span>
              <select
                value={get("connections.interval", "120")}
                onChange={(event) =>
                  update("connections.interval", event.target.value)
                }
              >
                {[30, 60, 120, 300, 600, 900].map((value) => (
                  <option key={value} value={value}>
                    {value < 60
                      ? t("connections.seconds", { count: value })
                      : t("connections.minutes", {
                          count: Math.round(value / 60),
                        })}
                  </option>
                ))}
              </select>
              <span className="field-hint">
                {t("settings.connections.intervalHint")}
              </span>
            </label>
            <div className="connection-settings-list">
              {connections.map((connection) => (
                <div className="connection-settings-row" key={connection.id}>
                  <div>
                    <strong>
                      {t(`connections.${connection.id}.label` as MessageKey)}
                    </strong>
                    <span>
                      {t(
                        `connections.status.${connection.status}` as MessageKey,
                      )}
                    </span>
                  </div>
                  <label className="connection-settings-toggle">
                    <input
                      type="checkbox"
                      checked={connection.enabled}
                      onChange={async () => {
                        await invoke("connection_set_enabled", {
                          id: connection.id,
                          enabled: !connection.enabled,
                        }).catch(() => undefined);
                        await load();
                      }}
                    />
                    {t("connections.enabled")}
                  </label>
                  <label className="connection-settings-toggle">
                    <input
                      type="checkbox"
                      checked={connection.sendAllowed}
                      onChange={async () => {
                        await invoke("connection_set_send_allowed", {
                          id: connection.id,
                          allowed: !connection.sendAllowed,
                        }).catch(() => undefined);
                        await load();
                      }}
                    />
                    {t("connections.sendAllowed")}
                  </label>
                  <button
                    type="button"
                    className="text-button"
                    onClick={async () => {
                      await invoke("connection_purge", {
                        id: connection.id,
                      }).catch(() => undefined);
                      await load();
                    }}
                  >
                    <Trash2 size={13} />
                    {t("connections.purge")}
                  </button>
                </div>
              ))}
            </div>
          </>
        )}

        {section === "updates" && (
          <>
            <h3>{t("settings.section.updates")}</h3>
            <div className="update-card">
              <div className="update-current">
                <span>{t("settings.updates.current")}</span>
                <strong>v{appInfo?.version ?? "—"}</strong>
              </div>
              <Toggle
                checked={get("update.auto", "true") !== "false"}
                onChange={(value) =>
                  update("update.auto", value ? "true" : "false")
                }
                label={t("settings.updates.auto")}
                hint={t("settings.updates.autoHint")}
              />
              <div className="update-actions">
                <button
                  type="button"
                  className="cta-button"
                  onClick={() => void checkUpdates(true)}
                  disabled={checkingUpdate}
                >
                  <RefreshCw
                    size={14}
                    className={checkingUpdate ? "spin" : undefined}
                  />
                  {checkingUpdate
                    ? t("settings.updates.checking")
                    : t("settings.updates.check")}
                </button>
              </div>

              {updateError && (
                <p className="update-error" role="alert">
                  {updateError}
                </p>
              )}

              {updateInfo && !updateInfo.available && !updateError && (
                <p className="update-ok">
                  {t("settings.updates.upToDate", {
                    version: updateInfo.latestVersion,
                  })}
                </p>
              )}

              {updateInfo?.available && (
                <div className="update-available">
                  <strong>
                    {t("settings.updates.available", {
                      version: updateInfo.latestVersion,
                    })}
                  </strong>
                  <p className="settings-footnote">
                    {t("settings.updates.notesHint")}
                  </p>
                  {installingUpdate && updateProgress && (
                    <div className="update-progress" aria-hidden="true">
                      <span
                        style={{
                          width: `${
                            updateProgress.total > 0
                              ? Math.round(
                                  (updateProgress.downloaded /
                                    updateProgress.total) *
                                    100,
                                )
                              : 0
                          }%`,
                        }}
                      />
                    </div>
                  )}
                  {!updateInstalled ? (
                    <button
                      type="button"
                      className="cta-button cta-primary"
                      onClick={() => void downloadAndInstall()}
                      disabled={installingUpdate || !updateInfo.package}
                    >
                      <Download size={14} />
                      {installingUpdate
                        ? t("settings.updates.downloading", {
                            percent:
                              updateProgress && updateProgress.total > 0
                                ? Math.round(
                                    (updateProgress.downloaded /
                                      updateProgress.total) *
                                      100,
                                  )
                                : 0,
                          })
                        : t("settings.updates.download", {
                            version: updateInfo.latestVersion,
                          })}
                    </button>
                  ) : (
                    <button
                      type="button"
                      className="cta-button cta-primary"
                      onClick={() => void invoke("restart_app")}
                    >
                      <RefreshCw size={14} />
                      {t("settings.updates.restart")}
                    </button>
                  )}
                </div>
              )}

              {fallbackCommand && (
                <div className="update-fallback">
                  <code>{fallbackCommand}</code>
                  <button
                    type="button"
                    className="text-button"
                    onClick={async () => {
                      try {
                        await navigator.clipboard.writeText(fallbackCommand);
                        setNotice(t("settings.updates.copied"));
                      } catch {
                        // presse-papiers indisponible
                      }
                    }}
                  >
                    {t("settings.updates.copy")}
                  </button>
                </div>
              )}

              {updateInstalled && (
                <p className="update-ok">
                  {t("settings.updates.installed")}
                </p>
              )}
            </div>
          </>
        )}

        {section === "about" && (
          <>
            <h3>{t("settings.section.about")}</h3>
            <div className="stats-grid">
              <div><span>{t("settings.about.version")}</span><strong>{appInfo?.version ?? "1.1.0"}</strong></div>
              <div><span>{t("settings.about.license")}</span><strong>MIT</strong></div>
            </div>
            <p className="settings-mono">{appInfo?.dataDir ?? stats?.dataDir}</p>
            <div className="about-actions">
              <button
                type="button"
                className="cta-button"
                onClick={async () => {
                  try {
                    setDoctorOutput(await invoke<string>("run_doctor"));
                  } catch (error) {
                    setDoctorOutput(errorMessage(error));
                  }
                }}
              >
                <Activity size={14} /> glm doctor
              </button>
              <button
                type="button"
                className="cta-button"
                onClick={async () => {
                  setNotice(t("settings.about.benchmarkRunning"));
                  try {
                    setDoctorOutput(await invoke<string>("run_benchmark"));
                  } catch (error) {
                    setDoctorOutput(errorMessage(error));
                  } finally {
                    setNotice(null);
                  }
                }}
              >
                Benchmark
              </button>
            </div>
            {doctorOutput && <pre className="doctor-output">{doctorOutput}</pre>}
            <p className="settings-footnote">{t("settings.about.update")}</p>
            <p className="settings-footnote">
              <BookOpen size={12} /> README · ARCHITECTURE · PERFORMANCE
            </p>
          </>
        )}
      </section>

      {editor && (
        <ProviderEditor
          provider={editor === "new" ? null : editor}
          catalog={catalog}
          onClose={() => setEditor(null)}
          onSaved={refresh}
        />
      )}

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("settings.providers.deleteTitle")}
        message={translate(locale, "settings.providers.deleteMessage", {
          name: pendingDelete?.provider.name ?? "",
        })}
        confirmLabel={t("settings.providers.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={async () => {
          const target = pendingDelete;
          setPendingDelete(null);
          if (!target) return;
          try {
            await invoke("delete_provider", { providerId: target.provider.id });
            await refresh();
          } catch (error) {
            setNotice(errorMessage(error));
          }
        }}
      />

      <ConfirmDialog
        open={resetOpen}
        title={t("settings.general.reset")}
        message={t("settings.general.resetConfirm")}
        confirmLabel={t("settings.general.reset")}
        onCancel={() => setResetOpen(false)}
        onConfirm={() => void resetSettings()}
      />

      <ConfirmDialog
        open={purgeOpen}
        title={t("settings.memory.purge")}
        message={t("settings.memory.purgeConfirm")}
        confirmLabel={t("settings.memory.purge")}
        onCancel={() => setPurgeOpen(false)}
        onConfirm={() => {
          setPurgeOpen(false);
          void purgeAttachments();
        }}
      />
    </div>
  );
}
