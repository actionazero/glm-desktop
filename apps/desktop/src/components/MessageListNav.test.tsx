import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { cleanup } from "@testing-library/react";
import { createRef } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ChatMessage } from "@glm/shared";
import { MessageList } from "./MessageList";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";

const MESSAGE_COUNT = 500;
const ANCHORS = MESSAGE_COUNT / 2;

function messages(count: number): ChatMessage[] {
  return Array.from({ length: count }, (_, index) => ({
    id: `message-${index}`,
    sessionId: "session-nav",
    role: index % 2 === 0 ? "user" : "assistant",
    content: `Message ${index} — contenu de test pour la navigation.`,
    reasoning: null,
    model: "qwen2.5:1.5b",
    tokensIn: null,
    tokensOut: null,
    providerId: "unsloth-local",
    costUsd: null,
    createdAt: 1_700_000_000_000 + index,
    seq: index,
  }));
}

function scrollElement(): HTMLDivElement {
  const scroll = document.createElement("div");
  scroll.style.height = "600px";
  scroll.style.overflow = "auto";
  document.body.appendChild(scroll);
  Object.defineProperty(scroll, "clientHeight", { value: 600, configurable: true });
  Object.defineProperty(scroll, "scrollHeight", {
    value: 500_000,
    configurable: true,
  });
  scroll.scrollTo = ((options?: ScrollToOptions | number) => {
    if (typeof options === "object" && options) {
      scroll.scrollTop = options.top ?? scroll.scrollTop;
    }
  }) as typeof scroll.scrollTo;
  scroll.scrollBy = (() => undefined) as typeof scroll.scrollBy;
  return scroll;
}

describe("MessageList — navigation entre messages", () => {
  beforeAll(() => {
    Object.defineProperty(globalThis, "ResizeObserver", {
      configurable: true,
      value: class {
        callback: (entries: unknown[]) => void;
        constructor(callback: (entries: unknown[]) => void) {
          this.callback = callback;
        }
        observe(target: Element) {
          this.callback([
            {
              target,
              contentRect: { width: 800, height: 600, top: 0, left: 0 },
              borderBoxSize: [{ inlineSize: 800, blockSize: 600 }],
            },
          ]);
        }
        unobserve() {}
        disconnect() {}
      },
    });
    useAppStore.setState({ locale: "fr" });
  });

  beforeEach(() => {
    useChatStore.setState({
      messages: messages(MESSAGE_COUNT),
      stream: null,
      activeBot: null,
      status: "idle",
      toolCalls: [],
    });
  });

  afterEach(() => {
    cleanup();
    document.body.innerHTML = "";
  });

  afterAll(() => {
    useChatStore.setState({ messages: [], stream: null, activeBot: null });
    document.body.innerHTML = "";
  });

  it("apparaît en remontant et affiche la première ancre", async () => {
    const scroll = scrollElement();
    const ref = createRef<HTMLDivElement>();
    (ref as { current: HTMLDivElement | null }).current = scroll;

    const { container } = render(<MessageList scrollRef={ref} />);
    await waitFor(() =>
      expect(container.querySelectorAll(".message-row").length).toBeGreaterThan(0),
    );

    scroll.scrollTop = 0;
    fireEvent.scroll(scroll);

    await waitFor(() =>
      expect(
        screen.getByRole("group", { name: "Navigation entre les messages" }),
      ).toBeTruthy(),
    );
    expect(screen.getByText(`1 / ${ANCHORS}`)).toBeTruthy();
    expect(
      (screen.getByLabelText("Message précédent") as HTMLButtonElement).disabled,
    ).toBe(true);

    scroll.remove();
  });

  it("avance, met à jour l'indicateur et surligne la cible", async () => {
    const scroll = scrollElement();
    const ref = createRef<HTMLDivElement>();
    (ref as { current: HTMLDivElement | null }).current = scroll;

    const { container } = render(<MessageList scrollRef={ref} />);
    await waitFor(() =>
      expect(container.querySelectorAll(".message-row").length).toBeGreaterThan(0),
    );
    scroll.scrollTop = 0;
    fireEvent.scroll(scroll);
    await waitFor(() => expect(screen.getByText(`1 / ${ANCHORS}`)).toBeTruthy());

    fireEvent.click(screen.getByLabelText("Message suivant"));

    await waitFor(() => expect(screen.getByText(`2 / ${ANCHORS}`)).toBeTruthy());
    await waitFor(() =>
      expect(container.querySelector(".message-row.is-nav-target")).toBeTruthy(),
    );

    fireEvent.click(screen.getByLabelText("Message précédent"));
    await waitFor(() => expect(screen.getByText(`1 / ${ANCHORS}`)).toBeTruthy());

    scroll.remove();
  });

  it("se masque quand on est en bas et apr\u00e8s un nouvel envoi", async () => {
    const scroll = scrollElement();
    const ref = createRef<HTMLDivElement>();
    (ref as { current: HTMLDivElement | null }).current = scroll;

    const { container } = render(<MessageList scrollRef={ref} />);
    await waitFor(() =>
      expect(container.querySelectorAll(".message-row").length).toBeGreaterThan(0),
    );
    scroll.scrollTop = 0;
    fireEvent.scroll(scroll);
    await waitFor(() =>
      expect(
        screen.getByRole("group", { name: "Navigation entre les messages" }),
      ).toBeTruthy(),
    );

    scroll.scrollTop = 500_000 - 600;
    fireEvent.scroll(scroll);
    await waitFor(() =>
      expect(
        screen.queryByRole("group", { name: "Navigation entre les messages" }),
      ).toBeNull(),
    );

    const extra = messages(2).map((message) => ({
      ...message,
      id: `extra-${message.id}`,
    }));
    useChatStore.setState((state) => ({
      messages: [...state.messages, ...extra],
    }));

    await waitFor(() =>
      expect(
        screen.queryByRole("group", { name: "Navigation entre les messages" }),
      ).toBeNull(),
    );

    scroll.remove();
  });
});
