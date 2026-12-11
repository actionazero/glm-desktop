
export type SettingsMap = Record<string, string>;

/** Applique les préférences d'apparence au document (live). */
export function applyAppearance(settings: SettingsMap) {
  if (typeof document === "undefined") return;
  const scale = Number(settings["appearance.fontScale"] ?? "100");
  document.body.style.zoom = `${Number.isFinite(scale) ? scale : 100}%`;
  document.body.classList.toggle(
    "density-compact",
    settings["appearance.density"] === "compact",
  );
  document.body.classList.toggle("grain-on", settings["appearance.grain"] === "true");
  document.body.classList.toggle(
    "no-animations",
    settings["appearance.animations"] === "false",
  );
}
