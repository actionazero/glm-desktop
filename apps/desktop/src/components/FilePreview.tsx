import { FileWarning, ImageOff, Info } from "lucide-react";
import type { StudioFile } from "@glm/shared";
import { useAppStore } from "../store/app";
import { translate, type MessageKey } from "../i18n";

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/**
 * Aperçu d'un fichier non éditable : image, binaire ou texte trop volumineux.
 * Les fichiers texte éditables passent par `CodeEditor`.
 */
export function FilePreview({ file }: { file: StudioFile }) {
  const locale = useAppStore((state) => state.locale);
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  return (
    <div className="studio-preview">
      <header className="studio-preview-head">
        <div className="studio-preview-title">
          <strong>{file.name}</strong>
          <span className="studio-preview-meta">
            {file.path} · {formatSize(file.size)}
          </span>
        </div>
      </header>

      {file.kind === "image" && file.dataUrl && (
        <div className="studio-image">
          <img src={file.dataUrl} alt={file.name} />
          {file.truncated && (
            <p className="studio-note">
              <Info size={13} /> {t("studio.imageTruncated")}
            </p>
          )}
        </div>
      )}

      {file.kind === "image" && !file.dataUrl && (
        <div className="studio-empty">
          <ImageOff size={26} strokeWidth={1.3} />
          <p>{t("studio.imageUnavailable")}</p>
        </div>
      )}

      {file.kind === "binary" && (
        <div className="studio-empty">
          <FileWarning size={26} strokeWidth={1.3} />
          <p>{t("studio.binary")}</p>
          <span className="studio-note">
            {t("studio.binaryHint", { size: formatSize(file.size) })}
          </span>
        </div>
      )}

      {file.kind === "text" && file.text !== null && (
        <div className="studio-text-preview">
          {file.truncated && (
            <p className="studio-note">
              <Info size={13} /> {t("studio.textTruncated")}
            </p>
          )}
          <pre>
            <code>{file.text}</code>
          </pre>
        </div>
      )}
    </div>
  );
}
