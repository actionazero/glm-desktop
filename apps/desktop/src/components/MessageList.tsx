import { useChatStore } from "../store/chat";
import { useAppStore } from "../store/app";
import { translate } from "../i18n";
import { DotAvatar } from "./DotAvatar";
import { Markdown } from "./Markdown";
import { MessageItem } from "./MessageItem";

function StreamingMessage() {
  const stream = useChatStore((state) => state.stream);
  const locale = useAppStore((state) => state.locale);
  if (!stream) return null;

  const waiting = !stream.content;
  return (
    <article className="message message--assistant is-streaming">
      <DotAvatar
        seed="glm"
        size={32}
        name="GLM"
        state={waiting ? "thinking" : "speaking"}
      />
      <div className="message__body" aria-live="polite">
        <header className="message__meta">
          <strong>GLM</strong>
          <span className="message__time">
            {waiting
              ? translate(locale, "chat.thinking")
              : translate(locale, "chat.generating")}
          </span>
        </header>

        {stream.reasoning && (
          <details className="thinking" open={waiting}>
            <summary>{translate(locale, "message.reasoning")}</summary>
            <Markdown content={stream.reasoning} className="thinking__content" />
          </details>
        )}

        {stream.content ? (
          <Markdown content={stream.content} />
        ) : (
          <div className="stream-skeleton" aria-hidden="true">
            <span />
            <span />
            <span />
          </div>
        )}
        <span className="stream-caret" aria-hidden="true" />
      </div>
    </article>
  );
}

export function MessageList() {
  const messages = useChatStore((state) => state.messages);
  const stream = useChatStore((state) => state.stream);

  return (
    <div className="message-list">
      {messages.map((message) => (
        <MessageItem
          key={message.id}
          message={message}
          hidden={stream?.messageId === message.id}
        />
      ))}
      <StreamingMessage />
    </div>
  );
}
