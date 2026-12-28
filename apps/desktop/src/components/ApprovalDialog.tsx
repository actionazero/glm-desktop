import { useEffect, useRef, useState } from "react";
import {
  ChevronDown,
  Clock3,
  FolderOpen,
  Infinity as InfinityIcon,
  ShieldAlert,
  ShieldCheck,
  X,
} from "lucide-react";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { translate, type MessageKey } from "../i18n";
import { trapFocus } from "../lib/focusTrap";

export function ApprovalDialog() {
  const approval = useChatStore((state) => state.approval);
  const resolve = useChatStore((state) => state.resolveApproval);
  const locale = useAppStore((state) => state.locale);
  const denyRef = useRef<HTMLButtonElement>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const previousFocus = useRef<HTMLElement | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    if (approval) {
      previousFocus.current = document.activeElement as HTMLElement | null;
      denyRef.current?.focus();
      setMenuOpen(false);
      return () => {
        const previous = previousFocus.current;
        if (previous?.isConnected) previous.focus();
      };
    }
  }, [approval]);

  useEffect(() => {
    if (!approval) return;
    const currentApproval = approval;
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        void resolve(false);
        return;
      }
      if (event.key === "Enter") {
        const target = event.target instanceof Element ? event.target : null;
        if (target?.closest(".approval-menu")) {
          // Laisse le bouton du menu appliquer sa propre portée.
          return;
        }
        event.preventDefault();
        if (event.shiftKey) {
          if (currentApproval.alwaysAllowEnabled && currentApproval.autoApprovable) {
            void resolve(true, "persistent");
          }
          return;
        }
        if (target?.closest(".approval-always__main")) {
          // Entrée sur « Toujours autoriser » = clic simple (persistant).
          void resolve(true, "persistent");
          return;
        }
        void resolve(true);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [approval, resolve]);

  if (!approval) return null;

  let argumentsText = "{}";
  try {
    argumentsText = JSON.stringify(approval.arguments, null, 2);
  } catch {
    argumentsText = String(approval.arguments);
  }

  const alwaysDisabled = !approval.autoApprovable;
  const groupedCalls = approval.calls && approval.calls.length > 1 ? approval.calls : null;
  const connectionApproval = approval.name.startsWith("connection_");
  const workspaceApprovable = Boolean(approval.workspaceApprovable && approval.workspaceRoot);
  const summarizeArguments = (value: unknown): string => {
    try {
      const text = JSON.stringify(value, null, 2);
      return text.length > 600 ? `${text.slice(0, 600)}\n…` : text;
    } catch {
      return String(value);
    }
  };
  const connectionArguments =
    approval.arguments && typeof approval.arguments === "object"
      ? (approval.arguments as Record<string, unknown>)
      : {};
  const connectionTarget = String(
    connectionArguments.channel ?? connectionArguments.to ?? connectionArguments.repo ?? "",
  );
  const connectionMessage = String(
    connectionArguments.text ?? connectionArguments.body ?? connectionArguments.subject ?? "",
  );

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onClick={(event) => {
        if (event.target === event.currentTarget) {
          void resolve(false);
        }
      }}
    >
      <div
        ref={dialogRef}
        onKeyDownCapture={(event) => trapFocus(event, dialogRef.current)}
        className="modal modal--approval"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="approval-title"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon modal-icon--danger">
              <ShieldAlert size={18} strokeWidth={1.5} />
            </span>
            <h2 id="approval-title">{t("tools.approvalTitle")}</h2>
          </div>
          <button
            type="button"
            className="icon-button"
            onClick={() => void resolve(false)}
            aria-label={t("common.close")}
          >
            <X size={17} />
          </button>
        </header>

        <div className="modal-body tool-body">
          <p className="tool-server">
            <strong>
              {groupedCalls
                ? t("tools.approvalGroupTitle", { count: groupedCalls.length })
                : approval.name}
            </strong>
          </p>
          {!groupedCalls && <p className="tool-description">{t("tools.approvalIntro")}</p>}
          {approval.security && (
            <div className={`approval-security is-${approval.security}`} role="alert">
              <strong>
                {approval.security === "destructive"
                  ? t("tools.destructiveTitle")
                  : t("tools.securityAlertTitle", {
                      class: approval.security.toUpperCase(),
                    })}
              </strong>
              <span>
                {approval.security === "destructive"
                  ? approval.securityReason
                    ? t("tools.destructiveReason", {
                        reason: approval.securityReason,
                      })
                    : t("tools.destructiveHint")
                  : approval.securityReason
                    ? t("tools.securityAlertReason", {
                        class: approval.security.toUpperCase(),
                        reason: approval.securityReason,
                      })
                    : t("tools.securityAlertHint")}
              </span>
            </div>
          )}
          {groupedCalls ? (
            <div className="approval-group" data-testid="approval-group">
              <p className="tool-description">
                {t("tools.approvalGroupIntro", { count: groupedCalls.length })}
              </p>
              <ul className="approval-group__list">
                {groupedCalls.map((entry) => (
                  <li className="approval-group__call" key={entry.callId}>
                    <div className="approval-group__head">
                      <strong>{entry.name}</strong>
                      {entry.security && (
                        <span className={`approval-chip is-${entry.security}`}>
                          {entry.security.toUpperCase()}
                        </span>
                      )}
                    </div>
                    <pre>{summarizeArguments(entry.arguments)}</pre>
                    {entry.securityReason && (
                      <small className="approval-group__reason">{entry.securityReason}</small>
                    )}
                  </li>
                ))}
              </ul>
            </div>
          ) : connectionApproval ? (
            <div className="approval-preview">
              <strong>{t("tools.connectionPreviewTitle")}</strong>
              {connectionTarget && (
                <p>
                  {t("tools.connectionTarget")} : <code>{connectionTarget}</code>
                </p>
              )}
              {connectionMessage && (
                <>
                  <span>{t("tools.connectionMessage")}</span>
                  <pre>{connectionMessage}</pre>
                </>
              )}
              <details>
                <summary>{t("common.details")}</summary>
                <pre className="tool-arguments">{argumentsText}</pre>
              </details>
            </div>
          ) : (
            <pre className="tool-arguments">{argumentsText}</pre>
          )}

          <div className="modal-actions modal-actions--approval">
            <button
              ref={denyRef}
              type="button"
              className="cta-button"
              onClick={() => void resolve(false)}
            >
              {t("tools.deny")}
            </button>
            <button
              type="button"
              className="cta-button cta-primary"
              onClick={() => void resolve(true)}
            >
              {t("tools.allow")}
            </button>
            {approval.alwaysAllowEnabled && (
              <div className="approval-always">
                <button
                  type="button"
                  className="cta-button approval-always__main"
                  disabled={alwaysDisabled}
                  title={
                    alwaysDisabled ? t("tools.alwaysDisabledHint") : t("tools.alwaysPersistentHint")
                  }
                  onClick={() => void resolve(true, "persistent")}
                >
                  <ShieldCheck size={14} strokeWidth={1.7} />
                  {t("tools.alwaysAllow")}
                </button>
                <button
                  type="button"
                  className="cta-button approval-always__caret"
                  disabled={alwaysDisabled}
                  aria-label={t("tools.scopeMenu")}
                  aria-haspopup="menu"
                  aria-expanded={menuOpen}
                  title={t("tools.scopeMenu")}
                  onClick={() => setMenuOpen((open) => !open)}
                >
                  <ChevronDown size={14} strokeWidth={1.8} />
                </button>
                {menuOpen && !alwaysDisabled && (
                  <div className="approval-menu" role="menu">
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => void resolve(true, "session")}
                    >
                      <Clock3 size={14} strokeWidth={1.7} />
                      <span>
                        <strong>{t("tools.alwaysSession")}</strong>
                        <small>{t("tools.alwaysSessionHint")}</small>
                      </span>
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => void resolve(true, "persistent")}
                    >
                      <InfinityIcon size={14} strokeWidth={1.7} />
                      <span>
                        <strong>{t("tools.alwaysPersistent")}</strong>
                        <small>{t("tools.alwaysPersistentHint")}</small>
                      </span>
                    </button>
                  </div>
                )}
              </div>
            )}
            {workspaceApprovable && (
              <button
                type="button"
                className="cta-button approval-workspace"
                title={t("tools.workspaceHint", { root: approval.workspaceRoot ?? "" })}
                onClick={() => void resolve(true, "workspace")}
              >
                <FolderOpen size={14} strokeWidth={1.7} />
                {t("tools.workspaceAllow")}
              </button>
            )}
          </div>

          {workspaceApprovable && (
            <p className="approval-note approval-note--workspace">
              {t("tools.workspaceHint", { root: approval.workspaceRoot ?? "" })}
            </p>
          )}
          {connectionApproval ? (
            <p className="approval-note approval-note--warning">
              {t("tools.connectionApprovalNote")}
            </p>
          ) : approval.autoApprovable ? (
            <p className="approval-note">{t("tools.autoExplain", { name: approval.name })}</p>
          ) : (
            <p className="approval-note approval-note--warning">{t("tools.blacklistedHint")}</p>
          )}
        </div>
      </div>
    </div>
  );
}
