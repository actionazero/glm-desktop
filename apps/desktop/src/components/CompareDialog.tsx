import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Copy, GitCompareArrows, MessageSquarePlus, Square, X } from "lucide-react";
import type { CompareDone, CompareDelta, CompareTarget, Session } from "@glm/shared";
import { IPC_EVENTS } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { errorMessage, inTauri } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { isChatModelName } from "../lib/models";
import { Markdown } from "./Markdown";
import { trapFocus } from "../lib/focusTrap";

interface SideState {
  providerId: string;
  model: string;
  content: string;
  reasoning: string;
  pending: boolean;
  done: boolean;
  stopped: boolean;
  error: string | null;
  latencyMs: number | null;
  firstTokenMs: number | null;
  promptTokens: number;
  evalTokens: number;
  costUsd: number;
}

interface ModelOption extends CompareTarget {
  key: string;
  label: string;
  providerName: string;
}

function emptySide(target: CompareTarget | null): SideState {
  return {
    providerId: target?.providerId ?? "",
    model: target?.model ?? "",
    content: "",
    reasoning: "",
    pending: false,
    done: false,
    stopped: false,
    error: null,
    latencyMs: null,
    firstTokenMs: null,
    promptTokens: 0,
    evalTokens: 0,
    costUsd: 0,
  };
}

