import type { ThemeName } from "@glm/shared";

export type ArtifactLanguage = "html" | "svg" | "mermaid" | "chart";

export interface Artifact {
  id: string;
  language: ArtifactLanguage;
  code: string;
  title: string;
}

const FENCE = /```(html|svg|mermaid|chart)\s*\n([\s\S]*?)```/gi;

function stripTags(value: string): string {
  return value.replace(/<[^>]+>/g, "").trim();
}

function titleFor(language: ArtifactLanguage, code: string): string {
  if (language === "html") {
    const title = /<title[^>]*>([\s\S]*?)<\/title>/i.exec(code);
    if (title?.[1]) return stripTags(title[1]);
    const heading = /<h1[^>]*>([\s\S]*?)<\/h1>/i.exec(code);
    if (heading?.[1]) return stripTags(heading[1]);
    return "Page HTML";
  }
  if (language === "svg") {
    const title = /<title[^>]*>([\s\S]*?)<\/title>/i.exec(code);
    return title?.[1] ? stripTags(title[1]) : "Graphique SVG";
  }
  if (language === "mermaid") {
    const first = code.split("\n").find((line) => line.trim());
    return first ? `Diagramme · ${first.trim().slice(0, 40)}` : "Diagramme Mermaid";
  }
  try {
    const parsed = JSON.parse(code) as { type?: string };
    return parsed.type ? `Graphique · ${parsed.type}` : "Graphique";
  } catch {
    return "Graphique";
  }
}

/** Extrait les blocs ```html / svg / mermaid / chart d'un message. */
export function extractArtifacts(content: string): Artifact[] {
  const artifacts: Artifact[] = [];
  let match: RegExpExecArray | null;
  let index = 0;
  FENCE.lastIndex = 0;
  while ((match = FENCE.exec(content)) !== null) {
    const language = match[1].toLowerCase() as ArtifactLanguage;
    const code = match[2].trim();
    if (!code) continue;
    artifacts.push({
      id: `${language}-${index}`,
      language,
      code,
      title: titleFor(language, code),
    });
    index += 1;
  }
  return artifacts;
}

function palette(theme: ThemeName) {
  if (theme === "light") {
    return { bg: "#ffffff", fg: "#0f172a", muted: "#475569", border: "rgba(15,23,42,.1)" };
  }
  return { bg: "#07090c", fg: "#e8eef4", muted: "#9aa7b4", border: "rgba(255,255,255,.09)" };
}

const BASE_CSS = (theme: ThemeName) => {
  const colors = palette(theme);
  return `
    :root { color-scheme: ${theme === "light" ? "light" : "dark"}; }
    * { box-sizing: border-box; }
    body { margin: 0; padding: 16px; background: ${colors.bg}; color: ${colors.fg};
      font: 14px/1.6 Inter, system-ui, sans-serif; }
    h1, h2, h3 { line-height: 1.25; }
    a { color: #34d3c8; }
    pre, code { font-family: "JetBrains Mono", ui-monospace, monospace; }
    table { border-collapse: collapse; width: 100%; }
    th, td { border: 1px solid ${colors.border}; padding: 6px 10px; text-align: left; }
    th { color: ${colors.muted}; }
    .glm-artifact-error { color: #ff6b6b; font-family: monospace; white-space: pre-wrap; }
  `;
};

/** Construit le document rendu dans l'iframe sandboxée. */
export function buildArtifactDocument(
  artifact: Artifact,
  theme: ThemeName,
): string {
  if (artifact.language === "html") {
    const css = `<style>${BASE_CSS(theme)}</style>`;
    if (/<html[\s>]/i.test(artifact.code)) {
      return /<\/head>/i.test(artifact.code)
        ? artifact.code.replace(/<\/head>/i, `${css}</head>`)
        : `${css}${artifact.code}`;
    }
    return `<!doctype html><html><head><meta charset="utf-8">${css}</head><body>${artifact.code}</body></html>`;
  }

  if (artifact.language === "svg") {
    return `<!doctype html><html><head><meta charset="utf-8"><style>${BASE_CSS(theme)}
      body { display: grid; place-items: center; min-height: 100vh; }
      svg { max-width: 100%; height: auto; }</style></head><body>${artifact.code}</body></html>`;
  }

  // Mermaid : rendu hors iframe par le composant MermaidBlock.
  return artifact.code;
}

/** Représentation Markdown d'un artifact (export). */
export function artifactMarkdown(artifact: Artifact): string {
  return `## ${artifact.title}\n\n\`\`\`${artifact.language}\n${artifact.code}\n\`\`\`\n`;
}
