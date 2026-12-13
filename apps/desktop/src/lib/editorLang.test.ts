import { describe, expect, it } from "vitest";
import {
  extensionForLanguage,
  languageForExtension,
  languageLabel,
  normalizeLanguageKey,
  suggestedFileName,
} from "./editorLang";

describe("editorLang", () => {
  it("résout les extensions courantes", () => {
    expect(languageForExtension("rs")?.id).toBe("rs");
    expect(languageForExtension(".tsx")?.id).toBe("tsx");
    expect(languageForExtension("tsx")?.label).toBe("TypeScript (TSX)");
    expect(languageForExtension("yml")?.id).toBe("yaml");
    expect(languageForExtension("inconnue")).toBeNull();
  });

  it("normalise les alias des blocs de code", () => {
    expect(normalizeLanguageKey("TypeScript")).toBe("ts");
    expect(normalizeLanguageKey("Rust")).toBe("rs");
    expect(normalizeLanguageKey("c++")).toBe("cpp");
    expect(normalizeLanguageKey("shell")).toBe("sh");
    expect(extensionForLanguage("typescript")).toBe("ts");
    expect(extensionForLanguage("inconnu")).toBe("txt");
  });

  it("propose un nom de fichier pour un extrait", () => {
    expect(suggestedFileName("typescript")).toBe("extrait.ts");
    expect(suggestedFileName("rust")).toBe("extrait.rs");
    expect(suggestedFileName("markdown")).toBe("extrait.md");
    expect(suggestedFileName("mystere")).toBe("extrait.txt");
  });

  it("affiche un libellé lisible", () => {
    expect(languageLabel("rs")).toBe("Rust");
    expect(languageLabel("md")).toBe("Markdown");
    expect(languageLabel("?")).toBe("Texte");
  });
});
