//! Application atomique de patches unifiés multi-fichiers pour les agents.
//!
//! Le parseur accepte les diffs Git standard (`diff --git`, `---`, `+++`,
//! hunks `@@ -a,b +c,d @@`) : modification, ajout (`/dev/null` côté ancien)
//! et suppression (`/dev/null` côté nouveau). L'application vérifie tous les
//! hunks en mémoire avant d'écrire ; le handler d'outil sauvegarde les
//! contenus originaux pour rollback en cas d'échec d'écriture.

use std::path::{Component, Path};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchLine {
    Context(String),
    Add(String),
    Remove(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchHunk {
    pub old_start: usize,
    pub old_count: usize,
    pub new_start: usize,
    pub new_count: usize,
    pub lines: Vec<PatchLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePatch {
    /// `None` pour un ajout (`/dev/null`).
    pub old_path: Option<String>,
    /// `None` pour une suppression.
    pub new_path: Option<String>,
    pub hunks: Vec<PatchHunk>,
}

impl FilePatch {
    pub fn target_path(&self) -> Option<&str> {
        self.new_path.as_deref().or(self.old_path.as_deref())
    }
    pub fn is_add(&self) -> bool {
        self.old_path.is_none() && self.new_path.is_some()
    }
    pub fn is_delete(&self) -> bool {
        self.new_path.is_none() && self.old_path.is_some()
    }
}

fn clean_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed == "/dev/null" {
        return None;
    }
    let path = trimmed
        .strip_prefix("a/")
        .or_else(|| trimmed.strip_prefix("b/"))
        .or_else(|| trimmed.strip_prefix("w/"))
        .or_else(|| trimmed.strip_prefix("i/"))
        .unwrap_or(trimmed);
    Some(path.trim().to_string())
}

/// Vérifie qu'un chemin de patch est relatif, sans `..`, sans composant
/// spécial et sans NUL.
pub fn safe_patch_path(path: &str) -> Result<(), String> {
    let candidate = Path::new(path);
    if path.trim().is_empty()
        || path.contains('\0')
        || path.contains('\\')
        || candidate.is_absolute()
    {
        return Err(format!("Chemin de patch refusé : {path}"));
    }
    for component in candidate.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            _ => return Err(format!("Chemin de patch refusé : {path}")),
        }
    }
    Ok(())
}

fn parse_range(raw: &str) -> Result<(usize, usize), String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("plage de hunk vide".into());
    }
    if let Some((start, count)) = raw.split_once(',') {
        Ok((
            start
                .trim()
                .parse::<usize>()
                .map_err(|_| "début de hunk invalide".to_string())?,
            count
                .trim()
                .parse::<usize>()
                .map_err(|_| "taille de hunk invalide".to_string())?,
        ))
    } else {
        Ok((
            raw.parse::<usize>()
                .map_err(|_| "début de hunk invalide".to_string())?,
            1,
        ))
    }
}

fn parse_hunk_header(line: &str) -> Result<Option<(usize, usize, usize, usize)>, String> {
    let Some(rest) = line.strip_prefix("@@ -") else {
        return Ok(None);
    };
    let Some((old_range, rest)) = rest.split_once(" +") else {
        return Err(format!("En-tête de hunk invalide : {line}"));
    };
    let Some((new_range, _)) = rest.split_once(" @@") else {
        return Err(format!("En-tête de hunk invalide : {line}"));
    };
    let (old_start, old_count) = parse_range(old_range)?;
    let (new_start, new_count) = parse_range(new_range)?;
    Ok(Some((old_start, old_count, new_start, new_count)))
}

