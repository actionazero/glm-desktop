/**
 * Analyse de diff unifié (Git) — logique pure, testée sans UI.
 *
 * Le Studio affiche les diffs de la flotte, des sous-agents et du dossier de
 * travail avec le même viewer. Le parseur accepte les préfixes `a/`/`b/`,
 * `i/`/`w/` (mnemonicPrefix) et l'absence de préfixe.
 */

export type DiffLineType = "context" | "add" | "del";

export interface DiffLine {
  type: DiffLineType;
  text: string;
  oldLine: number | null;
  newLine: number | null;
}

export interface DiffHunk {
  id: string;
  header: string;
  section: string;
  oldStart: number;
  oldLines: number;
  newStart: number;
  newLines: number;
  lines: DiffLine[];
  additions: number;
  deletions: number;
}

export interface DiffFile {
  path: string;
  oldPath: string | null;
  newPath: string | null;
  hunks: DiffHunk[];
  additions: number;
  deletions: number;
  binary: boolean;
}

export interface SideBySideRow {
  kind: "context" | "add" | "del" | "change" | "spacer";
  left: DiffLine | null;
  right: DiffLine | null;
}

const HUNK_HEADER =
  /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@ ?(.*)$/;

function stripPrefix(path: string): string {
  if (path === "/dev/null") return "";
  return path.replace(/^[a-z]\//, "");
}

/** Extrait les deux chemins d'une ligne `diff --git`. */
function gitHeaderPaths(rest: string): { oldPath: string; newPath: string } {
  // Forme normale : "a/foo bar.txt b/foo bar.txt". On cherche le dernier
  // séparateur de destination (b/ ou w/ pour mnemonicPrefix) pour gérer les
  // espaces dans les noms.
  const marker = Math.max(rest.lastIndexOf(" b/"), rest.lastIndexOf(" w/"));
  if (marker > 0) {
    return {
      oldPath: stripPrefix(rest.slice(0, marker)),
      newPath: rest.slice(marker + 3),
    };
  }
  // Forme `--no-prefix` : deux tokens identiques.
  const tokens = rest.split(" ");
  if (tokens.length >= 2) {
    return {
      oldPath: stripPrefix(tokens[0]),
      newPath: stripPrefix(tokens[tokens.length - 1]),
    };
  }
  return { oldPath: rest, newPath: rest };
}

/** Vrai si un chemin correspond à un secret qu'il ne faut jamais afficher. */
export function isSensitiveDiffPath(path: string): boolean {
  const cleaned = path.trim().replace(/^[a-z]\//, "").toLowerCase();
  if (!cleaned) return false;
  const parts = cleaned.split("/");
  if (parts.includes(".ssh")) return true;
  const name = parts[parts.length - 1] ?? "";
  if (
    [
      ".netrc",
      ".git-credentials",
      "id_rsa",
      "id_dsa",
      "id_ecdsa",
      "id_ed25519",
      "credentials",
      ".env",
    ].includes(name)
  ) {
    return true;
  }
  if (
    name.startsWith(".env.") &&
    ![".env.example", ".env.sample", ".env.template"].includes(name)
  ) {
    return true;
  }
  const extension = name.includes(".") ? name.split(".").pop() : "";
  return ["pem", "key", "p12", "pfx"].includes(extension ?? "");
}

/**
 * Retire les sections de diff dont le fichier est sensible. Le backend
 * applique déjà ce filtre aux diffs du dossier de travail ; cette seconde
 * barrière couvre les diffs venus de la flotte ou des sous-agents.
 */
export function filterSensitiveDiff(text: string): string {
  const output: string[] = [];
  let skipping = false;
  for (const line of text.split(/\r?\n/)) {
    if (line.startsWith("diff --git ")) {
      const rest = line.slice(11);
      const marker = rest.lastIndexOf(" b/");
      const alternate = rest.lastIndexOf(" w/");
      const index = Math.max(marker, alternate);
      const target = index > 0 ? rest.slice(index + 3) : rest;
      skipping = isSensitiveDiffPath(target);
    }
    if (!skipping) output.push(line);
  }
  return output.join("\n");
}

/** Parse un diff unifié complet en fichiers et hunks. */
export function parseUnifiedDiff(text: string): DiffFile[] {
  const files: DiffFile[] = [];
  let current: DiffFile | null = null;
  let hunk: DiffHunk | null = null;
  let oldLine = 0;
  let newLine = 0;

  function closeHunk() {
    if (hunk) {
      current?.hunks.push(hunk);
      hunk = null;
    }
  }

  function startFile(oldPath: string, newPath: string): DiffFile {
    closeHunk();
    const path = newPath || oldPath || "fichier";
    const created: DiffFile = {
      path,
      oldPath: oldPath || null,
      newPath: newPath || null,
      hunks: [],
      additions: 0,
      deletions: 0,
      binary: false,
    };
    files.push(created);
    return created;
  }

  for (const raw of text.split(/\r?\n/)) {
    if (raw.startsWith("diff --git ")) {
      const { oldPath, newPath } = gitHeaderPaths(raw.slice(11));
      current = startFile(oldPath, newPath);
      continue;
    }
    if (raw.startsWith("--- ")) {
      const candidate = stripPrefix(raw.slice(4).trim());
      if (!current) current = startFile(candidate, candidate);
      else if (candidate) current.oldPath = candidate;
      continue;
    }
    if (raw.startsWith("+++ ")) {
      const candidate = stripPrefix(raw.slice(4).trim());
      if (!current) current = startFile(candidate, candidate);
      else if (candidate) {
        current.newPath = candidate;
        current.path = candidate;
      }
      continue;
    }
    if (raw.startsWith("Binary files ") || raw.startsWith("GIT binary patch")) {
      if (!current) current = startFile("fichier binaire", "fichier binaire");
      current.binary = true;
      continue;
    }
    const header = raw.match(HUNK_HEADER);
    if (header) {
      closeHunk();
      if (!current) current = startFile("fichier", "fichier");
      const oldStart = Number(header[1]);
      const oldCount = header[2] === undefined ? 1 : Number(header[2]);
      const newStart = Number(header[3]);
      const newCount = header[4] === undefined ? 1 : Number(header[4]);
      oldLine = oldStart;
      newLine = newStart;
      hunk = {
        id: `${current.path}:${oldStart}:${newStart}:${current.hunks.length}`,
        header: raw,
        section: header[5]?.trim() ?? "",
        oldStart,
        oldLines: oldCount,
        newStart,
        newLines: newCount,
        lines: [],
        additions: 0,
        deletions: 0,
      };
      continue;
    }
    if (!hunk) continue;
    if (raw.startsWith("\\ No newline")) continue;
    if (raw.startsWith("+")) {
      hunk.lines.push({
        type: "add",
        text: raw.slice(1),
        oldLine: null,
        newLine,
      });
      hunk.additions += 1;
      if (current) current.additions += 1;
      newLine += 1;
    } else if (raw.startsWith("-")) {
      hunk.lines.push({
        type: "del",
        text: raw.slice(1),
        oldLine,
        newLine: null,
      });
      hunk.deletions += 1;
      if (current) current.deletions += 1;
      oldLine += 1;
    } else if (raw.startsWith(" ")) {
      hunk.lines.push({
        type: "context",
        text: raw.slice(1),
        oldLine,
        newLine,
      });
      oldLine += 1;
      newLine += 1;
    }
  }
  closeHunk();
  return files;
}

/** Regroupe les lignes d'un hunk en rangées côte à côte. */
export function sideBySideRows(hunk: DiffHunk): SideBySideRow[] {
  const rows: SideBySideRow[] = [];
  let deletions: DiffLine[] = [];
  let additions: DiffLine[] = [];

  function flush() {
    const count = Math.max(deletions.length, additions.length);
    for (let index = 0; index < count; index += 1) {
      const left = deletions[index] ?? null;
      const right = additions[index] ?? null;
      const kind = left && right ? "change" : left ? "del" : "add";
      rows.push({ kind, left, right });
    }
    deletions = [];
    additions = [];
  }

  for (const line of hunk.lines) {
    if (line.type === "context") {
      flush();
      rows.push({ kind: "context", left: line, right: line });
    } else if (line.type === "del") {
      deletions.push(line);
    } else {
      additions.push(line);
    }
  }
  flush();
  return rows;
}

export interface HunkPayload {
  path: string;
  oldStart: number;
  newStart: number;
  oldLines: string[];
  newLines: string[];
  direction: "apply" | "revert";
  approved: boolean;
}

/**
 * Construit la charge utile d'application d'un hunk. Les lignes de contexte
 * figurent des deux côtés : le backend remplace la séquence attendue par la
 * nouvelle, ce qui rend l'opération réversible.
 */
export function hunkPayload(
  file: DiffFile,
  hunk: DiffHunk,
  direction: "apply" | "revert",
  approved: boolean,
): HunkPayload {
  return {
    path: file.path,
    oldStart: hunk.oldStart,
    newStart: hunk.newStart,
    oldLines: hunk.lines
      .filter((line) => line.type !== "add")
      .map((line) => line.text),
    newLines: hunk.lines
      .filter((line) => line.type !== "del")
      .map((line) => line.text),
    direction,
    approved,
  };
}

/** Statistiques globales d'un ensemble de fichiers. */
export function diffStats(files: DiffFile[]): {
  files: number;
  additions: number;
  deletions: number;
} {
  return files.reduce(
    (total, file) => ({
      files: total.files + 1,
      additions: total.additions + file.additions,
      deletions: total.deletions + file.deletions,
    }),
    { files: 0, additions: 0, deletions: 0 },
  );
}
