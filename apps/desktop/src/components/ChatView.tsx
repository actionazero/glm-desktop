import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Bot, RotateCcw, Sparkles, Users } from "lucide-react";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { translate } from "../i18n";
import { DotAvatar } from "./DotAvatar";

const MessageList = lazy(() =>
  import("./MessageList").then((module) => ({ default: module.MessageList })),
);

export function ChatView() {
  const locale = useAppStore((state) => state.locale);
  const togglePanel = useAppStore((state) => state.togglePanel);
  const messages = useChatStore((state) => state.messages);
  const activeSessionId = useChatStore((state) => state.activeSessionId);
  const activeBot = useChatStore((state) => state.activeBot);
  const stream = useChatStore((state) => state.stream);
  const ready = useChatStore((state) => state.ready);
  const modelsError = useChatStore((state) => state.modelsError);
  const refreshModels = useChatStore((state) => state.refreshModels);
  const loading = useChatStore((state) => state.status === "loading");
  const setView = useAppStore((state) => state.setView);
  const t = (key: Parameters<typeof translate>[1]) => translate(locale, key);

  const scrollRef = useRef<HTMLDivElement>(null);
  const [summary, setSummary] = useState<string | null>(null);

  useEffect(() => {
    if (!activeSessionId) {
      setSummary(null);
      return;
    }
    let cancelled = false;
    void invoke<string | null>("get_session_summary", {
      sessionId: activeSessionId,
    })
      .then((value) => {
        if (!cancelled) setSummary(value ?? null);
      })
      .catch(() => {
        if (!cancelled) setSummary(null);
      });
    return () => {
      cancelled = true;
    };
  }, [activeSessionId]);

  const empty = messages.length === 0 && !stream;

  return (
    <div className="chat-scroll" ref={scrollRef}>
      <div className="chat-column">
        {!empty && summary && (
          <details className="session-summary">
            <summary>{t("chat.summary")}</summary>
            <p>{summary}</p>
          </details>
        )}
        {!ready || loading ? (
          <div className="chat-loading" role="status">
            <span className="skeleton-line" />
            <span className="skeleton-line" />
            <span className="skeleton-line" />
          </div>
        ) : empty ? (
          <section className="empty-state" aria-labelledby="empty-title">
            <div className="dot-stage">
              <span className="dot-stage-halo" aria-hidden="true" />
              <DotAvatar
                seed={activeBot?.avatarSeed ?? "glm"}
                size={132}
                glow
                name={activeBot?.name ?? "GLM"}
              />
            </div>

            <h2 id="empty-title" className="empty-title">
              {translate(locale, "empty.title", {
                name: activeBot?.name ?? "GLM",
              })}
            </h2>
            <p className="empty-subtitle">{t("empty.subtitle")}</p>

            {modelsError && (
              <div className="empty-warning" role="alert">
                <p>{t("empty.ollamaDown")}</p>
                <button
                  type="button"
                  className="cta-button"
                  onClick={() => void refreshModels()}
                >
                  <RotateCcw size={15} strokeWidth={1.5} />
                  {t("common.retry")}
                </button>
              </div>
            )}

            <div className="empty-actions">
              <button
                type="button"
                className="cta-button cta-primary"
                onClick={() => {
                  document.getElementById("composer-input")?.focus();
                }}
              >
                <Sparkles size={16} strokeWidth={1.5} />
                {t("empty.cta.chat")}
              </button>
              <button
                type="button"
                className="cta-button"
                onClick={() => setView("bots")}
              >
                <Bot size={16} strokeWidth={1.5} />
                {t("empty.cta.bots")}
              </button>
              <button
                type="button"
                className="cta-button"
                onClick={() => togglePanel("fleet")}
              >
                <Users size={16} strokeWidth={1.5} />
                {t("empty.cta.fleet")}
              </button>
            </div>

            <span className="empty-hint">{t("empty.hint")}</span>

          </section>
        ) : (
          <Suspense
            fallback={
              <div className="chat-loading" role="status">
                <span className="skeleton-line" />
                <span className="skeleton-line" />
                <span className="skeleton-line" />
              </div>
            }
          >
            <MessageList scrollRef={scrollRef} />
          </Suspense>
        )}
      </div>
    </div>
  );
}