/// Analyse un diff unifié multi-fichiers.
pub fn parse_unified_patch(patch: &str) -> Result<Vec<FilePatch>, String> {
    let raw_lines: Vec<&str> = patch.lines().collect();
    let mut files: Vec<FilePatch> = Vec::new();
    let mut current: Option<FilePatch> = None;
    let mut pending_old: Option<Option<String>> = None;
    let mut current_hunk: Option<PatchHunk> = None;
    let mut old_seen = 0usize;
    let mut new_seen = 0usize;

    fn finish_hunk(
        current: &mut Option<FilePatch>,
        current_hunk: &mut Option<PatchHunk>,
        old_seen: usize,
        new_seen: usize,
    ) -> Result<(), String> {
        let Some(hunk) = current_hunk.take() else {
            return Ok(());
        };
        if old_seen != hunk.old_count || new_seen != hunk.new_count {
            return Err(format!(
                "Hunk incohérent : {} ligne(s) ancienne(s) au lieu de {}, {} ligne(s) nouvelle(s) au lieu de {}.",
                old_seen, hunk.old_count, new_seen, hunk.new_count
            ));
        }
        let Some(file) = current.as_mut() else {
            return Err("Hunk sans fichier.".into());
        };
        file.hunks.push(hunk);
        Ok(())
    }

    fn finish_file(
        files: &mut Vec<FilePatch>,
        current: &mut Option<FilePatch>,
    ) -> Result<(), String> {
        let Some(file) = current.take() else {
            return Ok(());
        };
        if file.hunks.is_empty() && !file.is_delete() && !file.is_add() {
            return Ok(());
        }
        if file.old_path.is_none() && file.new_path.is_none() {
            return Err("Fichier de patch sans chemin.".into());
        }
        files.push(file);
        Ok(())
    }

    let mut index = 0usize;
    while index < raw_lines.len() {
        let line = raw_lines[index].trim_end_matches('\r');
        if line.starts_with("diff --git ") {
            finish_hunk(&mut current, &mut current_hunk, old_seen, new_seen)?;
            finish_file(&mut files, &mut current)?;
            pending_old = None;
            index += 1;
            continue;
        }
        if let Some(rest) = line.strip_prefix("--- ") {
            finish_hunk(&mut current, &mut current_hunk, old_seen, new_seen)?;
            if let Some(file) = current.take() {
                files.push(file);
            }
            pending_old = Some(clean_path(rest));
            index += 1;
            continue;
        }
        if let Some(rest) = line.strip_prefix("+++ ") {
            finish_hunk(&mut current, &mut current_hunk, old_seen, new_seen)?;
            let old_path = pending_old.take().flatten();
            let new_path = clean_path(rest);
            if old_path.is_none() && new_path.is_none() {
                return Err("Fichier de patch avec deux chemins /dev/null.".into());
            }
            current = Some(FilePatch {
                old_path,
                new_path,
                hunks: Vec::new(),
            });
            index += 1;
            continue;
        }
        if let Some((old_start, old_count, new_start, new_count)) = parse_hunk_header(line)? {
            finish_hunk(&mut current, &mut current_hunk, old_seen, new_seen)?;
            if current.is_none() {
                let old_path = pending_old.take().flatten();
                return Err(match old_path {
                    Some(path) => format!("Hunk sans en-tête +++ pour {path}."),
                    None => "Hunk avant tout en-tête de fichier.".into(),
                });
            }
            current_hunk = Some(PatchHunk {
                old_start,
                old_count,
                new_start,
                new_count,
                lines: Vec::new(),
            });
            old_seen = 0;
            new_seen = 0;
            index += 1;
            continue;
        }
        if let Some(hunk) = current_hunk.as_mut() {
            if line.starts_with('\\') {
                index += 1;
                continue;
            }
            let first = line.chars().next();
            match first {
                Some(' ') | None => {
                    let text = line.get(1..).unwrap_or("").to_string();
                    hunk.lines.push(PatchLine::Context(text));
                    old_seen += 1;
                    new_seen += 1;
                }
                Some('+') => {
                    hunk.lines.push(PatchLine::Add(line[1..].to_string()));
                    new_seen += 1;
                }
                Some('-') => {
                    hunk.lines.push(PatchLine::Remove(line[1..].to_string()));
                    old_seen += 1;
                }
                _ => {
                    return Err(format!(
                        "Ligne de hunk invalide (préfixe espace/+/- attendu) : {line}"
                    ));
                }
            }
        }
        index += 1;
    }
    finish_hunk(&mut current, &mut current_hunk, old_seen, new_seen)?;
    finish_file(&mut files, &mut current)?;
    if files.is_empty() {
        return Err("Patch vide ou sans changement textuel applicable.".into());
    }
    Ok(files)
}

fn split_lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_string).collect()
}

