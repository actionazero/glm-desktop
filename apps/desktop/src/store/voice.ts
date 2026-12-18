import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type {
  VoiceLevelPayload,
  VoiceModeState,
  VoiceSessionStatus,
  VoiceStatePayload,
  VoiceTranscriptPayload,
} from "@glm/shared";
import { errorMessage, inTauri } from "../lib/tauri";
import { useAppStore } from "./app";
import { useChatStore } from "./chat";

export interface VoiceTurn {
  id: string;
  role: "user";
  text: string;
  at: number;
}

interface VoiceStore {
  /** Mode conversation actif côté backend. */
  active: boolean;
  mode: VoiceModeState;
  level: number;
  pending: number;
  speaking: boolean;
  transcript: string | null;
  turns: VoiceTurn[];
  error: string | null;
  /** Dernière interruption (barge-in) — l'UI peut la signaler. */
  bargeInAt: number | null;
  /**
   * Message assistant dont la lecture est coupée (barge-in ou bouton stop) :
   * les tokens suivants ne relancent pas Piper pour ce message.
   */
  speechMutedFor: string | null;
  /** Message en cours de lecture via le bouton « Lire à voix haute ». */
  speakingMessageId: string | null;

  refresh: () => Promise<void>;
  start: () => Promise<void>;
  stop: () => Promise<void>;
  interrupt: () => Promise<void>;
  toggleMessageSpeech: (messageId: string, text: string, voiceId?: string | null) => Promise<void>;
  onState: (payload: VoiceStatePayload) => void;
  onTranscript: (payload: VoiceTranscriptPayload) => void;
  onLevel: (payload: VoiceLevelPayload) => void;
  setError: (message: string | null) => void;
}

function statusPatch(status: VoiceSessionStatus) {
  return {
    active: status.active,
    mode: status.state,
    level: status.level,
    pending: status.pending,
    speaking: status.speaking,
    transcript: status.transcript,
    error: status.error,
  };
}

/** Envoie une transcription au chat et l'ajoute au fil conversationnel. */
async function sendTranscript(text: string) {
  const trimmed = text.trim();
  if (!trimmed) return;
  const voice = useVoiceStore.getState();
  voice.onTranscript({ text: trimmed, final: true, at: Date.now() });
}

