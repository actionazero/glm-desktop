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
}
