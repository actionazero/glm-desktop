import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Box,
  Camera,
  Compass,
  FileText,
  Film,
  FlaskConical,
  FolderOpen,
  Image as ImageIcon,
  Layers,
  LayoutGrid,
  Music,
  Package,
  PenTool,
  Play,
  Presentation,
  RefreshCw,
  ScrollText,
  Search,
  Shapes,
  Sparkles,
  Square,
  Table,
  Wrench,
} from "lucide-react";
import type { ArtCraftApp, ArtCraftArtifact } from "@glm/shared";
import { useAppStore } from "../store/app";
import { translate, type MessageKey } from "../i18n";
import { errorMessage, inTauri } from "../lib/tauri";
import {
  ARTCRAFT_APP_NAMES,
  fetchArtCraftLogs,
  listArtCraftApps,
  listArtCraftArtifacts,
  openArtCraftApp,
  openArtCraftArtifact,
  refreshArtCraftApps,
  setArtCraftSuiteDir,
  setArtCraftWorkspaceDir,
  stopArtCraftApp,
  testArtCraftAction,
} from "../lib/artcraft";
import { ExternalLink } from "./ExternalLink";

const CATEGORY_ICONS: Record<string, typeof Sparkles> = {
  image: ImageIcon,
  vector: PenTool,
  video: Film,
  photo: Camera,
  document: FileText,
  motion: Sparkles,
  animation: Film,
  layout: LayoutGrid,
  design: Shapes,
  texture: Layers,
  material: Box,
  audio: Music,
  word: FileText,
  slides: Presentation,
  cad: Compass,
  spreadsheet: Table,
  investigation: Search,
  studio: Sparkles,
};

function appIcon(app: ArtCraftApp) {
  return CATEGORY_ICONS[app.category] ?? Wrench;
}

function formatDate(ms: number, locale: string): string {
  return new Date(ms).toLocaleString(locale, {
    dateStyle: "short",
    timeStyle: "short",
  });
}

