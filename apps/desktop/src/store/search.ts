import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type { ChatMessage } from "@glm/shared";

interface MessageSearchState {
  query: string;
  results: ChatMessage[];
  loading: boolean;
  error: string | null;
  search: (query: string) => void;
  clear: () => void;
}

let debounceTimer = 0;
let requestSequence = 0;

/** Recherche FTS5 + RRF des messages, débouncée 200 ms avec annulation logique. */
export const useMessageSearchStore = create<MessageSearchState>()((set) => ({
  query: "",
  results: [],
  loading: false,
  error: null,

  search: (query) => {
    const trimmed = query.trim();
    window.clearTimeout(debounceTimer);
    const sequence = ++requestSequence;
    if (!trimmed) {
      set({ query: "", results: [], loading: false, error: null });
      return;
    }
    set({ query, loading: true, error: null });
    debounceTimer = window.setTimeout(() => {
      void invoke<ChatMessage[]>("search_messages_hybrid", {
        query: trimmed,
        limit: 20,
      })
        .then((results) => {
          if (sequence !== requestSequence) return;
          set({
            results: Array.isArray(results) ? results : [],
            loading: false,
          });
        })
        .catch((error: unknown) => {
          if (sequence !== requestSequence) return;
          set({
            results: [],
            loading: false,
            error: error instanceof Error ? error.message : String(error),
          });
        });
    }, 200);
  },

  clear: () => {
    window.clearTimeout(debounceTimer);
    requestSequence += 1;
    set({ query: "", results: [], loading: false, error: null });
  },
}));