/// Applique un patch de fichier en mémoire. `original = None` pour un ajout ;
/// retourne `Ok(None)` pour une suppression.
pub fn apply_file_patch(
    original: Option<&str>,
    file: &FilePatch,
) -> Result<Option<String>, String> {
    let label = file.target_path().unwrap_or("fichier");
    if file.is_add() && original.is_some() {
        return Err(format!("Ajout de {label} : le fichier existe déjà."));
    }
    if !file.is_add() && original.is_none() {
        return Err(format!("Fichier à modifier introuvable : {label}"));
    }
    let original_text = original.unwrap_or("");
    let had_trailing_newline = original_text.ends_with('\n');
    let source = split_lines(original_text);
    let mut output: Vec<String> = Vec::new();
    let mut cursor = 0usize;
    for hunk in &file.hunks {
        let start = hunk.old_start.saturating_sub(1);
        if start < cursor {
            return Err(format!(
                "Hunk de {label} chevauchant un hunk précédent (ligne {}).",
                hunk.old_start
            ));
        }
        if start > source.len() {
            return Err(format!(
                "Hunk de {label} hors du fichier (ligne {} > {}).",
                hunk.old_start,
                source.len()
            ));
        }
        while cursor < start {
            output.push(source[cursor].clone());
            cursor += 1;
        }
        for line in &hunk.lines {
            match line {
                PatchLine::Context(text) => {
                    let Some(actual) = source.get(cursor) else {
                        return Err(format!(
                            "Contexte manquant dans {label} à la ligne {}.",
                            cursor + 1
                        ));
                    };
                    if actual != text {
                        return Err(format!(
                            "Contexte différent dans {label} ligne {} : attendu « {text} », trouvé « {actual} ».",
                            cursor + 1
                        ));
                    }
                    output.push(actual.clone());
                    cursor += 1;
                }
                PatchLine::Remove(text) => {
                    let Some(actual) = source.get(cursor) else {
                        return Err(format!(
                            "Ligne à supprimer absente dans {label} ligne {}.",
                            cursor + 1
                        ));
                    };
                    if actual != text {
                        return Err(format!(
                            "Ligne à supprimer différente dans {label} ligne {} : attendu « {text} », trouvé « {actual} ».",
                            cursor + 1
                        ));
                    }
                    cursor += 1;
                }
                PatchLine::Add(text) => output.push(text.clone()),
            }
        }
    }
    while cursor < source.len() {
        output.push(source[cursor].clone());
        cursor += 1;
    }
    if file.is_delete() {
        if !output.is_empty() {
            return Err(format!(
                "Suppression de {label} incomplète : {} ligne(s) restante(s).",
                output.len()
            ));
        }
        return Ok(None);
    }
    let mut result = output.join("\n");
    if (had_trailing_newline || file.is_add()) && !result.is_empty() {
        result.push('\n');
    }
    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_applies_multi_file_patch() {
        let patch = "\
diff --git a/src/a.txt b/src/a.txt
--- a/src/a.txt
+++ b/src/a.txt
@@ -1,3 +1,3 @@
 un
-deux
+DEUX
 trois
--- /dev/null
+++ b/src/new.txt
@@ -0,0 +1,2 @@
+bonjour
+monde
--- a/src/old.txt
+++ /dev/null
@@ -1,2 +0,0 @@
-ancien
-fichier
";
        let files = parse_unified_patch(patch).expect("parse");
        assert_eq!(files.len(), 3);
        assert!(files[0].hunks[0].lines.len() >= 3);
        assert!(files[1].is_add());
        assert!(files[2].is_delete());
        let modified = apply_file_patch(Some("un\ndeux\ntrois\n"), &files[0])
            .expect("modify")
            .expect("content");
        assert_eq!(modified, "un\nDEUX\ntrois\n");
        let added = apply_file_patch(None, &files[1])
            .expect("add")
            .expect("content");
        assert_eq!(added, "bonjour\nmonde\n");
        let deleted = apply_file_patch(Some("ancien\nfichier\n"), &files[2]).expect("delete");
        assert_eq!(deleted, None);
    }

    #[test]
    fn rejects_malformed_context_counts_and_unsafe_paths() {
        let bad_context = "\
--- a/a.txt
+++ b/a.txt
@@ -1,1 +1,1 @@
-inconnu
+nouveau
";
        let files = parse_unified_patch(bad_context).expect("parse");
        assert!(apply_file_patch(Some("ancien\n"), &files[0]).is_err());

        let bad_count = "\
--- a/a.txt
+++ b/a.txt
@@ -1,2 +1,2 @@
-un
";
        assert!(parse_unified_patch(bad_count).is_err());

        assert!(safe_patch_path("../secret").is_err());
        assert!(safe_patch_path("/etc/passwd").is_err());
        assert!(safe_patch_path("src/lib.rs").is_ok());
        assert!(parse_unified_patch("pas un patch").is_err());
        let files = parse_unified_patch("--- a/a.txt\n+++ /dev/null\n@@ -1,1 +0,0 @@\n-x\n")
            .expect("parse");
        assert!(files[0].is_delete());
        assert!(apply_file_patch(Some("x\ny\n"), &files[0]).is_err());
    }
}
