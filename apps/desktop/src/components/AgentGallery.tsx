import { useEffect, useMemo, useState } from "react";
import { Check, Copy, ExternalLink, Pencil, Search, Trash2 } from "lucide-react";
import type {
  AgentEndpointProtocol,
  AgentInfo,
  ProviderView,
} from "@glm/shared";
import { useAppStore } from "../store/app";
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
  useEffect(() => setDraft(value), [value]);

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
  onEndpointChange?: (
    id: string,
    providerId: string | null,
    model: string | null,
  ) => void;
  providers?: ProviderView[];
  searchable?: boolean;
}) {
  const locale = useAppStore((state) => state.locale);
  const [query, setQuery] = useState("");
  const [copied, setCopied] = useState<string | null>(null);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return agents;
    return agents.filter(
      (agent) =>
        agent.name.toLowerCase().includes(needle) ||
        agent.id.toLowerCase().includes(needle) ||
        agent.binary.toLowerCase().includes(needle),
    );
  }, [agents, query]);

  const enabledCount = useMemo(
    () => agents.filter((agent) => agent.enabled !== false).length,
    [agents],
  );

  const usableProviders = useMemo(
    () => providers.filter((view) => view.provider.enabled),
    [providers],
  );

  const groups = useMemo(
    () => [
      {
        key: "installed",
        label: t("fleet.group.installed"),
        items: filtered.filter(
          (agent) => agent.kind === "builtin" && agent.installed,
        ),
      },
      {
        key: "available",
        label: t("fleet.group.available"),
        items: filtered.filter(
          (agent) => agent.kind === "builtin" && !agent.installed,
        ),
      },
      {
        key: "custom",
        label: t("fleet.group.custom"),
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
                    } ${selectable ? "is-selectable" : ""} ${
                      enabled ? "" : "is-disabled"
                    }`}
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
                      <DotAvatar
                        seed={agent.avatar || agent.id}
                        size={30}
                        name={agent.name}
                      />
                      <div className="agent-card-title">
                        <strong>{agent.name}</strong>
                        <span className="agent-card-binary">{agent.binary}</span>
                      </div>
                      {onEnabledChange && (
                        <button
                          type="button"
                          role="switch"
                          aria-checked={enabled}
                          aria-label={
                            enabled
                              ? t("fleet.disableAgent")
                              : t("fleet.enableAgent")
                          }
                          title={
                            enabled
                              ? t("fleet.disableAgent")
                              : t("fleet.enableAgent")
                          }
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
                        <span className="agent-badge agent-badge--custom">
                          {t("fleet.custom")}
                        </span>
                      ) : agent.installed ? (
                        <span className="agent-badge agent-badge--installed">
                          {t("fleet.installed")}
                        </span>
                      ) : (
                        <span className="agent-badge agent-badge--available">
                          {t("fleet.available")}
                        </span>
                      )}
                      {onEnabledChange && (
                        <span
                          className={`agent-badge agent-badge--fleet ${
                            enabled ? "is-on" : "is-off"
                          }`}
                        >
                          {enabled
                            ? t("fleet.inFleet")
                            : t("fleet.outOfFleet")}
                        </span>
                      )}
                      {agent.installed && (
                        <span className="agent-version">
                          {agent.version ?? t("fleet.versionUnknown")}
                        </span>
                      )}
                    </div>

                    {onEndpointChange && (
                      <div
                        className="agent-endpoint"
                        onClick={(event) => event.stopPropagation()}
                      >
                        {agent.endpoint ? (
                          <>
                            <div className="agent-endpoint-row">
                              <span className="agent-badge agent-badge--protocol">
                                {t(protocolKey(agent.endpoint.protocol))}
                              </span>
                              <select
                                className="agent-endpoint-select"
                                value={providerId}
                                aria-label={`${agent.name} — ${t(
                                  "fleet.endpoint.provider",
                                )}`}
                                title={t("fleet.endpoint.hint")}
                                onChange={(event) =>
                                  onEndpointChange(
                                    agent.id,
                                    event.target.value || null,
                                    agent.endpointModel ?? null,
                                  )
                                }
                              >
                                <option value="">
                                  {t("fleet.endpoint.auto")}
                                </option>
                                {usableProviders.map((view) => (
                                  <option
                                    key={view.provider.id}
                                    value={view.provider.id}
                                  >
                                    {view.provider.name}
                                    {view.hasKey ? "" : " (sans clé)"}
                                  </option>
                                ))}
                              </select>
                            </div>
                            {providerId && (
                              <ModelInput
                                value={agent.endpointModel ?? ""}
                                placeholder={t("fleet.endpoint.model")}
                                onCommit={(model) =>
                                  onEndpointChange(agent.id, providerId, model)
                                }
                              />
                            )}
                          </>
                        ) : (
                          <p
                            className="agent-endpoint-account"
                            title={t("fleet.endpoint.accountOnlyHint")}
                          >
                            {t("fleet.endpoint.accountOnly")}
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
                          {copied === agent.id ? (
                            <Check size={13} />
                          ) : (
                            <Copy size={13} />
                          )}
                        </button>
                      </div>
                    )}

                    <div className="agent-card-footer">
                      {agent.docUrl && (
                        <a
                          className="agent-doc"
                          href={agent.docUrl}
                          target="_blank"
                          rel="noreferrer"
                          onClick={(event) => event.stopPropagation()}
                        >
                          <ExternalLink size={12} />
                          {t("fleet.doc")}
                        </a>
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

      {filtered.length === 0 && (
        <p className="fleet-gallery-empty">{t("fleet.noAgentMatch")}</p>
      )}
    </div>
  );
}
