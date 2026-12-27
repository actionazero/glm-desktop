import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Puzzle, RefreshCw, Trash2 } from "lucide-react";
import { useAppStore } from "../../store/app";
import { errorMessage } from "../../lib/tauri";
import {
  clearPluginStorage,
  pluginStorageKeys,
  pluginStorageTotal,
  removePluginStorageKey,
  PLUGIN_STORAGE_TOTAL_LIMIT,
} from "../../lib/pluginSandbox";
import { loadPluginViews } from "../../lib/pluginUi";
import { ConfirmDialog } from "../ConfirmDialog";
import { useSettingsContext } from "./context";

interface PluginView {
  name: string;
  version: string;
  description: string;
  source: string;
  root: string;
  installed: boolean;
  permissions: string[];
  skills: string[];
  mcpServers: string[];
  uiViews: string[];
}

export function SettingsPlugins() {
  const { t, locale } = useSettingsContext();
  const [plugins, setPlugins] = useState<PluginView[]>([]);
  const [path, setPath] = useState("plugins-optionnels/gallery");
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pendingRemove, setPendingRemove] = useState<PluginView | null>(null);
  const [storageVersion, setStorageVersion] = useState(0);

  const refreshPluginViews = useCallback(async () => {
    const views = await loadPluginViews();
    const store = useAppStore.getState();
    store.setPluginViews(views);
    store.setGalleryEnabled(views.some((view) => view.id === "images"));
  }, []);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const list = await invoke<PluginView[]>("plugins_list");
      setPlugins(Array.isArray(list) ? list : []);
      setStorageVersion((version) => version + 1);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function install() {
    if (!path.trim()) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const installed = await invoke<PluginView>("plugin_install", { path: path.trim() });
      setNotice(t("settings.plugins.installedNotice", { name: installed.name }));
      await load();
      await refreshPluginViews();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  }

  async function update() {
    if (!path.trim()) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const updated = await invoke<PluginView>("plugin_update", { path: path.trim() });
      setNotice(t("settings.plugins.updatedNotice", { name: updated.name }));
      await load();
      await refreshPluginViews();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  }

  async function remove(plugin: PluginView) {
    setPendingRemove(null);
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await invoke("plugin_remove", { name: plugin.name });
      clearPluginStorage(plugin.name);
      setStorageVersion((version) => version + 1);
      setNotice(t("settings.plugins.removedNotice", { name: plugin.name }));
      await load();
      await refreshPluginViews();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  }

  function deleteStorageKey(plugin: PluginView, key: string) {
    const removed = removePluginStorageKey(plugin.name, key);
    setStorageVersion((version) => version + 1);
    if (removed) {
      setNotice(t("settings.plugins.storageKeyDeleted", { name: plugin.name, key }));
    }
  }

  function clearStorage(plugin: PluginView) {
    const removed = clearPluginStorage(plugin.name);
    setStorageVersion((version) => version + 1);
    setNotice(
      t("settings.plugins.storageCleared", {
        name: plugin.name,
        count: removed,
      }),
    );
  }

  return (
    <>
      <div className="settings-audit-head">
        <div>
          <h3>{t("settings.section.plugins")}</h3>
          <p className="settings-footnote">{t("settings.plugins.intro")}</p>
        </div>
        <button type="button" className="cta-button" disabled={loading} onClick={() => void load()}>
          <RefreshCw size={13} />
          {t("settings.plugins.refresh")}
        </button>
      </div>

      <div className="setting-row">
        <div>
          <strong>{t("settings.plugins.pathLabel")}</strong>
          <p>{t("settings.plugins.pathHint")}</p>
        </div>
        <div className="integration-key">
          <input
            type="text"
            aria-label={t("settings.plugins.pathLabel")}
            value={path}
            placeholder="plugins-optionnels/gallery"
            onChange={(event) => setPath(event.target.value)}
          />
          <button
            type="button"
            className="cta-button cta-primary"
            disabled={busy || !path.trim()}
            onClick={() => void install()}
          >
            <Puzzle size={13} />
            {t("settings.plugins.install")}
          </button>
          <button
            type="button"
            className="cta-button"
            disabled={busy || !path.trim()}
            onClick={() => void update()}
          >
            {t("settings.plugins.update")}
          </button>
        </div>
      </div>

      {notice && (
        <p className="settings-notice" role="status">
          {notice} {t("settings.plugins.restartHint")}
        </p>
      )}
      {error && (
        <p className="settings-warning" role="alert">
          {error}
        </p>
      )}

      {loading && plugins.length === 0 ? (
        <p className="settings-footnote">{t("settings.plugins.loading")}</p>
      ) : plugins.length === 0 ? (
        <p className="settings-footnote">{t("settings.plugins.empty")}</p>
      ) : (
        <ul className="audit-journal">
          {plugins.map((plugin) => {
            const storageUsed = storageVersion >= 0 ? pluginStorageTotal(plugin.name) : 0;
            const storageKeys = storageVersion >= 0 ? pluginStorageKeys(plugin.name) : [];
            return (
              <li key={plugin.name} className="audit-entry">
                <div className="audit-entry-top">
                  <strong>{plugin.name}</strong>
                  <span className="audit-kind">
                    {plugin.version} ·{" "}
                    {plugin.installed
                      ? t("settings.plugins.installed")
                      : t("settings.plugins.example")}
                  </span>
                  {plugin.installed && (
                    <button
                      type="button"
                      className="icon-button"
                      aria-label={t("settings.plugins.remove")}
                      title={t("settings.plugins.remove")}
                      disabled={busy}
                      onClick={() => setPendingRemove(plugin)}
                    >
                      <Trash2 size={13} />
                    </button>
                  )}
                </div>
                <p className="settings-footnote">{plugin.description}</p>
                <div className="audit-entry-meta">
                  <span>
                    {t("settings.plugins.permissions")} :{" "}
                    {plugin.permissions.length > 0 ? plugin.permissions.join(", ") : "—"}
                  </span>
                  {plugin.skills.length > 0 && (
                    <span>
                      {t("settings.plugins.skills")} : {plugin.skills.join(", ")}
                    </span>
                  )}
                  {plugin.mcpServers.length > 0 && (
                    <span>
                      {t("settings.plugins.mcp")} : {plugin.mcpServers.join(", ")}
                    </span>
                  )}
                  {plugin.uiViews.length > 0 && (
                    <span>
                      {t("settings.plugins.ui")} : {plugin.uiViews.join(", ")}
                    </span>
                  )}
                </div>
                <div className="plugin-storage-row" data-testid={`plugin-storage-${plugin.name}`}>
                  <span className="settings-footnote">
                    {t("settings.plugins.storageUsage", {
                      used: storageUsed,
                      max: PLUGIN_STORAGE_TOTAL_LIMIT,
                    })}
                  </span>
                  <button
                    type="button"
                    className="cta-button"
                    disabled={busy || storageUsed === 0}
                    onClick={() => clearStorage(plugin)}
                    data-testid={`plugin-clear-storage-${plugin.name}`}
                  >
                    {t("settings.plugins.clearStorage")}
                  </button>
                </div>
                {storageKeys.length > 0 && (
                  <ul
                    className="plugin-storage-keys"
                    data-testid={`plugin-storage-keys-${plugin.name}`}
                  >
                    {storageKeys.map((entry) => (
                      <li key={entry.key}>
                        <code>{entry.key}</code>
                        <span>{t("settings.plugins.storageKeySize", { size: entry.size })}</span>
                        <button
                          type="button"
                          className="icon-button"
                          aria-label={t("settings.plugins.deleteStorageKey")}
                          title={t("settings.plugins.deleteStorageKey")}
                          onClick={() => deleteStorageKey(plugin, entry.key)}
                          data-testid={`plugin-delete-key-${plugin.name}-${entry.key}`}
                        >
                          <Trash2 size={12} />
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
                <code className="audit-detail">{plugin.root}</code>
              </li>
            );
          })}
        </ul>
      )}

      <ConfirmDialog
        open={pendingRemove !== null}
        title={t("settings.plugins.removeTitle")}
        message={t("settings.plugins.removeConfirm", { name: pendingRemove?.name ?? "" })}
        confirmLabel={t("settings.plugins.remove")}
        onConfirm={() => {
          if (pendingRemove) void remove(pendingRemove);
        }}
        onCancel={() => setPendingRemove(null)}
      />
      <p className="settings-footnote">
        {locale === "en"
          ? "UI plugin bundles are verified with the project Minisign key before loading."
          : "Les bundles UI des plugins sont vérifiés avec la clé Minisign du projet avant chargement."}
      </p>
    </>
  );
}
