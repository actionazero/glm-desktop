import { useEffect, useRef } from "react";
import { AlertTriangle, Check, RefreshCw } from "lucide-react";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { translate, type MessageKey } from "../i18n";

function formatSize(bytes: number, locale: string): string {
  if (!bytes) return "";
  const value = bytes / 1_000_000_000;
  return `${value.toFixed(1)} ${locale === "fr" ? "Go" : "GB"}`;
}

const RECOMMENDED = ["qwen3:8b", "qwen2.5-coder:7b", "gemma3:4b"];

const OVERHEAD_MIB = 800;

function gib(mib: number): string {
  return `${(mib / 1024).toFixed(1)}`;
}

export function ModelPicker({ onClose }: { onClose: () => void }) {
  const locale = useAppStore((state) => state.locale);
  const models = useChatStore((state) => state.models);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const modelsError = useChatStore((state) => state.modelsError);
  const modelsLoading = useChatStore((state) => state.modelsLoading);
  const refreshModels = useChatStore((state) => state.refreshModels);
  const setModel = useChatStore((state) => state.setModel);
  const hardware = useChatStore((state) => state.hardware);
  const refreshHardware = useChatStore((state) => state.refreshHardware);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!hardware) void refreshHardware();
  }, [hardware, refreshHardware]);

  const freeMib = hardware?.gpu?.freeMib ?? hardware?.ramAvailableMib ?? 0;
  const totalMib = hardware?.gpu?.totalMib ?? hardware?.ramTotalMib ?? 0;

  const missingRecommended = RECOMMENDED.filter(
    (name) => !models.some((model) => model.name === name),
  );

  const t = (key: MessageKey) => translate(locale, key);

  useEffect(() => {
    function onPointerDown(event: MouseEvent) {
      if (ref.current && !ref.current.contains(event.target as Node)) onClose();
    }
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") onClose();
    }
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [onClose]);

  return (
    <div
      className="model-popover"
      ref={ref}
      role="dialog"
      aria-label={t("model.title")}
    >
      <header className="model-popover-header">
        <span>{t("model.title")}</span>
        <button
          type="button"
          className="icon-button"
          onClick={() => void refreshModels()}
          title={t("model.refresh")}
          aria-label={t("model.refresh")}
          disabled={modelsLoading}
        >
          <RefreshCw
            size={15}
            strokeWidth={1.6}
            className={modelsLoading ? "spin" : undefined}
          />
        </button>
      </header>

      {modelsError && (
        <p className="model-error" role="alert">
          {t("model.unreachable").replace("{url}", "127.0.0.1:11434")}
        </p>
      )}

      {hardware && (
        <p className="model-budget">
          {hardware.gpu
            ? translate(locale, "model.budgetVram", {
                free: gib(freeMib),
                total: gib(totalMib),
              })
            : translate(locale, "model.budgetRam", { free: gib(freeMib) })}
          <span>{t("model.oneAtATime")}</span>
        </p>
      )}

      <ul className="model-list">
        {models.map((model) => {
          const requiredMib = Math.round(model.size / (1024 * 1024)) + OVERHEAD_MIB;
          const exceeds = freeMib > 0 && requiredMib > freeMib;
          return (
            <li key={model.name}>
              <button
                type="button"
                className={`model-option ${
                  model.name === selectedModel ? "is-selected" : ""
                } ${exceeds ? "is-over-budget" : ""}`}
                onClick={() => {
                  setModel(model.name);
                  onClose();
                }}
                title={exceeds ? t("model.exceeds") : undefined}
              >
                <span className="model-option-main">
                  <span className="model-option-name">{model.name}</span>
                  <span className="model-option-meta">
                    {[model.parameterSize, model.quantization, formatSize(model.size, locale)]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                </span>
                {exceeds ? (
                  <AlertTriangle
                    size={15}
                    strokeWidth={1.8}
                    className="model-warning"
                    aria-label={t("model.exceeds")}
                  />
                ) : (
                  model.name === selectedModel && (
                    <Check size={15} strokeWidth={2} />
                  )
                )}
              </button>
            </li>
          );
        })}
      </ul>

      {missingRecommended.length > 0 && (
        <details className="model-recommended">
          <summary>{t("model.recommended")}</summary>
          <ul>
            {missingRecommended.map((name) => (
              <li key={name}>
                <code>ollama pull {name}</code>
              </li>
            ))}
          </ul>
        </details>
      )}

      {models.length === 0 && !modelsLoading && !modelsError && (
        <p className="model-empty">{t("model.empty")}</p>
      )}
    </div>
  );
}
