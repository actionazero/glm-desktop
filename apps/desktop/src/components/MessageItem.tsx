import { memo, useMemo, useState } from "react";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import {
  BookOpen,
  Boxes,
  Check,
  Copy,
  FileText,
  GitBranch,
  Pencil,
  RefreshCw,
  ShieldAlert,
  Square,
  Volume2,
  Wrench,
  X,
} from "lucide-react";
import type { Bot, ChatMessage } from "@glm/shared";
import { DotAvatar } from "./DotAvatar";
import { Markdown } from "./Markdown";
import { extractArtifacts } from "../lib/artifacts";
import { connectionFromToolName } from "../lib/connections";
import { ConnectorIcon } from "../lib/connectorIcons";
import { documentSourcesFromToolCalls } from "../lib/documents";
import { useChatStore } from "../store/chat";
import { useAppStore } from "../store/app";
import { useVoiceStore } from "../store/voice";
import { translate, type MessageKey } from "../i18n";

function useT() {
  const locale = useAppStore((state) => state.locale);
  return (key: MessageKey, vars?: Record<string, string | number>) => translate(locale, key, vars);
}

function formatTime(timestamp: number, locale: string): string {
  return new Date(timestamp).toLocaleTimeString(locale, {
    hour: "2-digit",
    minute: "2-digit",
  });
}

