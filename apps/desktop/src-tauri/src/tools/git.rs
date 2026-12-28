//! Outils Git en lecture seule pour les agents : état, diff et journal bornés.
//! Aucune commande shell n'est construite : les arguments sont passés
//! directement à `git`, les références sont validées et les sorties tronquées.

use std::path::Path;
use std::process::Command;

const MAX_OUTPUT_CHARS: usize = 14_000;

fn run_git(cwd: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("--no-pager")
        .arg("-C")
        .arg(cwd)
        .args([
            "-c",
            "core.quotepath=false",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "color.ui=false",
            "-c",
            "log.showSignature=false",
        ])
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_PAGER", "cat")
        .env("LC_ALL", "C.UTF-8")
        .output()
        .map_err(|error| format!("git : {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Commande git en échec (code {:?}).", output.status.code())
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn ensure_repository(cwd: &Path) -> Result<(), String> {
    if !cwd.is_dir() {
        return Err(format!(
            "Dossier de travail introuvable : {}",
            cwd.display()
        ));
    }
    let inside = run_git(cwd, &["rev-parse", "--is-inside-work-tree"])?;
    if inside.trim() != "true" {
        return Err("Le dossier de travail n'est pas un dépôt Git.".into());
    }
    Ok(())
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let kept: String = text.chars().take(max_chars).collect();
    format!(
        "{kept}\n…[sortie tronquée à {max_chars} caractères ; {} caractères au total]",
        text.chars().count()
    )
}

fn truncate_lines(text: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= max_lines {
        return truncate_chars(text, MAX_OUTPUT_CHARS);
    }
    let kept = lines[..max_lines].join("\n");
    format!(
        "{kept}\n…[{} ligne(s) supplémentaire(s) non affichée(s) ; relancez avec un filtre path/ref ou max_lines plus grand]",
        lines.len() - max_lines
    )
}

/// Valide une référence Git simple (branche, tag, SHA, plage `a..b`) sans
/// permettre d'injection d'option (`-…`) ni d'espaces/contrôles.
pub fn validate_git_ref(reference: &str) -> Result<String, String> {
    let trimmed = reference.trim();
    if trimmed.is_empty() {
        return Err("Référence Git vide.".into());
    }
    if trimmed.len() > 200 {
        return Err("Référence Git trop longue (max 200).".into());
    }
    if trimmed.starts_with('-') {
        return Err(format!("Référence Git invalide : {trimmed}"));
    }
    let valid = trimmed.chars().all(|character| {
        character.is_ascii_alphanumeric()
            || matches!(
                character,
                '.' | '_' | '-' | '/' | '~' | '^' | ':' | '@' | '{' | '}' | '+'
            )
    });
    if !valid {
        return Err(format!("Référence Git invalide : {trimmed}"));
    }
    Ok(trimmed.to_string())
}

/// Empreinte rapide de l'état Git : HEAD courant + métadonnées de l'index
/// (mtime/taille). Sert de clé de cache pour `git_status` et `git_diff`.
pub fn git_fingerprint(cwd: &Path) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    cwd.to_string_lossy().hash(&mut hasher);
    run_git(cwd, &["rev-parse", "HEAD"])
        .unwrap_or_default()
        .trim()
        .hash(&mut hasher);
    if let Ok(metadata) = std::fs::metadata(cwd.join(".git").join("index")) {
        metadata.len().hash(&mut hasher);
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        modified.hash(&mut hasher);
    }
    hasher.finish()
}

pub fn git_status(cwd: &Path) -> Result<String, String> {
    ensure_repository(cwd)?;
    let output = run_git(cwd, &["status", "--short", "--branch"])?;
    let trimmed = output.trim_end();
    if trimmed.is_empty() {
        Ok("Arbre de travail propre.".into())
    } else {
        Ok(truncate_chars(trimmed, MAX_OUTPUT_CHARS))
    }
}

pub fn git_diff(
    cwd: &Path,
    staged: bool,
    stat: bool,
    reference: Option<&str>,
    path: Option<&str>,
    max_lines: usize,
) -> Result<String, String> {
    ensure_repository(cwd)?;
    let mut args: Vec<String> = vec![
        "diff".into(),
        "--no-color".into(),
        "--no-ext-diff".into(),
        "--no-textconv".into(),
    ];
    if stat {
        args.push("--stat".into());
    }
    if staged {
        args.push("--cached".into());
    }
    if let Some(reference) = reference.map(str::trim).filter(|value| !value.is_empty()) {
        args.push(validate_git_ref(reference)?);
    }
    let path = path.map(str::trim).filter(|value| !value.is_empty());
    if let Some(path) = path {
        args.push("--".into());
        args.push(path.to_string());
    }
    let args_ref = args.iter().map(String::as_str).collect::<Vec<_>>();
    let output = run_git(cwd, &args_ref)?;
    if output.trim().is_empty() {
        return Ok(if staged {
            "Aucune différence indexée.".into()
        } else {
            "Aucune différence.".into()
        });
    }
    Ok(truncate_lines(&output, max_lines.clamp(10, 1_500)))
}

pub fn git_log(
    cwd: &Path,
    limit: usize,
    reference: Option<&str>,
    path: Option<&str>,
) -> Result<String, String> {
    ensure_repository(cwd)?;
    let limit = limit.clamp(1, 100);
    let mut args: Vec<String> = vec![
        "log".into(),
        "--no-color".into(),
        "--date=short".into(),
        "--pretty=format:%h %ad %s".into(),
        format!("-n{limit}"),
    ];
    if let Some(reference) = reference.map(str::trim).filter(|value| !value.is_empty()) {
        args.push(validate_git_ref(reference)?);
    }
    let path = path.map(str::trim).filter(|value| !value.is_empty());
    if let Some(path) = path {
        args.push("--".into());
        args.push(path.to_string());
    }
    let args_ref = args.iter().map(String::as_str).collect::<Vec<_>>();
    let output = run_git(cwd, &args_ref)?;
    let trimmed = output.trim_end();
    if trimmed.is_empty() {
        Ok("Aucun commit trouvé.".into())
    } else {
        Ok(truncate_chars(trimmed, MAX_OUTPUT_CHARS))
    }
}

pub fn git_commit(cwd: &Path, message: &str, add_all: bool) -> Result<String, String> {
    ensure_repository(cwd)?;
    let message = message.trim();
    if message.is_empty() {
        return Err("Message de commit vide.".into());
    }
    if message.chars().count() > 2_000 {
        return Err("Message de commit trop long (2000 caractères max).".into());
    }
    if add_all {
        run_git(cwd, &["add", "-A"])?;
    }
    let staged = run_git(cwd, &["diff", "--cached", "--name-only"])?;
    if staged.trim().is_empty() {
        return Err("Aucune modification indexée à committer.".into());
    }
    let output = run_git(cwd, &["commit", "-m", message])?;
    let head = run_git(cwd, &["rev-parse", "--short", "HEAD"])?;
    Ok(format!(
        "Commit {} créé :\n{}",
        head.trim(),
        truncate_chars(output.trim(), 4_000)
    ))
}

pub fn git_branch(cwd: &Path, action: &str, name: Option<&str>) -> Result<String, String> {
    ensure_repository(cwd)?;
    match action.trim().to_lowercase().as_str() {
        "list" | "" => {
            let output = run_git(cwd, &["branch", "-vv", "--no-color"])?;
            if output.trim().is_empty() {
                Ok("Aucune branche.".into())
            } else {
                Ok(truncate_chars(output.trim_end(), MAX_OUTPUT_CHARS))
            }
        }
        "create" | "switch" => {
            let raw = name
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| "Nom de branche requis pour create/switch.".to_string())?;
            let branch = validate_git_ref(raw)?;
            if branch.contains("..") || branch.starts_with('/') || branch.ends_with('/') {
                return Err(format!("Nom de branche invalide : {raw}"));
            }
            if action.eq_ignore_ascii_case("create") {
                run_git(cwd, &["branch", &branch])?;
                Ok(format!("Branche créée : {branch}"))
            } else {
                run_git(cwd, &["checkout", &branch])?;
                Ok(format!("Branche active : {branch}"))
            }
        }
        other => Err(format!(
            "Action git_branch inconnue : « {other} » (list, create, switch)."
        )),
    }
}

