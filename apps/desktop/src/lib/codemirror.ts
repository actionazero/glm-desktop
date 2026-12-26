/**
 * Intégration CodeMirror 6 pour l'éditeur du Studio.
 *
 * Ce module isole les imports lourds (thème, langages, keymaps) : les tests
 * vitest le remplacent par un faux éditeur, et le bundle applicatif le charge
 * à la demande avec le composant `CodeEditor`.
 */
import { EditorState, type Extension } from "@codemirror/state";
import {
  EditorView,
  drawSelection,
  dropCursor,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
  rectangularSelection,
} from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import {
  HighlightStyle,
  bracketMatching,
  foldGutter,
  foldKeymap,
  indentOnInput,
  syntaxHighlighting,
} from "@codemirror/language";
import { tags } from "@lezer/highlight";

/** Palette Graphite Aurora appliquée via les tokens CSS. */
const auroraTheme = EditorView.theme(
  {
    "&": {
      height: "100%",
      color: "var(--text-1)",
      backgroundColor: "var(--code-bg)",
    },
    ".cm-scroller": {
      fontFamily: "var(--font-mono)",
      lineHeight: "1.55",
    },
    ".cm-content": {
      fontFamily: "var(--font-mono)",
      fontSize: "13px",
      padding: "10px 0 24px",
      caretColor: "var(--accent)",
    },
    ".cm-gutters": {
      backgroundColor: "var(--code-bg)",
      color: "var(--text-3)",
      border: "none",
    },
    ".cm-activeLine": { backgroundColor: "var(--hover)" },
    ".cm-activeLineGutter": {
      backgroundColor: "transparent",
      color: "var(--text-2)",
    },
    ".cm-selectionBackground, &.cm-focused .cm-selectionBackground": {
      backgroundColor: "var(--accent-soft)",
    },
    ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--accent)" },
    ".cm-matchingBracket, .cm-nonmatchingBracket": {
      backgroundColor: "var(--accent-2-soft)",
      color: "var(--accent-2)",
    },
    ".cm-foldPlaceholder": {
      backgroundColor: "var(--bg-3)",
      border: "1px solid var(--border)",
      color: "var(--text-2)",
    },
    ".cm-panels": {
      backgroundColor: "var(--bg-2)",
      color: "var(--text-1)",
    },
    ".cm-tooltip": {
      backgroundColor: "var(--bg-3)",
      border: "1px solid var(--border-strong)",
    },
  },
  { dark: document.documentElement.dataset.theme !== "light" },
);

const auroraHighlight = HighlightStyle.define([
  { tag: tags.keyword, color: "var(--accent)" },
  { tag: [tags.name, tags.propertyName], color: "var(--text-1)" },
  {
    tag: [tags.function(tags.variableName), tags.labelName],
    color: "var(--accent-2)",
  },
  {
    tag: [tags.number, tags.bool, tags.atom, tags.special(tags.variableName)],
    color: "var(--warning)",
  },
  {
    tag: [tags.typeName, tags.className, tags.namespace, tags.modifier],
    color: "var(--warning)",
  },
  {
    tag: [tags.operator, tags.operatorKeyword, tags.regexp, tags.escape],
    color: "var(--accent-2)",
  },
  {
    tag: [tags.string, tags.inserted, tags.processingInstruction],
    color: "var(--success)",
  },
  { tag: [tags.comment, tags.meta], color: "var(--text-3)", fontStyle: "italic" },
  { tag: tags.heading, color: "var(--accent)", fontWeight: "600" },
  { tag: tags.link, color: "var(--accent-2)", textDecoration: "underline" },
  { tag: tags.invalid, color: "var(--danger)" },
]);

export interface EditorOptions {
  doc: string;
  language?: Extension | null;
  readOnly?: boolean;
  onChange?: (content: string) => void;
  /** Ligne à révéler et sélectionner à l'ouverture (1-based). */
  line?: number | null;
}

export interface EditorHandle {
  getContent: () => string;
  focus: () => void;
  destroy: () => void;
}

/** Crée un éditeur et l'attache au conteneur fourni. */
export function createEditor(parent: HTMLElement, options: EditorOptions): EditorHandle {
  const extensions: Extension[] = [
    lineNumbers(),
    highlightActiveLineGutter(),
    history(),
    drawSelection(),
    dropCursor(),
    indentOnInput(),
    bracketMatching(),
    foldGutter(),
    rectangularSelection(),
    highlightActiveLine(),
    syntaxHighlighting(auroraHighlight),
    auroraTheme,
    keymap.of([...defaultKeymap, ...historyKeymap, ...foldKeymap, indentWithTab]),
    EditorView.lineWrapping,
  ];
  if (options.language) {
    extensions.push(options.language);
  }
  if (options.readOnly) {
    extensions.push(EditorState.readOnly.of(true));
  }
  if (options.onChange) {
    const onChange = options.onChange;
    extensions.push(
      EditorView.updateListener.of((update) => {
        if (update.docChanged) onChange(update.state.doc.toString());
      }),
    );
  }
  const state = EditorState.create({ doc: options.doc, extensions });
  const view = new EditorView({ state, parent });
  if (options.line && options.line > 0) {
    const lineNumber = Math.min(Math.max(1, Math.floor(options.line)), view.state.doc.lines);
    const position = view.state.doc.line(lineNumber).from;
    view.dispatch({
      selection: { anchor: position },
      effects: EditorView.scrollIntoView(position, { y: "center" }),
    });
  }
  return {
    getContent: () => view.state.doc.toString(),
    focus: () => view.focus(),
    destroy: () => view.destroy(),
  };
}
