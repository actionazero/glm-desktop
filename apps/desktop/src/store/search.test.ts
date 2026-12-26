import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { ChatMessage } from "@glm/shared";
import { useMessageSearchStore } from "./search";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

function message(id: string, content: string): ChatMessage {
  return {
    id,
    sessionId: "s1",
    role: "assistant",
    content,
    reasoning: null,
    model: null,
    tokensIn: null,
    tokensOut: null,
    providerId: null,
    costUsd: null,
    createdAt: 1,
    seq: 1,
    skills: [],
  };
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.mocked(invoke).mockReset();
  useMessageSearchStore.setState({
    query: "",
    results: [],
    loading: false,
    error: null,
  });
});

afterEach(() => {
  useMessageSearchStore.getState().clear();
  vi.useRealTimers();
});

describe("useMessageSearchStore — recherche hybride débouncée", () => {
  it("débounce 200 ms et ne lance qu'une requête pour des frappes rapides", async () => {
    vi.mocked(invoke).mockResolvedValue([message("m1", "réponse hybride")]);
    const { search } = useMessageSearchStore.getState();
    search("h");
    search("hy");
    search("hybride");
    expect(invoke).not.toHaveBeenCalled();
    vi.advanceTimersByTime(199);
    expect(invoke).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith("search_messages_hybrid", {
      query: "hybride",
      limit: 20,
    });
    expect(useMessageSearchStore.getState().results).toHaveLength(1);
    expect(useMessageSearchStore.getState().loading).toBe(false);
  });

  it("ignore une réponse obsolète quand une requête plus récente est partie", async () => {
    let resolveFirst: (value: ChatMessage[]) => void = () => undefined;
    let resolveSecond: (value: ChatMessage[]) => void = () => undefined;
    vi.mocked(invoke)
      .mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            resolveFirst = resolve as (value: ChatMessage[]) => void;
          }),
      )
      .mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            resolveSecond = resolve as (value: ChatMessage[]) => void;
          }),
      );
    const { search } = useMessageSearchStore.getState();
    search("ancien");
    vi.advanceTimersByTime(200);
    search("nouveau");
    vi.advanceTimersByTime(200);
    expect(invoke).toHaveBeenCalledTimes(2);

    resolveSecond([message("m2", "nouveau résultat")]);
    await Promise.resolve();
    await Promise.resolve();
    expect(useMessageSearchStore.getState().results[0].id).toBe("m2");

    // La réponse tardive de l'ancienne requête est ignorée.
    resolveFirst([message("m1", "ancien résultat")]);
    await Promise.resolve();
    await Promise.resolve();
    expect(useMessageSearchStore.getState().results[0].id).toBe("m2");
  });

  it("transmet les filtres session et période à la recherche", async () => {
    vi.mocked(invoke).mockResolvedValue([]);
    const { search } = useMessageSearchStore.getState();
    search("filtre", { sessionId: "s1", rangeDays: 7 });
    await vi.advanceTimersByTimeAsync(200);
    expect(invoke).toHaveBeenCalledWith("search_messages_hybrid", {
      query: "filtre",
      limit: 20,
      sessionId: "s1",
      sinceMs: expect.any(Number),
    });
  });

  it("annule le timer sur clear et expose l'erreur backend", async () => {
    vi.mocked(invoke).mockRejectedValueOnce(new Error("backend indisponible"));
    const { search, clear } = useMessageSearchStore.getState();
    search("test");
    clear();
    vi.advanceTimersByTime(500);
    expect(invoke).not.toHaveBeenCalled();

    search("erreur");
    await vi.advanceTimersByTimeAsync(200);
    expect(useMessageSearchStore.getState().error).toContain("indisponible");
    expect(useMessageSearchStore.getState().results).toEqual([]);
  });
});
