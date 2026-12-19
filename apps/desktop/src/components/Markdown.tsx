import { memo } from "react";
import ReactMarkdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import rehypeKatex from "rehype-katex";
import { CodeBlock } from "./CodeBlock";
import { ExternalLink } from "./ExternalLink";

const components: Components = {
  code({ className, children, node: _node, ...props }) {
    const text = String(children).replace(/\n$/, "");
    const match = /language-([\w+-]+)/.exec(className ?? "");
    const isBlock = Boolean(match) || text.includes("\n");
    if (!isBlock) {
      return (
        <code className={className} {...props}>
          {children}
        </code>
      );
    }
    return <CodeBlock language={match?.[1] ?? "texte"} code={text} />;
  },
  pre({ children }) {
    return <>{children}</>;
  },
  table({ children }) {
    return (
      <div className="table-scroll">
        <table>{children}</table>
      </div>
    );
  },
  a({ children, href, node: _node, ...props }) {
    return (
      <ExternalLink href={href ?? ""} {...props}>
        {children}
      </ExternalLink>
    );
  },
};

/**
 * Rendu Markdown mémoïsé : les mises à jour de sous-agents ou de statut qui
 * re-rendent un message sans changer son texte ne relancent pas le parsing
 * remark/KaTeX complet (coûteux sous WebKitGTK).
 */
export const Markdown = memo(function Markdown({
  content,
  className,
}: {
  content: string;
  className?: string;
}) {
  // Les plugins mathématiques ne servent que si le texte contient un
  // délimiteur `$` ; les charger inutilement ralentit chaque rendu Markdown.
  const hasMath = content.includes("$");
  return (
    <div className={`markdown ${className ?? ""}`}>
      <ReactMarkdown
        remarkPlugins={hasMath ? [remarkGfm, remarkMath] : [remarkGfm]}
        rehypePlugins={hasMath ? [rehypeKatex] : []}
        components={components}
      >
        {content}
      </ReactMarkdown>
    </div>
  );
});
