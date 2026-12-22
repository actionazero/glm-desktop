import { useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  Copy,
  ExternalLink as ExternalLinkIcon,
  Pencil,
  Search,
  Trash2,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import type { AgentEndpointProtocol, AgentInfo, OllamaModel, ProviderView } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useFleetStore } from "../store/fleet";
import { ExternalLink } from "./ExternalLink";
import { translate, type MessageKey } from "../i18n";
import { DotAvatar } from "./DotAvatar";

function protocolKey(protocol: AgentEndpointProtocol): MessageKey {
  switch (protocol) {
    case "anthropic":
      return "fleet.endpoint.protocol.anthropic";
    case "gemini":
      return "fleet.endpoint.protocol.gemini";
    default:
      return "fleet.endpoint.protocol.openai";
  }
}

/** Protocole d'endpoint parlé par un fournisseur (mêmes alias que le backend). */
function providerEndpointProtocol(protocol: string): AgentEndpointProtocol {
  switch (protocol.trim().toLowerCase()) {
    case "anthropic":
      return "anthropic";
    case "gemini":
    case "google":
      return "gemini";
    default:
      return "openai";
  }
}

/** Vrai si le fournisseur parle un protocole accepté par la liaison de l'agent. */
export function providerCompatibleWithAgent(agent: AgentInfo, protocol: string): boolean {
  const protocols = agent.endpoint
    ? agent.endpoint.protocols?.length
      ? agent.endpoint.protocols
      : [agent.endpoint.protocol]
    : [];
  if (protocols.length === 0) return true;
  return protocols.includes(providerEndpointProtocol(protocol));
}

/** Champ modèle : engagé au blur ou sur Entrée (pas à chaque frappe). */
function ModelInput({
  value,
  placeholder,
  onCommit,
}: {
  value: string;
  placeholder: string;
  onCommit: (model: string | null) => void;
}) {
  const [draft, setDraft] = useState(value);
  // Ne resynchroniser que lorsque la valeur du parent change réellement : un
  // setDraft au montage pouvait écraser une frappe très précoce.
  const previousValue = useRef(value);
  useEffect(() => {
    if (previousValue.current !== value) {
      previousValue.current = value;
      setDraft(value);
    }
  }, [value]);

  function commit() {
    const next = draft.trim();
    if (next === value.trim()) return;
    onCommit(next ? next : null);
  }

  return (
    <input
      className="agent-endpoint-model"
      value={draft}
      placeholder={placeholder}
      spellCheck={false}
      autoComplete="off"
      onClick={(event) => event.stopPropagation()}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          event.preventDefault();
          commit();
        }
      }}
    />
  );
}

type ModelDetection =
  { state: "loading" } | { state: "ready"; models: string[] } | { state: "fallback" };

/**
 * Modèle de l'agent : dès qu'un fournisseur est choisi, ses modèles sont
 * détectés automatiquement et proposés dans une liste ; si le fournisseur
 * n'en expose aucun, on retombe sur la saisie libre.
 */
export function ModelField({
  providerId,
  value,
  label,
  detectLabel,
  autoLabel,
  detectedTitle,
  fallbackHint,
  onCommit,
}: {
  providerId: string;
  value: string;
  label: string;
  detectLabel: string;
  autoLabel: string;
  detectedTitle: string;
  fallbackHint: string;
  onCommit: (model: string | null) => void;
}) {
  const [detection, setDetection] = useState<ModelDetection>({ state: "loading" });

  useEffect(() => {
    let alive = true;
    setDetection({ state: "loading" });
    invoke<OllamaModel[]>("list_provider_models", { providerId })
      .then((list) => {
        if (!alive) return;
        const models = Array.isArray(list)
          ? list
              .map((model) => model?.name)
              .filter((name): name is string => typeof name === "string" && name.trim() !== "")
          : [];
        setDetection(models.length > 0 ? { state: "ready", models } : { state: "fallback" });
      })
      .catch(() => {
        if (alive) setDetection({ state: "fallback" });
      });
    return () => {
      alive = false;
    };
  }, [providerId]);

  if (detection.state === "loading") {
    return (
      <select className="agent-endpoint-select" aria-label={label} disabled>
        <option>{detectLabel}</option>
      </select>
    );
  }

  if (detection.state === "ready") {
    const models = detection.models;
    const known = models.includes(value);
    return (
      <select
        className="agent-endpoint-select agent-endpoint-model"
        aria-label={label}
        title={detectedTitle}
        value={value}
        onClick={(event) => event.stopPropagation()}
        onChange={(event) => onCommit(event.target.value || null)}
      >
        <option value="">{autoLabel}</option>
        {value && !known && <option value={value}>{value}</option>}
        {models.map((model) => (
          <option key={model} value={model}>
            {model}
          </option>
        ))}
      </select>
    );
  }

  return (
    <>
      <ModelInput value={value} placeholder={label} onCommit={onCommit} />
      <p className="agent-endpoint-hint">{fallbackHint}</p>
    </>
  );
}

