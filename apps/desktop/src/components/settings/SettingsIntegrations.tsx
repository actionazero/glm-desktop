import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { errorMessage } from "../../lib/tauri";
import { Toggle } from "./Toggle";
import { useSettingsContext } from "./context";

interface CatalogEntryView {
  id: string;
  kind: string;
  name: string;
  version: string;
  description: string;
  publisher: string;
  permissions: string[];
  signatureValid: boolean;
  installed: boolean;
  error: string | null;
}

interface CatalogInstallResult {
  id: string;
  kind: string;
  message: string;
}

export function SettingsIntegrations() {
  const [catalog, setCatalog] = useState<CatalogEntryView[]>([]);
  const [catalogBusy, setCatalogBusy] = useState<string | null>(null);
  const [catalogNotice, setCatalogNotice] = useState<string | null>(null);
  const [catalogError, setCatalogError] = useState<string | null>(null);
  const {
    setView,
    providers,
    mcpCount,
    skillCount,
    integrationKeys,
    setIntegrationKeys,
    t,
    update,
    get,
    saveIntegrationKey,
    clearIntegrationKey,
  } = useSettingsContext();

  const loadCatalog = async () => {
    try {
      setCatalog(await invoke<CatalogEntryView[]>("catalog_list"));
      setCatalogError(null);
    } catch (catalogLoadError) {
      setCatalogError(errorMessage(catalogLoadError));
    }
  };

  useEffect(() => {
    void loadCatalog();
  }, []);

  async function installCatalogEntry(entry: CatalogEntryView) {
    setCatalogBusy(entry.id);
    setCatalogNotice(null);
    setCatalogError(null);
    try {
      const result = await invoke<CatalogInstallResult>("catalog_install", {
        entryId: entry.id,
      });
      setCatalogNotice(result.message);
      await loadCatalog();
    } catch (installError) {
      setCatalogError(errorMessage(installError));
    } finally {
      setCatalogBusy(null);
    }
  }

  async function uninstallCatalogEntry(entry: CatalogEntryView) {
    setCatalogBusy(entry.id);
    setCatalogNotice(null);
    setCatalogError(null);
    try {
      const result = await invoke<CatalogInstallResult>("catalog_uninstall", {
        entryId: entry.id,
      });
      setCatalogNotice(result.message);
      await loadCatalog();
    } catch (uninstallError) {
      setCatalogError(errorMessage(uninstallError));
    } finally {
      setCatalogBusy(null);
    }
  }

  return (
    <>
      <h3>{t("settings.section.integrations")}</h3>
      <div className="setting-row">
        <div>
          <strong>{t("settings.integrations.web")}</strong>
          <p>
            {providers.some((entry) => entry.provider.id === "deepseek" && entry.hasKey)
              ? t("settings.integrations.webDeepseekReady")
              : t("settings.integrations.webHint")}
          </p>
        </div>
      </div>
      <div className="setting-row">
        <div>
          <strong>{t("settings.integrations.webFetchMaxChars")}</strong>
          <p>{t("settings.integrations.webFetchMaxCharsHint")}</p>
        </div>
        <input
          className="setting-number"
          type="number"
          min={500}
          max={200000}
          step={500}
          value={get("integrations.webFetchMaxChars", "20000")}
          onChange={(event) => update("integrations.webFetchMaxChars", event.target.value)}
        />
      </div>
      <Toggle
        checked={get("integrations.opencodeWebBridge", "true") !== "false"}
        onChange={(value) => update("integrations.opencodeWebBridge", value ? "true" : "false")}
        label={t("settings.integrations.opencodeWebBridge")}
        hint={t("settings.integrations.opencodeWebBridgeHint")}
      />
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
            <button
              type="button"
              className="cta-button"
              onClick={() => void saveIntegrationKey(name)}
            >
              {t("common.save")}
            </button>
            <button
              type="button"
              className="text-button"
              onClick={() => void clearIntegrationKey(name)}
            >
              {t("settings.integrations.clear")}
            </button>
          </div>
        </div>
      ))}
      <Toggle
        checked={get("skills.autoMatch", "true") !== "false"}
        onChange={(value) => update("skills.autoMatch", value ? "true" : "false")}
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
          onChange={(event) => update("integrations.mcpTimeoutSec", event.target.value)}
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
      <h4 className="settings-subtitle">{t("settings.integrations.catalog")}</h4>
      <p className="settings-footnote settings-defaults-hint">
        {t("settings.integrations.catalogHint")}
      </p>
      {catalogNotice && (
        <p className="provider-test" role="status">
          {catalogNotice}
        </p>
      )}
      {catalogError && (
        <p className="setting-error" role="alert">
          {catalogError}
        </p>
      )}
      <div className="provider-list">
        {catalog.map((entry) => (
          <article className="provider-card" key={entry.id}>
            <header>
              <div>
                <strong>{entry.name}</strong>
                <span className="provider-meta">
                  {t(`settings.integrations.catalogKind.${entry.kind}` as never)} · v{entry.version}{" "}
                  · {entry.publisher}
                </span>
              </div>
              <span className={`model-badge ${entry.signatureValid ? "is-local" : "is-cloud"}`}>
                {entry.signatureValid
                  ? t("settings.integrations.catalogVerified")
                  : t("settings.integrations.catalogUnverified")}
              </span>
            </header>
            <p className="settings-footnote">{entry.description}</p>
            <div className="provider-flags">
              <span>{t("settings.integrations.catalogPermissions")}</span>
              <span className="settings-mono">{entry.permissions.join(" · ")}</span>
            </div>
            {entry.error && <p className="setting-error">{entry.error}</p>}
            <footer className="provider-actions">
              <span className="run-actions-spacer" />
              {entry.installed ? (
                <>
                  <span className="model-badge is-local">
                    {t("settings.integrations.catalogInstalled")}
                  </span>
                  <button
                    type="button"
                    className="text-button run-delete"
                    disabled={catalogBusy !== null}
                    onClick={() => void uninstallCatalogEntry(entry)}
                  >
                    {catalogBusy === entry.id
                      ? t("settings.integrations.catalogUninstalling")
                      : t("settings.integrations.catalogUninstall")}
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  className="cta-button cta-primary"
                  disabled={!entry.signatureValid || catalogBusy !== null}
                  onClick={() => void installCatalogEntry(entry)}
                >
                  {catalogBusy === entry.id
                    ? t("settings.integrations.catalogInstalling")
                    : t("settings.integrations.catalogInstall")}
                </button>
              )}
            </footer>
          </article>
        ))}
      </div>
    </>
  );
}
