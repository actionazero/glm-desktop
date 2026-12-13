import { describe, expect, it } from "vitest";
import {
  diffStats,
  filterSensitiveDiff,
  hunkPayload,
  isSensitiveDiffPath,
  parseUnifiedDiff,
  sideBySideRows,
} from "./diff";

const DIFF = `diff --git a/src/lib.rs b/src/lib.rs
index 1111111..2222222 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,3 +1,4 @@ fn main()
 un
-deux
+trois
+trois-bis
 trois
@@ -10,2 +11,2 @@
 ancien
-avant
+apres
diff --git a/assets/logo.png b/assets/logo.png
new file mode 100644
Binary files /dev/null and b/assets/logo.png differ
`;

describe("parseUnifiedDiff", () => {
  it("extrait les fichiers, hunks et numéros de ligne", () => {
    const files = parseUnifiedDiff(DIFF);
    expect(files).toHaveLength(2);

    const [source, image] = files;
    expect(source.path).toBe("src/lib.rs");
    expect(source.hunks).toHaveLength(2);
    expect(source.additions).toBe(3);
    expect(source.deletions).toBe(2);

    const [first, second] = source.hunks;
    expect(first.oldStart).toBe(1);
    expect(first.oldLines).toBe(3);
    expect(first.newStart).toBe(1);
    expect(first.newLines).toBe(4);
    expect(first.lines.map((line) => line.type)).toEqual([
      "context",
      "del",
      "add",
      "add",
      "context",
    ]);
    expect(first.lines[1].oldLine).toBe(2);
    expect(first.lines[2].newLine).toBe(2);
    expect(second.oldStart).toBe(10);

    expect(image.binary).toBe(true);
    expect(image.hunks).toHaveLength(0);
  });

  it("accepte les préfixes mnemonic et l'absence de préfixe", () => {
    const mnemonic = `diff --git i/a.txt w/a.txt
--- i/a.txt
+++ w/a.txt
@@ -1 +1 @@
-un
+deux
`;
    const files = parseUnifiedDiff(mnemonic);
    expect(files[0].path).toBe("a.txt");

    const bare = `diff --git notes.md notes.md
--- notes.md
+++ notes.md
@@ -1 +1 @@
-a
+b
`;
    expect(parseUnifiedDiff(bare)[0].path).toBe("notes.md");
  });

  it("gère un diff vide", () => {
    expect(parseUnifiedDiff("")).toEqual([]);
  });
});

describe("sideBySideRows", () => {
  it("apparie suppressions et ajouts", () => {
    const [file] = parseUnifiedDiff(DIFF);
    const rows = sideBySideRows(file.hunks[0]);
    expect(rows[0].kind).toBe("context");
    const change = rows.find((row) => row.kind === "change");
    expect(change?.left?.text).toBe("deux");
    expect(change?.right?.text).toBe("trois");
    const added = rows.filter((row) => row.kind === "add");
    expect(added).toHaveLength(1);
    expect(added[0].right?.text).toBe("trois-bis");
  });
});

describe("hunkPayload", () => {
  it("conserve le contexte des deux côtés et l'approbation", () => {
    const [file] = parseUnifiedDiff(DIFF);
    const payload = hunkPayload(file, file.hunks[0], "apply", true);
    expect(payload.path).toBe("src/lib.rs");
    expect(payload.oldLines).toEqual(["un", "deux", "trois"]);
    expect(payload.newLines).toEqual(["un", "trois", "trois-bis", "trois"]);
    expect(payload.direction).toBe("apply");
    expect(payload.approved).toBe(true);

    const revert = hunkPayload(file, file.hunks[0], "revert", true);
    expect(revert.direction).toBe("revert");
  });
});

describe("diffStats", () => {
  it("additionne les fichiers et les lignes", () => {
    expect(diffStats(parseUnifiedDiff(DIFF))).toEqual({
      files: 2,
      additions: 3,
      deletions: 2,
    });
  });
});

describe("filterSensitiveDiff", () => {
  const SECRETS = `diff --git a/.env b/.env
--- a/.env
+++ b/.env
@@ -1 +1 @@
-TOKEN=1
+TOKEN=2
diff --git a/.ssh/id_rsa b/.ssh/id_rsa
--- a/.ssh/id_rsa
+++ b/.ssh/id_rsa
@@ -1 +1 @@
-old
+new
diff --git a/src/a.rs b/src/a.rs
--- a/src/a.rs
+++ b/src/a.rs
@@ -1 +1 @@
-a
+b
`;

  it("reconnaît les chemins sensibles", () => {
    expect(isSensitiveDiffPath(".env")).toBe(true);
    expect(isSensitiveDiffPath("config/.env.local")).toBe(true);
    expect(isSensitiveDiffPath(".ssh/id_rsa")).toBe(true);
    expect(isSensitiveDiffPath("certs/server.pem")).toBe(true);
    expect(isSensitiveDiffPath(".env.example")).toBe(false);
    expect(isSensitiveDiffPath("src/keyboard.rs")).toBe(false);
  });

  it("retire les sections sensibles d'un diff d'agent", () => {
    const filtered = filterSensitiveDiff(SECRETS);
    expect(filtered).not.toContain("TOKEN");
    expect(filtered).not.toContain("id_rsa");
    expect(filtered).toContain("src/a.rs");
    const files = parseUnifiedDiff(filtered);
    expect(files.map((file) => file.path)).toEqual(["src/a.rs"]);
  });
});
