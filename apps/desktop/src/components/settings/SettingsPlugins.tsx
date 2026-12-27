import { useCallback, useEffect, useState } from "react";
import type { ChangeEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Pencil, Plus, Puzzle, RefreshCw, Trash2 } from "lucide-react";
import { useAppStore } from "../../store/app";
import { errorMessage } from "../../lib/tauri";
import {
  clearPluginStorage,
  getPluginStorageValue,
  importPluginStorage,
  parsePluginStorageFile,
  pluginStorageKeys,
  pluginStorageNamespaces,
  pluginStorageTotal,
  purgeOrphanPluginStorage,
  removePluginStorageKey,
  serializePluginStorage,
  setPluginStorageValue,
  PLUGIN_STORAGE_TOTAL_LIMIT,
  type PluginStorageWriteError,
} from "../../lib/pluginSandbox";
import { loadPluginViews } from "../../lib/pluginUi";
import { ConfirmDialog } from "../ConfirmDialog";
import type { MessageKey } from "../../i18n";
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
  const [editingKey, setEditingKey] = useState<{ plugin: string; key: string } | null>(null);
  const [editValue, setEditValue] = useState("");
  const [draftKeys, setDraftKeys] = useState<Record<string, { key: string; value: string }>>({});
  const [importModes, setImportModes] = useState<Record<string, "merge" | "replace">>({});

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

  function storageErrorText(error: PluginStorageWriteError): MessageKey {
    switch (error) {
      case "invalid-key":
        return "settings.plugins.storageError.invalidKey";
      case "value-too-large":
        return "settings.plugins.storageError.valueTooLarge";
      default:
        return "settings.plugins.storageError.quota";
    }
  }

  function startEditKey(plugin: PluginView, key: string) {
    setEditingKey({ plugin: plugin.name, key });
    setEditValue(getPluginStorageValue(plugin.name, key) ?? "");
    setError(null);
  }

  function saveStorageKey(plugin: PluginView, key: string) {
    const result = setPluginStorageValue(plugin.name, key, editValue);
    if (!result.ok) {
      setError(t(storageErrorText(result.error)));
      return;
    }
    setEditingKey(null);
    setEditValue("");
    setStorageVersion((version) => version + 1);
    setNotice(t("settings.plugins.storageKeySaved", { name: plugin.name, key }));
  }

  function updateDraft(plugin: string, patch: Partial<{ key: string; value: string }>) {
    setDraftKeys((current) => {
      const existing = current[plugin] ?? { key: "", value: "" };
      return { ...current, [plugin]: { ...existing, ...patch } };
    });
  }

  function addStorageKey(plugin: PluginView) {
    const draft = draftKeys[plugin.name] ?? { key: "", value: "" };
    const result = setPluginStorageValue(plugin.name, draft.key.trim(), draft.value);
    if (!result.ok) {
      setError(t(storageErrorText(result.error)));
      return;
    }
    setDraftKeys((current) => ({ ...current, [plugin.name]: { key: "", value: "" } }));
    setStorageVersion((version) => version + 1);
    setNotice(t("settings.plugins.storageKeyAdded", { name: plugin.name, key: draft.key.trim() }));
  }

  function purgeOrphans() {
    const counts = purgeOrphanPluginStorage(plugins.map((plugin) => plugin.name));
    setStorageVersion((version) => version + 1);
    setNotice(
      t("settings.plugins.orphansPurged", {
        namespaces: counts.namespaces,
        keys: counts.keys,
      }),
    );
  }

  async function exportStorage(plugin: PluginView) {
    setError(null);
    try {
      const content = serializePluginStorage(plugin.name);
      if (typeof URL !== "undefined" && typeof URL.createObjectURL === "function") {
        const url = URL.createObjectURL(new Blob([content], { type: "application/json" }));
        const link = document.createElement("a");
        link.href = url;
        link.download = `plugin-storage-${plugin.name}.json`;
        document.body.appendChild(link);
        link.click();
        link.remove();
        URL.revokeObjectURL(url);
      } else {
        await navigator.clipboard.writeText(content);
      }
      setNotice(t("settings.plugins.storageExported", { name: plugin.name }));
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }

  async function importStorage(plugin: PluginView, event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    if (!file) return;
    setError(null);
    try {
      const parsed = parsePluginStorageFile(await file.text());
      if (!parsed.ok) {
        setError(t(`settings.plugins.storageImportError.${parsed.error}` as MessageKey));
        return;
      }
      const mode = importModes[plugin.name] ?? "merge";
      const result = importPluginStorage(plugin.name, parsed.data.entries, mode);
      if (!result.ok) {
        setError(t(`settings.plugins.storageImportError.${result.error}` as MessageKey));
        return;
      }
      setStorageVersion((version) => version + 1);
      setNotice(
        t("settings.plugins.storageImported", {
          name: plugin.name,
          count: result.imported,
        }),
      );
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      event.target.value = "";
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

  const installedNames = new Set(plugins.map((plugin) => plugin.name));
  const orphanNamespaces =
    storageVersion >= 0
      ? pluginStorageNamespaces().filter((namespace) => !installedNames.has(namespace))
      : [];

  return (
    <>
      <div className="settings-audit-head">
        <div>
          <h3>{t("settings.section.plugins")}</h3>
          <p className="settings-footnote">{t("settings.plugins.intro")}</p>
        </div>
        <div className="settings-audit-actions">
          <button
            type="button"
            className="cta-button"
            disabled={loading || busy || orphanNamespaces.length === 0}
            onClick={purgeOrphans}
            data-testid="plugin-purge-orphans"
            title={t("settings.plugins.purgeOrphansHint")}
          >
            <Trash2 size={13} />
            {t("settings.plugins.purgeOrphans", { count: orphanNamespaces.length })}
          </button>
          <button
            type="button"
            className="cta-button"
            disabled={loading}
            onClick={() => void load()}
          >
            <RefreshCw size={13} />
            {t("settings.plugins.refresh")}
          </button>
        </div>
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
                <div className="plugin-storage-portability">
                  <button
                    type="button"
                    className="cta-button"
                    disabled={busy}
                    onClick={() => void exportStorage(plugin)}
                    data-testid={`plugin-export-storage-${plugin.name}`}
                  >
                    {t("settings.plugins.exportStorage")}
                  </button>
                  <select
                    value={importModes[plugin.name] ?? "merge"}
                    aria-label={t("settings.plugins.importMode")}
                    onChange={(event) =>
                      setImportModes((current) => ({
                        ...current,
                        [plugin.name]: event.target.value as "merge" | "replace",
                      }))
                    }
                    data-testid={`plugin-import-mode-${plugin.name}`}
                  >
                    <option value="merge">{t("settings.plugins.importModeMerge")}</option>
                    <option value="replace">{t("settings.plugins.importModeReplace")}</option>
                  </select>
                  <label className="cta-button plugin-storage-import">
                    {t("settings.plugins.importStorage")}
                    <input
                      type="file"
                      accept="application/json,.json"
                      aria-label={t("settings.plugins.importStorage")}
                      onChange={(event) => void importStorage(plugin, event)}
                      data-testid={`plugin-import-storage-${plugin.name}`}
                    />
                  </label>
                </div>
                {storageKeys.length > 0 && (
                  <ul
                    className="plugin-storage-keys"
                    data-testid={`plugin-storage-keys-${plugin.name}`}
                  >
                    {storageKeys.map((entry) => {
                      const editing =
                        editingKey?.plugin === plugin.name && editingKey.key === entry.key;
                      return (
                        <li key={entry.key}>
                          <code>{entry.key}</code>
                          {editing ? (
                            <div className="plugin-storage-edit">
                              <input
                                value={editValue}
                                aria-label={t("settings.plugins.storageKeyValue")}
                                onChange={(event) => setEditValue(event.target.value)}
                                data-testid={`plugin-edit-value-${plugin.name}-${entry.key}`}
                              />
                              <button
                                type="button"
                                className="cta-button"
                                onClick={() => saveStorageKey(plugin, entry.key)}
                                data-testid={`plugin-save-key-${plugin.name}-${entry.key}`}
                              >
                                {t("settings.plugins.save")}
                              </button>
                              <button
                                type="button"
                                className="text-button"
                                onClick={() => setEditingKey(null)}
                                data-testid={`plugin-cancel-key-${plugin.name}-${entry.key}`}
                              >
                                {t("common.cancel")}
                              </button>
                            </div>
                          ) : (
                            <>
                              <span>
                                {t("settings.plugins.storageKeySize", { size: entry.size })}
                              </span>
                              <button
                                type="button"
                                className="icon-button"
                                aria-label={t("settings.plugins.editStorageKey")}
                                title={t("settings.plugins.editStorageKey")}
                                onClick={() => startEditKey(plugin, entry.key)}
                                data-testid={`plugin-edit-key-${plugin.name}-${entry.key}`}
                              >
                                <Pencil size={12} />
                              </button>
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
                            </>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                )}
                <div className="plugin-storage-add">
                  <input
                    value={draftKeys[plugin.name]?.key ?? ""}
                    aria-label={t("settings.plugins.newStorageKey")}
                    placeholder={t("settings.plugins.newStorageKey")}
                    onChange={(event) => updateDraft(plugin.name, { key: event.target.value })}
                    data-testid={`plugin-new-key-${plugin.name}`}
                  />
                  <input
                    value={draftKeys[plugin.name]?.value ?? ""}
                    aria-label={t("settings.plugins.storageKeyValue")}
                    placeholder={t("settings.plugins.newStorageValue")}
                    onChange={(event) => updateDraft(plugin.name, { value: event.target.value })}
                    data-testid={`plugin-new-value-${plugin.name}`}
                  />
                  <button
                    type="button"
                    className="cta-button"
                    disabled={!(draftKeys[plugin.name]?.key ?? "").trim()}
                    onClick={() => addStorageKey(plugin)}
                    data-testid={`plugin-add-key-${plugin.name}`}
                  >
                    <Plus size={12} />
                    {t("settings.plugins.addStorageKey")}
                  </button>
                </div>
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
