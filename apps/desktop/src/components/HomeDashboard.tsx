import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  ArrowRight,
  CalendarClock,
  FileText,
  GitCompareArrows,
  MessageSquare,
  Plus,
  Wallet,
  Workflow,
} from "lucide-react";
import type { DocumentRecord, MissionSummary, ScheduledMission, Session } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { useCostStore } from "../store/costs";
import { translate, type MessageKey } from "../i18n";
import { errorMessage, inTauri } from "../lib/tauri";

export function HomeDashboard() {
  const locale = useAppStore((state) => state.locale);
  const setView = useAppStore((state) => state.setView);
  const setCompareOpen = useAppStore((state) => state.setCompareOpen);
  const sessions = useChatStore((state) => state.sessions);
  const openSession = useChatStore((state) => state.openSession);
  const newChat = useChatStore((state) => state.newChat);
  const dailyBudget = useCostStore((state) => state.dailyBudget);
  const costReport = useCostStore((state) => state.report);
  const [missions, setMissions] = useState<MissionSummary[]>([]);
  const [scheduled, setScheduled] = useState<ScheduledMission[]>([]);
  const [documents, setDocuments] = useState<DocumentRecord[]>([]);
  const [error, setError] = useState<string | null>(null);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    if (!inTauri()) return;
    let cancelled = false;
    void Promise.allSettled([
      invoke<MissionSummary[]>("missions_list"),
      invoke<ScheduledMission[]>("mission_schedule_list"),
      invoke<DocumentRecord[]>("documents_list"),
    ]).then(([missionResult, scheduledResult, documentResult]) => {
      if (cancelled) return;
      if (missionResult.status === "fulfilled") {
        setMissions(Array.isArray(missionResult.value) ? missionResult.value : []);
      }
      if (scheduledResult.status === "fulfilled") {
        setScheduled(Array.isArray(scheduledResult.value) ? scheduledResult.value : []);
      }
      if (documentResult.status === "fulfilled") {
        setDocuments(Array.isArray(documentResult.value) ? documentResult.value : []);
      }
      const firstError = [missionResult, scheduledResult, documentResult].find(
        (entry): entry is PromiseRejectedResult => entry.status === "rejected",
      );
      if (firstError) setError(errorMessage(firstError.reason));
    });
    return () => {
      cancelled = true;
    };
  }, []);

  const recentSessions = useMemo<Session[]>(
    () =>
      [...sessions]
        .filter((session) => !session.archivedAt)
        .sort(
          (left, right) =>
            Number(Boolean(right.pinnedAt)) - Number(Boolean(left.pinnedAt)) ||
            right.updatedAt - left.updatedAt,
        )
        .slice(0, 4),
    [sessions],
  );

  const activeMissions = useMemo(
    () =>
      missions
        .filter((mission) => ["running", "verifying", "pending"].includes(mission.status))
        .slice(0, 3),
    [missions],
  );
  const pendingScheduled = useMemo(
    () => scheduled.filter((entry) => entry.status === "pending").slice(0, 3),
    [scheduled],
  );
  const recentDocuments = useMemo(() => documents.slice(0, 3), [documents]);

  const dateFormatter = useMemo(
    () =>
      new Intl.DateTimeFormat(locale === "fr" ? "fr-FR" : "en-US", {
        dateStyle: "short",
        timeStyle: "short",
      }),
    [locale],
  );

  const spentToday = dailyBudget?.spentTodayUsd ?? costReport?.byDay.at(-1)?.totalUsd ?? null;

  return (
    <section className="home-dashboard" data-testid="home-dashboard" aria-label={t("home.title")}>
      <div className="home-dashboard-head">
        <h3>{t("home.title")}</h3>
        <div className="home-quick-actions">
          <button
            type="button"
            className="cta-button"
            onClick={() => {
              setView("missions");
              window.setTimeout(
                () => window.dispatchEvent(new Event("glm:open-mission-plan-preview")),
                60,
              );
            }}
            data-testid="home-new-mission"
          >
            <Workflow size={14} strokeWidth={1.7} />
            {t("home.action.mission")}
          </button>
          <button
            type="button"
            className="cta-button"
            onClick={() => setView("documents")}
            data-testid="home-add-document"
          >
            <Plus size={14} strokeWidth={1.7} />
            {t("home.action.document")}
          </button>
          <button
            type="button"
            className="cta-button"
            onClick={() => setCompareOpen(true)}
            data-testid="home-compare"
          >
            <GitCompareArrows size={14} strokeWidth={1.7} />
            {t("home.action.compare")}
          </button>
          <button
            type="button"
            className="cta-button"
            onClick={() => {
              void newChat();
              window.setTimeout(() => document.getElementById("composer-input")?.focus(), 40);
            }}
            data-testid="home-new-chat"
          >
            <MessageSquare size={14} strokeWidth={1.7} />
            {t("home.action.chat")}
          </button>
        </div>
      </div>
      {error && (
        <p className="settings-footnote" role="status">
          {error}
        </p>
      )}
      <div className="home-dashboard-grid">
        <article className="home-card">
          <header>
            <MessageSquare size={14} strokeWidth={1.6} />
            <h4>{t("home.recentSessions")}</h4>
          </header>
          {recentSessions.length === 0 ? (
            <p className="home-empty">{t("home.noSessions")}</p>
          ) : (
            <ul>
              {recentSessions.map((session) => (
                <li key={session.id}>
                  <button
                    type="button"
                    className="home-link"
                    onClick={() => {
                      void openSession(session.id);
                      setView("chat");
                    }}
                    data-testid={`home-session-${session.id}`}
                  >
                    <span>{session.title}</span>
                    <ArrowRight size={12} strokeWidth={1.7} />
                  </button>
                </li>
              ))}
            </ul>
          )}
        </article>

        <article className="home-card">
          <header>
            <CalendarClock size={14} strokeWidth={1.6} />
            <h4>{t("home.missions")}</h4>
          </header>
          {activeMissions.length === 0 && pendingScheduled.length === 0 ? (
            <p className="home-empty">{t("home.noMissions")}</p>
          ) : (
            <ul>
              {activeMissions.map((mission) => (
                <li key={mission.id}>
                  <button type="button" className="home-link" onClick={() => setView("missions")}>
                    <span className="home-item-main">
                      <strong>{mission.goal}</strong>
                      <small>{t("home.missionActive")}</small>
                    </span>
                    <ArrowRight size={12} strokeWidth={1.7} />
                  </button>
                </li>
              ))}
              {pendingScheduled.map((entry) => (
                <li key={entry.id}>
                  <button type="button" className="home-link" onClick={() => setView("missions")}>
                    <span className="home-item-main">
                      <strong>{entry.goal}</strong>
                      <small>
                        {t("home.missionScheduled", {
                          date: dateFormatter.format(new Date(entry.runAt)),
                        })}
                      </small>
                    </span>
                    <ArrowRight size={12} strokeWidth={1.7} />
                  </button>
                </li>
              ))}
            </ul>
          )}
        </article>

        <article className="home-card">
          <header>
            <FileText size={14} strokeWidth={1.6} />
            <h4>{t("home.documents")}</h4>
          </header>
          {recentDocuments.length === 0 ? (
            <p className="home-empty">{t("home.noDocuments")}</p>
          ) : (
            <ul>
              {recentDocuments.map((document) => (
                <li key={document.id}>
                  <button type="button" className="home-link" onClick={() => setView("documents")}>
                    <span className="home-item-main">
                      <strong>{document.name}</strong>
                      <small>{document.kind}</small>
                    </span>
                    <ArrowRight size={12} strokeWidth={1.7} />
                  </button>
                </li>
              ))}
            </ul>
          )}
        </article>

        <article className="home-card">
          <header>
            <Wallet size={14} strokeWidth={1.6} />
            <h4>{t("home.costs")}</h4>
          </header>
          <p className="home-cost-value" data-testid="home-cost">
            {spentToday != null ? `$${spentToday.toFixed(2)}` : t("home.costUnavailable")}
          </p>
          <p className="home-empty">
            {dailyBudget?.budgetUsd != null
              ? t("home.costBudget", {
                  spent: dailyBudget.spentTodayUsd.toFixed(2),
                  budget: dailyBudget.budgetUsd.toFixed(2),
                })
              : t("home.costHint")}
          </p>
          <button
            type="button"
            className="text-button"
            onClick={() => setView("costs")}
            data-testid="home-open-costs"
          >
            {t("home.openCosts")}
            <ArrowRight size={12} strokeWidth={1.7} />
          </button>
        </article>
      </div>
    </section>
  );
}
