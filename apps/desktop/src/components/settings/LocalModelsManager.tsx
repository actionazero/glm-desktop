import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Download, Play, RefreshCw, Square, Trash2 } from "lucide-react";
import type { OllamaManagerStatus, OllamaModelTestResult, OllamaPullProgress } from "@glm/shared";
import { errorMessage } from "../../lib/tauri";
import { localModelPresetsForVram, type LocalModelPreset } from "../../lib/modelPresets";
import { useChatStore } from "../../store/chat";
import { ConfirmDialog } from "../ConfirmDialog";
import { useSettingsContext } from "./context";

function formatBytes(value: number): string {
  if (!value) return "0 o";
  if (value >= 1_000_000_000) return `${(value / 1_000_000_000).toFixed(1)} Go`;
  if (value >= 1_000_000) return `${Math.round(value / 1_000_000)} Mo`;
  if (value >= 1_000) return `${Math.round(value / 1_000)} Ko`;
  return `${value} o`;
}

function formatDate(value: string | null, locale: string): string | null {
  if (!value) return null;
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleDateString(locale === "en" ? "en-US" : "fr-FR", {
    day: "2-digit",
    month: "short",
    year: "numeric",
  });
}

export function LocalModelsManager() {
  const { t, setNotice, locale } = useSettingsContext();
  const hardware = useChatStore((state) => state.hardware);
  const refreshHardware = useChatStore((state) => state.refreshHardware);
  const loadAllModels = useChatStore((state) => state.loadAllModels);

  const [status, setStatus] = useState<OllamaManagerStatus | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pullModel, setPullModel] = useState("");
  const [pull, setPull] = useState<OllamaPullProgress | null>(null);
  const [pullActive, setPullActive] = useState(false);
  const [pendingDelete, setPendingDelete] = useState<string | null>(null);
  const [testing, setTesting] = useState<string | null>(null);
  const [testResults, setTestResults] = useState<Record<string, OllamaModelTestResult>>({});

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const next = await invoke<OllamaManagerStatus>("ollama_manager_status");
      setStatus(next);
    } catch (statusError) {
      setError(errorMessage(statusError));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
    if (!hardware) void refreshHardware();
    const listener = listen<OllamaPullProgress>("ollama://pull", (event) => {
      const payload = event.payload;
      setPull(payload);
      if (!payload.done) {
        setPullActive(true);
        return;
      }
      setPullActive(false);
      if (payload.error) {
        setError(t("settings.models.pullFailed", { error: payload.error }));
      } else if (payload.status === "cancelled") {
        setNotice(t("settings.models.pullCancelled", { model: payload.model }));
      } else if (payload.status === "success") {
        setNotice(t("settings.models.pullDone", { model: payload.model }));
      }
      void refresh();
      void loadAllModels();
    });
    return () => {
      void listener.then((unlisten) => unlisten());
    };
  }, [refresh, refreshHardware, loadAllModels, hardware, setNotice, t]);

  async function startPull(target?: string) {
    const model = (target ?? pullModel).trim();
    if (!model || pullActive) return;
    setError(null);
    setTestResults((current) =>
      Object.fromEntries(Object.entries(current).filter(([name]) => name !== model)),
    );
    setPull({
      model,
      status: "starting",
      completed: null,
      total: null,
      digest: null,
      done: false,
      error: null,
    });
    setPullActive(true);
    try {
      await invoke("ollama_pull_start", { model });
      if (!target) setPullModel("");
    } catch (pullError) {
      setPullActive(false);
      setPull(null);
      setError(errorMessage(pullError));
    }
  }

  async function cancelPull() {
    try {
      await invoke<boolean>("ollama_pull_cancel");
    } catch (cancelError) {
      setError(errorMessage(cancelError));
    }
  }

  async function removeModel() {
    const model = pendingDelete;
    setPendingDelete(null);
    if (!model) return;
    setError(null);
    try {
      await invoke("ollama_model_delete", { model });
      setNotice(t("settings.models.deleted", { model }));
      await refresh();
      await loadAllModels();
    } catch (deleteError) {
      setError(errorMessage(deleteError));
    }
  }

  async function testModel(model: string) {
    if (testing) return;
    setTesting(model);
    setError(null);
    try {
      const result = await invoke<OllamaModelTestResult>("ollama_model_test", { model });
      setTestResults((current) => ({ ...current, [model]: result }));
    } catch (testError) {
      setError(errorMessage(testError));
    } finally {
      setTesting(null);
    }
  }

  const vramMib = hardware?.gpu?.totalMib ?? null;
  const { tierGb, presets } = localModelPresetsForVram(vramMib);
  const installedNames = new Set((status?.models ?? []).map((model) => model.name));
  const isInstalled = (preset: LocalModelPreset) =>
    installedNames.has(preset.name) || installedNames.has(`${preset.name}:latest`);

  const percent =
    pull?.total && pull.total > 0 && pull.completed != null
      ? Math.min(100, Math.round((pull.completed / pull.total) * 100))
      : null;

  return (
    <section className="model-manager" data-testid="model-manager">
      <div className="settings-defaults-head">
        <div>
          <h4 className="settings-subtitle">{t("settings.models.title")}</h4>
          <p className="settings-footnote settings-defaults-hint">
            {t("settings.models.hint", { url: status?.baseUrl ?? "http://127.0.0.1:11434" })}
          </p>
        </div>
        <button
          type="button"
          className="cta-button cta-ghost"
          onClick={() => void refresh()}
          disabled={loading}
        >
          <RefreshCw size={14} strokeWidth={1.7} className={loading ? "is-spinning" : undefined} />
          {t("settings.models.refresh")}
        </button>
      </div>

      {status?.reachable && (
        <p className="settings-footnote model-manager-total">
          {t("settings.models.installedSummary", {
            count: status.models.length,
            size: formatBytes(status.totalBytes),
          })}
        </p>
      )}

      {status && !status.reachable && (
        <p className="settings-defaults-error" role="status">
          {t("settings.models.unreachable", {
            url: status.baseUrl,
            error: status.error ?? "",
          })}
        </p>
      )}

      {error && (
        <p className="settings-defaults-error" role="alert">
          {error}
        </p>
      )}

      <div className="model-pull-row">
        <input
          type="text"
          value={pullModel}
          placeholder={t("settings.models.pullPlaceholder")}
          aria-label={t("settings.models.pullPlaceholder")}
          spellCheck={false}
          disabled={pullActive}
          onChange={(event) => setPullModel(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              void startPull();
            }
          }}
        />
        <button
          type="button"
          className="cta-button cta-primary"
          onClick={() => void startPull()}
          disabled={pullActive || pullModel.trim().length === 0}
        >
          <Download size={14} strokeWidth={1.7} />
          {t("settings.models.pull")}
        </button>
      </div>

      {pull && pullActive && (
        <div className="model-pull-progress" role="status" data-testid="model-pull-progress">
          <div className="model-pull-head">
            <strong>{pull.model}</strong>
            <span>{percent != null ? `${percent} %` : pull.status}</span>
          </div>
          <div className="model-pull-bar" aria-hidden="true">
            <span style={{ width: `${percent ?? 8}%` }} />
          </div>
          <p className="settings-footnote">
            {pull.status}
            {pull.total
              ? ` · ${formatBytes(pull.completed ?? 0)} / ${formatBytes(pull.total)}`
              : ""}
          </p>
          <button type="button" className="cta-button cta-ghost" onClick={() => void cancelPull()}>
            <Square size={12} strokeWidth={2} />
            {t("settings.models.pullCancel")}
          </button>
        </div>
      )}

      <div className="provider-list model-manager-list">
        {(status?.models ?? []).length === 0 ? (
          <p className="settings-footnote">
            {status?.reachable ? t("settings.models.empty") : t("settings.models.loading")}
          </p>
        ) : (
          status?.models.map((model) => {
            const result = testResults[model.name];
            const modified = formatDate(model.modifiedAt, locale);
            return (
              <article className="provider-card model-card" key={model.name}>
                <header>
                  <div>
                    <strong>{model.name}</strong>
                    <span className="provider-meta">
                      {[
                        formatBytes(model.size),
                        model.parameterSize,
                        model.quantization,
                        model.family,
                        modified,
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                    </span>
                  </div>
                  <span className="model-card-badges">
                    {model.vision && (
                      <span className="model-badge is-local">{t("settings.models.vision")}</span>
                    )}
                    {model.tools && (
                      <span className="model-badge is-cloud">{t("settings.models.tools")}</span>
                    )}
                  </span>
                </header>
                {result && (
                  <p
                    className={`model-test-result ${result.ok ? "is-ok" : "is-error"}`}
                    role="status"
                  >
                    {result.ok
                      ? t("settings.models.testOk", {
                          latency: result.latencyMs,
                          response: result.response || "OK",
                        })
                      : t("settings.models.testFailed", { error: result.error ?? "" })}
                  </p>
                )}
                <footer className="provider-actions">
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => void testModel(model.name)}
                    disabled={testing !== null || pullActive}
                  >
                    <Play size={13} strokeWidth={1.7} />
                    {testing === model.name
                      ? t("settings.models.testing")
                      : t("settings.models.test")}
                  </button>
                  <span className="run-actions-spacer" />
                  <button
                    type="button"
                    className="text-button run-delete"
                    onClick={() => setPendingDelete(model.name)}
                    disabled={pullActive}
                  >
                    <Trash2 size={13} strokeWidth={1.7} />
                    {t("settings.models.delete")}
                  </button>
                </footer>
              </article>
            );
          })
        )}
      </div>

      <div className="settings-defaults-head">
        <div>
          <h4 className="settings-subtitle">{t("settings.providers.localPresets")}</h4>
          <p className="settings-footnote settings-defaults-hint">
            {vramMib
              ? t("settings.providers.localPresetsHint", {
                  vram: (vramMib / 1024).toFixed(1),
                  tier: tierGb,
                })
              : t("settings.providers.localPresetsNoGpu")}
          </p>
        </div>
      </div>
      <div className="provider-list">
        {presets.map((preset) => {
          const installed = isInstalled(preset);
          return (
            <article className="provider-card" key={preset.name}>
              <header>
                <div>
                  <strong>{preset.label}</strong>
                  <span className="provider-meta">
                    {preset.name} · {preset.sizeGb.toString().replace(".", ",")} Go
                  </span>
                </div>
                <span className={`model-badge ${preset.tierGb <= 6 ? "is-local" : "is-cloud"}`}>
                  {t(
                    `settings.providers.localPresetRole.${preset.role}` as Parameters<typeof t>[0],
                  )}
                </span>
              </header>
              <div className="provider-actions">
                <code>ollama pull {preset.name}</code>
                <span className="run-actions-spacer" />
                {installed ? (
                  <span className="model-badge is-local">
                    {t("settings.providers.localPresetInstalled")}
                  </span>
                ) : (
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => void startPull(preset.name)}
                    disabled={pullActive}
                  >
                    <Download size={13} strokeWidth={1.7} />
                    {t("settings.models.pull")}
                  </button>
                )}
              </div>
            </article>
          );
        })}
      </div>
      <p className="settings-footnote">{t("settings.providers.localPresetsValidate")}</p>

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("settings.models.deleteTitle")}
        message={t("settings.models.deleteMessage", { model: pendingDelete ?? "" })}
        confirmLabel={t("settings.models.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => void removeModel()}
      />
    </section>
  );
}
