import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import {
  Brain,
  Copy,
  Download,
  Eraser,
  MessageSquarePlus,
  Pencil,
  Plus,
  RotateCcw,
  Sparkles,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import type { Bot, BotImportPreview } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { DotAvatar } from "./DotAvatar";
import { BotEditor } from "./BotEditor";
import { ConfirmDialog } from "./ConfirmDialog";
import { MemoryDialog } from "./MemoryDialog";

function slugify(value: string): string {
  return value
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 60);
}

function BotCard({
  bot,
  onChat,
  onEdit,
  onDelete,
  onDuplicate,
  onExport,
  onMemory,
  onClearMemory,
}: {
  bot: Bot;
  onChat: () => void;
  onEdit: () => void;
  onDelete: () => void;
  onDuplicate: () => void;
  onExport: () => void;
  onMemory: () => void;
  onClearMemory: () => void;
}) {
  const locale = useAppStore((state) => state.locale);
  const stats = useChatStore((state) => state.botStats[bot.id]);
  const providers = useChatStore((state) => state.providers);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const providerName = bot.providerId
    ? providers.find((view) => view.provider.id === bot.providerId)?.provider
        .name ?? bot.providerId
    : null;
  const statsProviders = (stats?.providers ?? []).map((id) => {
    return (
      providers.find((view) => view.provider.id === id)?.provider.name ?? id
    );
  });
  const totalTokens = (stats?.tokensIn ?? 0) + (stats?.tokensOut ?? 0);

  return (
    <article className="bot-card">
      <div className="bot-card-head">
        <DotAvatar seed={bot.avatarSeed} size={72} name={bot.name} />
        <div className="bot-card-title">
          <h3>{bot.name}</h3>
          <span className="bot-card-model" title={t("bots.effectiveModel")}>
            <Sparkles size={11} strokeWidth={1.7} />
            {providerName ? `${providerName} · ` : ""}
            {bot.model ?? t("bots.defaultModel")}
          </span>
          <div className="bot-card-badges">
            {bot.isPreset && (
              <span className="bot-card-preset">{t("bots.preset")}</span>
            )}
            <span className="bot-card-memory-state">
              <Brain size={11} strokeWidth={1.7} />
              {bot.memoryEnabled ? t("bots.memoryOn") : t("bots.memoryOff")}
            </span>
          </div>
        </div>
      </div>

      <p className="bot-card-persona">{bot.persona}</p>

      <div className="bot-card-stats">
        <span>
          <strong>{stats?.messages ?? 0}</strong> {t("bots.statsMessages")}
        </span>
        <span>
          <strong>{totalTokens}</strong> {t("bots.statsTokens")}
        </span>
        <span>
          <strong>${(stats?.costUsd ?? 0).toFixed(4)}</strong>{" "}
          {t("bots.statsCost")}
        </span>
        <span title={statsProviders.join(", ")}>
          <strong>{statsProviders.length ? statsProviders.join(", ") : "—"}</strong>{" "}
          {t("bots.statsProviders")}
        </span>
        <span>
          {t("bots.statsLastUsed")}{" "}
          <strong>
            {stats?.lastUsedAt
              ? new Date(stats.lastUsedAt).toLocaleDateString(locale, {
                  day: "2-digit",
                  month: "short",
                })
              : "—"}
          </strong>
        </span>
      </div>

      <div className="bot-card-memory-actions">
        <button
          type="button"
          className="text-button"
          onClick={onMemory}
          title={t("bots.viewMemory")}
        >
          <Brain size={13} strokeWidth={1.6} /> {t("bots.viewMemory")}
        </button>
        <button
          type="button"
          className="text-button bot-danger"
          onClick={onClearMemory}
          title={t("bots.clearMemory")}
        >
          <Eraser size={13} strokeWidth={1.6} /> {t("bots.clearMemory")}
        </button>
      </div>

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
        <button
          type="button"
          className="icon-button"
          onClick={onDuplicate}
          title={t("bots.duplicate")}
          aria-label={t("bots.duplicate")}
        >
          <Copy size={16} strokeWidth={1.5} />
        </button>
        <button
          type="button"
          className="icon-button"
          onClick={onExport}
          title={t("bots.export")}
          aria-label={t("bots.export")}
        >
          <Download size={16} strokeWidth={1.5} />
        </button>
        <button
          type="button"
          className="icon-button bot-card-delete"
          onClick={onDelete}
          title={t("bots.delete")}
          aria-label={t("bots.delete")}
        >
          <Trash2 size={16} strokeWidth={1.5} />
        </button>
      </footer>
    </article>
  );
}

