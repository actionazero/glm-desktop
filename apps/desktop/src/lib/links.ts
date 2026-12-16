import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "./tauri";

/** Vrai si le lien doit être ouvert dans le navigateur système. */
export function isExternalHref(href: string | undefined): href is string {
  return Boolean(href && /^(https?:\/\/|mailto:)/i.test(href.trim()));
}

/** Ouvre un lien externe sans jamais naviguer la WebView Tauri. */
export async function openExternalUrl(url: string): Promise<void> {
  const target = url.trim();
  if (!isExternalHref(target)) return;
  if (inTauri()) {
    await invoke("open_external_url", { url: target });
    return;
  }
  window.open(target, "_blank", "noopener,noreferrer");
}
