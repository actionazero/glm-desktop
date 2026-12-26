import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type { ChatMessage } from "@glm/shared";

export interface MessageSearchFilters {
  sessionId?: string | null;
  rangeDays?: number | null;
  sinceMs?: number | null;
  untilMs?: number | null;
}

interface MessageSearchState {
  query: string;
  filters: MessageSearchFilters;
  results: ChatMessage[];
  loading: boolean;
  error: string | null;
  search: (query: string, filters?: MessageSearchFilters) => void;
  clear: () => void;
}

let debounceTimer = 0;
let requestSequence = 0;

/** Recherche FTS5 + RRF des messages, débouncée 200 ms avec annulation logique. */
export const useMessageSearchStore = create<MessageSearchState>()((set) => ({
  query: "",
  filters: {},
  results: [],
  loading: false,
  error: null,

  search: (query, filters = {}) => {
    const trimmed = query.trim();
    window.clearTimeout(debounceTimer);
    const sequence = ++requestSequence;
    if (!trimmed) {
      set({ query: "", filters: {}, results: [], loading: false, error: null });
      return;
    }
    set({ query, filters, loading: true, error: null });
    debounceTimer = window.setTimeout(() => {
      const args: Record<string, unknown> = { query: trimmed, limit: 20 };
      if (filters.sessionId) args.sessionId = filters.sessionId;
      const sinceMs =
        filters.sinceMs ??
        (filters.rangeDays != null ? Date.now() - filters.rangeDays * 86_400_000 : null);
      if (sinceMs != null) args.sinceMs = sinceMs;
      if (filters.untilMs != null) args.untilMs = filters.untilMs;
      void invoke<ChatMessage[]>("search_messages_hybrid", args)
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
    set({ query: "", filters: {}, results: [], loading: false, error: null });
  },
}));
