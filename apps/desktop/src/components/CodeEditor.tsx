import { useEffect, useRef, useState } from "react";
import { Check, FileCode2, Loader2, Save } from "lucide-react";
import { languageForExtension, languageLabel } from "../lib/editorLang";
import { createEditor, type EditorHandle } from "../lib/codemirror";
import { useAppStore } from "../store/app";
import type { EditorBuffer } from "../store/studio";
import { translate, type MessageKey } from "../i18n";

export interface CodeEditorProps {
  buffer: EditorBuffer;
  saving: boolean;
  savedAt: number | null;
  onChange: (content: string) => void;
  onSavePath: (path: string) => void;
  onSave: () => void;
}

/**
 * Éditeur CodeMirror 6 avec coloration syntaxique, indicateur « modifié » et
 * sauvegarde contrôlée (`Ctrl+S` ou bouton, puis confirmation côté Studio).
 */
export function CodeEditor({
  buffer,
  saving,
  savedAt,
  onChange,
  onSavePath,
  onSave,
}: CodeEditorProps) {
  const locale = useAppStore((state) => state.locale);
  const hostRef = useRef<HTMLDivElement>(null);
  const changeRef = useRef(onChange);
  const [ready, setReady] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const dirty = buffer.content !== buffer.original;
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);

  useEffect(() => {
    changeRef.current = onChange;
  }, [onChange]);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    let cancelled = false;
    let handle: EditorHandle | null = null;
    setReady(false);
    setError(null);

    void (async () => {
      try {
        const spec = languageForExtension(buffer.language);
        const language = spec ? await spec.load() : null;
        if (cancelled || !hostRef.current) return;
        handle = createEditor(hostRef.current, {
          doc: buffer.content,
          language,
          readOnly: buffer.readOnly,
          onChange: (value) => changeRef.current(value),
        });
        setReady(true);
      } catch (editorError) {
        if (!cancelled) {
          setError(
            editorError instanceof Error
              ? editorError.message
              : String(editorError),
          );
        }
      }
    })();

    return () => {
      cancelled = true;
      handle?.destroy();
    };
    // L'éditeur est recréé au changement de fichier, pas à chaque frappe.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    buffer.path,
    buffer.name,
    buffer.language,
    buffer.readOnly,
    buffer.fromChat,
    buffer.revision,
  ]);

  function onKeyDown(event: React.KeyboardEvent<HTMLDivElement>) {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
      event.preventDefault();
      onSave();
    }
  }

  return (
    <div className="studio-editor" role="presentation" onKeyDown={onKeyDown}>
      <header className="studio-editor-head">
        <div className="studio-editor-file">
          <FileCode2 size={15} strokeWidth={1.6} aria-hidden="true" />
          {buffer.fromChat || !buffer.path ? (
            <input
              className="studio-editor-path"
              value={buffer.name}
              onChange={(event) => onSavePath(event.target.value)}
              placeholder={t("studio.pathPlaceholder")}
              aria-label={t("studio.path")}
              spellCheck={false}
            />
          ) : (
            <span className="studio-editor-path" title={buffer.path}>
              {buffer.path}
            </span>
          )}
          <span className="studio-editor-lang">
            {languageLabel(buffer.language)}
          </span>
          {dirty && (
            <span className="studio-dirty" title={t("studio.modified")}>
              <span className="studio-dirty-dot" aria-hidden="true" />
              {t("studio.modified")}
            </span>
          )}
          {!dirty && savedAt !== null && (
            <span className="studio-saved">
              <Check size={12} /> {t("studio.saved")}
            </span>
          )}
          {buffer.readOnly && (
            <span className="studio-readonly">{t("studio.readOnly")}</span>
          )}
        </div>
        <div className="studio-editor-actions">
          <button
            type="button"
            className="cta-button cta-primary"
            onClick={onSave}
            disabled={saving || !dirty}
          >
            {saving ? (
              <Loader2 size={14} className="studio-spin" />
            ) : (
              <Save size={14} strokeWidth={1.6} />
            )}
            {saving ? t("studio.saving") : t("studio.save")}
          </button>
        </div>
      </header>

      {buffer.fromChat && (
        <p className="studio-editor-hint">{t("studio.snippetHint")}</p>
      )}

      <div className="studio-editor-host" ref={hostRef} />

      {!ready && !error && (
        <p className="studio-editor-loading">
          <Loader2 size={13} className="studio-spin" /> {t("studio.editorLoading")}
        </p>
      )}
      {error && (
        <p className="studio-editor-error" role="alert">
          {t("studio.editorError", { message: error })}
        </p>
      )}
    </div>
  );
}
