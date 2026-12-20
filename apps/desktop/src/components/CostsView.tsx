import "../styles/costs.css";
import { useEffect, useMemo, useRef } from "react";
import type { MessageKey } from "../i18n";
import { RefreshCw } from "lucide-react";
import { useAppStore } from "../store/app";
import { useCostStore } from "../store/costs";
import { translate } from "../i18n";

function formatUsd(value: number): string {
  if (value === 0) return "$0.00";
  if (Math.abs(value) < 0.01) return `$${value.toFixed(4)}`;
  return `$${value.toFixed(2)}`;
}

export function CostsView() {
  const locale = useAppStore((state) => state.locale);
  const theme = useAppStore((state) => state.theme);
  const report = useCostStore((state) => state.report);
  const dailyBudget = useCostStore((state) => state.dailyBudget);
  const loading = useCostStore((state) => state.loading);
  const error = useCostStore((state) => state.error);
  const refresh = useCostStore((state) => state.refresh);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    let chart: { destroy: () => void } | null = null;
    let cancelled = false;
    if (!report || report.byDay.length === 0) return;
    import("chart.js/auto")
      .then((module) => {
        if (cancelled || !canvasRef.current) return;
        const Chart = module.default;
        const styles = getComputedStyle(document.documentElement);
        const text = styles.getPropertyValue("--text-2").trim() || "#9aa7b4";
        const grid = theme === "light" ? "rgba(15,23,42,.1)" : "rgba(255,255,255,.09)";
        chart = new Chart(canvasRef.current, {
          type: "bar",
          data: {
            labels: report.byDay.map((day) => day.date.slice(5)),
            datasets: [
              {
                label: t("costs.chart.chat"),
                data: report.byDay.map((day) => day.chatUsd),
                backgroundColor: "#7c6bff",
              },
              {
                label: t("costs.chart.fleet"),
                data: report.byDay.map((day) => day.fleetUsd),
                backgroundColor: "#34d3c8",
              },
              {
                label: t("costs.chart.subagents"),
                data: report.byDay.map((day) => day.subagentsUsd),
                backgroundColor: "#f59e0b",
              },
              {
                label: t("costs.chart.orchestration"),
                data: report.byDay.map((day) => day.orchestrationUsd),
                backgroundColor: "#ef4444",
              },
            ],
          },
          options: {
            responsive: true,
            maintainAspectRatio: false,
            scales: {
              x: { stacked: true, ticks: { color: text }, grid: { color: grid } },
              y: {
                stacked: true,
                beginAtZero: true,
                ticks: { color: text },
                grid: { color: grid },
              },
            },
            plugins: { legend: { labels: { color: text } } },
          },
        }) as unknown as { destroy: () => void };
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      chart?.destroy();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [report, theme, locale]);

  const budgetEntries = useMemo(
    () => (report?.monthByProvider ?? []).filter((entry) => entry.budgetUsd != null),
    [report],
  );

  return (
    <div className="costs-view">
      <header className="costs-head">
        <div>
          <h2>{t("costs.title")}</h2>
          <p>{t("costs.subtitle")}</p>
        </div>
        <button
          type="button"
          className="cta-button"
          disabled={loading}
          onClick={() => void refresh()}
        >
          <RefreshCw size={14} strokeWidth={1.6} />
          {t("costs.refresh")}
        </button>
      </header>

      {error && (
        <p className="costs-error" role="alert">
          {error}
        </p>
      )}
      {loading && !report && <p className="costs-footnote">{t("costs.loading")}</p>}
      {!loading && !report && !error && <p className="costs-footnote">{t("costs.empty")}</p>}

      {report && (
        <>
          <div className="costs-cards">
            <article className="costs-card is-primary">
              <span>{t("costs.total30")}</span>
              <strong>{formatUsd(report.total30dUsd)}</strong>
            </article>
            <article className="costs-card">
              <span>{t("costs.chat")}</span>
              <strong>{formatUsd(report.totals.chatUsd)}</strong>
            </article>
            <article className="costs-card">
              <span>{t("costs.fleet")}</span>
              <strong>{formatUsd(report.totals.fleetUsd)}</strong>
            </article>
            <article className="costs-card">
              <span>{t("costs.subagents")}</span>
              <strong>{formatUsd(report.totals.subagentsUsd)}</strong>
            </article>
            <article className="costs-card">
              <span>{t("costs.orchestration")}</span>
              <strong>{formatUsd(report.totals.orchestrationUsd)}</strong>
            </article>
            <article className="costs-card">
              <span>{t("costs.monthTotal")}</span>
              <strong>{formatUsd(report.monthTotalUsd)}</strong>
            </article>
          </div>

          <section className="costs-panel">
            <h3>{t("costs.chart.title")}</h3>
            <div className="costs-chart">
              <canvas ref={canvasRef} aria-label={t("costs.chart.title")} />
            </div>
          </section>

          <section className="costs-panel">
            <h3>{t("costs.table.title")}</h3>
            {report.byProvider.length === 0 ? (
              <p className="costs-footnote">{t("costs.empty")}</p>
            ) : (
              <div className="costs-table-wrap">
                <table className="costs-table">
                  <thead>
                    <tr>
                      <th>{t("costs.table.provider")}</th>
                      <th>{t("costs.table.model")}</th>
                      <th>{t("costs.chat")}</th>
                      <th>{t("costs.fleet")}</th>
                      <th>{t("costs.subagents")}</th>
                      <th>{t("costs.orchestration")}</th>
                      <th>{t("costs.table.total")}</th>
                      <th>{t("costs.table.tokens")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {report.byProvider.map((row) => (
                      <tr key={`${row.providerId}-${row.model}`}>
                        <td>{row.providerName}</td>
                        <td className="costs-mono">{row.model}</td>
                        <td>{formatUsd(row.chatUsd)}</td>
                        <td>{formatUsd(row.fleetUsd)}</td>
                        <td>{formatUsd(row.subagentsUsd)}</td>
                        <td>{formatUsd(row.orchestrationUsd)}</td>
                        <td>
                          <strong>{formatUsd(row.totalUsd)}</strong>
                        </td>
                        <td className="costs-mono">
                          {row.tokensIn.toLocaleString(locale)} →{" "}
                          {row.tokensOut.toLocaleString(locale)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>

          <section className="costs-panel">
            <h3>{t("costs.daily.title")}</h3>
            {dailyBudget?.enabled ? (
              <ul className="costs-budgets">
                <li className={`is-${dailyBudget.level}`}>
                  <span className="costs-budget-name">{t("costs.daily.today")}</span>
                  <span className="costs-budget-bar" aria-hidden="true">
                    <span
                      style={{
                        width: `${Math.min(
                          100,
                          Math.round(
                            (dailyBudget.budgetUsd ?? 0) <= 0 ? 100 : dailyBudget.ratio * 100,
                          ),
                        )}%`,
                      }}
                    />
                  </span>
                  <span className="costs-mono">
                    {formatUsd(dailyBudget.spentTodayUsd)} / {formatUsd(dailyBudget.budgetUsd ?? 0)}{" "}
                    ({Math.round((dailyBudget.budgetUsd ?? 0) <= 0 ? 100 : dailyBudget.ratio * 100)}{" "}
                    %)
                  </span>
                </li>
              </ul>
            ) : (
              <p className="costs-footnote">{t("costs.daily.disabled")}</p>
            )}
          </section>

          <section className="costs-panel">
            <h3>{t("costs.budgets.title")}</h3>
            {budgetEntries.length === 0 ? (
              <p className="costs-footnote">{t("costs.budgets.none")}</p>
            ) : (
              <ul className="costs-budgets">
                {budgetEntries.map((entry) => (
                  <li key={entry.providerId} className={`is-${entry.level}`}>
                    <span className="costs-budget-name">{entry.providerName}</span>
                    <span className="costs-budget-bar" aria-hidden="true">
                      <span style={{ width: `${Math.min(100, Math.round(entry.ratio * 100))}%` }} />
                    </span>
                    <span className="costs-mono">
                      {formatUsd(entry.spentUsd)} / {formatUsd(entry.budgetUsd ?? 0)} (
                      {Math.round(entry.ratio * 100)} %)
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </>
      )}
    </div>
  );
}
