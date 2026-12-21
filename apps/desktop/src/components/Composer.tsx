import { useEffect, useMemo, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import {
  ArrowUp,
  Brain,
  FileSearch,
  FileText,
  GitCommit,
  ImageDown,
  Mic,
  Paperclip,
  RotateCcw,
  Square,
  X,
} from "lucide-react";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useFleetStore } from "../store/fleet";
import { useWorkspaceStore } from "../store/workspace";
import { translate } from "../i18n";
import { resolveSkillCommand } from "../lib/skills";
import type { Skill } from "@glm/shared";

function formatSize(bytes: number): string {
  if (bytes >= 1_000_000) return `${(bytes / 1_000_000).toFixed(1)} Mo`;
  if (bytes >= 1_000) return `${Math.round(bytes / 1_000)} ko`;
  return `${bytes} o`;
}

type Suggestion =
  | { kind: "command"; value: string; label: string; hint: string }
  | { kind: "bot"; value: string; label: string; hint: string }
  | { kind: "skill"; value: string; label: string; hint: string }
  | { kind: "file" };

export function Composer() {
  const locale = useAppStore((state) => state.locale);
  const runtime = useAppStore((state) => state.runtime);
  const status = useChatStore((state) => state.status);
  const send = useChatStore((state) => state.send);
  const stop = useChatStore((state) => state.stop);
  const models = useChatStore((state) => state.models);
  const modelsError = useChatStore((state) => state.modelsError);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const budget = useChatStore((state) => state.budget);
  const resume = useChatStore((state) => state.resume);
  const checkpoint = useChatStore((state) => state.checkpoint);
  const rollbackCheckpoint = useChatStore((state) => state.rollbackCheckpoint);
  const refreshModels = useChatStore((state) => state.refreshModels);
  const attachments = useChatStore((state) => state.attachments);
  const attachFile = useChatStore((state) => state.attachFile);
  const removeAttachment = useChatStore((state) => state.removeAttachment);
  const pasteImage = useChatStore((state) => state.pasteImage);
  const voice = useChatStore((state) => state.voice);
  const enterToSend = useAppStore((state) => state.enterToSend);
  const setChatError = useChatStore((state) => state.setError);
  const bots = useChatStore((state) => state.bots);
  const activeBot = useChatStore((state) => state.activeBot);
  const startChatWithBot = useChatStore((state) => state.startChatWithBot);
  const setView = useAppStore((state) => state.setView);
  const setMissionOpen = useFleetStore((state) => state.setMissionOpen);
  const setMissionDraft = useFleetStore((state) => state.setMissionDraft);
  const workingDir = useWorkspaceStore((state) => state.workingDir);
  const injectedMemories = useChatStore((state) => state.injectedMemories);
  const setMemoryOpen = useAppStore((state) => state.setMemoryOpen);
  const [skills, setSkills] = useState<Skill[]>([]);
  const effort = useAppStore((state) => state.effort);
  const pendingComposerDraft = useAppStore((state) => state.pendingComposerDraft);
  const clearPendingComposerDraft = useAppStore((state) => state.clearPendingComposerDraft);

  const t = (key: Parameters<typeof translate>[1], vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const [value, setValue] = useState("");
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const streaming = status === "streaming";
  // Budget épuisé avec bilan disponible : le témoin de budget devient
  // l'action de reprise (aucune barre ajoutée sous le composer).
  const resumable = Boolean(budget?.exhausted && budget.checkpoint && !streaming);
  const [dictating, setDictating] = useState(false);
  const [autoRag, setAutoRag] = useState(false);
  const [suggestIndex, setSuggestIndex] = useState(0);
  const [dismissed, setDismissed] = useState(false);

  useEffect(() => {
    if (runtime !== "tauri") return;
    void invoke<Skill[]>("list_skills")
      .then(setSkills)
      .catch(() => undefined);
    void invoke<Record<string, string>>("get_settings")
      .then((settings) => setAutoRag(settings["documents.autoRag"] === "true"))
      .catch(() => undefined);
  }, [runtime]);

  async function toggleAutoRag() {
    const next = !autoRag;
    setAutoRag(next);
    try {
      await invoke("set_setting", {
        key: "documents.autoRag",
        value: next ? "true" : "false",
      });
    } catch (error) {
      setAutoRag(!next);
      setChatError(error instanceof Error ? error.message : String(error));
    }
  }

  useEffect(() => {
    const element = textareaRef.current;
    if (!element) return;
    element.style.height = "auto";
    element.style.height = `${Math.min(element.scrollHeight, 240)}px`;
  }, [value]);

  // Brouillon poussé par la recherche web.
  useEffect(() => {
    function onDraft(event: Event) {
      const detail = (event as CustomEvent<string>).detail;
      if (typeof detail !== "string") return;
      setValue((current) => (current ? `${current}\n\n${detail}` : detail));
      textareaRef.current?.focus();
    }
    window.addEventListener("glm:composer-draft", onDraft);
    return () => window.removeEventListener("glm:composer-draft", onDraft);
  }, []);

  useEffect(() => {
    if (!pendingComposerDraft) return;
    setValue((current) =>
      current ? `${current}\n\n${pendingComposerDraft}` : pendingComposerDraft,
    );
    clearPendingComposerDraft();
    textareaRef.current?.focus();
  }, [pendingComposerDraft, clearPendingComposerDraft]);

  const disabled = runtime !== "tauri" || !selectedModel;
  const placeholder =
    runtime !== "tauri"
      ? t("composer.browser")
      : modelsError
        ? t("composer.ollamaDown")
        : models.length === 0
          ? t("composer.noModel")
          : t("composer.placeholder");

  const commands = useMemo(
    () => [
      { value: "/web", label: t("composer.cmd.web"), hint: t("composer.cmd.webHint") },
      { value: "/image", label: t("composer.cmd.image"), hint: t("composer.cmd.imageHint") },
      { value: "/fleet", label: t("composer.cmd.fleet"), hint: t("composer.cmd.fleetHint") },
      { value: "/skill", label: t("composer.cmd.skill"), hint: t("composer.cmd.skillHint") },
    ],
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [locale],
  );

  const suggestions = useMemo<Suggestion[]>(() => {
    if (dismissed) return [];
    const trimmedStart = value.trimStart();
    if (trimmedStart.startsWith("/") && !trimmedStart.includes(" ")) {
      const query = trimmedStart.toLowerCase();
      return commands
        .filter((command) => command.value.startsWith(query))
        .map((command) => ({ kind: "command" as const, ...command }));
    }
    const skillMatch = /^\/skill\s+([^\s]*)$/.exec(trimmedStart);
    if (skillMatch) {
      const query = skillMatch[1].toLowerCase();
      const allowed = activeBot?.skills ?? [];
      const noneAllowed = allowed.length === 1 && allowed[0] === "__none__";
      return skills
        .filter((skill) => {
          if (noneAllowed) return false;
          if (allowed.length > 0 && !allowed.includes(skill.id)) return false;
          return skill.name.toLowerCase().includes(query) || skill.id.toLowerCase().includes(query);
        })
        .slice(0, 8)
        .map((skill) => ({
          kind: "skill" as const,
          value: skill.id,
          label: skill.name,
          hint: translate(locale, "composer.skillHint"),
        }));
    }
    const match = /(^|\s)@([^\s@]*)$/.exec(value);
    if (!match) return [];
    const query = (match[2] ?? "").toLowerCase();
    const botMatches = bots
      .filter(
        (bot) => bot.name.toLowerCase().includes(query) || bot.id.toLowerCase().includes(query),
      )
      .slice(0, 6)
      .map((bot) => ({
        kind: "bot" as const,
        value: bot.id,
        label: bot.name,
        hint: translate(locale, "composer.mention.bot"),
      }));
    return [...botMatches, { kind: "file" as const }];
  }, [value, commands, bots, activeBot, locale, dismissed, skills]);

  const menuOpen = suggestions.length > 0;
  const activeSuggestion = suggestions[Math.min(suggestIndex, suggestions.length - 1)];

  useEffect(() => {
    setSuggestIndex(0);
  }, [value]);

  function resetMenus() {
    setDismissed(true);
  }

  async function pickImage() {
    if (runtime !== "tauri") return;
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        title: t("composer.pickImage"),
        filters: [
          {
            name: t("composer.image"),
            extensions: ["png", "jpg", "jpeg", "webp", "gif"],
          },
        ],
      });
      if (typeof selected === "string") void attachFile(selected);
    } catch {
      // annulé
    }
  }

  async function chooseSuggestion(suggestion: Suggestion) {
    if (suggestion.kind === "file") {
      setDismissed(true);
      setValue(value.replace(/@[^\s@]*$/, ""));
      await pickFile();
      return;
    }
    if (suggestion.kind === "skill") {
      setDismissed(true);
      setValue(`/skill ${suggestion.label} `);
      textareaRef.current?.focus();
      return;
    }
    if (suggestion.kind === "bot") {
      setDismissed(true);
      setValue("");
      await startChatWithBot(suggestion.value);
      return;
    }
    setDismissed(true);
    if (suggestion.value === "/image") {
      setValue("");
      await pickImage();
      return;
    }
    setValue(`${suggestion.value} `);
    setDismissed(false);
    textareaRef.current?.focus();
  }

  async function resolveAttachmentMentions(text: string) {
    if (runtime !== "tauri") return;
    const tokens = [...text.matchAll(/(^|\s)@([^\s@]+)/g)].map((match) => match[2]).filter(Boolean);
    for (const token of tokens) {
      if (bots.some((bot) => bot.id === token || bot.name === token)) continue;
      try {
        const path = await invoke<string | null>("resolve_mention_path", { token });
        if (path) await attachFile(path);
      } catch {
        // mention non résolue : texte conservé tel quel
      }
    }
  }

  async function runWebCommand(query: string) {
    if (!query) return;
    try {
      const results = await invoke<{ title: string; url: string; snippet: string }[]>(
        "web_search",
        { query },
      );
      if (results.length === 0) {
        setChatError(t("composer.webEmpty"));
        return;
      }
      const body = results
        .map(
          (result, index) => `${index + 1}. ${result.title} — ${result.url}\n   ${result.snippet}`,
        )
        .join("\n");
      void send(
        `${translate(locale, "composer.webHeader", { query })}\n\n${body}\n\n${translate(locale, "composer.webFooter")}`,
      );
    } catch (error) {
      setChatError(error instanceof Error ? error.message : String(error));
    }
  }

  /**
   * `/skill <nom ou id> [demande]` : le nom peut contenir des espaces.
   * On résout le préfixe le plus long qui correspond à une compétence.
   */
  async function runSkillCommand(input: string) {
    try {
      const available = skills.length > 0 ? skills : await invoke<Skill[]>("list_skills");
      const resolved = resolveSkillCommand(available, input);
      if (!resolved) {
        setChatError(translate(locale, "composer.skillUnknown", { name: input.trim() }));
        return;
      }
      const message =
        resolved.request || translate(locale, "composer.skillApply", { name: resolved.skill.name });
      await resolveAttachmentMentions(message);
      await send(message, [resolved.skill.id]);
    } catch (error) {
      setChatError(error instanceof Error ? error.message : String(error));
    }
  }

  async function pickFile() {
    if (runtime !== "tauri") return;
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        title: t("composer.attach"),
        defaultPath: workingDir ?? undefined,
      });
      if (typeof selected === "string") void attachFile(selected);
    } catch {
      // boîte de dialogue annulée ou indisponible
    }
  }

  async function dictate() {
    if (!voice?.sttReady || dictating) return;
    setDictating(true);
    try {
      const text = await invoke<string>("dictate", { seconds: 8 });
      if (text.trim()) {
        setValue((current) => (current ? `${current} ${text.trim()}` : text.trim()));
        textareaRef.current?.focus();
      }
    } catch (error) {
      setChatError(error instanceof Error ? error.message : String(error));
    } finally {
      setDictating(false);
    }
  }

  function submit() {
    const text = value.trim();
    if (!text || disabled || streaming) return;

    if (text.startsWith("/")) {
      const [command, ...restParts] = text.split(/\s+/);
      const rest = restParts.join(" ").trim();
      if (command === "/web") {
        setValue("");
        void runWebCommand(rest);
        return;
      }
      if (command === "/image") {
        setValue("");
        void pickImage();
        return;
      }
      if (command === "/fleet") {
        setValue("");
        setMissionDraft(rest);
        setMissionOpen(true);
        setView("fleet");
        return;
      }
      if (command === "/skill" && rest) {
        setValue("");
        void runSkillCommand(rest);
        return;
      }
    }

    setValue("");
    setDismissed(true);
    void (async () => {
      await resolveAttachmentMentions(text);
      await send(text);
    })();
  }

  return (
    <div className="composer-wrap">
      {dictating && (
        <div className="composer-dictating" role="status">
          <span className="composer-dictating-dot" />
          {t("composer.dictatingHint")}
        </div>
      )}
      {attachments.length > 0 && (
        <div className="composer-attachments">
          {attachments.map((attachment) => (
            <span className="attachment-chip" key={attachment.id}>
              <FileText size={13} strokeWidth={1.5} />
              <span className="attachment-name">{attachment.name}</span>
              <span className="attachment-size">
                {attachment.kind === "image" ? t("composer.image") : formatSize(attachment.size)}
              </span>
              <button
                type="button"
                className="attachment-remove"
                onClick={() => void removeAttachment(attachment.id)}
                title={t("composer.removeAttachment")}
                aria-label={t("composer.removeAttachment")}
              >
                <X size={12} />
              </button>
            </span>
          ))}
        </div>
      )}

      {menuOpen && (
        <div className="composer-suggest" role="listbox" aria-label={t("composer.suggest")}>
          {suggestions.map((suggestion, index) => (
            <button
              key={`${suggestion.kind}-${"value" in suggestion ? suggestion.value : "file"}`}
              type="button"
              role="option"
              aria-selected={index === suggestIndex}
              className={`composer-suggest-item ${index === suggestIndex ? "is-active" : ""}`}
              onMouseEnter={() => setSuggestIndex(index)}
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => void chooseSuggestion(suggestion)}
            >
              {suggestion.kind === "file" ? (
                <>
                  <span className="composer-suggest-label">{t("composer.mention.file")}</span>
                  <span className="composer-suggest-hint">{t("composer.mention.fileHint")}</span>
                </>
              ) : (
                <>
                  <span className="composer-suggest-label">
                    {suggestion.kind === "command"
                      ? suggestion.value
                      : suggestion.kind === "bot"
                        ? `@${suggestion.label}`
                        : suggestion.label}
                  </span>
                  <span className="composer-suggest-hint">{suggestion.hint}</span>
                </>
              )}
            </button>
          ))}
        </div>
      )}

      <form
        className="composer"
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <button
          type="button"
          className="icon-button composer-attach"
          title={t("composer.attach")}
          aria-label={t("composer.attach")}
          onClick={() => void pickFile()}
        >
          <Paperclip size={18} strokeWidth={1.5} />
        </button>

        <button
          type="button"
          className="icon-button composer-attach"
          title={t("composer.pasteImage")}
          aria-label={t("composer.pasteImage")}
          onClick={() => void pasteImage()}
        >
          <ImageDown size={18} strokeWidth={1.5} />
        </button>

        <button
          type="button"
          className={`icon-button composer-attach ${autoRag ? "is-active" : ""}`}
          title={t("composer.autoRagHint")}
          aria-label={autoRag ? t("composer.autoRagOn") : t("composer.autoRagOff")}
          aria-pressed={autoRag}
          onClick={() => void toggleAutoRag()}
        >
          <FileSearch size={18} strokeWidth={1.5} />
        </button>

        <button
          type="button"
          className={`icon-button composer-attach composer-memory-button ${
            injectedMemories.length > 0 ? "is-active" : ""
          }`}
          title={
            injectedMemories.length > 0
              ? `${t("composer.injectedMemoryHint")} — ${injectedMemories
                  .map((memory) => memory.content)
                  .join(" · ")}`
              : t("composer.memoryButton")
          }
          aria-label={
            injectedMemories.length > 0
              ? t("composer.memoryButtonActive", { count: injectedMemories.length })
              : t("composer.memoryButton")
          }
          onClick={() => setMemoryOpen(true)}
        >
          <Brain size={18} strokeWidth={1.5} />
          {injectedMemories.length > 0 && (
            <span className="composer-memory-count" aria-hidden="true">
              {injectedMemories.length > 9 ? "9+" : injectedMemories.length}
            </span>
          )}
        </button>

        <button
          type="button"
          className={`icon-button composer-attach ${dictating ? "is-active" : ""}`}
          title={voice?.sttReady ? t("composer.dictate") : t("composer.voiceUnavailable")}
          aria-label={t("composer.dictate")}
          onClick={() => void dictate()}
          disabled={!voice?.sttReady || dictating}
        >
          <Mic size={18} strokeWidth={1.5} />
        </button>

        <textarea
          id="composer-input"
          ref={textareaRef}
          className="composer-input"
          value={value}
          rows={1}
          autoFocus
          placeholder={placeholder}
          disabled={disabled}
          onChange={(event) => {
            setDismissed(false);
            setValue(event.target.value);
          }}
          onPaste={(event) => {
            const hasImage = Array.from(event.clipboardData.files).some((file) =>
              file.type.startsWith("image/"),
            );
            if (hasImage) {
              event.preventDefault();
              void pasteImage();
            }
          }}
          onKeyDown={(event) => {
            if (menuOpen) {
              if (event.key === "ArrowDown") {
                event.preventDefault();
                setSuggestIndex((index) => (index + 1) % suggestions.length);
                return;
              }
              if (event.key === "ArrowUp") {
                event.preventDefault();
                setSuggestIndex((index) => (index - 1 + suggestions.length) % suggestions.length);
                return;
              }
              if (event.key === "Escape") {
                event.preventDefault();
                resetMenus();
                return;
              }
              if ((event.key === "Enter" || event.key === "Tab") && activeSuggestion) {
                event.preventDefault();
                void chooseSuggestion(activeSuggestion);
                return;
              }
            }
            if (event.key !== "Enter" || event.shiftKey) return;
            if (event.ctrlKey || event.metaKey || enterToSend) {
              event.preventDefault();
              submit();
            }
          }}
        />

        {streaming ? (
          <button
            type="button"
            className="composer-send composer-stop"
            onClick={() => void stop()}
            title={t("composer.stop")}
            aria-label={t("composer.stop")}
          >
            <Square size={16} strokeWidth={2} />
          </button>
        ) : (
          <button
            type="submit"
            className="composer-send"
            disabled={!value.trim() || disabled}
            title={t("composer.send")}
            aria-label={t("composer.send")}
          >
            <ArrowUp size={18} strokeWidth={2} />
          </button>
        )}
      </form>

      <div className="composer-meta">
        {checkpoint && !checkpoint.rolledBack && (
          <span
            className="composer-checkpoint"
            role="status"
            title={`${t("composer.checkpointCreated", {
              hash: checkpoint.short,
            })} — ${t("composer.restoreCheckpoint")}`}
          >
            <GitCommit size={11} strokeWidth={1.7} aria-hidden="true" />
            <code>{checkpoint.short}</code>
            <button
              type="button"
              className="composer-checkpoint-restore"
              onClick={() => void rollbackCheckpoint()}
              title={t("composer.restoreCheckpoint")}
              aria-label={t("composer.restoreCheckpoint")}
            >
              <RotateCcw size={10} strokeWidth={2} aria-hidden="true" />
              <span className="composer-checkpoint-restore-label">
                {t("composer.restoreCheckpointShort")}
              </span>
            </button>
          </span>
        )}
        {budget &&
          (resumable ? (
            <button
              type="button"
              className={`composer-budget is-action is-${budget.mode} is-exhausted`}
              onClick={() => void resume()}
              title={`${t("agent.resume")} — ${t(
                `agent.mode.${budget.mode}` as Parameters<typeof t>[0],
              )}`}
              aria-label={t("agent.resume")}
            >
              <RotateCcw size={10} strokeWidth={2} aria-hidden="true" />
              <span className="composer-budget-resume-label">{t("agent.resumeShort")}</span>
              <span className="composer-budget-count">
                {t("agent.iterations", { used: budget.used, total: budget.total })}
              </span>
            </button>
          ) : (
            <span
              className={`composer-budget is-${budget.mode} ${
                budget.exhausted ? "is-exhausted" : ""
              }`}
              title={t(`agent.mode.${budget.mode}` as Parameters<typeof t>[0])}
            >
              {t("agent.iterations", { used: budget.used, total: budget.total })}
            </span>
          ))}
        <span className="composer-hint">{t("composer.hint")}</span>
        <span className="composer-model">
          {selectedModel ?? "—"}
          <span className="composer-effort-mention">
            {" "}
            · {t(`agent.effort.${effort}Short` as Parameters<typeof t>[0])}
          </span>
          {modelsError && (
            <button
              type="button"
              className="composer-retry"
              onClick={() => void refreshModels()}
              title={t("model.refresh")}
              aria-label={t("model.refresh")}
            >
              <RotateCcw size={12} strokeWidth={1.8} />
            </button>
          )}
        </span>
      </div>
    </div>
  );
}
