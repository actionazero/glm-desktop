import { useEffect, useRef, useState } from "react";
import { ArrowUp, Paperclip } from "lucide-react";
import { useAppStore } from "../store/app";
import { translate } from "../i18n";

export function Composer() {
  const locale = useAppStore((state) => state.locale);
  const t = (key: Parameters<typeof translate>[1]) => translate(locale, key);
  const [value, setValue] = useState("");
  const [notice, setNotice] = useState(false);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    const element = textareaRef.current;
    if (!element) return;
    element.style.height = "auto";
    element.style.height = `${Math.min(element.scrollHeight, 240)}px`;
  }, [value]);

  function submit() {
    if (!value.trim()) return;
    setNotice(true);
    setValue("");
    window.setTimeout(() => setNotice(false), 4000);
  }

  return (
    <div className="composer-wrap">
      <form
        className="composer"
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
        aria-label={t("composer.placeholder")}
      >
        <button
          type="button"
          className="icon-button composer-attach"
          title={t("composer.attach")}
          aria-label={t("composer.attach")}
        >
          <Paperclip size={18} strokeWidth={1.5} />
        </button>

        <textarea
          ref={textareaRef}
          className="composer-input"
          value={value}
          rows={1}
          placeholder={t("composer.placeholderM1")}
          onChange={(event) => setValue(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              submit();
            }
          }}
        />

        <button
          type="submit"
          className="composer-send"
          disabled={!value.trim()}
          title={t("composer.send")}
          aria-label={t("composer.send")}
        >
          <ArrowUp size={18} strokeWidth={2} />
        </button>
      </form>

      <div className="composer-meta">
        <span className="composer-hint">{t("composer.hint")}</span>
        {notice && (
          <span className="composer-notice" role="status" aria-live="polite">
            {t("composer.m1Notice")}
          </span>
        )}
      </div>
    </div>
  );
}
