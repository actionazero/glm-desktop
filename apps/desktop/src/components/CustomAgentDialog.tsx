import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FlaskConical, Plus, RefreshCw, Save, Trash2, X } from "lucide-react";
import type { AgentTestResult, CustomAgent, CustomAgentInput } from "@glm/shared";
import { useAppStore } from "../store/app";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { DotAvatar } from "./DotAvatar";

export function CustomAgentDialog({
  initial,
  onClose,
  onSaved,
  onDelete,
}: {
  initial: CustomAgent | null;
  onClose: () => void;
  onSaved: (agent: CustomAgent) => Promise<void> | void;
  onDelete?: (agent: CustomAgent) => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const [name, setName] = useState(initial?.name ?? "");
  const [avatarSeed, setAvatarSeed] = useState(
    initial?.avatarSeed ?? `agent-${Math.random().toString(36).slice(2, 8)}`,
  );
  const [detection, setDetection] = useState(
    initial?.detectionCommand ?? "",
  );
  const [template, setTemplate] = useState(
    initial?.commandTemplate ?? "",
  );
  const [format, setFormat] = useState<"plain" | "ndjson" | "json">(
    initial?.outputFormat ?? "plain",
  );
  const [env, setEnv] = useState(initial?.env ?? "");
  const [docUrl, setDocUrl] = useState(initial?.docUrl ?? "");
  const [busy, setBusy] = useState(false);
  const [testing, setTesting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [test, setTest] = useState<AgentTestResult | null>(null);

  function input(): CustomAgentInput {
    return {
      id: initial?.id ?? null,
      name: name.trim(),
      avatarSeed: avatarSeed.trim() || name.trim(),
      detectionCommand: detection.trim(),
      commandTemplate: template.trim(),
      outputFormat: format,
      env: env.trim() || "{}",
      docUrl: docUrl.trim(),
    };
  }

  async function runTest() {
    if (!template.trim() || testing) return;
    setTesting(true);
    setError(null);
    setTest(null);
    try {
      setTest(await invoke<AgentTestResult>("test_custom_agent", { input: input() }));
    } catch (testError) {
      setError(errorMessage(testError));
    } finally {
      setTesting(false);
    }
  }

  async function save() {
    if (!name.trim() || !template.trim() || busy) return;
    setBusy(true);
    setError(null);
    try {
      const saved = await invoke<CustomAgent>("custom_agent_save", {
        input: input(),
      });
      await onSaved(saved);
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
        className="modal modal--custom-agent"
        role="dialog"
        aria-modal="true"
        aria-labelledby="custom-agent-title"
        onClick={(event) => event.stopPropagation()}
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Plus size={18} strokeWidth={1.5} />
            </span>
            <h2 id="custom-agent-title">
              {initial ? t("fleet.editAgent") : t("fleet.addAgent")}
            </h2>
          </div>
          <button
            type="button"
            className="icon-button"
            onClick={onClose}
            aria-label={t("common.close")}
          >
            <X size={17} strokeWidth={1.5} />
          </button>
        </header>

        <div className="modal-body custom-agent-body">
          <div className="custom-agent-identity">
            <DotAvatar seed={avatarSeed || name || "agent"} size={54} name={name} />
            <div>
              <button
                type="button"
                className="text-button"
                onClick={() =>
                  setAvatarSeed(`agent-${Math.random().toString(36).slice(2, 10)}`)
                }
              >
                <RefreshCw size={13} /> {t("fleet.regenerateAvatar")}
              </button>
              <input
                value={avatarSeed}
                onChange={(event) => setAvatarSeed(event.target.value)}
                aria-label={t("fleet.avatarSeed")}
                placeholder={t("fleet.avatarSeed")}
              />
            </div>
          </div>

          <label className="field">
            <span>{t("fleet.agentName")}</span>
            <input
              value={name}
              autoFocus
              onChange={(event) => setName(event.target.value)}
              placeholder="Mon agent"
            />
          </label>

          <label className="field">
            <span>{t("fleet.detectionCommand")}</span>
            <input
              value={detection}
              onChange={(event) => setDetection(event.target.value)}
              placeholder="monagent --version"
            />
            <span className="field-hint">{t("fleet.detectionHint")}</span>
          </label>

          <label className="field">
            <span>{t("fleet.commandTemplate")}</span>
            <textarea
              value={template}
              rows={4}
              onChange={(event) => setTemplate(event.target.value)}
              placeholder={'monagent run --prompt "{{mission}}" --cwd "{{cwd}}"'}
            />
            <span className="field-hint">{t("fleet.templateHint")}</span>
          </label>

          <div className="custom-agent-row">
            <label className="field">
              <span>{t("fleet.outputFormat")}</span>
              <select
                value={format}
                onChange={(event) =>
                  setFormat(event.target.value as "plain" | "ndjson" | "json")
                }
              >
                <option value="plain">plain</option>
                <option value="ndjson">ndjson</option>
                <option value="json">json</option>
              </select>
            </label>
            <label className="field">
              <span>{t("fleet.docUrl")}</span>
              <input
                value={docUrl}
                onChange={(event) => setDocUrl(event.target.value)}
                placeholder="https://…"
              />
            </label>
          </div>

          <label className="field">
            <span>{t("fleet.env")}</span>
            <textarea
              value={env}
              rows={2}
              onChange={(event) => setEnv(event.target.value)}
              placeholder={'{"API_KEY":"…"}'}
            />
            <span className="field-hint">{t("fleet.envHint")}</span>
          </label>

          {test && (
            <div
              className={`agent-test-result ${test.success ? "is-ok" : "is-error"}`}
            >
              <header>
                <strong>
                  {test.success ? t("fleet.testOk") : t("fleet.testFailed")}
                </strong>
                <span>
                  {test.durationMs} ms
                  {test.fileCreated ? ` · ${t("fleet.testFile")}` : ""}
                </span>
              </header>
              <pre>{test.output || t("fleet.testNoOutput")}</pre>
            </div>
          )}

          {error && (
            <p className="mission-error" role="alert">
              {error}
            </p>
          )}

          <div className="modal-actions custom-agent-actions">
            {initial && onDelete && (
              <button
                type="button"
                className="text-button agent-delete"
                onClick={() => onDelete(initial)}
              >
                <Trash2 size={13} /> {t("fleet.deleteAgent")}
              </button>
            )}
            <span className="agent-card-spacer" />
            <button
              type="button"
              className="cta-button"
              onClick={() => void runTest()}
              disabled={!template.trim() || testing}
            >
              <FlaskConical size={14} strokeWidth={1.6} />
              {testing ? t("fleet.testing") : t("fleet.testAgent")}
            </button>
            <button
              type="button"
              className="cta-button cta-primary"
              onClick={() => void save()}
              disabled={!name.trim() || !template.trim() || busy}
            >
              <Save size={14} strokeWidth={1.6} />
              {t("common.save")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
