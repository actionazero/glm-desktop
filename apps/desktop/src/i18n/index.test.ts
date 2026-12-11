import { describe, expect, it } from "vitest";
import { dictionaries, translate } from "./index";

describe("i18n", () => {
  it("le français et l'anglais exposent exactement les mêmes clés", () => {
    const frKeys = Object.keys(dictionaries.fr).sort();
    const enKeys = Object.keys(dictionaries.en).sort();
    expect(enKeys).toEqual(frKeys);
  });

  it("traduit en français par défaut", () => {
    expect(translate("fr", "app.name")).toBe("GLM Desktop");
    expect(translate("fr", "nav.newChat")).toBe("Nouveau chat");
  });

  it("traduit en anglais", () => {
    expect(translate("en", "nav.newChat")).toBe("New chat");
  });

  it("interpole les variables", () => {
    expect(translate("fr", "app.tagline", { x: 1 })).toBe(
      "Assistant local, privé par défaut",
    );
  });

  it("retombe sur la clé si elle est inconnue", () => {
    // @ts-expect-error clé volontairement invalide pour le test
    expect(translate("fr", "cle.inexistante")).toBe("cle.inexistante");
  });
});