export const useVoiceStore = create<VoiceStore>()((set, get) => ({
  active: false,
  mode: "idle",
  level: 0,
  pending: 0,
  speaking: false,
  transcript: null,
  turns: [],
  error: null,
  bargeInAt: null,
  speechMutedFor: null,
  speakingMessageId: null,

  refresh: async () => {
    if (!inTauri()) return;
    try {
      const status = await invoke<VoiceSessionStatus>("voice_conversation_status");
      set({
        ...statusPatch(status),
        speakingMessageId: status.state === "speaking" ? get().speakingMessageId : null,
      });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  start: async () => {
    if (!inTauri()) {
      set({ error: "Backend Tauri non connecté (aperçu navigateur)." });
      return;
    }
    set({ error: null });
    try {
      const status = await invoke<VoiceSessionStatus>("voice_conversation_start");
      set({
        ...statusPatch(status),
        bargeInAt: null,
        speechMutedFor: null,
        speakingMessageId: null,
      });
    } catch (error) {
      set({ error: errorMessage(error), active: false, mode: "idle" });
    }
  },

  stop: async () => {
    if (!inTauri()) return;
    // Ne pas relire la fin du message en cours si la lecture auto est active.
    const stream = useChatStore.getState().stream;
    set({
      speechMutedFor: stream?.messageId ?? get().speechMutedFor,
      speakingMessageId: null,
    });
    try {
      const status = await invoke<VoiceSessionStatus>("voice_conversation_stop");
      set({ ...statusPatch(status), level: 0, bargeInAt: null, speakingMessageId: null });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  interrupt: async () => {
    if (!inTauri()) return;
    const stream = useChatStore.getState().stream;
    set({
      speechMutedFor: stream?.messageId ?? null,
      bargeInAt: Date.now(),
      speakingMessageId: null,
    });
    try {
      const status = await invoke<VoiceSessionStatus>("voice_interrupt");
      set({ ...statusPatch(status), speakingMessageId: null });
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  },

  toggleMessageSpeech: async (messageId, text, voiceId = null) => {
    if (!inTauri()) return;
    const current = get().speakingMessageId;
    if (current === messageId) {
      set({ speakingMessageId: null, error: null });
      try {
        const status = await invoke<VoiceSessionStatus>("voice_speak_stop");
        set({ ...statusPatch(status), speakingMessageId: null });
      } catch (error) {
        set({ error: errorMessage(error) });
      }
      return;
    }
    if (current) {
      try {
        await invoke("voice_speak_stop");
      } catch {
        // La nouvelle lecture remplace l'ancienne même si l'arrêt échoue.
      }
    }
    set({ speakingMessageId: messageId, error: null });
    try {
      await invoke("voice_speak_text", { text, voiceId });
    } catch (error) {
      set({ speakingMessageId: null, error: errorMessage(error) });
    }
  },

  onState: (payload) => {
    if (payload.bargeIn) {
      const chat = useChatStore.getState();
      // Barge-in : couper aussi la génération en cours, sinon le segment
      // suivant ne peut pas être envoyé au chat (déjà « streaming »).
      if (chat.status === "streaming") void chat.stop();
      set({
        bargeInAt: Date.now(),
        speechMutedFor: chat.stream?.messageId ?? get().speechMutedFor,
      });
    }
    set((state) => ({
      active: payload.active,
      mode: payload.state,
      error: payload.error,
      speakingMessageId: payload.state === "speaking" ? state.speakingMessageId : null,
    }));
  },

  onTranscript: (payload) => {
    const text = payload.text.trim();
    if (!text) return;
    set((state) => ({
      transcript: text,
      turns: [
        ...state.turns.slice(-19),
        {
          id: `turn-${payload.at}-${state.turns.length}`,
          role: "user",
          text,
          at: payload.at,
        },
      ],
    }));
    if (!get().active) {
      set({ speechMutedFor: null });
      return;
    }
    const chat = useChatStore.getState();
    if (chat.status === "streaming") {
      // Ne pas lever le mute : la fin du message en cours ne doit pas être
      // relue après un barge-in.
      set({ error: "Une réponse est déjà en cours ; segment ignoré." });
      return;
    }
    set({ speechMutedFor: null, error: null });
    void chat.send(text).catch((error: unknown) => {
      set({ error: errorMessage(error) });
    });
  },

  onLevel: (payload) => set({ level: payload.level }),

  setError: (message) => set({ error: message }),
}));

// ---- Lecture au fil de l'eau ---------------------------------------------
// Le store chat ne connaît pas le store voix : on s'abonne à ses mises à jour
// pour pousser les deltas au backend, phrase par phrase.

let unsubscribe: (() => void) | null = null;
let lastMessageId: string | null = null;
let lastLength = 0;
let flushedFor: string | null = null;

export function attachVoiceStreaming() {
  if (unsubscribe) return;
  unsubscribe = useChatStore.subscribe((state) => {
    const voice = useVoiceStore.getState();
    const autoRead = useAppStore.getState().autoRead;
    const stream = state.stream;

    // Sans Piper ni voix .onnx, ne pas inonder le backend d'erreurs : la
    // dictée et le mode conversation restent utilisables sans lecture.
    if (!state.voice?.ttsReady) {
      lastMessageId = null;
      lastLength = 0;
      return;
    }

    if (!voice.active && !autoRead) {
      lastMessageId = null;
      lastLength = 0;
      return;
    }

    if (!stream) {
      if (lastMessageId && flushedFor !== lastMessageId) {
        flushedFor = lastMessageId;
        void invoke("voice_speak_flush", {
          voiceId: state.activeBot?.voiceId ?? null,
        }).catch(() => undefined);
      }
      lastMessageId = null;
      lastLength = 0;
      return;
    }

    if (stream.messageId !== lastMessageId) {
      lastMessageId = stream.messageId;
      lastLength = 0;
    }

    // Barge-in ou arrêt manuel : ne pas relire la fin de ce message.
    if (voice.speechMutedFor === stream.messageId) {
      lastLength = stream.content.length;
      return;
    }

    if (stream.content.length > lastLength) {
      const delta = stream.content.slice(lastLength);
      lastLength = stream.content.length;
      void invoke<number>("voice_speak_push", {
        delta,
        voiceId: state.activeBot?.voiceId ?? null,
      }).catch(() => undefined);
    }
  });
}

export function detachVoiceStreaming() {
  unsubscribe?.();
  unsubscribe = null;
  lastMessageId = null;
  lastLength = 0;
  flushedFor = null;
}

/** Envoi manuel d'une transcription (bouton « Envoyer » du panneau). */
export function submitVoiceTranscript(text: string) {
  return sendTranscript(text);
}
