import { useState } from "react";
import { Dices, Sparkles, X } from "lucide-react";
import type { Bot } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { translate, type MessageKey } from "../i18n";
import { DotAvatar } from "./DotAvatar";

function randomSeed(): string {
  return `dot-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;
}

export function BotEditor({
  bot,
  onClose,
}: {
  bot: Bot | null;
  onClose: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const models = useChatStore((state) => state.models);
  const createBot = useChatStore((state) => state.createBot);
  const updateBot = useChatStore((state) => state.updateBot);

  const [name, setName] = useState(bot?.name ?? "");
  const [persona, setPersona] = useState(bot?.persona ?? "");
  const [seed, setSeed] = useState(bot?.avatarSeed ?? randomSeed());
  const [model, setModel] = useState(bot?.model ?? "");
  const [saving, setSaving] = useState(false);

  const t = (key: MessageKey) => translate(locale, key);
  const valid = name.trim().length > 0 && persona.trim().length > 0;

  async function save() {
    if (!valid || saving) return;
    setSaving(true);
    const input = {
      name: name.trim(),
      persona: persona.trim(),
      avatarSeed: seed,
      model: model || null,
    };
    const result = bot ? await updateBot(bot.id, input) : await createBot(input);
    setSaving(false);
    if (result) onClose();
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal modal--editor"
        role="dialog"
        aria-modal="true"
        aria-labelledby="bot-editor-title"
        onClick={(event) => event.stopPropagation()}
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Sparkles size={18} strokeWidth={1.5} />
            </span>
            <h2 id="bot-editor-title">
              {bot ? t("bots.edit") : t("bots.create")}
            </h2>
          </div>
          <button
            type="button"
            className="icon-button"
            onClick={onClose}
            aria-label={t("common.close")}
          >
            <X size={17} strokeWidth={1.5} />
          </button>
        </header>

        <form
          className="modal-body bot-editor"
          onSubmit={(event) => {
            event.preventDefault();
            void save();
          }}
        >
          <div className="bot-editor-top">
            <div className="bot-editor-preview">
              <DotAvatar seed={seed} size={108} glow name={name || "Dot"} />
              <span className="bot-editor-seed" title={seed}>
                {seed}
              </span>
            </div>

            <div className="bot-editor-fields">
              <label className="field">
                <span>{t("bots.name")}</span>
                <input
                  value={name}
                  autoFocus
                  maxLength={60}
                  placeholder="Ex. Coder"
                  onChange={(event) => setName(event.target.value)}
                />
              </label>

              <label className="field">
                <span>{t("bots.model")}</span>
                <select
                  value={model}
                  onChange={(event) => setModel(event.target.value)}
                >
                  <option value="">{t("bots.defaultModel")}</option>
                  {models.map((item) => (
                    <option key={item.name} value={item.name}>
                      {item.name}
                    </option>
                  ))}
                </select>
              </label>

              <button
                type="button"
                className="cta-button bot-editor-dice"
                onClick={() => setSeed(randomSeed())}
              >
                <Dices size={16} strokeWidth={1.5} />
                {t("bots.regenerateAvatar")}
              </button>
            </div>
          </div>

          <label className="field">
            <span>{t("bots.persona")}</span>
            <textarea
              value={persona}
              rows={7}
              maxLength={8000}
              placeholder={t("bots.personaPlaceholder")}
              onChange={(event) => setPersona(event.target.value)}
            />
            <span className="field-hint">{t("bots.personaHint")}</span>
          </label>

          <div className="modal-actions">
            <button type="button" className="cta-button" onClick={onClose}>
              {t("common.cancel")}
            </button>
            <button
              type="submit"
              className="cta-button cta-primary"
              disabled={!valid || saving}
            >
              {bot ? t("common.save") : t("bots.create")}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
