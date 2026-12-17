import { useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  ChevronDown,
  ChevronUp,
  Columns2,
  FileDiff,
  RotateCcw,
  Rows3,
  ShieldAlert,
} from "lucide-react";
import {
  diffStats,
  filterSensitiveDiff,
  hunkPayload,
  parseUnifiedDiff,
  sideBySideRows,
  type DiffFile,
  type DiffHunk,
  type DiffLine,
} from "../lib/diff";
import { useAppStore } from "../store/app";
import type { StudioDiff } from "../store/studio";
import { translate, type MessageKey } from "../i18n";

export type HunkAction = "apply" | "revert";

export interface DiffViewerProps {
  diff: StudioDiff;
  busy: boolean;
  onHunk: (file: DiffFile, hunk: DiffHunk, action: HunkAction) => void;
}

type ViewMode = "unified" | "split";

function LineNumber({ value }: { value: number | null }) {
  return <span className="studio-diff-num">{value ?? ""}</span>;
}

function UnifiedLine({ line }: { line: DiffLine }) {
  const sign = line.type === "add" ? "+" : line.type === "del" ? "−" : " ";
  return (
    <div className={`studio-diff-line is-${line.type}`}>
      <LineNumber value={line.oldLine} />
      <LineNumber value={line.newLine} />
      <span className="studio-diff-sign" aria-hidden="true">
        {sign}
      </span>
      <span className="studio-diff-text">{line.text || " "}</span>
    </div>
  );
}

function SplitLine({
  left,
  right,
  kind,
}: {
  left: DiffLine | null;
  right: DiffLine | null;
  kind: string;
}) {
  return (
    <div className={`studio-diff-split-row is-${kind}`}>
      <span className="studio-diff-num">{left?.oldLine ?? ""}</span>
      <span
        className={`studio-diff-cell ${left ? `is-${left.type}` : "is-empty"}`}
      >
        {left?.text ?? ""}
      </span>
      <span className="studio-diff-num">{right?.newLine ?? ""}</span>
      <span
        className={`studio-diff-cell ${right ? `is-${right.type}` : "is-empty"}`}
      >
        {right?.text ?? ""}
      </span>
    </div>
  );
}

