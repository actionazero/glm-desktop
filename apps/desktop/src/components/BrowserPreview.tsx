import "../styles/browser-preview.css";
import { useEffect, useState } from "react";
import { ExternalLink, Globe, RotateCw } from "lucide-react";
import { useAppStore } from "../store/app";
import { usePreviewStore } from "../store/preview";
import { translate } from "../i18n";

export function BrowserPreview() {
  const locale = useAppStore((state) => state.locale);
  const url = usePreviewStore((state) => state.url);
  const open = usePreviewStore((state) => state.open);
  const t = (key: Parameters<typeof translate>[1]) => translate(locale, key);
  const [draft, setDraft] = useState(url);
  const [nonce, setNonce] = useState(0);

  useEffect(() => setDraft(url), [url]);

  return (
    <div className="browser-preview">
      <form
        className="browser-bar"
        onSubmit={(event) => {
          event.preventDefault();
          void open(draft.trim());
        }}
      >
        <Globe size={14} strokeWidth={1.6} />
        <input
          className="browser-url"
          value={draft}
          onChange={(event) => setDraft(event.target.value)}
          placeholder="http://localhost:5173"
          aria-label={t("preview.url")}
        />
        <button
          type="submit"
          className="icon-button"
          title={t("preview.go")}
          aria-label={t("preview.go")}
        >
          <ExternalLink size={14} />
        </button>
        <button
          type="button"
          className="icon-button"
          title={t("preview.reload")}
          aria-label={t("preview.reload")}
          onClick={() => setNonce((value) => value + 1)}
        >
          <RotateCw size={14} />
        </button>
      </form>
      {url ? (
        <iframe
          key={`${url}-${nonce}`}
          className="browser-frame"
          src={url}
          title={t("preview.title")}
          sandbox="allow-scripts allow-same-origin allow-forms allow-popups"
        />
      ) : (
        <div className="panel-empty">
          <span className="panel-empty-icon" aria-hidden="true">
            <Globe size={26} />
          </span>
          <p>{t("preview.empty")}</p>
        </div>
      )}
    </div>
  );
}
