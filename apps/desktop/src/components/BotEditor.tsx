import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Brain, Dices, Eraser, Sparkles, Wrench, X } from "lucide-react";
import type {
  Bot,
  BotInput,
  OllamaModel,
  Skill,
  ToolCatalogEntry,
} from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { errorMessage } from "../lib/tauri";
import { translate, type MessageKey } from "../i18n";
import { DotAvatar } from "./DotAvatar";
import { ConfirmDialog } from "./ConfirmDialog";
import { MemoryDialog } from "./MemoryDialog";

const NONE_ALLOWLIST = "__none__";

function randomSeed(): string {
  return `dot-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;
}

function parseOptionalNumber(value: string): number | null | "invalid" {
  const trimmed = value.trim().replace(",", ".");
  if (!trimmed) return null;
  const parsed = Number(trimmed);
  if (!Number.isFinite(parsed)) return "invalid";
  return parsed;
}

function parseOptionalInt(value: string): number | null | "invalid" {
  const trimmed = value.trim();
  if (!trimmed) return null;
  const parsed = Number(trimmed);
  if (!Number.isFinite(parsed) || !Number.isInteger(parsed)) return "invalid";
  return parsed;
}

export function BotEditor({
  bot,
  onClose,
  onSaved,
}: {
  bot: Bot | null;
  onClose: () => void;
  onSaved?: () => Promise<void> | void;
}) {
  const locale = useAppStore((state) => state.locale);
  const models = useChatStore((state) => state.models);
  const providers = useChatStore((state) => state.providers);
  const voice = useChatStore((state) => state.voice);
  const botStat = useChatStore((state) =>
    bot ? state.botStats[bot.id] : undefined,
  );
  const createBot = useChatStore((state) => state.createBot);
  const updateBot = useChatStore((state) => state.updateBot);

  const [name, setName] = useState(bot?.name ?? "");
  const [persona, setPersona] = useState(bot?.persona ?? "");
  const [seed, setSeed] = useState(bot?.avatarSeed ?? randomSeed());
  const [providerId, setProviderId] = useState(bot?.providerId ?? "");
  const [model, setModel] = useState(bot?.model ?? "");
  const [providerModels, setProviderModels] = useState<string[]>([]);
  const [tools, setTools] = useState<string[]>(bot?.tools ?? []);
  const [toolCatalog, setToolCatalog] = useState<ToolCatalogEntry[]>([]);
  const [skills, setSkills] = useState<string[]>(bot?.skills ?? []);
  const [availableSkills, setAvailableSkills] = useState<Skill[]>([]);
  const [skillSearch, setSkillSearch] = useState("");
  const [memoryEnabled, setMemoryEnabled] = useState(
    bot?.memoryEnabled ?? true,
  );
  const [temperature, setTemperature] = useState(
    bot?.temperature != null ? String(bot.temperature) : "",
  );
  const [maxTokens, setMaxTokens] = useState(
    bot?.maxTokens != null ? String(bot.maxTokens) : "",
  );
  const [topP, setTopP] = useState(bot?.topP != null ? String(bot.topP) : "");
  const [voiceId, setVoiceId] = useState(bot?.voiceId ?? "");
  const [voices, setVoices] = useState<string[]>([]);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [memoryOpen, setMemoryOpen] = useState(false);
  const [pendingClearMemory, setPendingClearMemory] = useState(false);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const valid = name.trim().length > 0 && persona.trim().length > 0;

  const builtInTools = useMemo(
    () => toolCatalog.filter((tool) => !tool.name.startsWith("skill__")),
    [toolCatalog],
  );
  const allToolsSelected = tools.length === 0;
  const noToolsSelected = tools.length === 1 && tools[0] === NONE_ALLOWLIST;
  const allSkillsSelected = skills.length === 0;
  const noSkillsSelected = skills.length === 1 && skills[0] === NONE_ALLOWLIST;

  useEffect(() => {
    void invoke<ToolCatalogEntry[]>("tools_catalog")
      .then((list) => setToolCatalog(Array.isArray(list) ? list : []))
      .catch(() => setToolCatalog([]));
    void invoke<Skill[]>("list_skills")
      .then((list) => setAvailableSkills(Array.isArray(list) ? list : []))
      .catch(() => setAvailableSkills([]));
    void invoke<string[]>("list_piper_voices")
      .then((list) => setVoices(Array.isArray(list) ? list : []))
      .catch(() => setVoices([]));
  }, []);

  useEffect(() => {
    let alive = true;
    if (!providerId) {
      setProviderModels(models.map((entry) => entry.name));
      return () => {
        alive = false;
      };
    }
    setProviderModels([]);
    void invoke<OllamaModel[]>("list_provider_models", { providerId })
      .then((list) => {
        if (!alive) return;
        setProviderModels(
          Array.isArray(list)
            ? list
                .map((entry) => entry?.name)
                .filter((entry): entry is string => typeof entry === "string")
            : [],
        );
      })
      .catch(() => {
        if (alive) setProviderModels([]);
      });
    return () => {
      alive = false;
    };
  }, [providerId, models]);

  const modelOptions = useMemo(() => {
    const list = [...providerModels];
    if (model && !list.includes(model)) list.push(model);
    return list;
  }, [providerModels, model]);

  const visibleSkills = useMemo(() => {
    const needle = skillSearch.trim().toLowerCase();
    if (!needle) return availableSkills;
    return availableSkills.filter(
      (skill) =>
        skill.name.toLowerCase().includes(needle) ||
        skill.id.toLowerCase().includes(needle) ||
        skill.description.toLowerCase().includes(needle),
    );
  }, [availableSkills, skillSearch]);

  const selectedProvider = providers.find(
    (view) => view.provider.id === providerId,
  );

  function toggleTool(toolName: string) {
    if (allToolsSelected) {
      setTools(
        builtInTools
          .map((tool) => tool.name)
          .filter((entry) => entry !== toolName),
      );
      return;
    }
    if (noToolsSelected) {
      setTools([toolName]);
      return;
    }
    const next = tools.includes(toolName)
      ? tools.filter((entry) => entry !== toolName)
      : [...tools, toolName];
    setTools(next.length === 0 ? [NONE_ALLOWLIST] : next);
  }

  function toolChecked(toolName: string): boolean {
    if (allToolsSelected) return true;
    if (noToolsSelected) return false;
    return tools.includes(toolName);
  }

  function toggleSkill(skillId: string) {
    if (allSkillsSelected) {
      setSkills(
        availableSkills
          .map((skill) => skill.id)
          .filter((entry) => entry !== skillId),
      );
      return;
    }
    if (noSkillsSelected) {
      setSkills([skillId]);
      return;
    }
    const next = skills.includes(skillId)
      ? skills.filter((entry) => entry !== skillId)
      : [...skills, skillId];
    setSkills(next.length === 0 ? [NONE_ALLOWLIST] : next);
  }

  function skillChecked(skillId: string): boolean {
    if (allSkillsSelected) return true;
    if (noSkillsSelected) return false;
    return skills.includes(skillId);
  }

  async function save() {
    if (!valid || saving) return;
    const parsedTemperature = parseOptionalNumber(temperature);
    const parsedTopP = parseOptionalNumber(topP);
    const parsedMaxTokens = parseOptionalInt(maxTokens);
    if (parsedTemperature === "invalid" || parsedTopP === "invalid" || parsedMaxTokens === "invalid") {
      setError(t("bots.errorNumber"));
      return;
    }
    if (
      (parsedTemperature !== null && (parsedTemperature < 0 || parsedTemperature > 2)) ||
      (parsedTopP !== null && (parsedTopP < 0 || parsedTopP > 1)) ||
      (parsedMaxTokens !== null && (parsedMaxTokens < 1 || parsedMaxTokens > 200000))
    ) {
      setError(t("bots.errorRange"));
      return;
    }
    setSaving(true);
    setError(null);
    const input: BotInput = {
      id: bot?.id ?? null,
      name: name.trim(),
      persona: persona.trim(),
      avatarSeed: seed,
      providerId: providerId || null,
      model: model.trim() || null,
      tools,
      skills,
      memoryEnabled,
      temperature: parsedTemperature,
      maxTokens: parsedMaxTokens,
      topP: parsedTopP,
      voiceId: voiceId || null,
    };
    const result = bot ? await updateBot(input) : await createBot(input);
    setSaving(false);
    if (result) {
      await onSaved?.();
      onClose();
    } else {
      setError(t("bots.saveError"));
    }
  }

  async function clearMemory() {
    if (!bot) return;
    try {
      await invoke("bot_memory_clear", { botId: bot.id });
      await useChatStore.getState().refreshBotStats();
    } catch (clearError) {
      setError(errorMessage(clearError));
    }
  }

  const providerName = (id: string | null) => {
    if (!id) return t("bots.providerDefault");
    return (
      providers.find((view) => view.provider.id === id)?.provider.name ?? id
    );
  };

  return (
    <>
      <div
        className="modal-backdrop"
        role="presentation"
        onClick={(event) => {
          if (event.target === event.currentTarget) {
            onClose();
          }
        }}
      >
        <div
          className="modal modal--editor bot-editor-modal"
          role="dialog"
          aria-modal="true"
          aria-labelledby="bot-editor-title"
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

                <div className="bot-editor-grid">
                  <label className="field">
                    <span>{t("bots.provider")}</span>
                    <select
                      value={providerId}
                      aria-label={t("bots.provider")}
                      onChange={(event) => {
                        setProviderId(event.target.value);
                        setModel("");
                      }}
                    >
                      <option value="">{t("bots.providerDefault")}</option>
                      {providers
                        .filter((view) => view.provider.enabled)
                        .map((view) => (
                          <option
                            key={view.provider.id}
                            value={view.provider.id}
                          >
                            {view.provider.name}
                            {view.hasKey
                              ? ""
                              : ` (${t("bots.noKey")})`}
                          </option>
                        ))}
                    </select>
                  </label>

                  <label className="field">
                    <span>{t("bots.model")}</span>
                    <select
                      value={model}
                      aria-label={t("bots.model")}
                      onChange={(event) => setModel(event.target.value)}
                    >
                      <option value="">{t("bots.defaultModel")}</option>
                      {modelOptions.map((entry) => (
                        <option key={entry} value={entry}>
                          {entry}
                        </option>
                      ))}
                    </select>
                  </label>
                </div>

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
                rows={9}
                maxLength={16000}
                placeholder={t("bots.personaPlaceholder")}
                onChange={(event) => setPersona(event.target.value)}
              />
              <span className="field-hint">{t("bots.personaHint")}</span>
            </label>

            <section className="bot-editor-section">
              <h3>
                <Wrench size={15} /> {t("bots.toolsTitle")}
              </h3>
              <p className="field-hint">{t("bots.toolsHint")}</p>
              <label className="bot-check-all">
                <input
                  type="checkbox"
                  checked={allToolsSelected}
                  onChange={(event) =>
                    setTools(event.target.checked ? [] : [NONE_ALLOWLIST])
                  }
                />
                <span>{t("bots.allowAll")}</span>
              </label>
              <div className="bot-check-grid">
                {builtInTools.map((tool) => (
                  <label key={tool.name} className="bot-check">
                    <input
                      type="checkbox"
                      checked={toolChecked(tool.name)}
                      onChange={() => toggleTool(tool.name)}
                    />
                    <span title={tool.description}>{tool.name}</span>
                  </label>
                ))}
              </div>
            </section>

            <section className="bot-editor-section">
              <h3>{t("bots.skillsTitle")}</h3>
              <p className="field-hint">{t("bots.skillsHint")}</p>
              <label className="bot-check-all">
                <input
                  type="checkbox"
                  checked={allSkillsSelected}
                  onChange={(event) =>
                    setSkills(event.target.checked ? [] : [NONE_ALLOWLIST])
                  }
                />
                <span>{t("bots.allowAllSkills")}</span>
              </label>
              <input
                className="bot-skill-search"
                value={skillSearch}
                placeholder={t("bots.searchSkill")}
                aria-label={t("bots.searchSkill")}
                onChange={(event) => setSkillSearch(event.target.value)}
              />
              <div className="bot-check-grid bot-check-grid--skills">
                {visibleSkills.map((skill) => (
                  <label key={skill.id} className="bot-check">
                    <input
                      type="checkbox"
                      checked={skillChecked(skill.id)}
                      onChange={() => toggleSkill(skill.id)}
                    />
                    <span title={skill.description}>{skill.name}</span>
                  </label>
                ))}
                {visibleSkills.length === 0 && (
                  <span className="field-hint">{t("bots.noSkillMatch")}</span>
                )}
              </div>
            </section>

            <section className="bot-editor-section">
              <h3>
                <Brain size={15} /> {t("bots.memoryTitle")}
              </h3>
              <label className="bot-check-all">
                <input
                  type="checkbox"
                  checked={memoryEnabled}
                  onChange={(event) => setMemoryEnabled(event.target.checked)}
                />
                <span>{t("bots.memoryEnabled")}</span>
              </label>
              <p className="field-hint">{t("bots.memoryHint")}</p>
              {bot && (
                <div className="bot-memory-actions">
                  <button
                    type="button"
                    className="cta-button"
                    onClick={() => setMemoryOpen(true)}
                  >
                    {t("bots.viewMemory")}
                  </button>
                  <button
                    type="button"
                    className="cta-button bot-danger"
                    onClick={() => setPendingClearMemory(true)}
                  >
                    <Eraser size={14} /> {t("bots.clearMemory")}
                  </button>
                </div>
              )}
            </section>

            <section className="bot-editor-section">
              <h3>{t("bots.paramsTitle")}</h3>
              <div className="bot-editor-grid bot-editor-grid--params">
                <label className="field">
                  <span>{t("bots.temperature")}</span>
                  <input
                    type="number"
                    min={0}
                    max={2}
                    step={0.1}
                    value={temperature}
                    placeholder={t("bots.defaultValue")}
                    onChange={(event) => setTemperature(event.target.value)}
                  />
                </label>
                <label className="field">
                  <span>{t("bots.maxTokens")}</span>
                  <input
                    type="number"
                    min={1}
                    max={200000}
                    step={1}
                    value={maxTokens}
                    placeholder={t("bots.defaultValue")}
                    onChange={(event) => setMaxTokens(event.target.value)}
                  />
                </label>
                <label className="field">
                  <span>{t("bots.topP")}</span>
                  <input
                    type="number"
                    min={0}
                    max={1}
                    step={0.05}
                    value={topP}
                    placeholder={t("bots.defaultValue")}
                    onChange={(event) => setTopP(event.target.value)}
                  />
                </label>
              </div>
              <p className="field-hint">{t("bots.paramsHint")}</p>
            </section>

            <section className="bot-editor-section">
              <h3>{t("bots.voiceTitle")}</h3>
              <label className="field">
                <span>{t("bots.voice")}</span>
                <select
                  value={voiceId}
                  aria-label={t("bots.voice")}
                  onChange={(event) => setVoiceId(event.target.value)}
                >
                  <option value="">{t("bots.voiceDefault")}</option>
                  {voiceId && !voices.includes(voiceId) && (
                    <option value={voiceId}>{voiceId}</option>
                  )}
                  {voices.map((entry) => (
                    <option key={entry} value={entry}>
                      {entry.split("/").pop() ?? entry}
                    </option>
                  ))}
                </select>
                <span className="field-hint">
                  {voice?.ttsReady
                    ? t("bots.voiceHint")
                    : t("bots.voiceNotConfigured")}
                </span>
              </label>
            </section>

            {bot && (
              <section className="bot-editor-section bot-stats-panel">
                <h3>{t("bots.statsTitle")}</h3>
                <div className="bot-stats-grid">
                  <span>{t("bots.statsMessages")}</span>
                  <strong>{botStat?.messages ?? 0}</strong>
                  <span>{t("bots.statsTokens")}</span>
                  <strong>
                    {(botStat?.tokensIn ?? 0) + (botStat?.tokensOut ?? 0)}
                  </strong>
                  <span>{t("bots.statsCost")}</span>
                  <strong>${(botStat?.costUsd ?? 0).toFixed(4)}</strong>
                  <span>{t("bots.provider")}</span>
                  <strong>
                    {botStat?.providers.length
                      ? botStat.providers.map(providerName).join(", ")
                      : providerName(bot.providerId)}
                  </strong>
                  <span>{t("bots.statsLastUsed")}</span>
                  <strong>
                    {botStat?.lastUsedAt
                      ? new Date(botStat.lastUsedAt).toLocaleString(locale)
                      : "—"}
                  </strong>
                </div>
              </section>
            )}

            {selectedProvider && (
              <p className="field-hint">
                {selectedProvider.provider.name} · {selectedProvider.provider.protocol}
              </p>
            )}
            {error && (
              <p className="mission-error" role="alert">
                {error}
              </p>
            )}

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

      {bot && (
        <MemoryDialog
          open={memoryOpen}
          onClose={() => setMemoryOpen(false)}
          botId={bot.id}
          botName={name || bot.name}
        />
      )}

      <ConfirmDialog
        open={pendingClearMemory}
        title={t("bots.clearMemoryTitle")}
        message={translate(locale, "bots.clearMemoryMessage", {
          name: name || bot?.name || "",
        })}
        confirmLabel={t("bots.clearMemory")}
        onCancel={() => setPendingClearMemory(false)}
        onConfirm={() => {
          setPendingClearMemory(false);
          void clearMemory();
        }}
      />
    </>
  );
}
