import { useMemo, useState } from "react";
import { Check, Copy, ExternalLink, Pencil, Search, Trash2 } from "lucide-react";
import type { AgentInfo } from "@glm/shared";
import { useAppStore } from "../store/app";
import { translate, type MessageKey } from "../i18n";
import { DotAvatar } from "./DotAvatar";

export function AgentGallery({
  agents,
  selected = [],
  onToggle,
  onEdit,
  onDelete,
  searchable = false,
}: {
  agents: AgentInfo[];
  selected?: string[];
  onToggle?: (id: string) => void;
  onEdit?: (agent: AgentInfo) => void;
  onDelete?: (agent: AgentInfo) => void;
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
                const selectable = Boolean(onToggle) && agent.installed;
                return (
                  <div
                    key={agent.id}
                    className={`agent-card agent-card--${group.key} ${
                      checked ? "is-selected" : ""
                    } ${selectable ? "is-selectable" : ""}`}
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
                      {agent.installed && (
                        <span className="agent-version">
                          {agent.version ?? t("fleet.versionUnknown")}
                        </span>
                      )}
                    </div>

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