export function BotsView() {
  const locale = useAppStore((state) => state.locale);
  const bots = useChatStore((state) => state.bots);
  const startChatWithBot = useChatStore((state) => state.startChatWithBot);
  const deleteBot = useChatStore((state) => state.deleteBot);
  const duplicateBot = useChatStore((state) => state.duplicateBot);
  const restoreBuiltinBots = useChatStore((state) => state.restoreBuiltinBots);
  const exportBot = useChatStore((state) => state.exportBot);
  const previewBotImport = useChatStore((state) => state.previewBotImport);
  const importBot = useChatStore((state) => state.importBot);
  const refreshBotStats = useChatStore((state) => state.refreshBotStats);

  const [editorOpen, setEditorOpen] = useState(false);
  const [editing, setEditing] = useState<Bot | null>(null);
  const [pendingDelete, setPendingDelete] = useState<Bot | null>(null);
  const [pendingClearMemory, setPendingClearMemory] = useState<Bot | null>(
    null,
  );
  const [memoryBot, setMemoryBot] = useState<Bot | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [importOpen, setImportOpen] = useState(false);
  const [importText, setImportText] = useState("");
  const [importPreview, setImportPreview] = useState<BotImportPreview | null>(
    null,
  );
  const [importError, setImportError] = useState<string | null>(null);
  const [importBusy, setImportBusy] = useState(false);
  const fileRef = useRef<HTMLInputElement | null>(null);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    void refreshBotStats();
  }, [refreshBotStats]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 4500);
    return () => window.clearTimeout(timer);
  }, [notice]);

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

  async function handleExport(bot: Bot) {
    try {
      const content = await exportBot(bot.id);
      if (!content) return;
      const path = await save({
        title: t("bots.export"),
        defaultPath: `${slugify(bot.name) || "bot"}.glm-bot.json`,
        filters: [{ name: "GLM Bot JSON", extensions: ["json"] }],
      });
      if (!path) return;
      await invoke<string>("save_text_file", { path, content });
      setNotice(t("bots.exported", { name: bot.name }));
    } catch (exportError) {
      setNotice(errorMessage(exportError));
    }
  }

  async function handleDuplicate(bot: Bot) {
    const copy = await duplicateBot(bot.id);
    if (copy) {
      setNotice(t("bots.duplicated", { name: copy.name }));
      await refreshBotStats();
    }
  }

  async function handleRestore() {
    const restored = await restoreBuiltinBots();
    setNotice(
      restored > 0
        ? t("bots.restored", { count: restored })
        : t("bots.restoreNone"),
    );
  }

  function openImport() {
    setImportText("");
    setImportPreview(null);
    setImportError(null);
    setImportOpen(true);
  }

  async function previewImport() {
    if (!importText.trim() || importBusy) return;
    setImportBusy(true);
    setImportError(null);
    try {
      const preview = await previewBotImport(importText);
      if (!preview) {
        setImportError(t("bots.importInvalid"));
        setImportPreview(null);
      } else {
        setImportPreview(preview);
      }
    } catch (previewError) {
      setImportError(errorMessage(previewError));
    } finally {
      setImportBusy(false);
    }
  }

  async function executeImport(mode: "overwrite" | "duplicate") {
    if (!importText.trim() || importBusy) return;
    setImportBusy(true);
    setImportError(null);
    try {
      const imported = await importBot(importText, mode);
      if (imported) {
        setImportOpen(false);
        setImportPreview(null);
        setNotice(t("bots.imported", { name: imported.name }));
        await refreshBotStats();
      } else {
        setImportError(t("bots.importInvalid"));
      }
    } catch (importFailure) {
      setImportError(errorMessage(importFailure));
    } finally {
      setImportBusy(false);
    }
  }

  async function handleFile(event: React.ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    if (!file) return;
    try {
      setImportText(await file.text());
      setImportPreview(null);
      setImportError(null);
    } catch (fileError) {
      setImportError(errorMessage(fileError));
    } finally {
      event.target.value = "";
    }
  }

  async function clearMemory() {
    if (!pendingClearMemory) return;
    try {
      await invoke("bot_memory_clear", { botId: pendingClearMemory.id });
      setNotice(
        translate(locale, "bots.memoryCleared", {
          name: pendingClearMemory.name,
        }),
      );
    } catch (clearError) {
      setNotice(errorMessage(clearError));
    } finally {
      setPendingClearMemory(null);
    }
  }

  const conflict = useMemo(() => {
    if (!importPreview) return null;
    if (importPreview.conflictId) return "id";
    if (importPreview.conflictName) return "name";
    return null;
  }, [importPreview]);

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
          <div className="bots-header-actions">
            <button
              type="button"
              className="cta-button"
              onClick={() => void handleRestore()}
              title={t("bots.restoreHint")}
            >
              <RotateCcw size={15} strokeWidth={1.5} />
              {t("bots.restore")}
            </button>
            <button
              type="button"
              className="cta-button"
              onClick={openImport}
            >
              <Upload size={15} strokeWidth={1.5} />
              {t("bots.import")}
            </button>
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
          </div>
        </header>

        {notice && (
          <p className="field-hint bots-notice" role="status">
            {notice}
          </p>
        )}
        <p className="bots-count">
          {t("bots.count", { count: bots.length })}
        </p>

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
              onDuplicate={() => void handleDuplicate(bot)}
              onExport={() => void handleExport(bot)}
              onMemory={() => setMemoryBot(bot)}
              onClearMemory={() => setPendingClearMemory(bot)}
            />
          ))}
        </div>

        <p className="bots-hint">{t("bots.hint")}</p>
      </div>

      {editorOpen && (
        <BotEditor
          bot={editing}
          onClose={() => setEditorOpen(false)}
          onSaved={async () => {
            await refreshBotStats();
          }}
        />
      )}

      {memoryBot && (
        <MemoryDialog
          open={true}
          botId={memoryBot.id}
          botName={memoryBot.name}
          onClose={() => setMemoryBot(null)}
        />
      )}

      {importOpen && (
        <div
        className="modal-backdrop"
        role="presentation"
        onClick={(event) => {
          if (event.target === event.currentTarget) {
            setImportOpen(false);
          }
        }}
      >
          <div
            className="modal modal--small"
            role="dialog"
            aria-modal="true"
            aria-labelledby="bot-import-title"
          >
            <header className="modal-header">
              <div className="modal-title">
                <span className="modal-icon">
                  <Upload size={18} strokeWidth={1.5} />
                </span>
                <h2 id="bot-import-title">{t("bots.importTitle")}</h2>
              </div>
              <button
                type="button"
                className="icon-button"
                onClick={() => setImportOpen(false)}
                aria-label={t("common.close")}
              >
                <X size={17} strokeWidth={1.5} />
              </button>
            </header>
            <div className="modal-body bot-import-body">
              {!importPreview ? (
                <>
                  <p className="field-hint">{t("bots.importHint")}</p>
                  <input
                    ref={fileRef}
                    type="file"
                    accept=".json,application/json"
                    className="bot-import-file"
                    onChange={(event) => void handleFile(event)}
                  />
                  <textarea
                    rows={8}
                    value={importText}
                    aria-label={t("bots.importJson")}
                    placeholder='{"format":"glm-bot","version":1,...}'
                    onChange={(event) => setImportText(event.target.value)}
                  />
                  {importError && (
                    <p className="mission-error" role="alert">
                      {importError}
                    </p>
                  )}
                  <div className="modal-actions">
                    <button
                      type="button"
                      className="cta-button"
                      onClick={() => setImportOpen(false)}
                    >
                      {t("common.cancel")}
                    </button>
                    <button
                      type="button"
                      className="cta-button cta-primary"
                      disabled={!importText.trim() || importBusy}
                      onClick={() => void previewImport()}
                    >
                      {t("bots.importPreview")}
                    </button>
                  </div>
                </>
              ) : (
                <>
                  <div className="bot-import-preview">
                    <DotAvatar
                      seed={importPreview.bot.avatarSeed}
                      size={54}
                      name={importPreview.bot.name}
                    />
                    <div>
                      <strong>{importPreview.bot.name}</strong>
                      <span>
                        {importPreview.bot.providerId
                          ? `${importPreview.bot.providerId} · `
                          : ""}
                        {importPreview.bot.model ?? t("bots.defaultModel")}
                      </span>
                      <span>
                        {importPreview.bot.tools.length
                          ? t("bots.toolsCount", {
                              count: importPreview.bot.tools.length,
                            })
                          : t("bots.allowAll")}
                        {" · "}
                        {importPreview.bot.skills.length
                          ? t("bots.skillsCount", {
                              count: importPreview.bot.skills.length,
                            })
                          : t("bots.allowAllSkills")}
                      </span>
                    </div>
                  </div>
                  <p className="bot-import-persona">
                    {importPreview.bot.persona.slice(0, 500)}
                  </p>
                  {conflict && (
                    <p className="mission-error" role="alert">
                      {conflict === "id"
                        ? t("bots.importConflictId")
                        : t("bots.importConflictName")}
                    </p>
                  )}
                  {importError && (
                    <p className="mission-error" role="alert">
                      {importError}
                    </p>
                  )}
                  <p className="field-hint">{t("bots.importNoSecret")}</p>
                  <div className="modal-actions">
                    <button
                      type="button"
                      className="cta-button"
                      onClick={() => setImportPreview(null)}
                    >
                      {t("common.cancel")}
                    </button>
                    {conflict === "id" && (
                      <button
                        type="button"
                        className="cta-button bot-danger"
                        disabled={importBusy}
                        onClick={() => void executeImport("overwrite")}
                      >
                        {t("bots.importOverwrite")}
                      </button>
                    )}
                    <button
                      type="button"
                      className="cta-button cta-primary"
                      disabled={importBusy}
                      onClick={() => void executeImport("duplicate")}
                    >
                      {conflict
                        ? t("bots.importDuplicate")
                        : t("bots.importConfirm")}
                    </button>
                  </div>
                </>
              )}
            </div>
          </div>
        </div>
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

      <ConfirmDialog
        open={pendingClearMemory !== null}
        title={t("bots.clearMemoryTitle")}
        message={translate(locale, "bots.clearMemoryMessage", {
          name: pendingClearMemory?.name ?? "",
        })}
        confirmLabel={t("bots.clearMemory")}
        onCancel={() => setPendingClearMemory(null)}
        onConfirm={() => void clearMemory()}
      />
    </div>
  );
}
