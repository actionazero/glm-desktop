//! Worktrees git isolés et calcul des diffs.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::adapter::repository_root;
use crate::AgentError;

const MAX_DIFF_CHARS: usize = 200_000;

/// Artefacts générés qui ne doivent pas voyager dans le diff d'un sous-agent
/// (et qui rendraient `git apply` inutilisable, notamment pour les binaires
/// tronqués). Les vrais fichiers source restent suivis normalement ; ces
/// motifs écartent les caches et dépendances reconstruisibles.
const GENERATED_EXCLUDES: &[&str] = &[
    ":(exclude)__pycache__",
    ":(exclude)**/__pycache__/**",
    ":(exclude)*.pyc",
    ":(exclude)*.pyo",
    ":(exclude).pytest_cache",
    ":(exclude)**/.pytest_cache/**",
    ":(exclude).mypy_cache",
    ":(exclude)**/.mypy_cache/**",
    ":(exclude).ruff_cache",
    ":(exclude)**/.ruff_cache/**",
    ":(exclude).venv",
    ":(exclude)**/.venv/**",
    ":(exclude)venv",
    ":(exclude)**/venv/**",
    ":(exclude)node_modules",
    ":(exclude)**/node_modules/**",
    ":(exclude)target",
    ":(exclude)**/target/**",
    ":(exclude)dist",
    ":(exclude)**/dist/**",
    ":(exclude)build",
    ":(exclude)**/build/**",
    ":(exclude).next",
    ":(exclude)**/.next/**",
    ":(exclude).cache",
    ":(exclude)**/.cache/**",
    ":(exclude)coverage",
    ":(exclude)**/coverage/**",
    ":(exclude)*.tsbuildinfo",
    ":(exclude).DS_Store",
    ":(exclude)Thumbs.db",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub branch: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub files_changed: u32,
    pub insertions: u32,
    pub deletions: u32,
    pub text: String,
}

/// Crée un worktree dédié à une exécution d'agent, sur une branche `glm/<id>`.
pub fn prepare_worktree(repo: &Path, run_id: &str) -> Result<Worktree, AgentError> {
    prepare_worktree_from(repo, run_id, "HEAD")
}

