import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderPlus, RefreshCw, Trash2 } from "lucide-react";
import type { WatchedFolder, WatchScanResult } from "@glm/shared";
import { errorMessage, inTauri } from "../../lib/tauri";
import { useAppStore } from "../../store/app";
import { ConfirmDialog } from "../ConfirmDialog";
import { bytes } from "./format";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

function baseName(path: string): string {
  if (path === "/") return "/";
  const parts = path.split("/").filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

export function SettingsDocuments() {
  const { setView, setNotice, documentStats, providers, t, update, get, load } =
    useSettingsContext();
  const [folders, setFolders] = useState<WatchedFolder[]>([]);
  const [foldersError, setFoldersError] = useState<string | null>(null);
  const [scanning, setScanning] = useState<string | null>(null);
  const [pendingRemove, setPendingRemove] = useState<WatchedFolder | null>(null);
  const [adding, setAdding] = useState(false);
  const [availableTags, setAvailableTags] = useState<string[]>([]);
  const locale = useAppStore((state) => state.locale);

  const refreshFolders = useCallback(async () => {
    if (!inTauri()) return;
    try {
      const list = await invoke<WatchedFolder[]>("documents_watch_list");
      setFolders(list);
    } catch (error) {
      setFoldersError(errorMessage(error));
    }
  }, []);

  const refreshTags = useCallback(async () => {
    if (!inTauri()) return;
    try {
      const tags = await invoke<string[]>("documents_tags_list");
      setAvailableTags(Array.isArray(tags) ? tags : []);
    } catch {
      setAvailableTags([]);
    }
  }, []);

  useEffect(() => {
    void refreshFolders();
    void refreshTags();
  }, [refreshFolders, refreshTags]);

  function formatDate(value: number): string {
    try {
      return new Date(value).toLocaleString(locale === "en" ? "en-US" : "fr-FR", {
        day: "2-digit",
        month: "2-digit",
        hour: "2-digit",
        minute: "2-digit",
      });
    } catch {
      return new Date(value).toISOString();
    }
  }

  async function scanFolders(folder: WatchedFolder | null) {
    if (!inTauri() || scanning) return;
    setFoldersError(null);
    setScanning(folder?.id ?? "all");
    try {
      const results = await invoke<WatchScanResult[]>("documents_watch_scan", {
        folderId: folder?.id ?? null,
      });
      await refreshFolders();
      await refreshTags();
      await load();
      const totals = results.reduce(
        (acc, result) => ({
          added: acc.added + result.added,
          updated: acc.updated + result.updated,
          removed: acc.removed + result.removed,
          failed: acc.failed + result.failed,
        }),
        { added: 0, updated: 0, removed: 0, failed: 0 },
      );
      const errors = results.map((result) => result.error).filter(Boolean);
      if (errors.length > 0) {
        setFoldersError(errors.join(" · "));
      } else {
        setNotice(
          t("settings.documents.watchScanDone", {
            added: totals.added,
            updated: totals.updated,
            removed: totals.removed,
            failed: totals.failed,
          }),
        );
      }
    } catch (error) {
      setFoldersError(errorMessage(error));
    } finally {
      setScanning(null);
    }
  }

  async function addFolder() {
    if (!inTauri() || adding) return;
    setFoldersError(null);
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: t("settings.documents.watchAdd"),
      });
      if (typeof selected !== "string") return;
      setAdding(true);
      const folder = await invoke<WatchedFolder>("documents_watch_add", { path: selected });
      await refreshFolders();
      setAdding(false);
      await scanFolders(folder);
    } catch (error) {
      setFoldersError(errorMessage(error));
    } finally {
      setAdding(false);
    }
  }

  async function toggleFolder(folder: WatchedFolder) {
    if (!inTauri()) return;
    try {
      const updated = await invoke<WatchedFolder>("documents_watch_set_enabled", {
        folderId: folder.id,
        enabled: !folder.enabled,
      });
      setFolders((current) => current.map((item) => (item.id === updated.id ? updated : item)));
    } catch (error) {
      setFoldersError(errorMessage(error));
    }
  }

  async function removeFolder() {
    const target = pendingRemove;
    setPendingRemove(null);
    if (!target || !inTauri()) return;
    try {
      await invoke("documents_watch_remove", { folderId: target.id });
      setFolders((current) => current.filter((item) => item.id !== target.id));
    } catch (error) {
      setFoldersError(errorMessage(error));
    }
  }

  return (
    <>
      <h3>{t("settings.section.documents")}</h3>
      <p className="settings-footnote">{t("settings.documents.providerHint")}</p>
      <div className="setting-row">
        <div>
          <strong>{t("settings.documents.provider")}</strong>
          <p>{t("settings.documents.providerHint")}</p>
        </div>
        <select
          value={get("documents.embedProvider", "ollama")}
          onChange={(event) => update("documents.embedProvider", event.target.value)}
        >
          <option value="ollama">Ollama (local)</option>
          <option value="openai">OpenAI-compatible</option>
          <option value="local">{t("settings.documents.local")}</option>
        </select>
      </div>
      {get("documents.embedProvider", "ollama") !== "local" && (
        <div className="setting-row">
          <div>
            <strong>{t("settings.documents.model")}</strong>
            <p>{t("settings.documents.modelHint")}</p>
          </div>
          <input
            type="text"
            value={get(
              "documents.embedModel",
              get("documents.embedProvider", "ollama") === "openai"
                ? "text-embedding-3-small"
                : "nomic-embed-text",
            )}
            placeholder="nomic-embed-text"
            onChange={(event) => update("documents.embedModel", event.target.value)}
          />
        </div>
      )}
      {get("documents.embedProvider", "ollama") === "openai" && (
        <div className="setting-row">
          <div>
            <strong>{t("settings.documents.providerId")}</strong>
            <p>{t("settings.documents.providerIdHint")}</p>
          </div>
          <select
            value={get("documents.embedProviderId", "")}
            onChange={(event) => update("documents.embedProviderId", event.target.value)}
          >
            <option value="">—</option>
            {providers
              .filter((entry) => entry.provider.protocol !== "ollama")
              .map((entry) => (
                <option key={entry.provider.id} value={entry.provider.id}>
                  {entry.provider.name}
                </option>
              ))}
          </select>
        </div>
      )}
      {get("documents.embedProvider", "ollama") !== "local" && (
        <div className="setting-row">
          <div>
            <strong>{t("settings.documents.baseUrl")}</strong>
            <p>{t("settings.documents.baseUrlHint")}</p>
          </div>
          <input
            type="text"
            value={get("documents.embedBaseUrl", "")}
            placeholder="http://127.0.0.1:11434"
            onChange={(event) => update("documents.embedBaseUrl", event.target.value)}
          />
        </div>
      )}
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
          onChange={(event) => update("documents.quotaMb", event.target.value)}
        />
      </div>
      <Toggle
        checked={get("documents.inject", "false") === "true"}
        onChange={(value) => update("documents.inject", value ? "true" : "false")}
        label={t("documents.inject")}
        hint={t("documents.injectHint")}
      />
      <Toggle
        checked={get("documents.autoRag", "false") === "true"}
        onChange={(value) => update("documents.autoRag", value ? "true" : "false")}
        label={t("documents.autoRag")}
        hint={t("documents.autoRagHint")}
      />
      <div className="setting-row">
        <div>
          <strong>{t("settings.documents.ragCollection")}</strong>
          <p>{t("settings.documents.ragCollectionHint")}</p>
        </div>
        <select
          value={get("documents.autoRagCollection", "")}
          onChange={(event) => update("documents.autoRagCollection", event.target.value)}
          data-testid="documents-rag-collection"
        >
          <option value="">{t("settings.documents.ragCollectionAll")}</option>
          {availableTags.map((tag) => (
            <option key={tag} value={tag}>
              {tag}
            </option>
          ))}
        </select>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("documents.autoRagThreshold")}</strong>
          <p>{t("documents.autoRagThresholdHint")}</p>
        </div>
        <input
          type="number"
          min={0}
          max={1}
          step={0.001}
          disabled={get("documents.autoRag", "false") !== "true"}
          value={get("documents.autoRagThreshold", "0.010")}
          onChange={(event) => update("documents.autoRagThreshold", event.target.value)}
        />
      </div>
      <div className="settings-defaults-head">
        <div>
          <h4 className="settings-subtitle">{t("settings.documents.watchTitle")}</h4>
          <p className="settings-footnote settings-defaults-hint">
            {t("settings.documents.watchHint")}
          </p>
        </div>
        <button
          type="button"
          className="cta-button cta-ghost"
          onClick={() => void addFolder()}
          disabled={adding || scanning !== null}
        >
          <FolderPlus size={14} strokeWidth={1.7} />
          {t("settings.documents.watchAdd")}
        </button>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.documents.watchInterval")}</strong>
          <p>{t("settings.documents.watchIntervalHint")}</p>
        </div>
        <input
          className="setting-number"
          type="number"
          min={1}
          max={1440}
          aria-label={t("settings.documents.watchInterval")}
          value={get("documents.watchIntervalMin", "15")}
          onChange={(event) => update("documents.watchIntervalMin", event.target.value)}
        />
      </div>
      <div className="watched-folder-list">
        {folders.length === 0 ? (
          <p className="settings-footnote">{t("settings.documents.watchEmpty")}</p>
        ) : (
          folders.map((folder) => (
            <article className="provider-card watched-folder-card" key={folder.id}>
              <header>
                <div className="watched-folder-path">
                  <strong title={folder.path}>{baseName(folder.path)}</strong>
                  <span className="provider-meta">{folder.path}</span>
                </div>
                <label className="watched-folder-toggle">
                  <input
                    type="checkbox"
                    checked={folder.enabled}
                    onChange={() => void toggleFolder(folder)}
                  />
                  {t("settings.documents.watchEnabled")}
                </label>
              </header>
              <p className="settings-footnote">
                {folder.lastScanAt
                  ? t("settings.documents.watchLastScan", {
                      date: formatDate(folder.lastScanAt),
                      added: folder.lastAdded,
                      updated: folder.lastUpdated,
                      removed: folder.lastRemoved,
                      failed: folder.lastFailed,
                    })
                  : t("settings.documents.watchNever")}
              </p>
              {folder.lastError && (
                <p className="watched-folder-error" role="status">
                  {folder.lastError}
                </p>
              )}
              <footer className="watched-folder-actions">
                <button
                  type="button"
                  className="text-button"
                  onClick={() => void scanFolders(folder)}
                  disabled={scanning !== null || !folder.enabled}
                >
                  <RefreshCw
                    size={13}
                    strokeWidth={1.7}
                    className={scanning === folder.id ? "is-spinning" : undefined}
                  />
                  {scanning === folder.id
                    ? t("settings.documents.watchScanning")
                    : t("settings.documents.watchScan")}
                </button>
                <span className="run-actions-spacer" />
                <button
                  type="button"
                  className="text-button run-delete"
                  onClick={() => setPendingRemove(folder)}
                  disabled={scanning !== null}
                >
                  <Trash2 size={13} strokeWidth={1.7} />
                  {t("settings.documents.watchRemove")}
                </button>
              </footer>
            </article>
          ))
        )}
      </div>
      {folders.some((folder) => folder.enabled) && (
        <div className="watched-folder-global">
          <button
            type="button"
            className="cta-button cta-ghost"
            onClick={() => void scanFolders(null)}
            disabled={scanning !== null}
          >
            <RefreshCw
              size={14}
              strokeWidth={1.7}
              className={scanning === "all" ? "is-spinning" : undefined}
            />
            {scanning === "all"
              ? t("settings.documents.watchScanning")
              : t("settings.documents.watchScanAll")}
          </button>
        </div>
      )}
      {foldersError && (
        <p className="settings-defaults-error" role="alert">
          {foldersError}
        </p>
      )}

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
        <button type="button" className="cta-button" onClick={() => setView("documents")}>
          {t("settings.documents.openView")}
        </button>
      </div>
      <ConfirmDialog
        open={pendingRemove !== null}
        title={t("settings.documents.watchRemoveTitle")}
        message={t("settings.documents.watchRemoveMessage", {
          path: pendingRemove?.path ?? "",
        })}
        confirmLabel={t("settings.documents.watchRemove")}
        onCancel={() => setPendingRemove(null)}
        onConfirm={() => void removeFolder()}
      />
    </>
  );
}
