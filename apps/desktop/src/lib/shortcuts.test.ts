import { describe, expect, it } from "vitest";
import {
  DEFAULT_SHORTCUT_BINDINGS,
  comboFromEvent,
  findShortcutConflict,
  formatCombo,
  normalizeCombo,
} from "./shortcuts";

describe("raccourcis clavier — normalisation et conflits", () => {
  it("convertit les événements en combinaisons canoniques", () => {
    expect(
      comboFromEvent({ key: "k", ctrlKey: true, metaKey: false, altKey: false, shiftKey: true }),
    ).toBe("Mod+Shift+K");
    expect(
      comboFromEvent({ key: ",", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false }),
    ).toBe("Mod+,");
    expect(
      comboFromEvent({ key: "`", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false }),
    ).toBe("Mod+Backquote");
    // AZERTY : la touche physique Backquote produit « ² » avec Ctrl.
    expect(
      comboFromEvent({
        key: "²",
        code: "Backquote",
        ctrlKey: true,
        metaKey: false,
        altKey: false,
        shiftKey: false,
      }),
    ).toBe("Mod+Backquote");
    expect(
      comboFromEvent({
        key: "Control",
        ctrlKey: true,
        metaKey: false,
        altKey: false,
        shiftKey: false,
      }),
    ).toBeNull();
    expect(
      comboFromEvent({ key: "a", ctrlKey: false, metaKey: false, altKey: false, shiftKey: false }),
    ).toBeNull();
  });

  it("normalise, formate et détecte les conflits", () => {
    expect(normalizeCombo("shift+ctrl+p")).toBe("Mod+Shift+P");
    expect(normalizeCombo("Ctrl+Alt+,")).toBe("Mod+Alt+,");
    expect(normalizeCombo("Ctrl+`")).toBe("Mod+Backquote");
    expect(normalizeCombo("K")).toBeNull();
    expect(formatCombo("Mod+Shift+P")).toBe("Ctrl + Shift + P");
    expect(formatCombo("Mod+Backquote")).toBe("Ctrl + `");
    expect(findShortcutConflict(DEFAULT_SHORTCUT_BINDINGS, "palette", "Mod+L")).toBe("composer");
    expect(findShortcutConflict(DEFAULT_SHORTCUT_BINDINGS, "palette", "Mod+Alt+K")).toBeNull();
  });
});