/// Crée un worktree dédié sur une branche `glm/<id>`, à partir d'une référence
/// Git donnée (HEAD, branche d'intégration, tag…).
pub fn prepare_worktree_from(
    repo: &Path,
    run_id: &str,
    base_ref: &str,
) -> Result<Worktree, AgentError> {
    let root = repository_root(repo)?;
    let parent = glm_core::data_dir().join("worktrees");
    std::fs::create_dir_all(&parent)?;
    let path = parent.join(run_id);
    let short: String = run_id.chars().take(8).collect();
    let branch = format!("glm/{short}");

    let output = Command::new("git")
        .arg("-C")
        .arg(&root)
        .arg("worktree")
        .arg("add")
        .arg("-b")
        .arg(&branch)
        .arg(&path)
        .arg(if base_ref.trim().is_empty() {
            "HEAD"
        } else {
            base_ref.trim()
        })
        .output()?;
    if !output.status.success() {
        return Err(AgentError::Git(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }

    Ok(Worktree { path, branch })
}

/// Stage les changements du worktree en écartant les caches reconstruisibles.
pub fn stage_changes(worktree: &Path) -> Result<(), AgentError> {
    let mut add_args = vec![
        "add".to_string(),
        "-A".to_string(),
        "--".to_string(),
        ".".to_string(),
    ];
    add_args.extend(GENERATED_EXCLUDES.iter().map(|value| (*value).to_string()));
    let add = Command::new("git")
        .arg("-C")
        .arg(worktree)
        .args(&add_args)
        .output()?;
    if !add.status.success() {
        return Err(AgentError::Git(
            String::from_utf8_lossy(&add.stderr).trim().to_string(),
        ));
    }
    Ok(())
}

/// Stage tout le contenu utile du worktree puis calcule le diff contre HEAD.
pub fn compute_diff(worktree: &Path) -> Result<Diff, AgentError> {
    stage_changes(worktree)?;
    let numstat = Command::new("git")
        .arg("-C")
        .arg(worktree)
        .args(["diff", "--cached", "--numstat", "HEAD"])
        .output()?;
    if !numstat.status.success() {
        return Err(AgentError::Git(
            String::from_utf8_lossy(&numstat.stderr).trim().to_string(),
        ));
    }

    let mut diff = Diff::default();
    for line in String::from_utf8_lossy(&numstat.stdout).lines() {
        let mut parts = line.split('\t');
        let Some(insertions) = parts.next() else {
            continue;
        };
        let Some(deletions) = parts.next() else {
            continue;
        };
        diff.files_changed += 1;
        diff.insertions += insertions.parse::<u32>().unwrap_or(0);
        diff.deletions += deletions.parse::<u32>().unwrap_or(0);
    }

    let text = Command::new("git")
        .arg("-C")
        .arg(worktree)
        .args(["diff", "--cached", "--no-color", "HEAD"])
        .output()?;
    let text = String::from_utf8_lossy(&text.stdout);
    diff.text = text.chars().take(MAX_DIFF_CHARS).collect();
    Ok(diff)
}

/// Supprime le worktree et sa branche (best-effort).
pub fn remove_worktree(repo: &Path, path: &Path, branch: &str) {
    let _ = Command::new("git")
        .arg("-C")
        .arg(repo)
        .arg("worktree")
        .arg("remove")
        .arg("--force")
        .arg(path)
        .output();
    if let Ok(root) = repository_root(repo) {
        let _ = Command::new("git")
            .arg("-C")
            .arg(root)
            .arg("branch")
            .arg("-D")
            .arg(branch)
            .output();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(repo: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?}");
    }

    fn unique_id(prefix: &str) -> String {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        format!(
            "wt-{prefix}{}-{}-{nanos}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        )
    }

    fn repository() -> tempfile::TempDir {
        let directory = tempfile::tempdir().expect("tempdir");
        let repo = directory.path();
        git(repo, &["init", "-q", "-b", "main"]);
        git(repo, &["config", "user.name", "Test"]);
        git(repo, &["config", "user.email", "test@example.com"]);
        std::fs::write(repo.join("README.md"), "# Demo\n").expect("README");
        git(repo, &["add", "."]);
        git(repo, &["commit", "-qm", "init"]);
        directory
    }

    #[test]
    fn two_worktrees_are_isolated() {
        let directory = repository();
        let repo = directory.path();
        let first = prepare_worktree(repo, &unique_id("a")).expect("worktree A");
        let second = prepare_worktree(repo, &unique_id("b")).expect("worktree B");

        std::fs::write(first.path.join("alpha.txt"), "bonjour\n").expect("alpha");
        std::fs::write(second.path.join("beta.txt"), "monde\n").expect("beta");

        let diff_a = compute_diff(&first.path).expect("diff A");
        let diff_b = compute_diff(&second.path).expect("diff B");

        assert_eq!(diff_a.files_changed, 1);
        assert_eq!(diff_b.files_changed, 1);
        assert!(diff_a.text.contains("alpha.txt"));
        assert!(diff_b.text.contains("beta.txt"));
        assert!(!diff_a.text.contains("beta.txt"));
        assert!(!first.path.join("beta.txt").exists());

        remove_worktree(repo, &first.path, &first.branch);
        remove_worktree(repo, &second.path, &second.branch);
        assert!(!first.path.exists());
        assert!(!second.path.exists());
    }

    #[test]
    fn rejects_a_non_git_directory() {
        let directory = tempfile::tempdir().expect("tempdir");
        let error = prepare_worktree(directory.path(), "run").expect_err("refus");
        assert!(matches!(error, AgentError::NotARepository(_)));
    }

    #[test]
    fn generated_caches_do_not_pollute_the_diff() {
        let directory = repository();
        let repo = directory.path();
        let worktree = prepare_worktree(repo, &unique_id("cache")).expect("worktree");
        std::fs::create_dir_all(worktree.path.join("src")).expect("src");
        std::fs::create_dir_all(worktree.path.join("__pycache__")).expect("cache");
        std::fs::create_dir_all(worktree.path.join("node_modules/pkg")).expect("modules");
        std::fs::write(worktree.path.join("src/app.py"), "print('bonjour')\n").expect("source");
        std::fs::write(
            worktree.path.join("__pycache__/app.cpython-314.pyc"),
            b"\x00\x01binaire",
        )
        .expect("pyc");
        std::fs::write(
            worktree.path.join("node_modules/pkg/index.js"),
            "module.exports = 1;\n",
        )
        .expect("module");
        let diff = compute_diff(&worktree.path).expect("diff");
        assert_eq!(diff.files_changed, 1);
        assert!(diff.text.contains("src/app.py"), "{}", diff.text);
        assert!(!diff.text.contains("__pycache__"));
        assert!(!diff.text.contains("node_modules"));
        remove_worktree(repo, &worktree.path, &worktree.branch);
    }

    #[test]
    fn worktree_can_start_from_a_requested_ref() {
        let directory = repository();
        let repo = directory.path();
        git(repo, &["switch", "-q", "-c", "integration"]);
        std::fs::write(repo.join("feature.txt"), "branche\n").expect("feature");
        git(repo, &["add", "."]);
        git(repo, &["commit", "-qm", "feature"]);

        let worktree =
            prepare_worktree_from(repo, &unique_id("branch"), "integration").expect("worktree");
        assert_eq!(
            std::fs::read_to_string(worktree.path.join("feature.txt")).expect("feature"),
            "branche\n"
        );
        remove_worktree(repo, &worktree.path, &worktree.branch);
        assert!(!worktree.path.exists());
    }
}
