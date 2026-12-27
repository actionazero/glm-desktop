import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ChatMessage } from "@glm/shared";
import { MessageItem } from "./MessageItem";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useDocumentsStore } from "../store/documents";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
  convertFileSrc: (path: string) => path,
}));

const MESSAGE: ChatMessage = {
  id: "assistant-rag",
  sessionId: "session-rag",
  role: "assistant",
  content: "Réponse appuyée sur le guide.",
  reasoning: null,
  model: "qwen",
  tokensIn: null,
  tokensOut: null,
  createdAt: 1_700_000_000_000,
  seq: 2,
};

beforeEach(() => {
  useAppStore.setState({ locale: "fr", view: "chat" });
  useDocumentsStore.setState({ citation: null });
  useChatStore.setState({
    status: "idle",
    voice: null,
    toolCalls: [],
    ragSources: {
      "assistant-rag": [
        {
          documentId: "doc-1",
          name: "guide.pdf",
          path: "/tmp/guide.pdf",
          chunkId: "chunk-2",
          seq: 2,
          page: 4,
          section: "Installation",
          score: 0.02,
        },
      ],
    },
  });
  vi.mocked(invoke).mockClear();
});

afterEach(() => {
  cleanup();
});

describe("MessageItem — sources auto-RAG", () => {
  it("affiche le titre du document, le chunk et ouvre la vue Documents sur la citation", async () => {
    render(<MessageItem message={MESSAGE} />);
    expect(screen.getByText("Sources auto-RAG")).toBeTruthy();
    const source = screen.getByRole("button", {
      name: /guide\.pdf · page 4 · Installation/,
    });
    expect(source.textContent).toContain("#3");
    expect(source.getAttribute("title")).toContain("/tmp/guide.pdf");
    fireEvent.click(source);
    await waitFor(() => expect(useAppStore.getState().view).toBe("documents"));
    expect(useDocumentsStore.getState().citation).toMatchObject({
      documentId: "doc-1",
      path: "/tmp/guide.pdf",
      chunkId: "chunk-2",
      seq: 2,
      page: 4,
      section: "Installation",
    });
  });

  it("n'affiche aucune source sans auto-RAG", () => {
    useChatStore.setState({ ragSources: {} });
    render(<MessageItem message={MESSAGE} />);
    expect(screen.queryByText("Sources auto-RAG")).toBeNull();
  });
});
