//! Intégration de la flotte : proposition de merge, tests, branche d'intégration.
//!
//! Aucun merge n'est appliqué sans approbation explicite de l'utilisateur : la
//! proposition est calculée d'abord (`propose_merge`), puis appliquée seulement
//! si l'utilisateur confirme (`apply_merge`).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::adapter::repository_root;
use crate::AgentError;

const MAX_DIFF_CHARS: usize = 160_000;
const TEST_TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MergeConflict {
    pub run_id: String,
    pub files: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TestReport {
    pub command: String,
    pub success: bool,
    #[serde(default)]
    pub exit_code: Option<i32>,
    pub output: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MergeReviewFinding {
    /// `blocking` ou `non_blocking`.
    pub severity: String,
    pub file: String,
    pub line: Option<u32>,
    pub justification: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MergeReview {
    pub findings: Vec<MergeReviewFinding>,
    pub summary: Option<String>,
    pub model: Option<String>,
    /// Renseigné quand la revue a échoué : le merge reste toujours possible
    /// (fail-open), la revue n'est jamais bloquante.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeProposal {
    pub base: String,
    pub branch: String,
    pub worktree: String,
    pub files: Vec<String>,
    pub conflicts: Vec<MergeConflict>,
    pub diff: String,
    pub tests: Option<TestReport>,
    #[serde(default)]
    pub review: Option<MergeReview>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeResult {
    pub branch: String,
    pub commit: String,
    pub worktree: String,
    pub files: Vec<String>,
    pub tests: Option<TestReport>,
    pub report: String,
}

#[derive(Debug, Clone)]
pub struct MergeInput {
    pub run_id: String,
    pub task: String,
    pub worktree: PathBuf,
}

fn unique_suffix() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    format!(
        "{millis}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    )
}

fn git(dir: &Path, args: &[&str]) -> Result<String, AgentError> {
    let output = Command::new("git").arg("-C").arg(dir).args(args).output()?;
    if !output.status.success() {
        return Err(AgentError::Git(format!(
            "git {} : {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn git_raw(dir: &Path, args: &[&str]) -> Result<String, AgentError> {
    let output = Command::new("git").arg("-C").arg(dir).args(args).output()?;
    if !output.status.success() {
        return Err(AgentError::Git(format!(
            "git {} : {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Prépare une branche d'intégration et y applique les diffs des exécutions.
pub fn propose_merge(
    repo: &Path,
    runs: &[MergeInput],
    test_command: Option<&str>,
) -> Result<MergeProposal, AgentError> {
    if runs.is_empty() {
        return Err(AgentError::Git("aucune exécution à intégrer".into()));
    }
    let root = repository_root(repo)?;
    let base = git(&root, &["rev-parse", "HEAD"])?;
    let stamp = unique_suffix();
    let branch = format!("glm/integration-{stamp}");
    let worktree = glm_core::data_dir()
        .join("worktrees")
        .join(format!("integration-{stamp}"));
    std::fs::create_dir_all(worktree.parent().unwrap_or(&worktree))?;

    git(
        &root,
        &[
            "worktree",
            "add",
            "-b",
            &branch,
            &worktree.to_string_lossy(),
            "HEAD",
        ],
    )?;

    let mut conflicts = Vec::new();
    for run in runs {
        let _ = git(&run.worktree, &["add", "-A"]);
        let diff = match git_raw(
            &run.worktree,
            &[
                "-c",
                "diff.mnemonicPrefix=false",
                "diff",
                "--cached",
                "--no-color",
                "HEAD",
            ],
        ) {
            Ok(diff) => diff,
            Err(error) => {
                conflicts.push(MergeConflict {
                    run_id: run.run_id.clone(),
                    files: Vec::new(),
                    message: error.to_string(),
                });
                continue;
            }
        };
        if diff.trim().is_empty() {
            continue;
        }
        match apply_diff(&worktree, &diff) {
            Ok(()) => {}
            Err(message) => {
                let files = diff_files(&diff);
                conflicts.push(MergeConflict {
                    run_id: run.run_id.clone(),
                    files,
                    message,
                });
            }
        }
    }

    let _ = git(&worktree, &["add", "-A"]);
    let files = git(&worktree, &["diff", "--cached", "--name-only", "HEAD"])
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    let diff = git_raw(
        &worktree,
        &[
            "-c",
            "diff.mnemonicPrefix=false",
            "diff",
            "--cached",
            "--no-color",
            "HEAD",
        ],
    )
    .unwrap_or_default()
    .chars()
    .take(MAX_DIFF_CHARS)
    .collect::<String>();

    let tests = match test_command.map(str::trim).filter(|cmd| !cmd.is_empty()) {
        Some(command) if conflicts.is_empty() => Some(run_tests(&worktree, command)?),
        _ => None,
    };

    Ok(MergeProposal {
        base,
        branch,
        worktree: worktree.to_string_lossy().into_owned(),
        files,
        conflicts,
        diff,
        tests,
        review: None,
    })
}

/// Applique réellement la proposition puis commite sur la branche d'intégration.
pub fn apply_merge(
    repo: &Path,
    proposal: &MergeProposal,
    runs: &[MergeInput],
    test_command: Option<&str>,
) -> Result<MergeResult, AgentError> {
    if !proposal.conflicts.is_empty() {
        return Err(AgentError::Git(
            "Des conflits subsistent : résolvez-les dans le worktree d'intégration.".into(),
        ));
    }
    let root = repository_root(repo)?;
    let worktree = PathBuf::from(&proposal.worktree);
    if !worktree.is_dir() {
        return Err(AgentError::Git(
            "Le worktree d'intégration a disparu : relancez la proposition.".into(),
        ));
    }

    git(&worktree, &["add", "-A"])?;
    let staged = git(&worktree, &["diff", "--cached", "--name-only", "HEAD"]).unwrap_or_default();
    if staged.trim().is_empty() {
        return Err(AgentError::Git("Aucune modification à intégrer.".into()));
    }
    let tests = match test_command.map(str::trim).filter(|cmd| !cmd.is_empty()) {
        Some(command) => Some(run_tests(&worktree, command)?),
        None => None,
    };
    if let Some(report) = &tests {
        if !report.success {
            return Err(AgentError::Git(format!(
                "Les tests échouent ({}) : merge annulé, le worktree est conservé pour correction.",
                report.command
            )));
        }
    }

    let message = format!("glm: intégration de {} exécution(s)", runs.len());
    git(&worktree, &["commit", "-q", "-m", &message])?;
    let commit = git(&worktree, &["rev-parse", "HEAD"])?;
    let report = mission_report(proposal, runs, &commit, tests.as_ref());
    let _ = root;

    Ok(MergeResult {
        branch: proposal.branch.clone(),
        commit,
        worktree: proposal.worktree.clone(),
        files: proposal.files.clone(),
        tests,
        report,
    })
}

/// Nettoie le worktree d'intégration (la branche est conservée).
pub fn cleanup_merge_worktree(repo: &Path, worktree: &Path) {
    if let Ok(root) = repository_root(repo) {
        let _ = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["worktree", "remove", "--force"])
            .arg(worktree)
            .output();
    }
}

fn apply_diff(worktree: &Path, diff: &str) -> Result<(), String> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(worktree)
        .args(["apply", "--3way", "--whitespace=nowarn", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(stdin) = child.stdin.as_mut() {
        stdin
            .write_all(diff.as_bytes())
            .map_err(|error| error.to_string())?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!(
            "application du diff échouée : {}",
            stderr.trim().chars().take(400).collect::<String>()
        ))
    }
}

fn diff_files(diff: &str) -> Vec<String> {
    let mut files: Vec<String> = diff
        .lines()
        .filter_map(|line| line.strip_prefix("+++ "))
        .map(|line| line.split('\t').next().unwrap_or(line))
        .map(|path| {
            path.strip_prefix("b/")
                .or_else(|| path.strip_prefix("i/"))
                .or_else(|| path.strip_prefix("w/"))
                .unwrap_or(path)
        })
        .filter(|path| !path.is_empty() && *path != "/dev/null")
        .map(str::to_string)
        .collect();
    files.sort();
    files.dedup();
    files
}

pub fn run_tests(worktree: &Path, command: &str) -> Result<TestReport, AgentError> {
    let started = Instant::now();
    let log_path = worktree.join(format!(".glm-tests-{}.log", started.elapsed().as_nanos()));
    let log = std::fs::File::create(&log_path)?;
    let log_err = log.try_clone()?;
    let mut child = Command::new("sh")
        .arg("-c")
        .arg(command)
        .current_dir(worktree)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err))
        .spawn()?;

    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if started.elapsed() >= TEST_TIMEOUT {
            timed_out = true;
            let _ = child.kill();
            break child.wait().ok();
        }
        std::thread::sleep(Duration::from_millis(150));
    };
    let _ = child.wait();

    let text = std::fs::read_to_string(&log_path).unwrap_or_default();
    let _ = std::fs::remove_file(&log_path);
    let text = text.chars().take(12_000).collect::<String>();
    let exit_code = status.and_then(|status| status.code());
    let success = status.map(|status| status.success()).unwrap_or(false) && !timed_out;

    Ok(TestReport {
        command: command.to_string(),
        success,
        exit_code,
        output: if timed_out {
            format!("Délai de 600 s dépassé.\n{text}")
        } else {
            text
        },
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

fn mission_report(
    proposal: &MergeProposal,
    runs: &[MergeInput],
    commit: &str,
    tests: Option<&TestReport>,
) -> String {
    let mut report = String::from("# Rapport de mission\n\n");
    report.push_str(&format!(
        "- Base : `{}`\n- Branche d'intégration : `{}`\n- Commit : `{}`\n",
        &proposal.base[..proposal.base.len().min(12)],
        proposal.branch,
        &commit[..commit.len().min(12)]
    ));
    report.push_str(&format!("- Worktree : `{}`\n", proposal.worktree));
    report.push_str("\n## Sous-tâches\n\n");
    for run in runs {
        report.push_str(&format!("- `{}` — {}\n", run.run_id, run.task));
    }
    report.push_str("\n## Fichiers modifiés\n\n");
    for file in &proposal.files {
        report.push_str(&format!("- {file}\n"));
    }
    if let Some(report_tests) = tests {
        report.push_str(&format!(
            "\n## Tests\n\n`{}` — {}{} en {} ms\n\n```\n{}\n```\n",
            report_tests.command,
            if report_tests.success {
                "succès"
            } else {
                "échec"
            },
            report_tests
                .exit_code
                .map(|code| format!(" (code {code})"))
                .unwrap_or_default(),
            report_tests.duration_ms,
            report_tests.output.chars().take(4000).collect::<String>()
        ));
    } else {
        report.push_str("\n## Tests\n\nAucune commande de test configurée.\n");
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prepare_worktree;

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
            "merge-{prefix}{}-{}-{nanos}",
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
        std::fs::write(repo.join("app.txt"), "ligne 1\n").expect("app");
        git(repo, &["add", "."]);
        git(repo, &["commit", "-qm", "init"]);
        directory
    }

    #[test]
    fn merges_independent_diffs_and_runs_tests() {
        let directory = repository();
        let repo = directory.path();
        let first = prepare_worktree(repo, &unique_id("a")).expect("A");
        let second = prepare_worktree(repo, &unique_id("b")).expect("B");
        std::fs::write(first.path.join("a.txt"), "alpha\n").expect("a");
        std::fs::write(second.path.join("b.txt"), "beta\n").expect("b");
        let runs = vec![
            MergeInput {
                run_id: "run-a".into(),
                task: "ajoute a".into(),
                worktree: first.path.clone(),
            },
            MergeInput {
                run_id: "run-b".into(),
                task: "ajoute b".into(),
                worktree: second.path.clone(),
            },
        ];

        let proposal = propose_merge(repo, &runs, Some("test -f a.txt && test -f b.txt"))
            .expect("proposition");
        assert!(proposal.conflicts.is_empty(), "{:?}", proposal.conflicts);
        assert_eq!(proposal.files.len(), 2);
        assert!(proposal.tests.as_ref().expect("tests").success);

        let result = apply_merge(repo, &proposal, &runs, None).expect("merge");
        assert!(result.report.contains("Rapport"));
        assert_eq!(result.commit.len(), 40);

        cleanup_merge_worktree(repo, Path::new(&proposal.worktree));
        crate::remove_worktree(repo, &first.path, &first.branch);
        crate::remove_worktree(repo, &second.path, &second.branch);
    }

    #[test]
    fn reports_conflicts_on_same_file() {
        let directory = repository();
        let repo = directory.path();
        let first = prepare_worktree(repo, &unique_id("a")).expect("A");
        let second = prepare_worktree(repo, &unique_id("b")).expect("B");
        std::fs::write(first.path.join("app.txt"), "ligne 1\nligne A\n").expect("a");
        std::fs::write(second.path.join("app.txt"), "ligne 1\nligne B\n").expect("b");
        let runs = vec![
            MergeInput {
                run_id: "run-a".into(),
                task: "A".into(),
                worktree: first.path.clone(),
            },
            MergeInput {
                run_id: "run-b".into(),
                task: "B".into(),
                worktree: second.path.clone(),
            },
        ];

        let proposal = propose_merge(repo, &runs, None).expect("proposition");
        assert_eq!(proposal.conflicts.len(), 1, "{:?}", proposal.conflicts);
        assert_eq!(proposal.conflicts[0].files, vec!["app.txt".to_string()]);

        cleanup_merge_worktree(repo, Path::new(&proposal.worktree));
        crate::remove_worktree(repo, &first.path, &first.branch);
        crate::remove_worktree(repo, &second.path, &second.branch);
    }

    #[test]
    fn test_report_captures_failure() {
        let directory = tempfile::tempdir().expect("tempdir");
        let report = run_tests(directory.path(), "exit 3").expect("tests");
        assert!(!report.success);
        assert_eq!(report.command, "exit 3");
        assert_eq!(report.exit_code, Some(3));
    }
}
