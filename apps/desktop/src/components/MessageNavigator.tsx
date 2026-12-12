import { ArrowDown, ArrowUp } from "lucide-react";
import { useAppStore } from "../store/app";
import { translate, type MessageKey } from "../i18n";

/**
 * Pilule flottante de navigation entre les messages utilisateur.
 * Présentation pure : la visibilité et les actions viennent de MessageList.
 */
export function MessageNavigator({
  visible,
  position,
  total,
  onPrevious,
  onNext,
}: {
  visible: boolean;
  position: number;
  total: number;
  onPrevious: () => void;
  onNext: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  if (!visible) return null;

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const atFirst = position <= 1;
  const atLast = position >= total;
  const nextLabel = atLast ? t("messageNav.latest") : t("messageNav.next");

  return (
    <div
      className="message-nav"
      role="group"
      aria-label={t("messageNav.label")}
    >
      <button
        type="button"
        className="message-nav-button"
        onClick={onPrevious}
        disabled={atFirst}
        aria-label={t("messageNav.previous")}
        title={t("messageNav.previous")}
      >
        <ArrowUp size={15} strokeWidth={2} />
      </button>
      <span
        className="message-nav-position"
        aria-label={t("messageNav.position", { position, total })}
      >
        {position} / {total}
      </span>
      <button
        type="button"
        className="message-nav-button"
        onClick={onNext}
        aria-label={nextLabel}
        title={nextLabel}
      >
        <ArrowDown size={15} strokeWidth={2} />
      </button>
    </div>
  );
}