export const MessageItem = memo(function MessageItem({
  message,
  bot,
  hidden = false,
}: {
  message: ChatMessage;
  bot?: Bot | null;
  hidden?: boolean;
}) {
  const t = useT();
  const locale = useAppStore((state) => state.locale);
  const status = useChatStore((state) => state.status);
  const regenerate = useChatStore((state) => state.regenerate);
  const edit = useChatStore((state) => state.edit);
  const branch = useChatStore((state) => state.branch);
  const setArtifact = useAppStore((state) => state.setArtifact);
  const togglePanel = useAppStore((state) => state.togglePanel);
  const voice = useChatStore((state) => state.voice);
  const speakingMessageId = useVoiceStore((state) => state.speakingMessageId);
  const toggleMessageSpeech = useVoiceStore((state) => state.toggleMessageSpeech);
  const allToolCalls = useChatStore((state) => state.toolCalls);
  const toolCalls = useMemo(
    () => allToolCalls.filter((call) => call.messageId === message.id),
    [allToolCalls, message.id],
  );
  const messageRagSources = useChatStore((state) => state.ragSources[message.id]);
  const [copied, setCopied] = useState(false);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(message.content);

  const artifacts = message.role === "assistant" ? extractArtifacts(message.content) : [];
  const connectionSources = useMemo(() => {
    const sources = new Set<string>();
    for (const call of toolCalls) {
      const id = connectionFromToolName(call.name);
      if (id) sources.add(id);
    }
    return [...sources];
  }, [toolCalls]);
  const documentSources = useMemo(() => documentSourcesFromToolCalls(toolCalls), [toolCalls]);
  const flaggedCalls = useMemo(
    () => toolCalls.filter((call) => (call.injectionSeverity ?? 0) > 0),
    [toolCalls],
  );
  const flaggedSeverity = useMemo(
    () => Math.max(0, ...flaggedCalls.map((call) => call.injectionSeverity ?? 0)),
    [flaggedCalls],
  );

  if (hidden) return null;
  if (!message.content && message.role === "assistant") return null;

  async function copy() {
    try {
      await navigator.clipboard.writeText(message.content);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    } catch {
      setCopied(false);
    }
  }

  if (message.role === "user") {
    return (
      <article className="message message--user">
        <div className="message__user-wrap">
          {editing ? (
            <form
              className="message-edit"
              onSubmit={(event) => {
                event.preventDefault();
                if (!draft.trim()) return;
                setEditing(false);
                void edit(message.id, draft);
              }}
            >
              <textarea
                value={draft}
                rows={3}
                autoFocus
                onChange={(event) => setDraft(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === "Escape") {
                    setEditing(false);
                    setDraft(message.content);
                  }
                }}
              />
              <div className="message-edit-actions">
                <button
                  type="button"
                  className="text-button"
                  onClick={() => {
                    setEditing(false);
                    setDraft(message.content);
                  }}
                >
                  <X size={14} /> {t("message.cancel")}
                </button>
                <button
                  type="submit"
                  className="text-button is-primary"
                  disabled={!draft.trim() || status === "streaming"}
                >
                  {t("message.save")}
                </button>
              </div>
            </form>
          ) : (
            <div className="message__bubble">{message.content}</div>
          )}

          {!editing && message.skills && message.skills.length > 0 && (
            <div className="message-skills">
              {message.skills.map((skill) => (
                <div className="message-skill" key={skill.id}>
                  <span className="message-skill-pill">
                    <BookOpen size={12} strokeWidth={1.6} />
                    {t("message.skillUsed", { name: skill.name })}
                    <span className="message-skill-score">
                      {t("message.skillScore", {
                        percent: Math.round(skill.score * 100),
                      })}
                    </span>
                  </span>
                  <details className="message-skill-details">
                    <summary>{t("message.skillDetails")}</summary>
                    <pre>{skill.content}</pre>
                  </details>
                </div>
              ))}
            </div>
          )}

          {!editing && (
            <div className="message__actions">
              <button
                type="button"
                className="message-action"
                onClick={copy}
                title={t("message.copy")}
                aria-label={t("message.copy")}
              >
                {copied ? <Check size={14} /> : <Copy size={14} />}
              </button>
              <button
                type="button"
                className="message-action"
                onClick={() => {
                  setDraft(message.content);
                  setEditing(true);
                }}
                title={t("message.edit")}
                aria-label={t("message.edit")}
              >
                <Pencil size={14} />
              </button>
              <button
                type="button"
                className="message-action"
                onClick={() => void branch(message.id)}
                title={t("message.branch")}
                aria-label={t("message.branch")}
              >
                <GitBranch size={14} />
              </button>
            </div>
          )}
        </div>
      </article>
    );
  }

  return (
    <article className="message message--assistant">
      <DotAvatar seed={bot?.avatarSeed ?? "glm"} size={32} name={bot?.name ?? "GLM"} />
      <div className="message__body">
        <header className="message__meta">
          <strong>{bot?.name ?? "GLM"}</strong>
          <span className="message__time">{formatTime(message.createdAt, locale)}</span>
          {message.model && <span className="message__model">{message.model}</span>}
          {message.tokensOut !== null && message.tokensOut > 0 && (
            <span className="message__tokens">
              {message.tokensIn ?? 0} → {message.tokensOut} tokens
            </span>
          )}
          {message.costUsd != null && message.costUsd > 0 && (
            <span className="message__cost">
              ${message.costUsd < 0.0001 ? message.costUsd.toFixed(6) : message.costUsd.toFixed(4)}
            </span>
          )}
        </header>

        {flaggedCalls.length > 0 && (
          <details className="injection-banner">
            <summary>
              <ShieldAlert size={14} strokeWidth={1.7} />
              <span>{t("message.suspiciousContent")}</span>
              <span className="injection-banner-severity">
                {t("message.suspiciousSeverity", { score: flaggedSeverity })}
              </span>
            </summary>
            <div className="injection-banner-body">
              <p>{t("message.suspiciousHint")}</p>
              {flaggedCalls.map((call) => (
                <p key={call.id}>
                  <strong>{call.name}</strong>
                  {call.injectionExcerpt
                    ? ` — ${t("message.suspiciousExcerpt", { excerpt: call.injectionExcerpt })}`
                    : ""}
                </p>
              ))}
            </div>
          </details>
        )}

        {message.reasoning && (
          <details className="thinking">
            <summary>{t("message.reasoning")}</summary>
            <Markdown content={message.reasoning} className="thinking__content" />
          </details>
        )}

        <Markdown content={message.content} />

        {messageRagSources && messageRagSources.length > 0 && (
          <div className="message-sources message-sources--auto-rag">
            <span className="message-rag-label">{t("message.ragSources")}</span>
            {messageRagSources.map((source) => {
              const location = [
                source.page != null ? `page ${source.page}` : null,
                source.section?.trim() || null,
              ]
                .filter(Boolean)
                .join(" · ");
              return (
                <button
                  type="button"
                  className="message-source message-source--document"
                  key={source.chunkId}
                  title={`${source.path} · chunk ${source.seq + 1}`}
                  onClick={() => void invoke("documents_open_path", { path: source.path })}
                >
                  <FileText size={12} strokeWidth={1.8} />
                  {source.name}
                  {location ? ` · ${location}` : ""}
                  <span className="message-rag-chunk">#{source.seq + 1}</span>
                </button>
              );
            })}
          </div>
        )}

        {connectionSources.length > 0 && (
          <div className="message-sources">
            {connectionSources.map((id) => (
              <span className="message-source" key={id}>
                <ConnectorIcon id={id} size={12} />
                {t("message.sourceUsed", {
                  name: t(`connections.${id}.label` as MessageKey),
                })}
              </span>
            ))}
          </div>
        )}

        {documentSources.length > 0 && (
          <div className="message-sources">
            {documentSources.map((source) => (
              <button
                type="button"
                className="message-source message-source--document"
                key={source.path}
                title={source.path}
                onClick={() => void invoke("documents_open_path", { path: source.path })}
              >
                <FileText size={12} strokeWidth={1.8} />
                {source.name}
              </button>
            ))}
          </div>
        )}

        {toolCalls.length > 0 && (
          <details className="tool-usage">
            <summary>
              <Wrench size={13} strokeWidth={1.5} />
              {translate(locale, "tools.used", { count: toolCalls.length })}
            </summary>
            <div className="tool-usage-list">
              {toolCalls.map((call) => (
                <div className="tool-entry" key={call.id}>
                  <header>
                    <span className="tool-entry-name">{call.name}</span>
                    <span className={`tool-entry-status is-${call.status}`}>{call.status}</span>
                    {call.autoApproved && (
                      <span className="tool-entry-auto">{translate(locale, "tools.auto")}</span>
                    )}
                    {call.security && (
                      <span
                        className={`tool-entry-security is-${call.security}`}
                        title={translate(locale, "tools.security")}
                      >
                        {call.security.toUpperCase()}
                      </span>
                    )}
                    {(call.injectionSeverity ?? 0) > 0 && (
                      <span className="tool-entry-injection" title={t("message.suspiciousContent")}>
                        {t("message.suspiciousContent")} · {call.injectionSeverity}
                      </span>
                    )}
                    {call.durationMs != null && (
                      <span className="tool-entry-duration">{call.durationMs} ms</span>
                    )}
                  </header>
                  <details>
                    <summary>{translate(locale, "tools.details")}</summary>
                    <pre>{call.arguments}</pre>
                    <pre>{call.result}</pre>
                    {call.name === "screenshot" &&
                      (() => {
                        const match = call.result.match(/Capture enregistrée\s*:\s*(.+)$/);
                        const path = match?.[1]?.trim();
                        return path ? (
                          <img
                            className="tool-screenshot"
                            src={convertFileSrc(path)}
                            alt="Capture Computer Use"
                          />
                        ) : null;
                      })()}
                  </details>
                </div>
              ))}
            </div>
          </details>
        )}

        <div className="message__actions">
          <button
            type="button"
            className="message-action"
            onClick={copy}
            title={t("message.copy")}
            aria-label={t("message.copy")}
          >
            {copied ? <Check size={14} /> : <Copy size={14} />}
          </button>
          <button
            type="button"
            className="message-action"
            onClick={() => void regenerate(message.id)}
            title={t("message.regenerate")}
            aria-label={t("message.regenerate")}
            disabled={status === "streaming"}
          >
            <RefreshCw size={14} />
          </button>
          <button
            type="button"
            className="message-action"
            onClick={() => void branch(message.id)}
            title={t("message.branch")}
            aria-label={t("message.branch")}
          >
            <GitBranch size={14} />
          </button>
          {voice?.ttsReady &&
            (() => {
              const speaking = speakingMessageId === message.id;
              return (
                <button
                  type="button"
                  className={`message-action message-action--speak ${speaking ? "is-active" : ""}`}
                  onClick={() =>
                    void toggleMessageSpeech(message.id, message.content, bot?.voiceId ?? null)
                  }
                  title={speaking ? t("message.stopSpeaking") : t("message.speak")}
                  aria-label={speaking ? t("message.stopSpeaking") : t("message.speak")}
                  aria-pressed={speaking}
                >
                  {speaking ? (
                    <Square size={12} strokeWidth={2} fill="currentColor" />
                  ) : (
                    <Volume2 size={14} />
                  )}
                </button>
              );
            })()}
          {artifacts.length > 0 && (
            <button
              type="button"
              className="message-action message-action--artifact"
              onClick={() => {
                setArtifact(artifacts[artifacts.length - 1]);
                togglePanel("artifacts");
              }}
              title={t("message.artifact")}
              aria-label={t("message.artifact")}
            >
              <Boxes size={14} />
              <span>{artifacts.length}</span>
            </button>
          )}
        </div>
      </div>
    </article>
  );
});
