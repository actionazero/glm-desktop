/**
 * Types partagés entre l'UI (TypeScript) et le cœur Rust (IPC Tauri).
 * Les noms de champs sont en anglais (règle §17.2).
 */

export type ThemeName = "dark" | "light" | "oled";
export type Locale = "fr" | "en";
export type DotState = "idle" | "thinking" | "speaking" | "happy" | "error";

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

/** Événements streamés du backend vers l'UI (M1+). */
export const IPC_EVENTS = {
  chatToken: "chat://token",
  chatDone: "chat://done",
  chatError: "chat://error",
  agentStatus: "agent://status",
} as const;

export type IpcEvent = (typeof IPC_EVENTS)[keyof typeof IPC_EVENTS];
