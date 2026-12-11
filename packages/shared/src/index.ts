/**
 * Types partagés entre l'UI (TypeScript) et le cœur Rust (IPC Tauri).
 * Les noms de champs sont en anglais (règle §17.2).
 */

export type ThemeName = "dark" | "light" | "oled";
export type Locale = "fr" | "en";
export type DotState = "idle" | "thinking" | "speaking" | "happy" | "error";
export type ChatRole = "user" | "assistant";

/** Réponse de la commande `app_info`. */
export interface AppInfo {
  name: string;
  version: string;
  tauriVersion: string;
  dataDir: string;
  platform: string;
  arch: string;
  debug: boolean;
}

export interface Session {
  id: string;
  title: string;
  model: string | null;
  dotId: string;
  createdAt: number;
  updatedAt: number;
}

export interface ChatMessage {
  id: string;
  sessionId: string;
  role: ChatRole | "system";
  content: string;
  reasoning: string | null;
  model: string | null;
  tokensIn: number | null;
  tokensOut: number | null;
  createdAt: number;
  seq: number;
}

export interface OllamaModel {
  name: string;
  size: number;
  parameterSize: string;
  quantization: string;
  family: string;
}

export interface OllamaStatus {
  reachable: boolean;
  baseUrl: string;
  models: OllamaModel[];
  error: string | null;
}

export interface SendResult {
  session: Session;
  userMessage: ChatMessage;
  assistantMessage: ChatMessage;
}

export interface GenerationOutcome {
  session: Session;
  messages: ChatMessage[];
}

export interface Usage {
  promptTokens: number;
  evalTokens: number;
}

export interface TokenPayload {
  sessionId: string;
  messageId: string;
  delta: string;
}

export interface DonePayload {
  sessionId: string;
  messageId: string;
  content: string;
  reasoning: string;
  usage: Usage;
  stopped: boolean;
}

export interface ChatErrorPayload {
  sessionId: string;
  messageId: string;
  message: string;
}

/** Événements streamés du backend vers l'UI. */
export const IPC_EVENTS = {
  chatToken: "chat://token",
  chatThinking: "chat://thinking",
  chatDone: "chat://done",
  chatError: "chat://error",
  agentStatus: "agent://status",
} as const;

export type IpcEvent = (typeof IPC_EVENTS)[keyof typeof IPC_EVENTS];
