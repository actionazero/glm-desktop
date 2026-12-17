import { useEffect, useId, useRef, useState } from "react";

let mermaidPromise: Promise<typeof import("mermaid").default> | null = null;

function loadMermaid() {
  if (!mermaidPromise) {
    mermaidPromise = import("mermaid").then((module) => module.default);
  }
  return mermaidPromise;
}

export function MermaidBlock({ code }: { code: string }) {
  const [svg, setSvg] = useState<string>("");
  const [error, setError] = useState<string | null>(null);
  const generatedId = useId().replace(/[^a-zA-Z0-9]/g, "");
  const idRef = useRef(`mermaid-${generatedId}`);
  const theme = document.documentElement.dataset.theme;

  useEffect(() => {
    let cancelled = false;
    setError(null);
    loadMermaid()
      .then(async (mermaid) => {
        mermaid.initialize({
          startOnLoad: false,
          securityLevel: "strict",
          theme: theme === "light" ? "default" : "dark",
          fontFamily: "Inter, system-ui, sans-serif",
        });
        try {
          const rendered = await mermaid.render(idRef.current, code);
          if (!cancelled) setSvg(rendered.svg);
        } catch (renderError) {
          if (!cancelled) {
            setError(
              renderError instanceof Error ? renderError.message : String(renderError),
            );
          }
        }
      })
      .catch((loadError) => {
        if (!cancelled) setError(String(loadError));
      });
    return () => {
      cancelled = true;
    };
  }, [code, theme]);

  if (error) {
    return (
      <pre className="code-fallback" title="Diagramme Mermaid invalide">
        {code}
      </pre>
    );
  }

  if (!svg) {
    return <div className="mermaid-loading">Rendu du diagramme…</div>;
  }

  return (
    <div
      className="mermaid-diagram"
      // Mermaid est configuré en securityLevel strict : le SVG produit est sûr.
      dangerouslySetInnerHTML={{ __html: svg }}
    />
  );
}
