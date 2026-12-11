import { useEffect, useRef } from "react";
import { ShieldAlert, X } from "lucide-react";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { translate, type MessageKey } from "../i18n";

export function ApprovalDialog() {
  const approval = useChatStore((state) => state.approval);
  const resolve = useChatStore((state) => state.resolveApproval);
  const locale = useAppStore((state) => state.locale);
  const denyRef = useRef<HTMLButtonElement>(null);
  const t = (key: MessageKey) => translate(locale, key);

  useEffect(() => {
    if (approval) denyRef.current?.focus();
  }, [approval]);

  if (!approval) return null;

  let argumentsText = "{}";
  try {
    argumentsText = JSON.stringify(approval.arguments, null, 2);
  } catch {
    argumentsText = String(approval.arguments);
  }

  return (
    <div className="modal-backdrop" onClick={() => void resolve(false)}>
      <div
        className="modal modal--approval"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="approval-title"
        onClick={(event) => event.stopPropagation()}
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
            <strong>{approval.name}</strong>
          </p>
          <p className="tool-description">{t("tools.approvalIntro")}</p>
          <pre className="tool-arguments">{argumentsText}</pre>
          <div className="modal-actions">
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
          </div>
        </div>
      </div>
    </div>
  );
}
