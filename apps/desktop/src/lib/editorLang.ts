/**
 * Correspondance extension / langage pour l'éditeur CodeMirror.
 *
 * Le backend renvoie l'extension brute (`rs`, `tsx`, …) ; les blocs de code
 * du chat fournissent un nom de langage (`rust`, `typescript`, …). Les deux
 * passent par cette table unique.
 */
import type { Extension } from "@codemirror/state";

export interface LanguageSpec {
  /** Identifiant stable, affiché dans la barre de l'éditeur. */
  id: string;
  label: string;
  load: () => Promise<Extension>;
}

async function js(): Promise<Extension> {
  const { javascript } = await import("@codemirror/lang-javascript");
  return javascript();
}

async function ts(): Promise<Extension> {
  const { javascript } = await import("@codemirror/lang-javascript");
  return javascript({ typescript: true });
}

async function tsx(): Promise<Extension> {
  const { javascript } = await import("@codemirror/lang-javascript");
  return javascript({ typescript: true, jsx: true });
}

async function jsx(): Promise<Extension> {
  const { javascript } = await import("@codemirror/lang-javascript");
  return javascript({ jsx: true });
}

const SPECS: Record<string, LanguageSpec> = {
  js: { id: "js", label: "JavaScript", load: js },
  mjs: { id: "js", label: "JavaScript", load: js },
  cjs: { id: "js", label: "JavaScript", load: js },
  jsx: { id: "jsx", label: "JavaScript (JSX)", load: jsx },
  ts: { id: "ts", label: "TypeScript", load: ts },
  mts: { id: "ts", label: "TypeScript", load: ts },
  cts: { id: "ts", label: "TypeScript", load: ts },
  tsx: { id: "tsx", label: "TypeScript (TSX)", load: tsx },
  rs: {
    id: "rs",
    label: "Rust",
    load: async () => (await import("@codemirror/lang-rust")).rust(),
  },
  py: {
    id: "py",
    label: "Python",
    load: async () => (await import("@codemirror/lang-python")).python(),
  },
  json: {
    id: "json",
    label: "JSON",
    load: async () => (await import("@codemirror/lang-json")).json(),
  },
  md: {
    id: "md",
    label: "Markdown",
    load: async () => (await import("@codemirror/lang-markdown")).markdown(),
  },
  markdown: {
    id: "md",
    label: "Markdown",
    load: async () => (await import("@codemirror/lang-markdown")).markdown(),
  },
  html: {
    id: "html",
    label: "HTML",
    load: async () => (await import("@codemirror/lang-html")).html(),
  },
  htm: {
    id: "html",
    label: "HTML",
    load: async () => (await import("@codemirror/lang-html")).html(),
  },
  css: {
    id: "css",
    label: "CSS",
    load: async () => (await import("@codemirror/lang-css")).css(),
  },
  scss: {
    id: "css",
    label: "SCSS",
    load: async () => (await import("@codemirror/lang-css")).css(),
  },
  yml: {
    id: "yaml",
    label: "YAML",
    load: async () => (await import("@codemirror/lang-yaml")).yaml(),
  },
  yaml: {
    id: "yaml",
    label: "YAML",
    load: async () => (await import("@codemirror/lang-yaml")).yaml(),
  },
  sql: {
    id: "sql",
    label: "SQL",
    load: async () => (await import("@codemirror/lang-sql")).sql(),
  },
  c: {
    id: "cpp",
    label: "C",
    load: async () => (await import("@codemirror/lang-cpp")).cpp(),
  },
  h: {
    id: "cpp",
    label: "C/C++",
    load: async () => (await import("@codemirror/lang-cpp")).cpp(),
  },
  hpp: {
    id: "cpp",
    label: "C++",
    load: async () => (await import("@codemirror/lang-cpp")).cpp(),
  },
  cpp: {
    id: "cpp",
    label: "C++",
    load: async () => (await import("@codemirror/lang-cpp")).cpp(),
  },
  cc: {
    id: "cpp",
    label: "C++",
    load: async () => (await import("@codemirror/lang-cpp")).cpp(),
  },
  java: {
    id: "java",
    label: "Java",
    load: async () => (await import("@codemirror/lang-java")).java(),
  },
  sh: {
    id: "sh",
    label: "Shell",
    load: async () => (await import("@codemirror/lang-javascript")).javascript(),
  },
  bash: {
    id: "sh",
    label: "Shell",
    load: async () => (await import("@codemirror/lang-javascript")).javascript(),
  },
  toml: {
    id: "toml",
    label: "TOML",
    load: async () => (await import("@codemirror/lang-yaml")).yaml(),
  },
  txt: { id: "txt", label: "Texte", load: async () => [] },
};

/** Alias de noms de langage (clôtures Markdown) vers une extension. */
const ALIASES: Record<string, string> = {
  javascript: "js",
  "node": "js",
  typescript: "ts",
  rust: "rs",
  python: "py",
  py3: "py",
  markdown: "md",
  gfm: "md",
  yaml: "yaml",
  yml: "yml",
  jsonc: "json",
  shell: "sh",
  zsh: "sh",
  console: "txt",
  text: "txt",
  plaintext: "txt",
  c: "c",
  "c++": "cpp",
  cxx: "cpp",
  hpp: "hpp",
  kotlin: "java",
  objectivec: "c",
};

/** Normalise une extension ou un nom de langage vers une clé de table. */
export function normalizeLanguageKey(value: string): string {
  const cleaned = value.trim().toLowerCase().replace(/^\./, "");
  return ALIASES[cleaned] ?? cleaned;
}

/** Spécification de langage pour une extension (`rs`, `.tsx`, …). */
export function languageForExtension(extension: string): LanguageSpec | null {
  return SPECS[normalizeLanguageKey(extension)] ?? null;
}

/** Extension déduite d'une clôture de code (`typescript` → `ts`). */
export function extensionForLanguage(language: string): string {
  const key = normalizeLanguageKey(language);
  return SPECS[key] ? key : "txt";
}

/** Nom lisible d'une extension, pour la barre de l'éditeur. */
export function languageLabel(extension: string): string {
  return languageForExtension(extension)?.label ?? "Texte";
}

/** Nom de fichier proposé pour un extrait de code du chat. */
export function suggestedFileName(language: string): string {
  const extension = extensionForLanguage(language);
  return extension === "txt" ? "extrait.txt" : `extrait.${extension}`;
}