export function CompareDialog() {
  const open = useAppStore((state) => state.compareOpen);
  const setOpen = useAppStore((state) => state.setCompareOpen);
  const locale = useAppStore((state) => state.locale);
  const setView = useAppStore((state) => state.setView);
  const modelGroups = useChatStore((state) => state.modelGroups);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const selectedProviderId = useChatStore((state) => state.selectedProviderId);
  const loadAllModels = useChatStore((state) => state.loadAllModels);
  const openSession = useChatStore((state) => state.openSession);
  const setModel = useChatStore((state) => state.setModel);
  const dialogRef = useRef<HTMLDivElement>(null);
  const previousFocus = useRef<HTMLElement | null>(null);
  const comparisonRef = useRef<string | null>(null);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const options = useMemo<ModelOption[]>(() => {
    const list: ModelOption[] = [];
    for (const group of modelGroups ?? []) {
      for (const model of group.models) {
        if (!isChatModelName(model.name)) continue;
        list.push({
          providerId: group.providerId,
          model: model.name,
          key: `${group.providerId}::${model.name}`,
          providerName: group.providerName,
          label: `${group.providerName} — ${model.name}`,
        });
      }
    }
    return list;
  }, [modelGroups]);

  const [targetA, setTargetA] = useState<CompareTarget | null>(null);
  const [targetB, setTargetB] = useState<CompareTarget | null>(null);
  const [prompt, setPrompt] = useState("");
  const [sideA, setSideA] = useState<SideState>(() => emptySide(null));
  const [sideB, setSideB] = useState<SideState>(() => emptySide(null));
  const [running, setRunning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const targetKey = (target: CompareTarget | null) =>
    target ? `${target.providerId}::${target.model}` : "";

  const selectTarget = (raw: string): CompareTarget | null => {
    const option = options.find((entry) => entry.key === raw);
    return option ? { providerId: option.providerId, model: option.model } : null;
  };

  useEffect(() => {
    if (!open) return;
    previousFocus.current = document.activeElement as HTMLElement | null;
    setPrompt("");
    setError(null);
    setNotice(null);
    setRunning(false);
    comparisonRef.current = null;
    setTargetA(null);
    setTargetB(null);
    setSideA(emptySide(null));
    setSideB(emptySide(null));
    void loadAllModels();
    return () => {
      const previous = previousFocus.current;
      if (previous?.isConnected) previous.focus();
    };
  }, [open, loadAllModels]);

  useEffect(() => {
    if (!open || options.length === 0 || (targetA && targetB)) return;
    const preferred =
      options.find(
        (entry) => entry.providerId === selectedProviderId && entry.model === selectedModel,
      ) ?? options[0];
    const other = options.find((entry) => entry.key !== preferred?.key) ?? options[0];
    const first = preferred ? { providerId: preferred.providerId, model: preferred.model } : null;
    const second = other ? { providerId: other.providerId, model: other.model } : null;
    if (!targetA && first) {
      setTargetA(first);
      setSideA((current) => (current.content ? current : emptySide(first)));
    }
    if (!targetB && second) {
      setTargetB(second);
      setSideB((current) => (current.content ? current : emptySide(second)));
    }
  }, [open, options, targetA, targetB, selectedModel, selectedProviderId]);

  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") closeDialog();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  useEffect(() => {
    if (!open || !inTauri()) return;
    const listeners = Promise.all([
      listen<CompareDelta>(IPC_EVENTS.compareDelta, (event) => {
        const payload = event.payload;
        if (comparisonRef.current && payload.comparisonId !== comparisonRef.current) return;
        if (!comparisonRef.current) comparisonRef.current = payload.comparisonId;
        const update = (current: SideState): SideState =>
          payload.thinking
            ? { ...current, reasoning: current.reasoning + payload.delta }
            : { ...current, content: current.content + payload.delta };
        if (payload.side === "a") setSideA(update);
        else setSideB(update);
      }),
      listen<CompareDone>(IPC_EVENTS.compareDone, (event) => {
        const payload = event.payload;
        if (comparisonRef.current && payload.comparisonId !== comparisonRef.current) return;
        comparisonRef.current = payload.comparisonId;
        const update = (current: SideState): SideState => ({
          ...current,
          providerId: payload.providerId,
          model: payload.model,
          content: payload.content,
          reasoning: payload.reasoning,
          pending: false,
          done: true,
          stopped: payload.stopped,
          error: payload.error,
          latencyMs: payload.latencyMs,
          firstTokenMs: payload.firstTokenMs,
          promptTokens: payload.usage.promptTokens,
          evalTokens: payload.usage.evalTokens,
          costUsd: payload.costUsd,
        });
        if (payload.side === "a") setSideA(update);
        else setSideB(update);
      }),
    ]);
    return () => {
      void listeners.then((unlisten) => unlisten.forEach((fn) => fn()));
    };
  }, [open]);

  useEffect(() => {
    if (!running) return;
    if ((sideA.done || sideA.error) && (sideB.done || sideB.error)) {
      setRunning(false);
    }
  }, [running, sideA.done, sideA.error, sideB.done, sideB.error]);

  async function start() {
    if (!prompt.trim() || !targetA || !targetB || running) return;
    setError(null);
    setNotice(null);
    setSideA({ ...emptySide(targetA), pending: true });
    setSideB({ ...emptySide(targetB), pending: true });
    setRunning(true);
    comparisonRef.current = null;
    try {
      const id = await invoke<string>("model_compare_start", {
        prompt: prompt.trim(),
        targetA,
        targetB,
      });
      comparisonRef.current = id;
    } catch (startError) {
      setRunning(false);
      setSideA(emptySide(targetA));
      setSideB(emptySide(targetB));
      setError(errorMessage(startError));
    }
  }

  async function cancel() {
    const id = comparisonRef.current;
    if (!id) return;
    try {
      await invoke<boolean>("model_compare_cancel", { comparisonId: id });
    } catch (cancelError) {
      setError(errorMessage(cancelError));
    }
  }

  function closeDialog() {
    if (running) void cancel();
    setOpen(false);
  }

  async function copySide(side: SideState) {
    if (!side.content) return;
    try {
      await navigator.clipboard.writeText(side.content);
      setNotice(t("compare.copied"));
    } catch (copyError) {
      setError(errorMessage(copyError));
    }
  }

  async function continueInChat(side: SideState) {
    if (!side.content || !prompt.trim()) return;
    try {
      const session = await invoke<Session>("model_compare_save_session", {
        prompt: prompt.trim(),
        providerId: side.providerId || null,
        model: side.model,
        content: side.content,
        reasoning: side.reasoning || null,
        promptTokens: side.promptTokens,
        evalTokens: side.evalTokens,
        costUsd: side.costUsd,
      });
      useChatStore.setState((state) => ({
        sessions: [session, ...state.sessions.filter((item) => item.id !== session.id)],
      }));
      setModel(side.model, side.providerId || undefined, null, null);
      setOpen(false);
      setView("chat");
      await openSession(session.id).catch(() => undefined);
    } catch (saveError) {
      setError(errorMessage(saveError));
    }
  }

  function formatCost(value: number): string {
    if (!value) return "$0";
    return value < 0.01 ? `$${value.toFixed(4)}` : `$${value.toFixed(2)}`;
  }

  if (!open) return null;

  const renderSide = (side: SideState, titleKey: MessageKey) => {
    const target = side.model
      ? { providerId: side.providerId, model: side.model }
      : titleKey === "compare.sideA"
        ? targetA
        : targetB;
    const label =
      options.find(
        (entry) => entry.providerId === target?.providerId && entry.model === target?.model,
      )?.label ?? side.model;
    return (
      <section
        className={`compare-pane ${side.done ? "is-done" : ""}`}
        data-testid={`compare-pane-${titleKey === "compare.sideA" ? "a" : "b"}`}
      >
        <header className="compare-pane-head">
          <span className="compare-side-badge">{t(titleKey)}</span>
          <strong>{label || t("compare.noModel")}</strong>
        </header>
        {(side.latencyMs != null || side.done) && (
          <div className="compare-stats">
            {side.latencyMs != null && <span>{t("compare.latency", { ms: side.latencyMs })}</span>}
            {side.firstTokenMs != null && (
              <span>{t("compare.firstToken", { ms: side.firstTokenMs })}</span>
            )}
            <span>
              {t("compare.tokens", {
                prompt: side.promptTokens,
                eval: side.evalTokens,
              })}
            </span>
            <span>{formatCost(side.costUsd)}</span>
          </div>
        )}
        {side.error && (
          <p className="mission-error" role="alert">
            {side.error}
          </p>
        )}
        {side.reasoning && (
          <details className="compare-reasoning">
            <summary>{t("compare.reasoning")}</summary>
            <Markdown content={side.reasoning} />
          </details>
        )}
        <div className="compare-content">
          {side.content ? (
            <Markdown content={side.content} />
          ) : side.pending || side.error ? (
            <p className="compare-placeholder">
              {side.pending ? t("compare.waiting") : t("compare.noResponse")}
            </p>
          ) : (
            <p className="compare-placeholder">{t("compare.empty")}</p>
          )}
        </div>
        {side.done && side.content && (
          <footer className="compare-pane-actions">
            <button type="button" className="text-button" onClick={() => void copySide(side)}>
              <Copy size={13} strokeWidth={1.6} />
              {t("compare.copy")}
            </button>
            <button
              type="button"
              className="cta-button"
              onClick={() => void continueInChat(side)}
              data-testid={`compare-continue-${titleKey === "compare.sideA" ? "a" : "b"}`}
            >
              <MessageSquarePlus size={13} strokeWidth={1.6} />
              {t("compare.continue")}
            </button>
          </footer>
        )}
      </section>
    );
  };

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onClick={(event) => {
        if (event.target === event.currentTarget) closeDialog();
      }}
    >
      <div
        ref={dialogRef}
        onKeyDownCapture={(event) => trapFocus(event, dialogRef.current)}
        className="modal modal--compare"
        role="dialog"
        aria-modal="true"
        aria-labelledby="compare-title"
        data-testid="compare-dialog"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <GitCompareArrows size={18} strokeWidth={1.5} />
            </span>
            <h2 id="compare-title">{t("compare.title")}</h2>
          </div>
          <button
            type="button"
            className="icon-button"
            onClick={closeDialog}
            aria-label={t("common.close")}
          >
            <X size={17} strokeWidth={1.5} />
          </button>
        </header>
        <div className="modal-body compare-body">
          <p className="settings-footnote">{t("compare.hint")}</p>
          <label className="field">
            <span>{t("compare.prompt")}</span>
            <textarea
              rows={4}
              value={prompt}
              disabled={running}
              placeholder={t("compare.promptPlaceholder")}
              onChange={(event) => setPrompt(event.target.value)}
              data-testid="compare-prompt"
            />
          </label>
          <div className="compare-targets">
            <label className="field">
              <span>{t("compare.sideA")}</span>
              <select
                value={targetKey(targetA)}
                disabled={running}
                onChange={(event) => setTargetA(selectTarget(event.target.value))}
                data-testid="compare-target-a"
              >
                <option value="">{t("compare.selectModel")}</option>
                {options.map((option) => (
                  <option key={option.key} value={option.key}>
                    {option.label}
                  </option>
                ))}
              </select>
            </label>
            <label className="field">
              <span>{t("compare.sideB")}</span>
              <select
                value={targetKey(targetB)}
                disabled={running}
                onChange={(event) => setTargetB(selectTarget(event.target.value))}
                data-testid="compare-target-b"
              >
                <option value="">{t("compare.selectModel")}</option>
                {options.map((option) => (
                  <option key={option.key} value={option.key}>
                    {option.label}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <div className="compare-toolbar">
            <button
              type="button"
              className="cta-button cta-primary"
              disabled={running || !prompt.trim() || !targetA || !targetB}
              onClick={() => void start()}
              data-testid="compare-start"
            >
              <GitCompareArrows size={14} strokeWidth={1.7} />
              {running ? t("compare.running") : t("compare.start")}
            </button>
            {running && (
              <button
                type="button"
                className="cta-button"
                onClick={() => void cancel()}
                data-testid="compare-cancel"
              >
                <Square size={12} strokeWidth={2} />
                {t("compare.cancel")}
              </button>
            )}
            {notice && (
              <span className="settings-footnote" role="status">
                {notice}
              </span>
            )}
          </div>
          {error && (
            <p className="mission-error" role="alert" data-testid="compare-error">
              {error}
            </p>
          )}
          <div className="compare-grid">
            {renderSide(sideA, "compare.sideA")}
            {renderSide(sideB, "compare.sideB")}
          </div>
        </div>
      </div>
    </div>
  );
}