export function DiffViewer({ diff, busy, onHunk }: DiffViewerProps) {
  const locale = useAppStore((state) => state.locale);
  const [mode, setMode] = useState<ViewMode>("unified");
  const [active, setActive] = useState<string | null>(null);
  const hunkRefs = useRef<Record<string, HTMLDivElement | null>>({});

  const files = useMemo(
    () => parseUnifiedDiff(filterSensitiveDiff(diff.text)),
    [diff.text],
  );
  const stats = useMemo(() => diffStats(files), [files]);
  const hunks = useMemo(
    () => files.flatMap((file) => file.hunks.map((hunk) => ({ file, hunk }))),
    [files],
  );

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    // Repart du premier hunk quand un nouveau diff est ouvert.
    setActive(hunks[0]?.hunk.id ?? null);
  }, [diff.text, hunks]);

  function navigate(delta: number) {
    if (hunks.length === 0) return;
    const index = Math.max(
      0,
      hunks.findIndex((item) => item.hunk.id === active),
    );
    const next = Math.min(hunks.length - 1, Math.max(0, index + delta));
    const target = hunks[next];
    setActive(target.hunk.id);
    hunkRefs.current[target.hunk.id]?.scrollIntoView?.({
      block: "center",
      behavior: "smooth",
    });
  }

  const canEdit = !diff.readOnly && diff.source === "working";

  if (files.length === 0) {
    return (
      <div className="studio-diff">
        <div className="studio-empty">
          <FileDiff size={28} strokeWidth={1.3} />
          <p>{t("studio.diff.empty")}</p>
          <span className="studio-note">{t("studio.diff.emptyHint")}</span>
        </div>
      </div>
    );
  }

  return (
    <div className="studio-diff">
      <header className="studio-diff-head">
        <div className="studio-diff-title">
          <FileDiff size={16} strokeWidth={1.6} />
          <strong title={diff.title}>{diff.title}</strong>
          <span className="studio-diff-stats">
            {t("studio.diff.stats", {
              files: stats.files,
              additions: stats.additions,
              deletions: stats.deletions,
            })}
          </span>
          {!canEdit && (
            <span className="studio-readonly" title={t("studio.diff.readOnly")}>
              <ShieldAlert size={12} /> {t("studio.diff.readOnly")}
            </span>
          )}
        </div>
        <div className="studio-diff-tools">
          <div className="studio-segmented" role="group">
            <button
              type="button"
              className={mode === "unified" ? "is-active" : ""}
              onClick={() => setMode("unified")}
              title={t("studio.diff.unified")}
              aria-pressed={mode === "unified"}
            >
              <Rows3 size={14} /> {t("studio.diff.unified")}
            </button>
            <button
              type="button"
              className={mode === "split" ? "is-active" : ""}
              onClick={() => setMode("split")}
              title={t("studio.diff.split")}
              aria-pressed={mode === "split"}
            >
              <Columns2 size={14} /> {t("studio.diff.split")}
            </button>
          </div>
          <div className="studio-diff-nav">
            <button
              type="button"
              className="icon-button"
              onClick={() => navigate(-1)}
              disabled={hunks.length === 0}
              title={t("studio.diff.prev")}
              aria-label={t("studio.diff.prev")}
            >
              <ChevronUp size={15} />
            </button>
            <span className="studio-diff-counter">
              {hunks.length === 0
                ? "0 / 0"
                : `${Math.max(
                    1,
                    hunks.findIndex((item) => item.hunk.id === active) + 1,
                  )} / ${hunks.length}`}
            </span>
            <button
              type="button"
              className="icon-button"
              onClick={() => navigate(1)}
              disabled={hunks.length === 0}
              title={t("studio.diff.next")}
              aria-label={t("studio.diff.next")}
            >
              <ChevronDown size={15} />
            </button>
          </div>
        </div>
      </header>

      <div className="studio-diff-scroll">
        {files.map((file) => (
          <section className="studio-diff-file" key={`${file.path}:${file.hunks.length}`}>
            <header className="studio-diff-file-head">
              <span className="studio-diff-file-path">{file.path}</span>
              <span className="studio-diff-file-stats">
                <span className="is-add">+{file.additions}</span>{" "}
                <span className="is-del">−{file.deletions}</span>
              </span>
            </header>

            {file.binary && (
              <p className="studio-note">{t("studio.diff.binary")}</p>
            )}

            {file.hunks.map((hunk) => (
              <div
                key={hunk.id}
                ref={(element) => {
                  hunkRefs.current[hunk.id] = element;
                }}
                className={`studio-hunk ${active === hunk.id ? "is-active" : ""}`}
              >
                <div className="studio-hunk-head">
                  <code>{hunk.header}</code>
                  {hunk.section && (
                    <span className="studio-hunk-section">{hunk.section}</span>
                  )}
                  <span className="studio-hunk-stats">
                    <span className="is-add">+{hunk.additions}</span>{" "}
                    <span className="is-del">−{hunk.deletions}</span>
                  </span>
                  {canEdit && (
                    <span className="studio-hunk-actions">
                      <button
                        type="button"
                        className="cta-button cta-primary"
                        disabled={busy}
                        onClick={() => onHunk(file, hunk, "apply")}
                        title={t("studio.diff.applyHint")}
                      >
                        <Check size={13} /> {t("studio.diff.apply")}
                      </button>
                      <button
                        type="button"
                        className="cta-button"
                        disabled={busy}
                        onClick={() => onHunk(file, hunk, "revert")}
                        title={t("studio.diff.rejectHint")}
                      >
                        <RotateCcw size={13} /> {t("studio.diff.reject")}
                      </button>
                    </span>
                  )}
                </div>

                {mode === "unified" ? (
                  <div className="studio-diff-lines">
                    {hunk.lines.map((line, index) => (
                      <UnifiedLine
                        key={`${hunk.id}:${index}`}
                        line={line}
                      />
                    ))}
                  </div>
                ) : (
                  <div className="studio-diff-split">
                    <div className="studio-diff-split-head">
                      <span />
                      <span>{t("studio.diff.before")}</span>
                      <span />
                      <span>{t("studio.diff.after")}</span>
                    </div>
                    {sideBySideRows(hunk).map((row, index) => (
                      <SplitLine
                        key={`${hunk.id}:${index}`}
                        left={row.left}
                        right={row.right}
                        kind={row.kind}
                      />
                    ))}
                  </div>
                )}
              </div>
            ))}
          </section>
        ))}
      </div>
    </div>
  );
}

/** Construit la requête approuvée pour le backend (exporté pour les tests). */
export function buildHunkRequest(
  file: DiffFile,
  hunk: DiffHunk,
  action: HunkAction,
) {
  return hunkPayload(file, hunk, action, true);
}
