import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, Gauge, Pin, RefreshCw, Search, Settings2, Sparkles } from "lucide-react";
import { useAppStore, type EffortLevel } from "../store/app";
import { useChatStore } from "../store/chat";
import { translate, type MessageKey } from "../i18n";
import { isChatModelName, parameterSizeBillions } from "../lib/models";

function formatSize(bytes: number, locale: string): string {
  if (!bytes) return "";
  const value = bytes / 1_000_000_000;
  return `${value.toFixed(1)} ${locale === "fr" ? "Go" : "GB"}`;
}

function formatPrice(value: number): string {
  return value < 0.01 ? value.toFixed(4) : value.toFixed(2);
}

export function ModelPicker({ onClose }: { onClose: () => void }) {
  const locale = useAppStore((state) => state.locale);
  const setView = useAppStore((state) => state.setView);
  const setSettingsSection = useAppStore((state) => state.setSettingsSection);
  const effort = useAppStore((state) => state.effort);
  const setEffort = useAppStore((state) => state.setEffort);
  const runtime = useAppStore((state) => state.runtime);

  const groups = useChatStore((state) => state.modelGroups);
  const providers = useChatStore((state) => state.providers);
  const selectedModel = useChatStore((state) => state.selectedModel);
  const selectedProviderId = useChatStore((state) => state.selectedProviderId);
  const modelsLoading = useChatStore((state) => state.modelsLoading);
  const modelsError = useChatStore((state) => state.modelsError);
  const pins = useChatStore((state) => state.pins);
  const loadAllModels = useChatStore((state) => state.loadAllModels);
  const togglePin = useChatStore((state) => state.togglePin);
  const setModel = useChatStore((state) => state.setModel);
  const hardware = useChatStore((state) => state.hardware);
  const refreshHardware = useChatStore((state) => state.refreshHardware);

  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);

  const t = (key: MessageKey) => translate(locale, key);

  const EFFORT_NEXT: Record<EffortLevel, EffortLevel> = {
    low: "medium",
    medium: "max",
    max: "low",
  };

  function cycleEffort() {
    const next = EFFORT_NEXT[effort];
    setEffort(next);
    if (runtime === "tauri") {
      void invoke("set_setting", { key: "agent.effort", value: next }).catch(() => undefined);
    }
  }

  useEffect(() => {
    void loadAllModels();
    if (!hardware) void refreshHardware();
  }, [loadAllModels, refreshHardware, hardware]);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return (groups ?? [])
      .map((group) => ({
        ...group,
        models: group.models.filter(
          (model) =>
            isChatModelName(model.name) && (!needle || model.name.toLowerCase().includes(needle)),
        ),
      }))
      .filter((group) => group.models.length > 0);
  }, [groups, query]);

  const flatModels = useMemo(
    () => filtered.flatMap((group) => group.models.map((model) => ({ group, model }))),
    [filtered],
  );

  useEffect(() => {
    setActive(0);
  }, [query]);

  useEffect(() => {
    if (flatModels.length === 0) return;
    setActive((current) => Math.min(current, flatModels.length - 1));
  }, [flatModels.length]);

  useEffect(() => {
    document
      .querySelector<HTMLElement>(`[data-model-index="${active}"]`)
      ?.scrollIntoView({ block: "nearest" });
  }, [active]);

  const pinnedModels = useMemo(() => {
    return (groups ?? []).flatMap((group) =>
      group.models
        .filter(
          (model) =>
            isChatModelName(model.name) &&
            pins.some(
              ([providerId, name]) => providerId === group.providerId && name === model.name,
            ),
        )
        .map((model) => ({ group, model })),
    );
  }, [groups, pins]);

  const freeVram = hardware?.gpu?.freeMib ?? hardware?.ramAvailableMib ?? 0;

  function select(
    providerId: string,
    model: { name: string; priceIn?: number | null; priceOut?: number | null },
  ) {
    setModel(model.name, providerId, model.priceIn ?? null, model.priceOut ?? null);
    onClose();
  }

  return (
    <div className="model-popover" role="dialog" aria-label={t("model.title")}>
      <header className="model-popover-header">
        <span>{t("model.title")}</span>
        <div className="model-popover-tools">
          <button
            type="button"
            className="icon-button"
            onClick={() => void loadAllModels()}
            title={t("model.refresh")}
            aria-label={t("model.refresh")}
            disabled={modelsLoading}
          >
            <RefreshCw size={15} className={modelsLoading ? "spin" : undefined} />
          </button>
        </div>
      </header>

      <div className="model-search">
        <Search size={14} strokeWidth={1.5} />
        <input
          autoFocus
          value={query}
          placeholder={t("model.search")}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "ArrowDown") {
              event.preventDefault();
              setActive((index) =>
                flatModels.length === 0 ? 0 : Math.min(index + 1, flatModels.length - 1),
              );
            } else if (event.key === "ArrowUp") {
              event.preventDefault();
              setActive((index) => Math.max(index - 1, 0));
            } else if (event.key === "Enter") {
              const entry = flatModels[active];
              if (entry) {
                event.preventDefault();
                select(entry.group.providerId, entry.model);
              }
            }
          }}
        />
      </div>

      {hardware?.gpu && freeVram > 0 && (
        <p className="model-budget">
          VRAM libre : {(freeVram / 1024).toFixed(1)} / {(hardware.gpu.totalMib / 1024).toFixed(1)}{" "}
          Go
          <span>{t("model.oneAtATime")}</span>
        </p>
      )}

      {groups === null && modelsLoading && <p className="model-empty">{t("model.loading")}</p>}

      {modelsError && (
        <p className="model-error" role="alert">
          Ollama : {modelsError}
        </p>
      )}

      {pinnedModels.length > 0 && query === "" && (
        <div className="model-pinned">
          <span className="model-group-title">{t("model.pinned")}</span>
          {pinnedModels.map(({ group, model }) => (
            <button
              type="button"
              key={`pin-${group.providerId}-${model.name}`}
              className="model-option is-pinned"
              onClick={() => select(group.providerId, model)}
            >
              <span className="model-option-main">
                <span className="model-option-name">{model.name}</span>
                <span className="model-option-meta">{group.providerName}</span>
              </span>
              <Pin size={13} className="model-pin is-on" />
            </button>
          ))}
        </div>
      )}

      <div className="model-groups">
        {filtered.map((group) => (
          <section className="model-group" key={group.providerId}>
            <header className="model-group-head">
              <span className="model-group-title">
                {group.providerName}
                <span className={`model-badge ${group.local ? "is-local" : "is-cloud"}`}>
                  {group.local
                    ? group.protocol === "ollama"
                      ? t("model.local")
                      : t("model.custom")
                    : t("model.cloud")}
                </span>
              </span>
            </header>
            {group.error && <p className="model-group-error">{group.error}</p>}
            {group.models.map((model) => {
              const selected =
                model.name === selectedModel && group.providerId === selectedProviderId;
              const index = flatModels.findIndex(
                (entry) =>
                  entry.group.providerId === group.providerId && entry.model.name === model.name,
              );
              return (
                <div className="model-row" key={model.name}>
                  <button
                    type="button"
                    data-model-index={index}
                    className={`model-option ${selected ? "is-selected" : ""} ${
                      index === active ? "is-active" : ""
                    }`}
                    onClick={() => select(group.providerId, model)}
                    onMouseEnter={() => setActive(index)}
                  >
                    <span className="model-option-main">
                      <span className="model-option-name">
                        {model.name}
                        {model.vision && (
                          <span className="model-cap" title="Vision">
                            vision
                          </span>
                        )}
                        {model.tools && (
                          <span className="model-cap" title="Outils">
                            tools
                          </span>
                        )}
                        {group.local && model.size > 3_000_000_000 && (
                          <span className="model-cap is-warning" title={t("model.localLargeHint")}>
                            {t("model.localSlow")}
                          </span>
                        )}
                        {group.local &&
                          (parameterSizeBillions(model.parameterSize) ?? 0) > 0 &&
                          (parameterSizeBillions(model.parameterSize) ?? 0) < 2 && (
                            <span className="model-cap is-warning" title={t("model.chatOnlyHint")}>
                              {t("model.chatOnly")}
                            </span>
                          )}
                      </span>
                      <span className="model-option-meta">
                        {[
                          model.parameterSize,
                          model.quantization,
                          formatSize(model.size, locale),
                          model.contextLength
                            ? `${Math.round(model.contextLength / 1000)}k ctx`
                            : null,
                          model.priceIn != null && model.priceOut != null
                            ? `$${formatPrice(model.priceIn)}/$${formatPrice(model.priceOut)} /M`
                            : null,
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      </span>
                    </span>
                    {selected && <Check size={15} strokeWidth={2} />}
                  </button>
                  <button
                    type="button"
                    className={`model-effort-button is-${effort}`}
                    onClick={(event) => {
                      event.stopPropagation();
                      cycleEffort();
                    }}
                    title={`${t("agent.effort")} : ${t(
                      `agent.effort.${effort}Short` as MessageKey,
                    )} — ${t("agent.effort.cycleHint")}`}
                    aria-label={`${t("agent.effort")} : ${t(
                      `agent.effort.${effort}Short` as MessageKey,
                    )}`}
                    data-effort={effort}
                  >
                    <Gauge size={13} strokeWidth={1.8} />
                    <span className="model-effort-dot" aria-hidden="true" />
                  </button>
                  <button
                    type="button"
                    className="model-pin-button"
                    onClick={() => void togglePin(group.providerId, model.name)}
                    title={t("model.pin")}
                    aria-label={t("model.pin")}
                  >
                    <Pin
                      size={12}
                      className={
                        pins.some(
                          ([providerId, name]) =>
                            providerId === group.providerId && name === model.name,
                        )
                          ? "model-pin is-on"
                          : "model-pin"
                      }
                    />
                  </button>
                </div>
              );
            })}
          </section>
        ))}
      </div>

      {filtered.length === 0 && !modelsLoading && (
        <p className="model-empty">{t("model.noResults")}</p>
      )}

      {providers.length === 0 && <p className="model-empty">{t("model.noProviders")}</p>}

      <button
        type="button"
        className="model-manage"
        onClick={() => {
          setSettingsSection("providers");
          setView("settings");
          onClose();
        }}
      >
        <Settings2 size={14} strokeWidth={1.5} />
        {t("model.manage")}
        <Sparkles size={12} className="model-manage-spark" />
      </button>
    </div>
  );
}
