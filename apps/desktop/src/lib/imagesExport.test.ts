import { describe, expect, it } from "vitest";
import { exportFileName, exportSlug } from "../../../../plugins-ui/gallery/src/lib/images";

describe("export d'images", () => {
  it("produit un slug lisible aligné sur le backend", () => {
    expect(exportSlug("Un Renard dans la neige !")).toBe("un-renard-dans-la-neige");
    expect(exportSlug("Été 2026 — Poster !!")).toBe("ete-2026-poster");
    expect(exportSlug("   ")).toBe("image");
  });

  it("nomme les fichiers selon plateforme, preset, slug et format", () => {
    const image = {
      platform: "instagram",
      presetId: "instagram-story",
      prompt: "Un Renard dans la neige !",
      promptUsed: null,
    };
    expect(exportFileName(image, "png")).toBe(
      "instagram-instagram-story-un-renard-dans-la-neige.png",
    );
    expect(exportFileName(image, "jpeg", true)).toBe(
      "instagram-instagram-story-un-renard-dans-la-neige-guides.jpg",
    );
    expect(
      exportFileName(
        { platform: null, presetId: null, prompt: "", promptUsed: "Prompt utilisé" },
        "png",
      ),
    ).toBe("generic-generic-prompt-utilise.png");
  });
});
