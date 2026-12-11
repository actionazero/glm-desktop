import { useEffect, useState } from "react";
import {
  Pencil,
  MessageSquarePlus,
  Plus,
  Sparkles,
  Trash2,
} from "lucide-react";
import type { Bot } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { translate, type MessageKey } from "../i18n";
import { DotAvatar } from "./DotAvatar";
import { BotEditor } from "./BotEditor";
import { ConfirmDialog } from "./ConfirmDialog";

function BotCard({
  bot,
  onChat,
  onEdit,
  onDelete,
}: {
  bot: Bot;
  onChat: () => void;
  onEdit: () => void;
  onDelete: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey) => translate(locale, key);

  return (
    <article className="bot-card">
      <div className="bot-card-head">
        <DotAvatar seed={bot.avatarSeed} size={72} name={bot.name} />
        <div className="bot-card-title">
          <h3>{bot.name}</h3>
          <span className="bot-card-model">
            {bot.model ?? t("bots.defaultModel")}
          </span>
          {bot.isPreset && <span className="bot-card-preset">{t("bots.preset")}</span>}
        </div>
      </div>

      <p className="bot-card-persona">{bot.persona}</p>

      <footer className="bot-card-actions">
        <button type="button" className="cta-button cta-primary" onClick={onChat}>
          <MessageSquarePlus size={16} strokeWidth={1.5} />
          {t("bots.chat")}
        </button>
        <button
          type="button"
          className="icon-button"
          onClick={onEdit}
          title={t("bots.edit")}
          aria-label={t("bots.edit")}
        >
          <Pencil size={16} strokeWidth={1.5} />
        </button>
        {!bot.isPreset && (
          <button
            type="button"
            className="icon-button bot-card-delete"
            onClick={onDelete}
            title={t("bots.delete")}
            aria-label={t("bots.delete")}
          >
            <Trash2 size={16} strokeWidth={1.5} />
          </button>
        )}
      </footer>
    </article>
  );
}

export function BotsView() {
  const locale = useAppStore((state) => state.locale);
  const bots = useChatStore((state) => state.bots);
  const startChatWithBot = useChatStore((state) => state.startChatWithBot);
  const deleteBot = useChatStore((state) => state.deleteBot);

  const [editorOpen, setEditorOpen] = useState(false);
  const [editing, setEditing] = useState<Bot | null>(null);
  const [pendingDelete, setPendingDelete] = useState<Bot | null>(null);

  const t = (key: MessageKey) => translate(locale, key);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (
        (event.ctrlKey || event.metaKey) &&
        event.shiftKey &&
        event.key.toLowerCase() === "n"
      ) {
        event.preventDefault();
        setEditing(null);
        setEditorOpen(true);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return (
    <div className="bots-view">
      <div className="bots-column">
        <header className="bots-header">
          <div>
            <h2 className="bots-title">
              <Sparkles size={20} strokeWidth={1.5} />
              {t("bots.title")}
            </h2>
            <p className="bots-subtitle">{t("bots.subtitle")}</p>
          </div>
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={() => {
              setEditing(null);
              setEditorOpen(true);
            }}
          >
            <Plus size={16} strokeWidth={1.5} />
            {t("bots.new")}
          </button>
        </header>

        <div className="bots-grid">
          {bots.map((bot) => (
            <BotCard
              key={bot.id}
              bot={bot}
              onChat={() => void startChatWithBot(bot.id)}
              onEdit={() => {
                setEditing(bot);
                setEditorOpen(true);
              }}
              onDelete={() => setPendingDelete(bot)}
            />
          ))}
        </div>

        <p className="bots-hint">{t("bots.hint")}</p>
      </div>

      {editorOpen && (
        <BotEditor bot={editing} onClose={() => setEditorOpen(false)} />
      )}

      <ConfirmDialog
        open={pendingDelete !== null}
        title={t("bots.deleteTitle")}
        message={translate(locale, "bots.deleteMessage", {
          name: pendingDelete?.name ?? "",
        })}
        confirmLabel={t("bots.delete")}
        onCancel={() => setPendingDelete(null)}
        onConfirm={() => {
          const target = pendingDelete;
          setPendingDelete(null);
          if (target) void deleteBot(target.id);
        }}
      />
    </div>
  );
}