export function AgentGallery({
  agents,
  selected = [],
  onToggle,
  onEdit,
  onDelete,
  onEnabledChange,
  onEndpointChange,
  providers = [],
  searchable = false,
}: {
  agents: AgentInfo[];
  selected?: string[];
  onToggle?: (id: string) => void;
  onEdit?: (agent: AgentInfo) => void;
  onDelete?: (agent: AgentInfo) => void;
  /** Présent = la flotte est gérable ici (interrupteur par agent). */
  onEnabledChange?: (id: string, enabled: boolean) => void;
  /** Présent = un fournisseur d'endpoint peut être associé à l'agent. */
  onEndpointChange?: (id: string, providerId: string | null, model: string | null) => void;
  providers?: ProviderView[];
  searchable?: boolean;
}) {
  const locale = useAppStore((state) => state.locale);
  const reliability = useFleetStore((state) => state.reliability);
  const [query, setQuery] = useState("");
  const [probeFilter, setProbeFilter] = useState<"all" | "routable" | "validated" | "untested">(
    "all",
  );
  const [copied, setCopied] = useState<string | null>(null);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return agents.filter((agent) => {
      const matchesQuery =
        !needle ||
        agent.name.toLowerCase().includes(needle) ||
        agent.id.toLowerCase().includes(needle) ||
        agent.binary.toLowerCase().includes(needle);
      if (!matchesQuery) return false;
      const probeState = agent.probe?.validated ? "validated" : "untested";
      switch (probeFilter) {
        case "routable":
          return Boolean(agent.endpoint);
        case "validated":
          return probeState === "validated";
        case "untested":
          return probeState === "untested";
        default:
          return true;
      }
    });
  }, [agents, query, probeFilter]);

  const enabledCount = useMemo(
    () => agents.filter((agent) => agent.enabled !== false).length,
    [agents],
  );

  const groups = useMemo(
    () => [
      {
        key: "installed",
        label: translate(locale, "fleet.group.installed"),
        items: filtered.filter((agent) => agent.kind === "builtin" && agent.installed),
      },
      {
        key: "available",
        label: translate(locale, "fleet.group.available"),
        items: filtered.filter((agent) => agent.kind === "builtin" && !agent.installed),
      },
      {
        key: "custom",
        label: translate(locale, "fleet.group.custom"),
        items: filtered.filter((agent) => agent.kind === "custom"),
      },
    ],
    [filtered, locale],
  );

  async function copyHint(agent: AgentInfo) {
    try {
      await navigator.clipboard.writeText(agent.installHint);
      setCopied(agent.id);
      window.setTimeout(() => setCopied(null), 1500);
    } catch {
      setCopied(null);
    }
  }

  return (
    <div className="agent-gallery">
      <div className="agent-gallery-controls">
        {searchable && (
          <label className="agent-gallery-search">
            <Search size={14} strokeWidth={1.7} />
            <input
              value={query}
              placeholder={t("fleet.searchAgent")}
              onChange={(event) => setQuery(event.target.value)}
            />
          </label>
        )}
        <select
          className="agent-gallery-filter"
          aria-label={t("fleet.filter.label")}
          title={t("fleet.filter.label")}
          value={probeFilter}
          onChange={(event) =>
            setProbeFilter(event.target.value as "all" | "routable" | "validated" | "untested")
          }
        >
          <option value="all">{t("fleet.filter.all")}</option>
          <option value="routable">{t("fleet.filter.routable")}</option>
          <option value="validated">{t("fleet.filter.validated")}</option>
          <option value="untested">{t("fleet.filter.untested")}</option>
        </select>
      </div>

      {onEnabledChange && (
        <p className="agent-gallery-fleetcount">
          {t("fleet.enabledCount", { count: enabledCount })}
        </p>
      )}

      {groups.map((group) =>
        group.items.length === 0 ? null : (
          <section className="agent-group" key={group.key}>
            <header className="agent-group-head">
              <span>{group.label}</span>
              <span className="agent-group-count">{group.items.length}</span>
            </header>
            <div className="agent-cards">
              {group.items.map((agent) => {
                const checked = selected.includes(agent.id);
                const enabled = agent.enabled !== false;
                const selectable = Boolean(onToggle) && agent.installed;
                const providerId = agent.endpointProvider ?? "";
                return (
                  <div
                    key={agent.id}
                    className={`agent-card agent-card--${group.key} ${
                      checked ? "is-selected" : ""
                    } ${selectable ? "is-selectable" : ""} ${enabled ? "" : "is-disabled"}`}
                    onClick={() => {
                      if (selectable) onToggle?.(agent.id);
                    }}
                    onKeyDown={(event) => {
                      if (selectable && (event.key === "Enter" || event.key === " ")) {
                        event.preventDefault();
                        onToggle?.(agent.id);
                      }
                    }}
                    role={selectable ? "button" : undefined}
                    tabIndex={selectable ? 0 : undefined}
                    aria-pressed={selectable ? checked : undefined}
                  >
                    <div className="agent-card-head">
                      <DotAvatar seed={agent.avatar || agent.id} size={30} name={agent.name} />
                      <div className="agent-card-title">
                        <strong>{agent.name}</strong>
                        <span className="agent-card-binary">{agent.binary}</span>
                      </div>
                      {onEnabledChange && (
                        <button
                          type="button"
                          role="switch"
                          aria-checked={enabled}
                          aria-label={enabled ? t("fleet.disableAgent") : t("fleet.enableAgent")}
                          title={enabled ? t("fleet.disableAgent") : t("fleet.enableAgent")}
                          className={`agent-switch ${enabled ? "is-on" : ""}`}
                          onClick={(event) => {
                            event.stopPropagation();
                            onEnabledChange(agent.id, !enabled);
                          }}
                        >
                          <span className="agent-switch-knob" />
                        </button>
                      )}
                      {checked && (
                        <span className="agent-card-check">
                          <Check size={14} strokeWidth={2} />
                        </span>
                      )}
                    </div>

                    <div className="agent-card-meta">
                      {agent.kind === "custom" ? (
                        <span className="agent-badge agent-badge--custom">{t("fleet.custom")}</span>
                      ) : agent.installed ? (
                        <span className="agent-badge agent-badge--installed">
                          {t("fleet.installed")}
                        </span>
                      ) : (
                        <span className="agent-badge agent-badge--available">
                          {t("fleet.available")}
                        </span>
                      )}
                      {agent.endpoint && (
                        <span
                          className="agent-badge agent-badge--routable"
                          title={t("fleet.badge.routableHint")}
                        >
                          {t("fleet.badge.routable")}
                        </span>
                      )}
                      {(() => {
                        const probe = agent.probe;
                        const label = probe
                          ? probe.validated
                            ? t("fleet.badge.validatedProbe")
                            : t("fleet.badge.probeFailed")
                          : t("fleet.badge.untested");
                        const detail = probe
                          ? `${t("fleet.probeShape", { shape: probe.outputShape })}${
                              probe.error ? ` — ${probe.error}` : ""
                            }`
                          : t("fleet.badge.untestedHint");
                        return (
                          <span
                            className={`agent-badge agent-badge--probe ${
                              probe?.validated
                                ? "is-validated"
                                : probe
                                  ? "is-failed"
                                  : "is-untested"
                            }`}
                            title={detail}
                          >
                            {label}
                          </span>
                        );
                      })()}
                      {onEnabledChange && (
                        <span
                          className={`agent-badge agent-badge--fleet ${
                            enabled ? "is-on" : "is-off"
                          }`}
                        >
                          {enabled ? t("fleet.inFleet") : t("fleet.outOfFleet")}
                        </span>
                      )}
                      {agent.installed && (
                        <span className="agent-version">
                          {agent.version ?? t("fleet.versionUnknown")}
                        </span>
                      )}
                    </div>

                    {(() => {
                      const stats = reliability[agent.id];
                      if (!stats || stats.runs <= 0) return null;
                      const duration =
                        stats.avgDurationMs < 1000
                          ? `${Math.round(stats.avgDurationMs)} ms`
                          : `${(stats.avgDurationMs / 1000).toFixed(1)} s`;
                      return (
                        <div
                          className="agent-card-stats"
                          title={t("fleet.stats.hint", { runs: stats.runs })}
                        >
                          <span
                            className={
                              stats.successRate >= 0.8
                                ? "is-good"
                                : stats.successRate >= 0.5
                                  ? "is-mid"
                                  : "is-bad"
                            }
                          >
                            {t("fleet.stats.success", {
                              percent: Math.round(stats.successRate * 100),
                            })}
                          </span>
                          <span>{t("fleet.stats.duration", { duration })}</span>
                          <span>
                            {t("fleet.stats.cost", {
                              cost: stats.costUsd.toFixed(2),
                            })}
                          </span>
                        </div>
                      );
                    })()}

                    {onEndpointChange && (
                      <div
                        className="agent-endpoint"
                        role="presentation"
                        onClick={(event) => event.stopPropagation()}
                      >
                        {agent.endpoint ? (
                          <>
                            <div className="agent-endpoint-row">
                              <span className="agent-badge agent-badge--protocol">
                                {(agent.endpoint.protocols?.length
                                  ? agent.endpoint.protocols
                                  : [agent.endpoint.protocol]
                                )
                                  .map((protocol) => t(protocolKey(protocol)))
                                  .join(" / ")}
                              </span>
                              <select
                                className="agent-endpoint-select"
                                value={providerId}
                                aria-label={`${agent.name} — ${t("fleet.endpoint.provider")}`}
                                title={t("fleet.endpoint.hint")}
                                onChange={(event) =>
                                  onEndpointChange(
                                    agent.id,
                                    event.target.value || null,
                                    agent.endpointModel ?? null,
                                  )
                                }
                              >
                                <option value="">{t("fleet.endpoint.auto")}</option>
                                {providers
                                  .filter(
                                    (view) =>
                                      view.provider.enabled &&
                                      providerCompatibleWithAgent(agent, view.provider.protocol),
                                  )
                                  .map((view) => (
                                    <option key={view.provider.id} value={view.provider.id}>
                                      {view.provider.name}
                                      {view.hasKey ? "" : " (sans clé)"}
                                    </option>
                                  ))}
                              </select>
                            </div>
                            {providerId ? (
                              <ModelField
                                providerId={providerId}
                                value={agent.endpointModel ?? ""}
                                label={t("fleet.endpoint.model")}
                                detectLabel={t("fleet.endpoint.modelDetect")}
                                autoLabel={t("fleet.endpoint.modelAuto")}
                                detectedTitle={t("fleet.endpoint.modelDetected")}
                                fallbackHint={t("fleet.endpoint.modelNone")}
                                onCommit={(model) => onEndpointChange(agent.id, providerId, model)}
                              />
                            ) : (
                              <select
                                className="agent-endpoint-select"
                                aria-label={t("fleet.endpoint.model")}
                                title={t("fleet.endpoint.modelHint")}
                                disabled
                              >
                                <option>{t("fleet.endpoint.modelChooseProvider")}</option>
                              </select>
                            )}
                          </>
                        ) : (
                          <p className="agent-endpoint-account">
                            <span
                              className="agent-badge agent-badge--unsupported"
                              title={t("fleet.endpoint.accountOnlyHint")}
                            >
                              {t("fleet.endpoint.accountOnly")}
                            </span>
                          </p>
                        )}
                      </div>
                    )}

                    {agent.kind === "custom" && agent.error && (
                      <p className="agent-card-error">{agent.error}</p>
                    )}

                    {!agent.installed && agent.kind === "builtin" && (
                      <div className="agent-install">
                        <code>{agent.installHint}</code>
                        <button
                          type="button"
                          className="icon-button agent-copy"
                          title={t("fleet.copyHint")}
                          aria-label={t("fleet.copyHint")}
                          onClick={(event) => {
                            event.stopPropagation();
                            void copyHint(agent);
                          }}
                        >
                          {copied === agent.id ? <Check size={13} /> : <Copy size={13} />}
                        </button>
                      </div>
                    )}

                    <div className="agent-card-footer">
                      {agent.docUrl && (
                        <ExternalLink
                          className="agent-doc"
                          href={agent.docUrl}
                          onClick={(event) => event.stopPropagation()}
                        >
                          <ExternalLinkIcon size={12} />
                          {t("fleet.doc")}
                        </ExternalLink>
                      )}
                      <span className="agent-card-spacer" />
                      {onEdit && agent.kind === "custom" && (
                        <button
                          type="button"
                          className="icon-button"
                          title={t("fleet.editAgent")}
                          aria-label={t("fleet.editAgent")}
                          onClick={(event) => {
                            event.stopPropagation();
                            onEdit(agent);
                          }}
                        >
                          <Pencil size={13} />
                        </button>
                      )}
                      {onDelete && agent.kind === "custom" && (
                        <button
                          type="button"
                          className="icon-button agent-delete"
                          title={t("fleet.deleteAgent")}
                          aria-label={t("fleet.deleteAgent")}
                          onClick={(event) => {
                            event.stopPropagation();
                            onDelete(agent);
                          }}
                        >
                          <Trash2 size={13} />
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          </section>
        ),
      )}

      {filtered.length === 0 && <p className="fleet-gallery-empty">{t("fleet.noAgentMatch")}</p>}
    </div>
  );
}