export function ArtCraftSettings({ onNotice }: { onNotice: (text: string) => void }) {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const [apps, setApps] = useState<ArtCraftApp[]>([]);
  const [artifacts, setArtifacts] = useState<ArtCraftArtifact[]>([]);
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [testing, setTesting] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [suiteDir, setSuiteDir] = useState("");
  const [workspaceDir, setWorkspaceDir] = useState("");
  const [logs, setLogs] = useState<Record<string, string>>({});
  const [openLogs, setOpenLogs] = useState<string | null>(null);

  const reloadArtifacts = useCallback(async () => {
    try {
      setArtifacts(await listArtCraftArtifacts(100));
    } catch {
      setArtifacts([]);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    void Promise.all([
      listArtCraftApps().catch((cause) => {
        if (!cancelled) setError(errorMessage(cause));
        return [] as ArtCraftApp[];
      }),
      listArtCraftArtifacts(100).catch(() => [] as ArtCraftArtifact[]),
      inTauri()
        ? invoke<Record<string, string>>("get_settings").catch(() => ({}) as Record<string, string>)
        : Promise.resolve({} as Record<string, string>),
    ]).then(([loadedApps, loadedArtifacts, settings]) => {
      if (cancelled) return;
      setApps(loadedApps);
      setArtifacts(loadedArtifacts);
      setSuiteDir(settings["artcraft.suiteDir"] ?? "");
      setWorkspaceDir(
        settings["artcraft.workspaceDir"] ??
          loadedApps[0]?.workspaceDir ??
          "",
      );
      setLoading(false);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!inTauri()) return;
    let unlisten: (() => void) | undefined;
    void listen<ArtCraftArtifact>("artcraft://artifact", () => {
      void reloadArtifacts();
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, [reloadArtifacts]);

  async function refresh() {
    setRefreshing(true);
    setError(null);
    try {
      const next = await refreshArtCraftApps();
      setApps(next);
      await reloadArtifacts();
      onNotice(t("artcraft.notice.refreshed"));
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setRefreshing(false);
    }
  }

  async function saveSuiteDir() {
    setBusy("suite");
    setError(null);
    try {
      const next = await setArtCraftSuiteDir(suiteDir.trim());
      setApps(next);
      onNotice(t("artcraft.notice.suiteSaved"));
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(null);
    }
  }

  async function saveWorkspaceDir() {
    setBusy("workspace");
    setError(null);
    try {
      const saved = await setArtCraftWorkspaceDir(workspaceDir.trim());
      setWorkspaceDir(saved);
      onNotice(t("artcraft.notice.workspaceSaved"));
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(null);
    }
  }

  async function toggleOpen(app: ArtCraftApp) {
    setBusy(app.id);
    setError(null);
    try {
      if (app.running) {
        await stopArtCraftApp(app.id);
        onNotice(t("artcraft.notice.stopped", { name: app.name }));
      } else {
        await openArtCraftApp(app.id);
        onNotice(t("artcraft.notice.launched", { name: app.name }));
      }
      setApps(await listArtCraftApps());
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(null);
    }
  }

  async function showLogs(app: ArtCraftApp) {
    if (openLogs === app.id) {
      setOpenLogs(null);
      return;
    }
    try {
      const content = await fetchArtCraftLogs(app.id);
      setLogs((current) => ({ ...current, [app.id]: content }));
      setOpenLogs(app.id);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }

  async function runTest(app: ArtCraftApp) {
    setTesting(app.id);
    setError(null);
    try {
      const result = await testArtCraftAction(app.id);
      onNotice(result.message);
      await reloadArtifacts();
      if (openLogs === app.id) {
        const content = await fetchArtCraftLogs(app.id);
        setLogs((current) => ({ ...current, [app.id]: content }));
      }
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setTesting(null);
    }
  }

  async function openArtifact(artifact: ArtCraftArtifact) {
    setError(null);
    try {
      await openArtCraftArtifact(artifact.id);
      onNotice(
        t("artcraft.notice.artifactOpened", {
          name: ARTCRAFT_APP_NAMES[artifact.appId] ?? artifact.appId,
        }),
      );
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }

  const studio = apps.find((app) => app.kind === "studio");
  const craft = apps.filter((app) => app.kind !== "studio");
  const installed = craft.filter((app) => app.status === "installed").length;

  return (
    <div data-testid="artcraft-settings">
      <div className="artcraft-head">
        <div>
          <h3>{t("settings.section.artcraft")}</h3>
          <p className="settings-footnote">
            {t("artcraft.intro", { installed, total: craft.length })}
          </p>
        </div>
        <button
          type="button"
          className="cta-button"
          data-testid="artcraft-refresh"
          onClick={() => void refresh()}
          disabled={refreshing}
        >
          <RefreshCw
            size={13}
            strokeWidth={1.5}
            className={refreshing ? "spin" : undefined}
          />
          {refreshing ? t("artcraft.refreshing") : t("artcraft.refresh")}
        </button>
      </div>

      {error && (
        <p className="artcraft-error" role="alert">
          {error}
        </p>
      )}

      <div className="settings-subsection artcraft-paths">
        <div className="setting-row">
          <div>
            <strong>{t("artcraft.suiteDir")}</strong>
            <p>{t("artcraft.suiteDirHint")}</p>
          </div>
          <div className="integration-key">
            <input
              className="artcraft-input"
              value={suiteDir}
              placeholder={t("artcraft.suiteDirPlaceholder")}
              onChange={(event) => setSuiteDir(event.target.value)}
              aria-label={t("artcraft.suiteDir")}
            />
            <button
              type="button"
              className="cta-button"
              disabled={busy === "suite"}
              onClick={() => void saveSuiteDir()}
            >
              {t("common.save")}
            </button>
          </div>
        </div>
        <div className="setting-row">
          <div>
            <strong>{t("artcraft.workspaceDir")}</strong>
            <p>{t("artcraft.workspaceDirHint")}</p>
          </div>
          <div className="integration-key">
            <input
              className="artcraft-input"
              value={workspaceDir}
              placeholder={t("artcraft.workspaceDirPlaceholder")}
              onChange={(event) => setWorkspaceDir(event.target.value)}
              aria-label={t("artcraft.workspaceDir")}
            />
            <button
              type="button"
              className="cta-button"
              disabled={busy === "workspace"}
              onClick={() => void saveWorkspaceDir()}
            >
              {t("common.save")}
            </button>
          </div>
        </div>
      </div>

      {loading ? (
        <p className="settings-footnote" role="status">
          {t("artcraft.loading")}
        </p>
      ) : (
        <>
          <div className="artcraft-grid" data-testid="artcraft-grid">
            {craft.map((app) => {
              const Icon = appIcon(app);
              const running = app.running;
              const installedApp = app.status === "installed";
              const dotClass = running
                ? "is-running"
                : installedApp
                  ? "is-installed"
                  : "is-missing";
              return (
                <article
                  key={app.id}
                  className={`artcraft-card ${running ? "is-running" : ""} ${
                    installedApp ? "" : "is-missing"
                  }`}
                  data-testid={`artcraft-card-${app.id}`}
                >
                  <header className="artcraft-card-head">
                    <span className="artcraft-card-icon" aria-hidden="true">
                      <Icon size={18} strokeWidth={1.5} />
                    </span>
                    <div className="artcraft-card-title">
                      <strong>{app.name}</strong>
                      <span className="artcraft-version">
                        {installedApp
                          ? `v${app.version ?? "?"}`
                          : t("artcraft.notDetected")}
                      </span>
                    </div>
                    <span
                      className={`artcraft-dot ${dotClass}`}
                      title={
                        running
                          ? t("artcraft.status.running")
                          : installedApp
                            ? t("artcraft.status.installed")
                            : t("artcraft.status.missing")
                      }
                      aria-label={
                        running
                          ? t("artcraft.status.running")
                          : installedApp
                            ? t("artcraft.status.installed")
                            : t("artcraft.status.missing")
                      }
                    />
                  </header>
                  <p className="artcraft-path" title={app.cliPath ?? app.appPath ?? ""}>
                    {installedApp
                      ? app.cliPath ?? app.appPath ?? "—"
                      : t("artcraft.missingHint")}
                  </p>
                  <div className="artcraft-badges">
                    {installedApp && (
                      <>
                        <span className="artcraft-badge">
                          {app.interface === "mcp" ? "MCP" : app.interface}
                        </span>
                        <span className="artcraft-badge">
                          {t("artcraft.toolsCount", { count: app.toolCount })}
                        </span>
                        {app.rootsRequired && (
                          <span className="artcraft-badge is-muted">
                            {t("artcraft.rootsRequired")}
                          </span>
                        )}
                      </>
                    )}
                    {app.lastError && (
                      <span className="artcraft-badge is-error" title={app.lastError}>
                        {t("artcraft.mcpError")}
                      </span>
                    )}
                  </div>
                  <footer className="artcraft-card-actions">
                    {installedApp ? (
                      <>
                        <button
                          type="button"
                          className={`cta-button ${running ? "cta-danger" : "cta-primary"}`}
                          data-testid={`artcraft-open-${app.id}`}
                          disabled={busy === app.id}
                          onClick={() => void toggleOpen(app)}
                        >
                          {running ? (
                            <Square size={13} strokeWidth={1.5} />
                          ) : (
                            <Play size={13} strokeWidth={1.5} />
                          )}
                          {running
                            ? t("artcraft.stop")
                            : t("artcraft.open")}
                        </button>
                        <button
                          type="button"
                          className="cta-button"
                          data-testid={`artcraft-test-${app.id}`}
                          disabled={testing === app.id}
                          onClick={() => void runTest(app)}
                        >
                          <FlaskConical size={13} strokeWidth={1.5} />
                          {testing === app.id
                            ? t("artcraft.testing")
                            : t("artcraft.test")}
                        </button>
                        <button
                          type="button"
                          className="cta-button"
                          onClick={() => void showLogs(app)}
                        >
                          <ScrollText size={13} strokeWidth={1.5} />
                          {t("artcraft.logs")}
                        </button>
                      </>
                    ) : (
                      <ExternalLink
                        href={app.installUrl}
                        className="cta-button"
                        data-testid={`artcraft-guide-${app.id}`}
                      >
                        <Package size={13} strokeWidth={1.5} />
                        {t("artcraft.installGuide")}
                      </ExternalLink>
                    )}
                    {running && (
                      <span className="artcraft-badge is-live">
                        {t("artcraft.pid", { pid: app.pid ?? "—" })}
                      </span>
                    )}
                  </footer>
                  {openLogs === app.id && (
                    <pre className="artcraft-logs" data-testid={`artcraft-logs-${app.id}`}>
                      {logs[app.id]?.trim() || t("artcraft.logsEmpty")}
                    </pre>
                  )}
                </article>
              );
            })}

            {studio && (
              <article
                className={`artcraft-card artcraft-card--studio ${
                  studio.status === "installed" ? "" : "is-missing"
                }`}
                data-testid="artcraft-card-artcraft-studio"
              >
                <header className="artcraft-card-head">
                  <span className="artcraft-card-icon" aria-hidden="true">
                    <Sparkles size={18} strokeWidth={1.5} />
                  </span>
                  <div className="artcraft-card-title">
                    <strong>{studio.name}</strong>
                    <span className="artcraft-version">
                      {studio.status === "installed"
                        ? `v${studio.version ?? "?"}`
                        : t("artcraft.notDetected")}
                    </span>
                  </div>
                  <span
                    className={`artcraft-dot ${
                      studio.status === "installed" ? "is-installed" : "is-missing"
                    }`}
                    aria-label={
                      studio.status === "installed"
                        ? t("artcraft.status.installed")
                        : t("artcraft.status.missing")
                    }
                  />
                </header>
                <p className="artcraft-path">
                  {studio.status === "installed"
                    ? studio.appPath ?? "—"
                    : t("artcraft.studioMissing")}
                </p>
                <div className="artcraft-badges">
                  <span className="artcraft-badge is-muted">
                    {t("artcraft.studioBadge")}
                  </span>
                </div>
                <footer className="artcraft-card-actions">
                  {studio.status === "installed" ? (
                    <button
                      type="button"
                      className="cta-button cta-primary"
                      disabled={busy === studio.id}
                      onClick={() => void toggleOpen(studio)}
                    >
                      <Play size={13} strokeWidth={1.5} />
                      {t("artcraft.open")}
                    </button>
                  ) : (
                    <ExternalLink href={studio.installUrl} className="cta-button">
                      <FolderOpen size={13} strokeWidth={1.5} />
                      {t("artcraft.studioGuide")}
                    </ExternalLink>
                  )}
                </footer>
              </article>
            )}
          </div>

          <section className="artcraft-artifacts" data-testid="artcraft-artifacts">
            <div className="data-subhead">
              <h4>
                <FolderOpen size={15} strokeWidth={1.5} />{" "}
                {t("artcraft.artifacts.title")}
              </h4>
              <span className="settings-footnote">
                {t("artcraft.artifacts.count", { count: artifacts.length })}
              </span>
            </div>
            {artifacts.length === 0 ? (
              <p className="settings-footnote">{t("artcraft.artifacts.empty")}</p>
            ) : (
              <ul className="artcraft-artifact-list">
                {artifacts.map((artifact) => (
                  <li
                    key={artifact.id}
                    data-testid={`artcraft-artifact-${artifact.appId}`}
                  >
                    <div>
                      <strong>
                        {ARTCRAFT_APP_NAMES[artifact.appId] ?? artifact.appId}
                      </strong>
                      <span className="artcraft-artifact-meta">
                        {artifact.action} · {formatDate(artifact.createdAt, locale)}
                      </span>
                      <span className="artcraft-artifact-path" title={artifact.path}>
                        {artifact.path}
                      </span>
                    </div>
                    <button
                      type="button"
                      className="cta-button"
                      onClick={() => void openArtifact(artifact)}
                    >
                      <FolderOpen size={13} strokeWidth={1.5} />
                      {t("artcraft.artifacts.open")}
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </>
      )}
    </div>
  );
}
