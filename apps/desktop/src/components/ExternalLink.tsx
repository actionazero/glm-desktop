import type { AnchorHTMLAttributes, MouseEvent, ReactNode } from "react";
import { isExternalHref, openExternalUrl } from "../lib/links";

type ExternalLinkProps = Omit<AnchorHTMLAttributes<HTMLAnchorElement>, "href"> & {
  href: string;
  children?: ReactNode;
};

/**
 * Ancre des contenus générés (Markdown, résultats web, documentation) :
 * le clic ouvre le navigateur système via Tauri au lieu de naviguer dans la
 * WebView, ce qui ne faisait rien avec `target="_blank"`.
 */
export function ExternalLink({
  href,
  children,
  onClick,
  ...rest
}: ExternalLinkProps) {
  function handleClick(event: MouseEvent<HTMLAnchorElement>) {
    onClick?.(event);
    if (event.defaultPrevented || !isExternalHref(href)) return;
    event.preventDefault();
    void openExternalUrl(href).catch((error) => {
      console.error("open_external_url failed", error);
    });
  }

  const external = isExternalHref(href);
  return (
    <a
      {...rest}
      href={href}
      {...(external ? { target: "_blank", rel: "noreferrer noopener" } : {})}
      onClick={handleClick}
    >
      {children}
    </a>
  );
}
