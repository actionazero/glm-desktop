import { useRef, useState, type ReactElement } from "react";
import { createPortal } from "react-dom";

interface TooltipState {
  left: number;
  top: number;
  width: number;
  above: boolean;
}

export function Tooltip({
  label,
  children,
}: {
  label: string;
  children: ReactElement;
}) {
  const anchorRef = useRef<HTMLSpanElement>(null);
  const [position, setPosition] = useState<TooltipState | null>(null);

  function show() {
    const anchor = anchorRef.current;
    if (!anchor) return;
    const rect = anchor.getBoundingClientRect();
    const width = Math.min(220, Math.max(120, window.innerWidth - 16));
    let left = rect.left + rect.width / 2 - width / 2;
    left = Math.max(8, Math.min(left, window.innerWidth - width - 8));
    const above = rect.bottom + 48 > window.innerHeight;
    const top = above ? rect.top - 8 : rect.bottom + 8;
    setPosition({ left, top, width, above });
  }

  function hide() {
    setPosition(null);
  }

  return (
    <span
      className="ui-tooltip-anchor"
      ref={anchorRef}
      onMouseEnter={show}
      onMouseLeave={hide}
      onFocus={show}
      onBlur={hide}
    >
      {children}
      {position &&
        createPortal(
          <div
            className="ui-tooltip"
            role="tooltip"
            style={{
              left: position.left,
              top: position.top,
              width: position.width,
              transform: position.above ? "translateY(-100%)" : undefined,
            }}
          >
            {label}
          </div>,
          document.body,
        )}
    </span>
  );
}
