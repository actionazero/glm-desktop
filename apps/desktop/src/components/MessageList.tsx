import { useEffect, useRef, type RefObject } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import type { Bot } from "@glm/shared";
import { useChatStore } from "../store/chat";
import { useAppStore } from "../store/app";
import { translate } from "../i18n";
import { DotAvatar } from "./DotAvatar";
import { Markdown } from "./Markdown";
import { MessageItem } from "./MessageItem";

function StreamingMessage({ bot }: { bot: Bot | null }) {
  const stream = useChatStore((state) => state.stream);
  const locale = useAppStore((state) => state.locale);
  if (!stream) return null;

  const waiting = !stream.content;
  return (
    <article className="message message--assistant is-streaming">
      <DotAvatar
        seed={bot?.avatarSeed ?? "glm"}
        size={32}
        name={bot?.name ?? "GLM"}
        state={waiting ? "thinking" : "speaking"}
      />
      <div className="message__body" aria-live="polite">
        <header className="message__meta">
          <strong>{bot?.name ?? "GLM"}</strong>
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

/**
 * Liste virtualisée (D016) : seuls les messages proches du viewport sont montés.
 * Le parent `.chat-scroll` reste le conteneur de défilement.
 */
export function MessageList({
  scrollRef,
}: {
  scrollRef: RefObject<HTMLDivElement | null>;
}) {
  const messages = useChatStore((state) => state.messages);
  const sessionId = useChatStore((state) => state.activeSessionId);
  const stream = useChatStore((state) => state.stream);
  const loading = useChatStore((state) => state.status === "loading");
  const bot = useChatStore((state) => state.activeBot);

  const virtualizer = useVirtualizer({
    count: messages.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: (index) => {
      const message = messages[index];
      if (!message) return 320;
      const chars =
        (message.content?.length ?? 0) + (message.reasoning?.length ?? 0);
      if (chars === 0) return 160;
      // Estimation volontairement haute : sous-estimer ferait ouvrir une
      // session longue au milieu de l'historique.
      const lines = Math.max(1, Math.ceil(chars / 110));
      return (message.role === "user" ? 90 : 200) + lines * 46;
    },
    overscan: 6,
    getItemKey: (index) => messages[index]?.id ?? index,
    initialRect: { width: 800, height: 720 },
  });

  const stickRef = useRef(true);
  const innerRef = useRef<HTMLDivElement>(null);
  const pendingBottom = useRef(true);
  const lastCount = useRef(0);
  const lastSession = useRef<string | null>(null);

  useEffect(() => {
    const element = scrollRef.current;
    if (!element) return;
    let lastTop = element.scrollTop;
    const onScroll = () => {
      const top = element.scrollTop;
      const atBottom =
        element.scrollHeight - top - element.clientHeight < 120;
      // Une hauteur qui change pendant l'auto-scroll ne doit pas casser le
      // « collé au bas » : seul un défilement vers le haut le désactive.
      if (top < lastTop - 2) {
        stickRef.current = false;
      } else if (atBottom) {
        stickRef.current = true;
      }
      lastTop = top;
    };
    element.addEventListener("scroll", onScroll, { passive: true });
    return () => element.removeEventListener("scroll", onScroll);
  }, [scrollRef]);

  // Nouvelle session : on repart collé au bas de la conversation.
  useEffect(() => {
    if (sessionId === lastSession.current) return;
    lastSession.current = sessionId;
    stickRef.current = true;
    pendingBottom.current = true;
  }, [sessionId]);

  // Suit la fin de la conversation (nouveaux messages, streaming, chargement).
  useEffect(() => {
    if (messages.length === 0) return;
    if (messages.length !== lastCount.current) {
      lastCount.current = messages.length;
      pendingBottom.current = true;
      stickRef.current = true;
    }
    if (!stickRef.current) return;
    virtualizer.scrollToEnd();
  }, [messages, stream?.content, stream?.reasoning, loading, virtualizer]);

  // Les hauteurs réelles arrivent après mesure : on recolle au bas quelques
  // frames plus tard, sinon une session longue s'ouvre au milieu.
  useEffect(() => {
    if (!pendingBottom.current || messages.length === 0) return;
    const inner = innerRef.current;
    const element = scrollRef.current;
    if (!inner || !element) return;
    const stick = () => {
      if (!stickRef.current) return;
      element.scrollTop = element.scrollHeight;
    };
    // Chaque mesure de ligne change la hauteur totale : on recolle au bas
    // tant que l'ouverture n'est pas stabilisée (ou que l'utilisateur scrolle).
    const observer = new ResizeObserver(stick);
    observer.observe(inner);
    stick();
    const timeout = window.setTimeout(() => {
      if (stickRef.current) {
        virtualizer.scrollToEnd();
        element.scrollTop = element.scrollHeight;
      }
      pendingBottom.current = false;
      observer.disconnect();
    }, 2500);
    return () => {
      window.clearTimeout(timeout);
      observer.disconnect();
    };
  }, [messages.length, loading, virtualizer]);

  const items = virtualizer.getVirtualItems();
  if (typeof document !== "undefined") {
    document.title = `GLM ${messages.length} msgs · ${items.length} rows · ${Math.round(virtualizer.getTotalSize())}px`;
  }

  return (
    <>
      <div className="message-list message-list--virtual">
        <div
          ref={innerRef}
          className="message-list-inner"
          style={{ height: virtualizer.getTotalSize() }}
        >
          {items.map((item) => (
            <div
              key={item.key}
              data-index={item.index}
              ref={virtualizer.measureElement}
              className="message-row"
              style={{ transform: `translateY(${item.start}px)` }}
            >
              <MessageItem
                message={messages[item.index]}
                bot={bot}
                hidden={stream?.messageId === messages[item.index]?.id}
              />
            </div>
          ))}
        </div>
      </div>
      <StreamingMessage bot={bot} />
    </>
  );
}
