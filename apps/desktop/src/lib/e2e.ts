//! Point d'entrée de test réservé aux suites Playwright.
//!
//! Activé uniquement par `?e2e=1` dans l'URL : l'application réelle (Tauri,
//! Vite sans paramètre) n'expose jamais les stores sur `window`.

import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useSubagentsStore } from "../store/subagents";

export const E2E_MODEL = "deepseek-ai/deepseek-v4.1-flash-1017";
export const E2E_PROVIDER = "ollama-local";

const SESSION_COUNT = 18;

function seed() {
  const now = Date.now();
  const sessions = Array.from({ length: SESSION_COUNT }, (_, index) => ({
    id: `e2e-session-${index}`,
    title: index === 0 ? "Conversation de référence" : `Conversation ${index + 1}`,
    model: E2E_MODEL,
    botId: "glm",
    createdAt: now - index * 3_600_000,
    updatedAt: now - index * 86_400_000,
  }));
  useChatStore.setState({
    sessions,
    activeSessionId: sessions[0].id,
    sessionsError: null,
    bots: [],
    ready: true,
    providers: [
      {
        provider: {
          id: E2E_PROVIDER,
          name: "Ollama local",
          protocol: "ollama",
          baseUrl: "http://127.0.0.1:11434",
          enabled: true,
          isBuiltin: true,
          createdAt: 1,
          updatedAt: 1,
        },
        hasKey: false,
        keyHint: null,
        local: true,
      },
    ],
    selectedModel: E2E_MODEL,
    selectedProviderId: E2E_PROVIDER,
  });
  useAppStore.setState({ locale: "fr", sidebarCollapsed: false, panelOpen: false });
}

const PALETTE_GROUPS = [
  {
    kind: "actions",
    items: [
      {
        id: "action:new-chat",
        title: "Nouvelle conversation",
        subtitle: "Ouvrir une conversation vierge",
        group: "actions",
        sessionId: null,
        messageId: null,
        target: "chat",
      },
      {
        id: "action:settings-server",
        title: "Réglages : Serveur local",
        subtitle: "Ouvrir les réglages du serveur local",
        group: "actions",
        sessionId: null,
        messageId: null,
        target: "settings:server",
      },
      {
        id: "action:toggle-interface-mode",
        title: "Basculer le mode Essentiel / Avancé",
        subtitle: "Passer de l'interface allégée à l'interface complète",
        group: "actions",
        sessionId: null,
        messageId: null,
        target: "interface-mode",
      },
      {
        id: "action:settings-voice",
        title: "Réglages : Voix",
        subtitle: "Ouvrir les réglages voix, dictée et synthèse Piper",
        group: "actions",
        sessionId: null,
        messageId: null,
        target: "settings:voice",
      },
      {
        id: "action:toggle-locale",
        title: "Basculer la langue (FR / EN)",
        subtitle: "Passer l'interface et l'assistant en français ou anglais",
        group: "actions",
        sessionId: null,
        messageId: null,
        target: "locale",
      },
    ],
  },
  {
    kind: "sessions",
    items: [
      {
        id: "session:e2e-session-0",
        title: "Conversation de référence",
        subtitle: E2E_MODEL,
        group: "sessions",
        sessionId: "e2e-session-0",
        messageId: null,
        target: "chat",
      },
      {
        id: "session:e2e-session-1",
        title: "Recette tarte aux pommes",
        subtitle: E2E_MODEL,
        group: "sessions",
        sessionId: "e2e-session-1",
        messageId: null,
        target: "chat",
      },
    ],
  },
  {
    kind: "messages",
    items: [
      {
        id: "message:m1",
        title: "Comment réussir une tarte croustillante ?",
        subtitle: "user · Recette tarte aux pommes",
        group: "messages",
        sessionId: "e2e-session-1",
        messageId: "m1",
        target: "chat",
      },
    ],
  },
  {
    kind: "documents",
    items: [
      {
        id: "document:d1",
        title: "Guide utilisateur",
        subtitle: "guide.pdf",
        group: "documents",
        sessionId: null,
        messageId: null,
        target: "documents",
      },
    ],
  },
  {
    kind: "bots",
    items: [
      {
        id: "bot:glm",
        title: "GLM",
        subtitle: "Assistant généraliste",
        group: "bots",
        sessionId: null,
        messageId: null,
        target: "bots",
      },
    ],
  },
  {
    kind: "skills",
    items: [
      {
        id: "skill:revue-code",
        title: "Revue de code",
        subtitle: "Analyse un diff",
        group: "skills",
        sessionId: null,
        messageId: null,
        target: "skills",
      },
    ],
  },
  {
    kind: "connections",
    items: [
      {
        id: "connection:telegram",
        title: "Telegram",
        subtitle: "messaging · connected",
        group: "connections",
        sessionId: null,
        messageId: null,
        target: "connections",
      },
    ],
  },
  {
    kind: "automations",
    items: [
      {
        id: "automation:a1",
        title: "Veille quotidienne",
        subtitle: "Résumé du matin",
        group: "automations",
        sessionId: null,
        messageId: null,
        target: "automations",
      },
    ],
  },
  {
    kind: "prompts",
    items: [
      {
        id: "prompt:p1",
        title: "Résumé de réunion",
        subtitle: "travail",
        group: "prompts",
        sessionId: null,
        messageId: null,
        target: "chat",
      },
    ],
  },
  {
    kind: "symbols",
    items: [
      {
        id: "symbol:src/lib.rs:3:gamma",
        title: "gamma",
        subtitle: "src/lib.rs:3 · function · rust",
        group: "symbols",
        sessionId: null,
        messageId: null,
        target: "studio",
        filePath: "src/lib.rs",
        line: 3,
      },
    ],
  },
  {
    kind: "git",
    items: [
      {
        id: "git:status",
        title: "Git : état du dépôt",
        subtitle: "git status · modifications en cours",
        group: "git",
        sessionId: null,
        messageId: null,
        target: "studio",
      },
    ],
  },
  {
    kind: "settings",
    items: [
      {
        id: "settings:data",
        title: "Données",
        subtitle: "settings",
        group: "settings",
        sessionId: null,
        messageId: null,
        target: "settings:data",
      },
      {
        id: "settings:general",
        title: "Général",
        subtitle: "settings",
        group: "settings",
        sessionId: null,
        messageId: null,
        target: "settings:general",
      },
    ],
  },
];

export function installE2E(): void {
  if (typeof window === "undefined") return;
  const params = new URLSearchParams(window.location.search);
  if (!params.has("e2e")) return;
  (window as unknown as Record<string, unknown>).__glmE2E = {
    seed,
    app: useAppStore,
    chat: useChatStore,
    subagents: useSubagentsStore,
    paletteGroups: PALETTE_GROUPS,
  };
}
