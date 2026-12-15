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

export function installE2E(): void {
  if (typeof window === "undefined") return;
  const params = new URLSearchParams(window.location.search);
  if (!params.has("e2e")) return;
  (window as unknown as Record<string, unknown>).__glmE2E = {
    seed,
    app: useAppStore,
    chat: useChatStore,
    subagents: useSubagentsStore,
  };
}
