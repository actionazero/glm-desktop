import { useEffect, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  ArrowUp,
  FileText,
  Paperclip,
  RotateCcw,
  Square,
  X,
} from "lucide-react";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { translate } from "../i18n";

function formatSize(bytes: number): string {
  if (bytes >= 1_000_000) return `${(bytes / 1_000_000).toFixed(1)} Mo`;
  if (bytes >= 1_000) return `${Math.round(bytes / 1_000)} ko`;
  return `${bytes} o`;
}

export function Composer() {
  const locale = useAppStore((state) => state.locale);
  const runtime = useAppStore((state) => state.runtime);
  const status = useChatStore((state) => state.status);
  const send = useChatStore((state) => state.send);
  const stop = useChatStore((state) => state.stop);
  const models = useChatStore((state) => state.models);
  const modelsError = useChatStore((state) => state.modelsError);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const refreshModels = useChatStore((state) => state.refreshModels);
  const attachments = useChatStore((state) => state.attachments);
  const attachFile = useChatStore((state) => state.attachFile);
  const removeAttachment = useChatStore((state) => state.removeAttachment);

  const t = (key: Parameters<typeof translate>[1]) => translate(locale, key);
  const [value, setValue] = useState("");
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const streaming = status === "streaming";

  useEffect(() => {
    const element = textareaRef.current;
    if (!element) return;
    element.style.height = "auto";
    element.style.height = `${Math.min(element.scrollHeight, 240)}px`;
  }, [value]);

  // Brouillon poussé par la recherche web.
  useEffect(() => {
    function onDraft(event: Event) {
      const detail = (event as CustomEvent<string>).detail;
      if (typeof detail !== "string") return;
      setValue((current) => (current ? `${current}\n\n${detail}` : detail));
      textareaRef.current?.focus();
    }
    window.addEventListener("glm:composer-draft", onDraft);
    return () => window.removeEventListener("glm:composer-draft", onDraft);
  }, []);

  const disabled = runtime !== "tauri" || !selectedModel;
  const placeholder =
    runtime !== "tauri"
      ? t("composer.browser")
      : modelsError
        ? t("composer.ollamaDown")
        : models.length === 0
          ? t("composer.noModel")
          : t("composer.placeholder");

  async function pickFile() {
    if (runtime !== "tauri") return;
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        title: t("composer.attach"),
      });
      if (typeof selected === "string") void attachFile(selected);
    } catch {
      // boîte de dialogue annulée ou indisponible
    }
  }

  function submit() {
    const text = value.trim();
    if (!text || disabled || streaming) return;
    setValue("");
    void send(text);
  }

  return (
    <div className="composer-wrap">
      {attachments.length > 0 && (
        <div className="composer-attachments">
          {attachments.map((attachment) => (
            <span className="attachment-chip" key={attachment.id}>
              <FileText size={13} strokeWidth={1.5} />
              <span className="attachment-name">{attachment.name}</span>
              <span className="attachment-size">
                {attachment.kind === "image"
                  ? t("composer.imageSoon")
                  : formatSize(attachment.size)}
              </span>
              <button
                type="button"
                className="attachment-remove"
                onClick={() => void removeAttachment(attachment.id)}
                title={t("composer.removeAttachment")}
                aria-label={t("composer.removeAttachment")}
              >
                <X size={12} />
              </button>
            </span>
          ))}
        </div>
      )}

      <form
        className="composer"
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <button
          type="button"
          className="icon-button composer-attach"
          title={t("composer.attach")}
          aria-label={t("composer.attach")}
          onClick={() => void pickFile()}
        >
          <Paperclip size={18} strokeWidth={1.5} />
        </button>

        <textarea
          id="composer-input"
          ref={textareaRef}
          className="composer-input"
          value={value}
          rows={1}
          autoFocus
          placeholder={placeholder}
          disabled={disabled}
          onChange={(event) => setValue(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              submit();
            }
          }}
        />

        {streaming ? (
          <button
            type="button"
            className="composer-send composer-stop"
            onClick={() => void stop()}
            title={t("composer.stop")}
            aria-label={t("composer.stop")}
          >
            <Square size={16} strokeWidth={2} />
          </button>
        ) : (
          <button
            type="submit"
            className="composer-send"
            disabled={!value.trim() || disabled}
            title={t("composer.send")}
            aria-label={t("composer.send")}
          >
            <ArrowUp size={18} strokeWidth={2} />
          </button>
        )}
      </form>

      <div className="composer-meta">
        <span className="composer-hint">{t("composer.hint")}</span>
        <span className="composer-model">
          {selectedModel ?? "—"}
          {modelsError && (
            <button
              type="button"
              className="composer-retry"
              onClick={() => void refreshModels()}
              title={t("model.refresh")}
              aria-label={t("model.refresh")}
            >
              <RotateCcw size={12} strokeWidth={1.8} />
            </button>
          )}
        </span>
      </div>
    </div>
  );
}
