import { invoke, isTauri } from "@tauri-apps/api/core";
import type { AppInfo } from "@glm/shared";

/** Vrai si l'UI tourne dans la fenêtre Tauri (et non dans un navigateur). */
export function inTauri(): boolean {
  return isTauri();
}

/** Lit les informations du backend. Renvoie `null` en aperçu navigateur. */
export async function fetchAppInfo(): Promise<AppInfo | null> {
  if (!isTauri()) return null;
  try {
    return await invoke<AppInfo>("app_info");
  } catch (error) {
    console.error("app_info failed", error);
    return null;
  }
}

/** Normalise une erreur Tauri (chaîne ou Error) en message affichable. */
export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return String(error);
}
