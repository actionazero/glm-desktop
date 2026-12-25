import "../styles/settings.css";
import { lazy, Suspense } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Search } from "lucide-react";
import { errorMessage } from "../lib/tauri";
import { ConfirmDialog } from "./ConfirmDialog";
import { PluginSettingsSlot } from "./PluginSlot";
import { SettingsContext, useSettingsContext } from "./settings/context";
import { useSettingsState } from "./settings/useSettingsState";

const SettingsGeneral = lazy(() =>
  import("./settings/SettingsGeneral").then((module) => ({ default: module.SettingsGeneral })),
);
const SettingsAppearance = lazy(() =>
  import("./settings/SettingsAppearance").then((module) => ({
    default: module.SettingsAppearance,
  })),
);
const SettingsProviders = lazy(() =>
  import("./settings/SettingsProviders").then((module) => ({
    default: module.SettingsProviders,
  })),
);
const SettingsVoice = lazy(() =>
  import("./settings/SettingsVoice").then((module) => ({ default: module.SettingsVoice })),
);
const SettingsComputer = lazy(() =>
  import("./settings/SettingsComputer").then((module) => ({ default: module.SettingsComputer })),
);
const SettingsMemory = lazy(() =>
  import("./settings/SettingsMemory").then((module) => ({ default: module.SettingsMemory })),
);
const SettingsDocuments = lazy(() =>
  import("./settings/SettingsDocuments").then((module) => ({
    default: module.SettingsDocuments,
  })),
);
const SettingsPrivacy = lazy(() =>
  import("./settings/SettingsPrivacy").then((module) => ({ default: module.SettingsPrivacy })),
);
const SettingsAudit = lazy(() =>
  import("./settings/SettingsAudit").then((module) => ({ default: module.SettingsAudit })),
);
const SettingsIntegrations = lazy(() =>
  import("./settings/SettingsIntegrations").then((module) => ({
    default: module.SettingsIntegrations,
  })),
);
const SettingsFleet = lazy(() =>
  import("./settings/SettingsFleet").then((module) => ({ default: module.SettingsFleet })),
);
const SettingsShortcuts = lazy(() =>
  import("./settings/SettingsShortcuts").then((module) => ({
    default: module.SettingsShortcuts,
  })),
);
const SettingsConnections = lazy(() =>
  import("./settings/SettingsConnections").then((module) => ({
    default: module.SettingsConnections,
  })),
);
const SettingsUpdates = lazy(() =>
  import("./settings/SettingsUpdates").then((module) => ({ default: module.SettingsUpdates })),
);
const SettingsAbout = lazy(() =>
  import("./settings/SettingsAbout").then((module) => ({ default: module.SettingsAbout })),
);
const SettingsServer = lazy(() =>
  import("./SettingsServer").then((module) => ({ default: module.SettingsServer })),
);
const SettingsImport = lazy(() =>
  import("./SettingsImport").then((module) => ({ default: module.SettingsImport })),
);
const SettingsData = lazy(() =>
  import("./SettingsData").then((module) => ({ default: module.SettingsData })),
);
const SettingsPlugins = lazy(() =>
  import("./settings/SettingsPlugins").then((module) => ({
    default: module.SettingsPlugins,
  })),
);
const ProviderEditor = lazy(() =>
  import("./settings/ProviderEditor").then((module) => ({ default: module.ProviderEditor })),
);

function SettingsServerSection() {
  const { setNotice } = useSettingsContext();
  return <SettingsServer onNotice={setNotice} />;
}

function SettingsImportSection() {
  const { setNotice } = useSettingsContext();
  return <SettingsImport onNotice={setNotice} />;
}

function SettingsDataSection() {
  const { setNotice } = useSettingsContext();
  return <SettingsData onNotice={setNotice} />;
}

function SettingsImagesSection() {
  return <PluginSettingsSlot viewId="images" />;
}

const SECTION_COMPONENTS = {
  general: SettingsGeneral,
  appearance: SettingsAppearance,
  providers: SettingsProviders,
  voice: SettingsVoice,
  computer: SettingsComputer,
  memory: SettingsMemory,
  documents: SettingsDocuments,
  images: SettingsImagesSection,
  server: SettingsServerSection,
  import: SettingsImportSection,
  privacy: SettingsPrivacy,
  audit: SettingsAudit,
  integrations: SettingsIntegrations,
  plugins: SettingsPlugins,
  fleet: SettingsFleet,
  connections: SettingsConnections,
  shortcuts: SettingsShortcuts,
  updates: SettingsUpdates,
  data: SettingsDataSection,
  about: SettingsAbout,
} as const;

export function SettingsView() {
  const value = useSettingsState();
  const {
    section,
    setSection,
    search,
    setSearch,
    searchRef,
    visibleSections,
    notice,
    setNotice,
    editor,
    setEditor,
    catalog,
    refresh,
    pendingDelete,
    setPendingDelete,
    resetOpen,
    setResetOpen,
    purgeOpen,
    setPurgeOpen,
    resetSettings,
    purgeAttachments,
    t,
  } = value;

  const ActiveSection =
    SECTION_COMPONENTS[section as keyof typeof SECTION_COMPONENTS] ?? SettingsGeneral;

  return (
    <SettingsContext.Provider value={value}>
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

          <Suspense fallback={<p className="settings-footnote">{t("settings.loading")}</p>}>
            <ActiveSection />
          </Suspense>
        </section>

        {editor && (
          <Suspense fallback={null}>
            <ProviderEditor
              key={editor === "new" ? "new" : editor.provider.id}
              provider={editor === "new" ? null : editor}
              catalog={catalog}
              onClose={() => setEditor(null)}
              onSaved={refresh}
            />
          </Suspense>
        )}

        <ConfirmDialog
          open={pendingDelete !== null}
          title={t("settings.providers.deleteTitle")}
          message={t("settings.providers.deleteMessage", {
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
    </SettingsContext.Provider>
  );
}
