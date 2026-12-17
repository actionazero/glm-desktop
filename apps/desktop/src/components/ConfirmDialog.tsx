import { useEffect, useRef } from "react";
import { AlertTriangle } from "lucide-react";
import { useAppStore } from "../store/app";
import { translate } from "../i18n";
import { trapFocus } from "../lib/focusTrap";

export interface ConfirmDialogProps {
  open: boolean;
  title: string;
  message: string;
  confirmLabel: string;
  onConfirm: () => void;
  onCancel: () => void;
}

export function ConfirmDialog({
  open,
  title,
  message,
  confirmLabel,
  onConfirm,
  onCancel,
}: ConfirmDialogProps) {
  const locale = useAppStore((state) => state.locale);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const previousFocus = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!open) return;
    previousFocus.current = document.activeElement as HTMLElement | null;
    cancelRef.current?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onCancel();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      const previous = previousFocus.current;
      if (previous?.isConnected) previous.focus();
    };
  }, [open, onCancel]);

  if (!open) return null;

  return (
    <div
        className="modal-backdrop"
        role="presentation"
        onClick={(event) => {
          if (event.target === event.currentTarget) {
            onCancel();
          }
        }}
      >
      <div
        ref={dialogRef}
        onKeyDownCapture={(event) => trapFocus(event, dialogRef.current)}
        className="modal modal--small"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="confirm-title"
        aria-describedby="confirm-message"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon modal-icon--danger">
              <AlertTriangle size={18} strokeWidth={1.5} />
            </span>
            <h2 id="confirm-title">{title}</h2>
          </div>
        </header>
        <div className="modal-body">
          <p className="modal-text" id="confirm-message">
            {message}
          </p>
          <div className="modal-actions">
            <button
              ref={cancelRef}
              type="button"
              className="cta-button"
              onClick={onCancel}
            >
              {translate(locale, "common.cancel")}
            </button>
            <button type="button" className="cta-button cta-danger" onClick={onConfirm}>
              {confirmLabel}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
