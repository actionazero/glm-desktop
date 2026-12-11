import { AlertTriangle, X } from "lucide-react";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { translate } from "../i18n";

export function ErrorBanner() {
  const locale = useAppStore((state) => state.locale);
  const error = useChatStore((state) => state.error);
  const setError = useChatStore((state) => state.setError);
  if (!error) return null;

  return (
    <div className="chat-error" role="alert">
      <AlertTriangle size={16} strokeWidth={1.6} />
      <span>{error}</span>
      <button
        type="button"
        className="icon-button"
        onClick={() => setError(null)}
        title={translate(locale, "common.dismiss")}
        aria-label={translate(locale, "common.dismiss")}
      >
        <X size={15} />
      </button>
    </div>
  );
}
