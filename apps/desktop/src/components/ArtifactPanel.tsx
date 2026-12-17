import "../styles/artifacts.css";
import { useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { Boxes, Check, Copy, Download } from "lucide-react";
import { useAppStore } from "../store/app";
import { errorMessage } from "../lib/tauri";
import { artifactMarkdown, buildArtifactDocument } from "../lib/artifacts";
import { translate, type MessageKey } from "../i18n";
import { MermaidBlock } from "./MermaidBlock";
import { ChartArtifact } from "./ChartArtifact";

function slugify(value: string): string {
  return (
    value
      .toLowerCase()
      .replace(/[^a-z0-9àâçéèêëîïôûùüÿñæœ]+/gi, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 60) || "artifact"
  );
}

export function ArtifactPanel() {
  const artifact = useAppStore((state) => state.artifact);
  const theme = useAppStore((state) => state.theme);
  const locale = useAppStore((state) => state.locale);
  const [copied, setCopied] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  if (!artifact) {
    return (
      <div className="panel-empty">
        <span className="panel-empty-icon" aria-hidden="true">
          <Boxes size={26} />
        </span>
        <p>{t("artifact.empty")}</p>
      </div>
    );
  }

  const document = buildArtifactDocument(artifact, theme);

  async function copy() {
    if (!artifact) return;
    try {
      await navigator.clipboard.writeText(artifact.code);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      setCopied(false);
    }
  }

  async function exportPng() {
    if (!artifact) return;
    try {
      const path = await save({
        title: t("artifact.export"),
        defaultPath: `${slugify(artifact.title)}.png`,
        filters: [{ name: "PNG", extensions: ["png"] }],
      });
      if (!path) return;
      const written = await invoke<string>("export_artifact_png", {
        html: document,
        path,
      });
      setNotice(
        t("artifact.exported", {
          path: written.split("/").pop() ?? written,
        }),
      );
      window.setTimeout(() => setNotice(null), 4000);
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  async function exportAs(format: "html" | "md") {
    if (!artifact) return;
    try {
      const path = await save({
        title: t("artifact.export"),
        defaultPath: `${slugify(artifact.title)}.${format}`,
        filters: [
          {
            name: format === "html" ? "HTML" : "Markdown",
            extensions: [format],
          },
        ],
      });
      if (!path) return;
      const content = format === "html" ? document : artifactMarkdown(artifact);
      const written = await invoke<string>("save_text_file", { path, content });
      setNotice(
        t("artifact.exported", {
          path: written.split("/").pop() ?? written,
        }),
      );
      window.setTimeout(() => setNotice(null), 4000);
    } catch (error) {
      setNotice(errorMessage(error));
    }
  }

  return (
    <div className="artifact-view">
      <header className="artifact-toolbar">
        <div className="artifact-heading">
          <strong>{artifact.title}</strong>
          <span className="artifact-language">{artifact.language}</span>
        </div>
        <div className="artifact-actions">
          <button
            type="button"
            className="icon-button"
            onClick={() => void copy()}
            title={t("artifact.copy")}
            aria-label={t("artifact.copy")}
          >
            {copied ? <Check size={15} /> : <Copy size={15} />}
          </button>
          <button
            type="button"
            className="text-button"
            onClick={() => void exportAs("html")}
            title={t("artifact.exportHtml")}
          >
            <Download size={13} /> HTML
          </button>
          <button
            type="button"
            className="text-button"
            onClick={() => void exportPng()}
            title={t("artifact.exportPng")}
          >
            <Download size={13} /> PNG
          </button>
          <button
            type="button"
            className="text-button"
            onClick={() => void exportAs("md")}
            title={t("artifact.exportMd")}
          >
            <Download size={13} /> MD
          </button>
        </div>
      </header>

      <div className="artifact-body">
        {artifact.language === "mermaid" ? (
          <div className="artifact-mermaid">
            <MermaidBlock code={artifact.code} />
          </div>
        ) : artifact.language === "chart" ? (
          <ChartArtifact code={artifact.code} />
        ) : (
          <iframe
            className="artifact-frame"
            sandbox="allow-scripts"
            srcDoc={document}
            title={artifact.title}
          />
        )}
      </div>

      {notice && (
        <div className="artifact-toast" role="status">
          {notice}
        </div>
      )}
    </div>
  );
}
