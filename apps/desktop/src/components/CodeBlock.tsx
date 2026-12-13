import { useEffect, useState } from "react";
import { Check, Copy, FolderTree, WrapText } from "lucide-react";
import { useAppStore } from "../store/app";
import { useStudioStore } from "../store/studio";
import { translate } from "../i18n";
import { MermaidBlock } from "./MermaidBlock";

type ShikiHighlighter = Awaited<
  ReturnType<typeof import("shiki").createHighlighter>
>;

let highlighterPromise: Promise<ShikiHighlighter> | null = null;

function getHighlighter(): Promise<ShikiHighlighter> {
  if (!highlighterPromise) {
    highlighterPromise = import("shiki").then((shiki) =>
      shiki.createHighlighter({
        themes: ["github-dark", "github-light"],
        langs: [],
      }),
    );
  }
  return highlighterPromise;
}

const LANGUAGE_ALIASES: Record<string, string> = {
  ts: "typescript",
  js: "javascript",
  jsx: "jsx",
  tsx: "tsx",
  py: "python",
  sh: "bash",
  shell: "bash",
  zsh: "bash",
  rs: "rust",
  md: "markdown",
  yml: "yaml",
  ps1: "powershell",
  "c++": "cpp",
  cs: "csharp",
};

function normalizeLanguage(language: string): string {
  return LANGUAGE_ALIASES[language.toLowerCase()] ?? language.toLowerCase();
}

export function CodeBlock({ language, code }: { language: string; code: string }) {
  const theme = useAppStore((state) => state.theme);
  const locale = useAppStore((state) => state.locale);
  const [html, setHtml] = useState<string>("");
  const [copied, setCopied] = useState(false);
  const [wrap, setWrap] = useState(false);

  useEffect(() => {
    if (!language || language === "mermaid") return;
    let cancelled = false;
    const shikiTheme = theme === "light" ? "github-light" : "github-dark";

    getHighlighter()
      .then(async (highlighter) => {
        const lang = normalizeLanguage(language);
        try {
          await highlighter.loadLanguage(lang as never);
        } catch {
          return; // langage inconnu : on garde le rendu brut
        }
        if (cancelled) return;
        setHtml(highlighter.codeToHtml(code, { lang, theme: shikiTheme }));
      })
      .catch(() => {
        // shiki indisponible : fallback <pre> plus bas
      });

    return () => {
      cancelled = true;
    };
  }, [code, language, theme]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    } catch {
      setCopied(false);
    }
  }

  return (
    <div className={`code-block ${wrap ? "is-wrapped" : ""}`}>
      <header className="code-header">
        <span className="code-lang">{language || "texte"}</span>
        <div className="code-actions">
          <button
            type="button"
            className="code-action code-action--studio"
            onClick={() => {
              useStudioStore.getState().openFromChat(code, language);
              useAppStore.getState().setView("studio");
            }}
            title={translate(locale, "studio.openFromChat")}
            aria-label={translate(locale, "studio.openFromChat")}
          >
            <FolderTree size={14} strokeWidth={1.5} />
          </button>
          <button
            type="button"
            className="code-action"
            onClick={() => setWrap((value) => !value)}
            title="Retour à la ligne"
            aria-label="Retour à la ligne"
            aria-pressed={wrap}
          >
            <WrapText size={14} strokeWidth={1.5} />
          </button>
          <button
            type="button"
            className="code-action"
            onClick={copy}
            title="Copier le code"
            aria-label="Copier le code"
          >
            {copied ? (
              <Check size={14} strokeWidth={1.5} />
            ) : (
              <Copy size={14} strokeWidth={1.5} />
            )}
          </button>
        </div>
      </header>

      {language === "mermaid" ? (
        <MermaidBlock code={code} />
      ) : html ? (
        <div className="code-body" dangerouslySetInnerHTML={{ __html: html }} />
      ) : (
        <pre className="code-fallback">
          <code>{code}</code>
        </pre>
      )}
    </div>
  );
}
