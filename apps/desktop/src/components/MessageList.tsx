import { useCallback, useEffect, useMemo, useRef, useState, type RefObject } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import type { Bot } from "@glm/shared";
import { useChatStore } from "../store/chat";
import { useAppStore } from "../store/app";
import { translate } from "../i18n";
import { DotAvatar } from "./DotAvatar";
import { Markdown } from "./Markdown";
import { MessageItem } from "./MessageItem";
import { MessageNavigator } from "./MessageNavigator";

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
            {waiting ? translate(locale, "chat.thinking") : translate(locale, "chat.generating")}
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
export function MessageList({ scrollRef }: { scrollRef: RefObject<HTMLDivElement | null> }) {
  const messages = useChatStore((state) => state.messages);
  const sessionId = useChatStore((state) => state.activeSessionId);
  const stream = useChatStore((state) => state.stream);
  const loading = useChatStore((state) => state.status === "loading");
  const bot = useChatStore((state) => state.activeBot);
  const pendingMessage = useChatStore((state) => state.pendingMessage);
  const clearPendingMessage = useChatStore((state) => state.clearPendingMessage);

  const virtualizer = useVirtualizer({
    count: messages.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: (index) => {
      const message = messages[index];
      if (!message) return 320;
      const chars = (message.content?.length ?? 0) + (message.reasoning?.length ?? 0);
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

  // Ancres de navigation : messages de l'utilisateur (comme ChatGPT).
  const anchors = useMemo(
    () =>
      messages
        .map((message, index) => ({ id: message.id, index }))
        .filter((_, index) => messages[index]?.role === "user"),
    [messages],
  );

  const [atBottom, setAtBottom] = useState(true);
  const [anchorPosition, setAnchorPosition] = useState(1);
  const [highlightId, setHighlightId] = useState<string | null>(null);
  const highlightTimer = useRef<number | null>(null);

  const stickRef = useRef(true);
  const innerRef = useRef<HTMLDivElement>(null);
  const pendingBottom = useRef(true);
  const lastCount = useRef(0);
  const lastSession = useRef<string | null>(null);
  const previousCount = useRef(messages.length);

  useEffect(() => {
    const element = scrollRef.current;
    if (!element) return;
    let lastTop = element.scrollTop;
    const onScroll = () => {
      const top = element.scrollTop;
      const atBottom = element.scrollHeight - top - element.clientHeight < 120;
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
    setAtBottom(true);
    setAnchorPosition(1);
    setHighlightId(null);
  }, [sessionId]);

  // Envoi d'un nouveau message : retour au plus récent.
  useEffect(() => {
    if (messages.length > previousCount.current && anchors.length > 0) {
      setAnchorPosition(anchors.length);
      setAtBottom(true);
      setHighlightId(null);
    }
    previousCount.current = messages.length;
  }, [messages.length, anchors.length]);

  // Position courante : ancre utilisateur la plus proche du haut du viewport.
  const updateNavigation = useCallback(() => {
    const element = scrollRef.current;
    if (!element) return;
    const bottom = element.scrollHeight - element.scrollTop - element.clientHeight < 80;
    setAtBottom(bottom);
    if (anchors.length === 0) {
      setAnchorPosition(1);
      return;
    }
    let position = 1;
    const top = element.scrollTop;
    for (let index = 0; index < anchors.length; index += 1) {
      const offset = virtualizer.getOffsetForIndex(anchors[index].index, "start");
      if (offset && offset[0] <= top + 8) {
        position = index + 1;
      } else {
        break;
      }
    }
    setAnchorPosition(position);
  }, [anchors, scrollRef, virtualizer]);

  useEffect(() => {
    const element = scrollRef.current;
    if (!element) return;
    let timer = 0;
    const schedule = () => {
      if (timer) return;
      timer = window.setTimeout(() => {
        timer = 0;
        updateNavigation();
      }, 16);
    };
    element.addEventListener("scroll", schedule, { passive: true });
    const inner = innerRef.current;
    const observer = inner ? new ResizeObserver(schedule) : null;
    observer?.observe(inner as Element);
    schedule();
    return () => {
      element.removeEventListener("scroll", schedule);
      observer?.disconnect();
      if (timer) window.clearTimeout(timer);
    };
  }, [scrollRef, updateNavigation]);

  const goToAnchor = useCallback(
    (position: number) => {
      const anchor = anchors[position - 1];
      if (!anchor) return;
      setAnchorPosition(position);
      setHighlightId(anchor.id);
      virtualizer.scrollToIndex(anchor.index, {
        align: "start",
        behavior: "smooth",
      });
      if (highlightTimer.current) window.clearTimeout(highlightTimer.current);
      highlightTimer.current = window.setTimeout(() => {
        setHighlightId(null);
      }, 1600);
    },
    [anchors, virtualizer],
  );

  const goPrevious = useCallback(() => {
    if (anchorPosition > 1) goToAnchor(anchorPosition - 1);
  }, [anchorPosition, goToAnchor]);

  const goNext = useCallback(() => {
    if (anchorPosition < anchors.length) {
      goToAnchor(anchorPosition + 1);
    } else {
      virtualizer.scrollToEnd({ behavior: "smooth" });
    }
  }, [anchorPosition, anchors.length, goToAnchor, virtualizer]);

  useEffect(() => {
    return () => {
      if (highlightTimer.current) window.clearTimeout(highlightTimer.current);
    };
  }, []);

  // Raccourcis Ctrl+↑ / Ctrl+↓ (ignorés pendant la saisie de texte).
  useEffect(() => {
    if (anchors.length === 0) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
      if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
      const target = event.target as HTMLElement | null;
      if (target?.closest("input, textarea, select, [contenteditable='true']")) {
        return;
      }
      event.preventDefault();
      if (event.key === "ArrowUp") {
        if (atBottom) goToAnchor(anchors.length);
        else goPrevious();
      } else {
        goNext();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [anchors.length, atBottom, goNext, goPrevious, goToAnchor]);

  const navigationVisible = messages.length >= 2 && anchors.length > 0 && !atBottom;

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
  }, [messages.length, loading, virtualizer, scrollRef]);

  // Navigation depuis la recherche : révèle le message ciblé et le surligne.
  useEffect(() => {
    if (!pendingMessage || pendingMessage.sessionId !== sessionId) return;
    const index = messages.findIndex((message) => message.id === pendingMessage.messageId);
    if (index < 0) return;
    stickRef.current = false;
    pendingBottom.current = false;
    setHighlightId(pendingMessage.messageId);
    const scrollTimer = window.setTimeout(() => {
      virtualizer.scrollToIndex(index, { align: "center", behavior: "smooth" });
    }, 40);
    if (highlightTimer.current) window.clearTimeout(highlightTimer.current);
    highlightTimer.current = window.setTimeout(() => {
      setHighlightId(null);
    }, 2400);
    clearPendingMessage();
    return () => window.clearTimeout(scrollTimer);
  }, [pendingMessage, messages, sessionId, virtualizer, clearPendingMessage]);

  const items = virtualizer.getVirtualItems();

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
              className={`message-row ${
                messages[item.index]?.id === highlightId ? "is-nav-target" : ""
              }`}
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
      <MessageNavigator
        visible={navigationVisible}
        position={anchorPosition}
        total={anchors.length}
        onPrevious={goPrevious}
        onNext={goNext}
      />
    </>
  );
}
