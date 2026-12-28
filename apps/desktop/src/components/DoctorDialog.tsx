import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { Check, Copy, Download, RefreshCw, RotateCcw, Stethoscope, X } from "lucide-react";
import type { CacheStatsView, DataDoctorReport, PerfReport, SupportReport } from "@glm/shared";
import { useAppStore } from "../store/app";
import { useChatStore } from "../store/chat";
import { translate, type MessageKey } from "../i18n";
import { dataDoctor } from "../lib/backup";
import { errorMessage } from "../lib/tauri";
import { DotAvatar } from "./DotAvatar";
import { trapFocus } from "../lib/focusTrap";

function formatBytes(value: number): string {
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(1)} Mo`;
  if (value >= 1_000) return `${Math.round(value / 1_000)} ko`;
  return `${value} o`;
}

function formatMs(value: number | null | undefined): string {
  if (value == null) return "—";
  if (value >= 1_000) return `${(value / 1_000).toFixed(2)} s`;
  return `${Math.round(value)} ms`;
}

function formatRate(hits: number, misses: number): string {
  const total = hits + misses;
  if (total === 0) return "—";
  return `${Math.round((hits / total) * 100)} % (${hits}/${total})`;
}

function formatDeltaMs(before: number, after: number): string {
  const delta = Math.round(after - before);
  const sign = delta > 0 ? "+" : "";
  return `${sign}${delta} ms`;
}

function formatDeltaCount(before: number, after: number): string {
  const delta = Math.round(after - before);
  const sign = delta > 0 ? "+" : "";
  if (before === 0) return `${sign}${delta}`;
  const percent = Math.round((delta / before) * 100);
  return `${sign}${delta} (${percent > 0 ? "+" : ""}${percent} %)`;
}

export function DoctorDialog() {
  const open = useAppStore((state) => state.doctorOpen);
  const setOpen = useAppStore((state) => state.setDoctorOpen);
  const appInfo = useAppStore((state) => state.appInfo);
  const locale = useAppStore((state) => state.locale);
  const replayLastTurn = useChatStore((state) => state.replayLastTurn);
  const canReplay = useChatStore(
    (state) =>
      state.status !== "streaming" && state.messages.some((message) => message.role === "user"),
  );
  const t = (key: Parameters<typeof translate>[1], vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  const closeRef = useRef<HTMLButtonElement>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const previousFocus = useRef<HTMLElement | null>(null);
  const [data, setData] = useState<DataDoctorReport | null>(null);
  const [support, setSupport] = useState<SupportReport | null>(null);
  const [perfReport, setPerfReport] = useState<PerfReport | null>(null);
  const [supportError, setSupportError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(async () => {
    setLoading(true);
    setSupportError(null);
    const [doctorResult, supportResult, perfResult] = await Promise.allSettled([
      dataDoctor(),
      invoke<SupportReport>("support_report"),
      invoke<PerfReport | null>("perf_report"),
    ]);
    if (doctorResult.status === "fulfilled") setData(doctorResult.value);
    if (supportResult.status === "fulfilled") {
      setSupport(supportResult.value);
      setSupportError(null);
    } else {
      setSupportError(errorMessage(supportResult.reason));
    }
    setPerfReport(perfResult.status === "fulfilled" ? (perfResult.value ?? null) : null);
    setLoading(false);
  }, []);

  useEffect(() => {
    if (!open) return;
    previousFocus.current = document.activeElement as HTMLElement | null;
    closeRef.current?.focus();
    let cancelled = false;
    setData(null);
    setSupport(null);
    setPerfReport(null);
    setSupportError(null);
    setNotice(null);
    setLoading(true);
    void Promise.allSettled([
      dataDoctor(),
      invoke<SupportReport>("support_report"),
      invoke<PerfReport | null>("perf_report"),
    ]).then(([doctorResult, supportResult, perfResult]) => {
      if (cancelled) return;
      if (doctorResult.status === "fulfilled") setData(doctorResult.value);
      if (supportResult.status === "fulfilled") {
        setSupport(supportResult.value);
      } else {
        setSupportError(errorMessage(supportResult.reason));
      }
      setPerfReport(perfResult.status === "fulfilled" ? (perfResult.value ?? null) : null);
      setLoading(false);
    });
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => {
      cancelled = true;
      window.removeEventListener("keydown", onKey);
      const previous = previousFocus.current;
      if (previous?.isConnected) previous.focus();
    };
  }, [open, setOpen]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(null), 3500);
    return () => window.clearTimeout(timer);
  }, [notice]);

  async function copyReport() {
    if (!support) return;
    try {
      await navigator.clipboard.writeText(support.markdown);
      setNotice(t("doctor.report.copied"));
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  async function exportReport() {
    if (!support) return;
    try {
      const date = new Date().toISOString().slice(0, 10);
      const target = await save({
        defaultPath: `glm-desktop-support-${date}.md`,
        filters: [{ name: "Markdown", extensions: ["md"] }],
      });
      if (!target) return;
      await invoke("save_text_file", { path: target, content: support.markdown });
      setNotice(t("doctor.report.exported", { path: target }));
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  async function copyPerfJson() {
    try {
      const json = await invoke<string>("perf_export", { format: "json" });
      await navigator.clipboard.writeText(json);
      setNotice(t("doctor.performance.copied"));
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  async function exportPerfCsv() {
    try {
      const csv = await invoke<string>("perf_export", { format: "csv" });
      const date = new Date().toISOString().slice(0, 10);
      const target = await save({
        defaultPath: `glm-desktop-perf-${date}.csv`,
        filters: [{ name: "CSV", extensions: ["csv"] }],
      });
      if (!target) return;
      await invoke("save_text_file", { path: target, content: csv });
      setNotice(t("doctor.performance.exported", { path: target }));
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  async function reindexDocuments() {
    if (busy) return;
    setBusy(true);
    setNotice(t("doctor.repair.reindexing"));
    try {
      const report = await invoke<{ documents: unknown[]; failed: string[] }>("documents_reindex", {
        documentId: null,
        documentIds: null,
      });
      setNotice(
        t("doctor.repair.reindexed", {
          count: report.documents.length,
          failed: report.failed.length,
        }),
      );
      await refresh();
    } catch (error) {
      setNotice(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  const checkLabel = (id: string, fallback: string): string => {
    const key = `doctor.check.${id}` as MessageKey;
    const translated = t(key);
    return translated === key ? fallback : translated;
  };

  if (!open) return null;

  const rows: Array<[string, string]> = appInfo
    ? [
        [t("doctor.version"), appInfo.version],
        [t("doctor.tauri"), appInfo.tauriVersion],
        [t("doctor.dataDir"), appInfo.dataDir],
        [t("doctor.platform"), appInfo.platform],
        [t("doctor.arch"), appInfo.arch],
        [t("doctor.mode"), appInfo.debug ? t("doctor.debug") : t("doctor.release")],
      ]
    : [];

  const dataRows: Array<[string, string]> = data
    ? [
        [
          t("doctor.data.integrity"),
          data.integrityOk ? t("doctor.data.ok") : t("doctor.data.corrupted"),
        ],
        [t("doctor.data.size"), formatBytes(data.databaseBytes)],
        [t("doctor.data.schema"), `v${data.schemaVersion}`],
        [t("doctor.data.sessions"), String(data.counts.sessions)],
        [t("doctor.data.messages"), String(data.counts.messages)],
        [
          t("doctor.data.lastBackup"),
          data.lastBackup ? `${data.lastBackup.name} · ${formatBytes(data.lastBackup.bytes)}` : "—",
        ],
        [
          t("doctor.data.bundle"),
          data.lastBundleIntegrity === null
            ? "—"
            : data.lastBundleIntegrity
              ? t("doctor.data.ok")
              : t("doctor.data.corrupted"),
        ],
        [
          t("doctor.data.encryption"),
          data.lastBundleEncrypted == null
            ? "—"
            : data.lastBundleEncrypted
              ? t("doctor.data.encryptedAge")
              : t("doctor.data.unencrypted"),
        ],
        [t("doctor.data.backups"), t("doctor.data.backupsCount", { count: data.backups.length })],
      ]
    : [];

  const perf = perfReport?.lastTurn ?? null;
  const perfHistory = perfReport?.history ?? [];
  const cacheStats: CacheStatsView | null = perfReport?.cacheStats ?? null;
  const perfRows: Array<[string, string]> = perf
    ? [
        [t("doctor.performance.total"), formatMs(perf.totalMs)],
        [t("doctor.performance.prep"), formatMs(perf.prepMs)],
        [t("doctor.performance.keyring"), formatMs(perf.keyringMs)],
        [t("doctor.performance.approval"), formatMs(perf.approvalMs)],
        [t("doctor.performance.firstToken"), formatMs(perf.firstTokenMs)],
        [t("doctor.performance.llm"), formatMs(perf.llmMs)],
        [t("doctor.performance.tools"), formatMs(perf.toolsMs)],
        [t("doctor.performance.context"), String(perf.contextTokens)],
        [t("doctor.performance.promptTokens"), String(perf.promptTokens ?? "—")],
        [
          t("doctor.performance.cached"),
          `${perf.cachedTokens ?? 0}${perf.cacheCreationTokens ? ` (+${perf.cacheCreationTokens} ${t("doctor.performance.cacheCreation")})` : ""}`,
        ],
        [
          t("doctor.performance.providerCacheRate"),
          perf.cacheRate != null ? `${Math.round(perf.cacheRate * 100)} %` : "—",
        ],
        [t("doctor.performance.calls"), String(perf.llmCalls)],
        [t("doctor.performance.iterations"), String(perf.iterations)],
      ]
    : [];
  const cacheRows: Array<[string, string]> = cacheStats
    ? [
        [
          t("doctor.performance.cacheHitRate"),
          `${Math.round(cacheStats.hitRate * 100)} % (${cacheStats.totalHits}/${cacheStats.totalHits + cacheStats.totalMisses})`,
        ],
        [
          t("doctor.performance.cacheProvider"),
          formatRate(cacheStats.providerHits, cacheStats.providerMisses),
        ],
        [
          t("doctor.performance.cachePrompt"),
          formatRate(cacheStats.promptHits, cacheStats.promptMisses),
        ],
        [
          t("doctor.performance.cacheToolRegistry"),
          formatRate(cacheStats.toolRegistryHits, cacheStats.toolRegistryMisses),
        ],
        [
          t("doctor.performance.cacheToolResult"),
          formatRate(cacheStats.toolResultHits, cacheStats.toolResultMisses),
        ],
        [
          t("doctor.performance.cacheSummary"),
          formatRate(cacheStats.summaryHits, cacheStats.summaryMisses),
        ],
        [
          t("doctor.performance.cacheQuery"),
          formatRate(cacheStats.queryCacheHits, cacheStats.queryCacheMisses),
        ],
      ]
    : [];
  const historyRows = perfHistory.slice(-6).reverse();
  const compareA = perfHistory.length >= 2 ? perfHistory[perfHistory.length - 2] : null;
  const compareB = perfHistory.length >= 2 ? perfHistory[perfHistory.length - 1] : null;
  const deltaTone = (before: number, after: number, lowerIsBetter = true): string => {
    if (after === before) return "";
    const worse = lowerIsBetter ? after > before : after < before;
    return worse ? "is-regression" : "is-improvement";
  };
  const compareRows: Array<[string, string, string, string, string]> =
    compareA && compareB
      ? [
          [
            t("doctor.performance.total"),
            formatMs(compareA.totalMs),
            formatMs(compareB.totalMs),
            formatDeltaMs(compareA.totalMs, compareB.totalMs),
            deltaTone(compareA.totalMs, compareB.totalMs),
          ],
          [
            t("doctor.performance.firstToken"),
            formatMs(compareA.firstTokenMs),
            formatMs(compareB.firstTokenMs),
            compareA.firstTokenMs != null && compareB.firstTokenMs != null
              ? formatDeltaMs(compareA.firstTokenMs, compareB.firstTokenMs)
              : "—",
            compareA.firstTokenMs != null && compareB.firstTokenMs != null
              ? deltaTone(compareA.firstTokenMs, compareB.firstTokenMs)
              : "",
          ],
          [
            t("doctor.performance.llm"),
            formatMs(compareA.llmMs),
            formatMs(compareB.llmMs),
            formatDeltaMs(compareA.llmMs, compareB.llmMs),
            deltaTone(compareA.llmMs, compareB.llmMs),
          ],
          [
            t("doctor.performance.tools"),
            formatMs(compareA.toolsMs),
            formatMs(compareB.toolsMs),
            formatDeltaMs(compareA.toolsMs, compareB.toolsMs),
            deltaTone(compareA.toolsMs, compareB.toolsMs),
          ],
          [
            t("doctor.performance.cached"),
            String(compareA.cachedTokens ?? 0),
            String(compareB.cachedTokens ?? 0),
            formatDeltaCount(compareA.cachedTokens ?? 0, compareB.cachedTokens ?? 0),
            deltaTone(compareA.cachedTokens ?? 0, compareB.cachedTokens ?? 0, false),
          ],
        ]
      : [];

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onClick={(event) => {
        if (event.target === event.currentTarget) {
          setOpen(false);
        }
      }}
    >
      <div
        ref={dialogRef}
        onKeyDownCapture={(event) => trapFocus(event, dialogRef.current)}
        className="modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="doctor-title"
      >
        <header className="modal-header">
          <div className="modal-title">
            <span className="modal-icon">
              <Stethoscope size={18} strokeWidth={1.5} />
            </span>
            <h2 id="doctor-title">{t("doctor.title")}</h2>
          </div>
          <button
            ref={closeRef}
            type="button"
            className="icon-button"
            onClick={() => setOpen(false)}
            title={t("doctor.close")}
            aria-label={t("doctor.close")}
          >
            <X size={17} strokeWidth={1.5} />
          </button>
        </header>

        <div className="modal-body">
          <div className="doctor-hero">
            <DotAvatar seed="glm" size={56} state="happy" name="GLM" />
            <p>{t("doctor.note")}</p>
          </div>

          <div className="doctor-actions" data-testid="doctor-actions">
            <button
              type="button"
              className="cta-button cta-ghost"
              onClick={() => void refresh()}
              disabled={loading || busy}
            >
              <RefreshCw
                size={14}
                strokeWidth={1.7}
                className={loading ? "is-spinning" : undefined}
              />
              {t("doctor.refresh")}
            </button>
            <button
              type="button"
              className="cta-button cta-ghost"
              onClick={() => void copyReport()}
              disabled={!support}
            >
              <Copy size={14} strokeWidth={1.7} />
              {t("doctor.report.copy")}
            </button>
            <button
              type="button"
              className="cta-button cta-ghost"
              onClick={() => void exportReport()}
              disabled={!support}
            >
              <Download size={14} strokeWidth={1.7} />
              {t("doctor.report.export")}
            </button>
            <button
              type="button"
              className="cta-button cta-ghost"
              onClick={() => void reindexDocuments()}
              disabled={busy}
            >
              <Check size={14} strokeWidth={1.7} />
              {t("doctor.repair.reindex")}
            </button>
          </div>
          {notice && (
            <p className="doctor-notice" role="status">
              {notice}
            </p>
          )}

          {appInfo ? (
            <dl className="doctor-grid">
              {rows.map(([label, value]) => (
                <div className="doctor-row" key={label}>
                  <dt>{label}</dt>
                  <dd title={value}>{value}</dd>
                </div>
              ))}
            </dl>
          ) : (
            <p className="doctor-loading">{t("doctor.loading")}</p>
          )}

          <div className="doctor-section-head">
            <h3 className="doctor-section-title">{t("doctor.performance.title")}</h3>
            <div className="doctor-perf-actions">
              <button
                type="button"
                className="cta-button cta-ghost"
                onClick={() => {
                  setOpen(false);
                  void replayLastTurn();
                }}
                disabled={!perf || !canReplay}
                title={t("doctor.performance.compareHint")}
              >
                <RotateCcw size={13} strokeWidth={1.7} />
                {t("doctor.performance.replayAb")}
              </button>
              <button
                type="button"
                className="cta-button cta-ghost"
                onClick={() => void copyPerfJson()}
                disabled={!perfReport}
              >
                <Copy size={13} strokeWidth={1.7} />
                {t("doctor.performance.copyJson")}
              </button>
              <button
                type="button"
                className="cta-button cta-ghost"
                onClick={() => void exportPerfCsv()}
                disabled={!perfReport}
              >
                <Download size={13} strokeWidth={1.7} />
                {t("doctor.performance.exportCsv")}
              </button>
            </div>
          </div>
          {perf ? (
            <dl className="doctor-grid doctor-performance" data-testid="doctor-performance">
              {perfRows.map(([label, value]) => (
                <div className="doctor-row" key={label}>
                  <dt>{label}</dt>
                  <dd title={value}>{value}</dd>
                </div>
              ))}
            </dl>
          ) : (
            <p className="doctor-loading">{t("doctor.performance.none")}</p>
          )}

          {cacheStats && (
            <>
              <h4 className="doctor-subtitle">{t("doctor.performance.cacheTitle")}</h4>
              <dl className="doctor-grid" data-testid="doctor-perf-cache">
                {cacheRows.map(([label, value]) => (
                  <div className="doctor-row" key={label}>
                    <dt>{label}</dt>
                    <dd title={value}>{value}</dd>
                  </div>
                ))}
              </dl>
            </>
          )}

          {compareRows.length > 0 && (
            <>
              <h4 className="doctor-subtitle">{t("doctor.performance.compareTitle")}</h4>
              <p className="doctor-perf-hint">{t("doctor.performance.compareHint")}</p>
              <table className="doctor-perf-table" data-testid="doctor-perf-compare">
                <thead>
                  <tr>
                    <th />
                    <th>{t("doctor.performance.compareA")}</th>
                    <th>{t("doctor.performance.compareB")}</th>
                    <th>{t("doctor.performance.compareDelta")}</th>
                  </tr>
                </thead>
                <tbody>
                  {compareRows.map(([label, a, b, delta, tone]) => (
                    <tr key={label}>
                      <th scope="row">{label}</th>
                      <td>{a}</td>
                      <td>{b}</td>
                      <td className={tone}>{delta}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </>
          )}

          {historyRows.length > 0 && (
            <>
              <h4 className="doctor-subtitle">{t("doctor.performance.historyTitle")}</h4>
              <table className="doctor-perf-table" data-testid="doctor-perf-history">
                <thead>
                  <tr>
                    <th>{t("doctor.performance.historyTime")}</th>
                    <th>{t("doctor.performance.historyModel")}</th>
                    <th>{t("doctor.performance.historyTotal")}</th>
                    <th>{t("doctor.performance.historyFirstToken")}</th>
                    <th>{t("doctor.performance.historyCached")}</th>
                  </tr>
                </thead>
                <tbody>
                  {historyRows.map((turn, index) => (
                    <tr key={`${turn.at ?? "turn"}-${index}`}>
                      <td>
                        {turn.at
                          ? new Date(turn.at).toLocaleTimeString(
                              locale === "fr" ? "fr-FR" : "en-US",
                            )
                          : "—"}
                      </td>
                      <td title={turn.model ?? ""}>{turn.model ?? "—"}</td>
                      <td>{formatMs(turn.totalMs)}</td>
                      <td>{formatMs(turn.firstTokenMs)}</td>
                      <td>{turn.cachedTokens ?? 0}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </>
          )}

          <h3 className="doctor-section-title">{t("doctor.checks.title")}</h3>
          {support ? (
            <dl className="doctor-grid doctor-checks" data-testid="doctor-checks">
              {support.checks.map((entry) => (
                <div className={`doctor-row is-${entry.status}`} key={entry.id}>
                  <dt>{checkLabel(entry.id, entry.label)}</dt>
                  <dd title={entry.detail}>
                    <span className={`doctor-status is-${entry.status}`}>
                      {t(`doctor.status.${entry.status}` as MessageKey)}
                    </span>{" "}
                    {entry.detail}
                  </dd>
                </div>
              ))}
            </dl>
          ) : supportError ? (
            <p className="doctor-error" role="alert">
              {supportError}
            </p>
          ) : (
            <p className="doctor-loading">{t("doctor.loading")}</p>
          )}

          <h3 className="doctor-section-title">{t("doctor.data.title")}</h3>
          {data ? (
            <dl className="doctor-grid" data-testid="doctor-data">
              {dataRows.map(([label, value]) => (
                <div className="doctor-row" key={label}>
                  <dt>{label}</dt>
                  <dd title={value}>{value}</dd>
                </div>
              ))}
            </dl>
          ) : (
            <p className="doctor-loading">{t("doctor.loading")}</p>
          )}
        </div>
      </div>
    </div>
  );
}
