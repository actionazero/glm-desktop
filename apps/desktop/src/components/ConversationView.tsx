import "../styles/conversation.css";
import { useEffect, useMemo } from "react";
import {
  Activity,
  AudioLines,
  CircleStop,
  Headphones,
  Mic,
  MicOff,
  Settings2,
  Volume2,
  Waves,
} from "lucide-react";
import type { VoiceModeState } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useVoiceStore } from "../store/voice";
import { translate, type MessageKey } from "../i18n";

const MODE_LABEL: Record<VoiceModeState, MessageKey> = {
  idle: "conversation.state.idle",
  listening: "conversation.state.listening",
  thinking: "conversation.state.thinking",
  speaking: "conversation.state.speaking",
};

/** Dernières paroles de l'assistant, pour le fil conversationnel. */
function lastAssistantText(messages: Array<{ role: string; content: string }>): string | null {
  for (let index = messages.length - 1; index >= 0; index -= 1) {
    const message = messages[index];
    if (message.role === "assistant" && message.content.trim()) {
      return message.content.trim();
    }
  }
  return null;
}

export function ConversationView() {
  const locale = useAppStore((state) => state.locale);
  const setView = useAppStore((state) => state.setView);
  const setSettingsSection = useAppStore((state) => state.setSettingsSection);

  const active = useVoiceStore((state) => state.active);
  const mode = useVoiceStore((state) => state.mode);
  const level = useVoiceStore((state) => state.level);
  const speaking = useVoiceStore((state) => state.speaking);
  const pending = useVoiceStore((state) => state.pending);
  const transcript = useVoiceStore((state) => state.transcript);
  const turns = useVoiceStore((state) => state.turns);
  const error = useVoiceStore((state) => state.error);
  const start = useVoiceStore((state) => state.start);
  const stop = useVoiceStore((state) => state.stop);
  const interrupt = useVoiceStore((state) => state.interrupt);

  const messages = useChatStore((state) => state.messages);
  const stream = useChatStore((state) => state.stream);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const voiceStatus = useChatStore((state) => state.voice);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  // Resynchronise l'état si la vue est ouverte après un rechargement.
  useEffect(() => {
    void useVoiceStore.getState().refresh();
  }, []);

  const assistantText = useMemo(() => {
    if (stream?.content.trim()) return stream.content.trim();
    return lastAssistantText(messages);
  }, [messages, stream?.content]);

  const meterLevel = Math.max(0, Math.min(1, level));
  const lastTurn = turns[turns.length - 1];
  const liveTranscript = transcript ?? lastTurn?.text ?? null;
  const speakingLabel = speaking ? t("conversation.speakingNow", { count: pending }) : null;

  function openVoiceSettings() {
    setSettingsSection("voice");
    setView("settings");
  }

  return (
    <div className="conversation-view">
      <div className="conversation-column">
        <header className="conversation-header">
          <div>
            <h1 className="conversation-title">
              <AudioLines size={22} strokeWidth={1.6} />
              {t("conversation.title")}
              <span
                className={`conversation-state is-${mode} ${active ? "is-live" : ""}`}
                role="status"
                aria-live="polite"
              >
                <span className="conversation-state-dot" aria-hidden="true" />
                {t(MODE_LABEL[mode])}
              </span>
            </h1>
            <p className="conversation-subtitle">{t("conversation.subtitle")}</p>
          </div>
          <button type="button" className="conversation-settings" onClick={openVoiceSettings}>
            <Settings2 size={15} strokeWidth={1.7} />
            {t("conversation.settings")}
          </button>
        </header>

        {!voiceStatus?.sttReady && (
          <div className="conversation-notice is-warning" role="status">
            {t("conversation.noStt")}
          </div>
        )}
        {error && (
          <div className="conversation-notice is-error" role="alert">
            {error}
          </div>
        )}

        <div className="conversation-grid">
          <section className="conversation-control" aria-label={t("conversation.controls")}>
            <button
              type="button"
              className={`conversation-mic ${active ? "is-active" : ""} ${
                mode === "speaking" ? "is-speaking" : ""
              }`}
              onClick={() => void (active ? stop() : start())}
              aria-label={active ? t("conversation.stop") : t("conversation.start")}
            >
              {active ? (
                <MicOff size={30} strokeWidth={1.6} />
              ) : (
                <Mic size={30} strokeWidth={1.6} />
              )}
            </button>
            <div className="conversation-control-copy">
              <strong>{active ? t("conversation.stop") : t("conversation.start")}</strong>
              <span>{active ? t("conversation.listeningHint") : t("conversation.idleHint")}</span>
            </div>

            <div className="conversation-level" aria-hidden="true">
              <Waves size={15} strokeWidth={1.6} />
              <span className="conversation-level-track">
                <span
                  className="conversation-level-fill"
                  style={{ width: `${Math.round(meterLevel * 100)}%` }}
                />
              </span>
              <span className="conversation-level-value">{Math.round(meterLevel * 100)}%</span>
            </div>

            <div className="conversation-actions">
              <button
                type="button"
                className="cta-button"
                onClick={() => void interrupt()}
                disabled={!speaking && mode !== "speaking"}
              >
                <CircleStop size={15} strokeWidth={1.8} />
                {t("conversation.interrupt")}
              </button>
              <button
                type="button"
                className="cta-button cta-ghost"
                onClick={() => void stop()}
                disabled={!active}
              >
                {t("conversation.stopShort")}
              </button>
            </div>

            {speakingLabel && (
              <p className="conversation-speaking" role="status">
                <Volume2 size={14} strokeWidth={1.7} />
                {speakingLabel}
              </p>
            )}

            <div className="conversation-hint">
              <Headphones size={14} strokeWidth={1.7} />
              <span>{t("conversation.hint")}</span>
            </div>
            <div className="conversation-model">
              <Activity size={13} strokeWidth={1.7} />
              <span>{selectedModel ?? t("conversation.noModel")}</span>
            </div>
          </section>

          <section className="conversation-thread" aria-label={t("conversation.thread")}>
            <div className="conversation-thread-head">
              <span>{t("conversation.live")}</span>
              {liveTranscript && (
                <span className="conversation-thread-badge">{t("conversation.lastSegment")}</span>
              )}
            </div>

            {liveTranscript ? (
              <div className="conversation-bubble is-user">
                <span className="conversation-bubble-role">{t("conversation.you")}</span>
                <p>{liveTranscript}</p>
              </div>
            ) : (
              <div className="conversation-empty">
                <AudioLines size={26} strokeWidth={1.3} />
                <p>{t("conversation.empty")}</p>
                <span>{t("conversation.emptyHint")}</span>
              </div>
            )}

            {assistantText && (
              <div className="conversation-bubble is-assistant">
                <span className="conversation-bubble-role">{t("conversation.assistant")}</span>
                <p>{assistantText.slice(0, 1_600)}</p>
              </div>
            )}

            {turns.length > 1 && (
              <ul className="conversation-history">
                {turns
                  .slice(0, -1)
                  .slice(-4)
                  .map((turn) => (
                    <li key={turn.id}>
                      <span>
                        {new Date(turn.at).toLocaleTimeString(locale, {
                          hour: "2-digit",
                          minute: "2-digit",
                        })}
                      </span>
                      <p>{turn.text}</p>
                    </li>
                  ))}
              </ul>
            )}
          </section>
        </div>

        <footer className="conversation-footer">
          <span>
            {t("conversation.engine", {
              stt: voiceStatus?.sttReady
                ? t("conversation.engineReady")
                : t("conversation.engineMissing"),
              tts: voiceStatus?.ttsReady
                ? t("conversation.engineReady")
                : t("conversation.engineMissing"),
            })}
          </span>
          <button type="button" className="text-button" onClick={openVoiceSettings}>
            {t("settings.section.voice")}
          </button>
        </footer>
      </div>
    </div>
  );
}
