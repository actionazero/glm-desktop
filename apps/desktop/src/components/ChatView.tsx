import { Bot, Sparkles, Users } from "lucide-react";
import { useAppStore } from "../store/app";
import { translate } from "../i18n";
import { DotAvatar } from "./DotAvatar";

export function ChatView() {
  const locale = useAppStore((state) => state.locale);
  const togglePanel = useAppStore((state) => state.togglePanel);
  const t = (key: Parameters<typeof translate>[1]) => translate(locale, key);

  return (
    <div className="chat-scroll">
      <div className="chat-column">
        <section className="empty-state" aria-labelledby="empty-title">
          <div className="dot-stage">
            <span className="dot-stage-halo" aria-hidden="true" />
            <DotAvatar seed="glm" size={132} glow name="GLM" />
          </div>

          <h2 id="empty-title" className="empty-title">
            {t("empty.title")}
          </h2>
          <p className="empty-subtitle">{t("empty.subtitle")}</p>

          <div className="empty-actions">
            <button type="button" className="cta-button cta-primary">
              <Sparkles size={16} strokeWidth={1.5} />
              {t("empty.cta.chat")}
            </button>
            <button type="button" className="cta-button">
              <Bot size={16} strokeWidth={1.5} />
              {t("empty.cta.bots")}
            </button>
            <button
              type="button"
              className="cta-button"
              onClick={() => togglePanel("fleet")}
            >
              <Users size={16} strokeWidth={1.5} />
              {t("empty.cta.fleet")}
            </button>
          </div>

          <span className="empty-hint">{t("empty.hint")}</span>
        </section>
      </div>
    </div>
  );
}