pub fn git_stash(
    cwd: &Path,
    action: &str,
    message: Option<&str>,
    include_untracked: bool,
) -> Result<String, String> {
    ensure_repository(cwd)?;
    match action.trim().to_lowercase().as_str() {
        "list" | "" => {
            let output = run_git(cwd, &["stash", "list", "--no-color"])?;
            if output.trim().is_empty() {
                Ok("Aucun stash.".into())
            } else {
                Ok(truncate_chars(output.trim_end(), MAX_OUTPUT_CHARS))
            }
        }
        "push" => {
            let mut args: Vec<String> = vec!["stash".into(), "push".into()];
            if include_untracked {
                args.push("-u".into());
            }
            if let Some(message) = message.map(str::trim).filter(|value| !value.is_empty()) {
                if message.chars().count() > 500 {
                    return Err("Message de stash trop long (500 caractères max).".into());
                }
                args.push("-m".into());
                args.push(message.to_string());
            }
            let refs = args.iter().map(String::as_str).collect::<Vec<_>>();
            let output = run_git(cwd, &refs)?;
            Ok(format!(
                "{}\n{}",
                output.trim(),
                truncate_chars(run_git(cwd, &["stash", "list"])?.trim_end(), 2_000)
            ))
        }
        "pop" | "apply" => {
            let command = if action.eq_ignore_ascii_case("pop") {
                "pop"
            } else {
                "apply"
            };
            let output = run_git(cwd, &["stash", command])?;
            Ok(truncate_chars(output.trim(), 4_000))
        }
        other => Err(format!(
            "Action git_stash inconnue : « {other} » (list, push, pop, apply)."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(cwd: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(cwd)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?}");
    }

    fn repository() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("dir");
        git(dir.path(), &["init", "-q"]);
        git(dir.path(), &["config", "user.name", "Test GLM"]);
        git(dir.path(), &["config", "user.email", "test@glm.local"]);
        std::fs::write(dir.path().join("a.txt"), "un\ndeux\n").expect("write a");
        git(dir.path(), &["add", "a.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "initial"]);
        dir
    }

    #[test]
    fn status_diff_and_log_are_bounded_and_read_only() {
        let dir = repository();
        let clean = git_status(dir.path()).expect("status clean");
        assert!(clean.contains("##"), "{clean}");
        assert!(!clean.contains("a.txt"), "{clean}");
        assert_eq!(
            git_diff(dir.path(), false, false, None, None, 100).expect("diff clean"),
            "Aucune différence."
        );

        std::fs::write(dir.path().join("a.txt"), "un\ndeux\ntrois\n").expect("write");
        let status = git_status(dir.path()).expect("status dirty");
        assert!(status.contains("a.txt"), "{status}");
        let diff = git_diff(dir.path(), false, false, None, Some("a.txt"), 100).expect("diff");
        assert!(diff.contains("+trois"), "{diff}");
        assert!(diff.contains("--- a/a.txt"), "{diff}");
        let staged_diff = git_diff(dir.path(), true, false, None, None, 100).expect("staged");
        assert_eq!(staged_diff, "Aucune différence indexée.");
        let stat = git_diff(dir.path(), false, true, None, None, 100).expect("stat");
        assert!(stat.contains("a.txt"), "{stat}");
        let many = (1..=40)
            .map(|number| format!("ligne {number}"))
            .collect::<Vec<_>>()
            .join("\n");
        let truncated = truncate_lines(&many, 10);
        assert!(truncated.contains("ligne 10"));
        assert!(!truncated.contains("ligne 11"));
        assert!(
            truncated.contains("30 ligne(s) supplémentaire(s)"),
            "{truncated}"
        );

        git(dir.path(), &["add", "a.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "ajout trois"]);
        let log = git_log(dir.path(), 5, None, None).expect("log");
        assert!(
            log.contains("ajout trois") && log.contains("initial"),
            "{log}"
        );
        let ranged = git_diff(dir.path(), false, false, Some("HEAD~1..HEAD"), None, 100)
            .expect("range diff");
        assert!(ranged.contains("+trois"), "{ranged}");
        assert!(git_log(dir.path(), 5, Some("HEAD~1"), None)
            .expect("log ref")
            .contains("initial"));
    }

    #[test]
    fn rejects_option_injection_and_non_repository_directories() {
        assert!(validate_git_ref("-p").is_err());
        assert!(validate_git_ref("HEAD --output=/tmp/x").is_err());
        assert!(validate_git_ref("  ").is_err());
        assert_eq!(
            validate_git_ref(" HEAD~1..HEAD ").expect("ref"),
            "HEAD~1..HEAD"
        );
        let dir = tempfile::tempdir().expect("dir");
        assert!(git_status(dir.path()).is_err());
        assert!(git_diff(dir.path(), false, false, Some("-p"), None, 50).is_err());
        assert!(git_log(dir.path(), 5, None, None).is_err());
    }

    #[test]
    fn write_tools_commit_branch_and_stash_are_controlled() {
        let dir = repository();
        assert!(git_commit(dir.path(), "   ", false).is_err());
        let created = git_branch(dir.path(), "create", Some("feature/test")).expect("create");
        assert!(created.contains("feature/test"), "{created}");
        let list = git_branch(dir.path(), "list", None).expect("list");
        assert!(list.contains("feature/test"), "{list}");
        assert!(git_branch(dir.path(), "switch", Some("feature/test"))
            .expect("switch")
            .contains("feature/test"));
        assert!(git_branch(dir.path(), "create", Some("-p")).is_err());
        assert!(git_branch(dir.path(), "switch", Some("inconnue")).is_err());

        std::fs::write(dir.path().join("b.txt"), "nouveau\n").expect("write");
        assert!(git_commit(dir.path(), "ajout b", false).is_err());
        let committed = git_commit(dir.path(), "ajout b", true).expect("commit");
        assert!(committed.contains("ajout b"), "{committed}");

        std::fs::write(dir.path().join("a.txt"), "un\ndeux\nmodifié\n").expect("write");
        let pushed = git_stash(dir.path(), "push", Some("wip"), true).expect("stash push");
        assert!(
            pushed.contains("wip") || pushed.contains("stash"),
            "{pushed}"
        );
        let listed = git_stash(dir.path(), "list", None, false).expect("stash list");
        assert!(listed.contains("stash@{0}"), "{listed}");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("a.txt")).expect("a"),
            "un\ndeux\n"
        );
        git_stash(dir.path(), "pop", None, false).expect("stash pop");
        assert!(std::fs::read_to_string(dir.path().join("a.txt"))
            .expect("a")
            .contains("modifié"));
        assert!(git_stash(dir.path(), "invalide", None, false).is_err());
    }
}
