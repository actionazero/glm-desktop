//! Checkpoints Git automatiques avant modification et rollback.

use std::path::Path;
use std::process::Command;

use glm_memory::AgentCheckpoint;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};

use crate::state::AppState;

pub const EVENT_CHECKPOINT: &str = "checkpoint://created";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointView {
    pub id: String,
    pub session_id: String,
    pub message_id: String,
    pub repo: String,
    pub commit: String,
    pub short: String,
    pub created_at: i64,
    pub rolled_back: bool,
}

impl From<AgentCheckpoint> for CheckpointView {
    fn from(value: AgentCheckpoint) -> Self {
        Self {
            id: value.id,
            session_id: value.session_id,
            message_id: value.message_id,
            repo: value.repo,
            short: value.commit_sha.chars().take(7).collect(),
            commit: value.commit_sha,
            created_at: value.created_at,
            rolled_back: value.rolled_back,
        }
    }
}

fn git(cwd: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .output()
        .map_err(|error| format!("git : {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub fn repository_root(cwd: &str) -> Option<String> {
    git(cwd, &["rev-parse", "--show-toplevel"])
        .ok()
        .filter(|value| !value.is_empty())
}

fn repo_is_clean(repo: &str) -> bool {
    git(repo, &["status", "--porcelain"])
        .map(|value| value.trim().is_empty())
        .unwrap_or(false)
}

/// Crée un checkpoint si le dépôt est propre, une seule fois par message.
pub fn ensure_checkpoint<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    session_id: &str,
    message_id: &str,
    cwd: &str,
) -> Option<AgentCheckpoint> {
    let repo = repository_root(cwd)?;
    if let Ok(Some(existing)) = state.db.checkpoint_for_message(message_id, &repo) {
        return Some(existing);
    }
    if !repo_is_clean(&repo) {
        return None;
    }
    let sha = git(&repo, &["rev-parse", "HEAD"]).ok()?;
    if sha.is_empty() {
        return None;
    }
    let checkpoint = state
        .db
        .create_agent_checkpoint(session_id, message_id, &repo, &sha)
        .ok()?;
    let _ = app.emit(EVENT_CHECKPOINT, CheckpointView::from(checkpoint.clone()));
    Some(checkpoint)
}

/// CWD pertinent pour un outil de modification.
pub fn tool_cwd(state: &AppState, tool: &str, arguments: &serde_json::Value) -> Option<String> {
    if let Some(cwd) = arguments.get("cwd").and_then(|value| value.as_str()) {
        return Some(cwd.to_string());
    }
    if let Some(path) = arguments.get("path").and_then(|value| value.as_str()) {
        let parent = Path::new(path)
            .parent()
            .filter(|value| !value.as_os_str().is_empty())
            .map(|value| value.to_string_lossy().into_owned());
        if parent.is_some() {
            return parent;
        }
    }
    let _ = tool;
    state
        .db
        .get_setting(crate::commands_settings::WORKING_DIR_KEY)
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| std::env::var("HOME").ok())
}

pub fn rollback(state: &AppState, checkpoint: &AgentCheckpoint) -> Result<String, String> {
    git(
        &checkpoint.repo,
        &["reset", "--hard", &checkpoint.commit_sha],
    )?;
    state
        .db
        .mark_checkpoint_rolled_back(&checkpoint.id)
        .map_err(|error| error.to_string())?;
    Ok(format!(
        "Rollback effectué vers {} dans {}.",
        checkpoint.commit_sha.chars().take(7).collect::<String>(),
        checkpoint.repo
    ))
}

pub fn latest(session_id: &str, state: &AppState) -> Option<AgentCheckpoint> {
    state.db.latest_agent_checkpoint(session_id).ok().flatten()
}

/// Vrai si l'outil peut modifier des fichiers.
pub fn is_write_tool(tool: &str, security: Option<&str>) -> bool {
    matches!(tool, "edit_file" | "write_file")
        || matches!(security, Some("write") | Some("destructive"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_memory::Db;

    fn git_run(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .expect("git");
        assert!(status.success());
    }

    #[test]
    fn rollback_restores_head_and_marks_checkpoint() {
        let dir = tempfile::tempdir().expect("dossier");
        git_run(dir.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(dir.path().join("file.txt"), "avant\n").expect("fichier");
        git_run(dir.path(), &["add", "."]);
        git_run(
            dir.path(),
            &[
                "-c",
                "user.email=t@e",
                "-c",
                "user.name=T",
                "commit",
                "-qm",
                "init",
            ],
        );
        let repo = dir.path().to_string_lossy().into_owned();
        let sha = git(&repo, &["rev-parse", "HEAD"]).expect("sha");
        let db = Db::open_in_memory().expect("base");
        let checkpoint = db
            .create_agent_checkpoint("s1", "m1", &repo, &sha)
            .expect("checkpoint");
        std::fs::write(dir.path().join("file.txt"), "après\n").expect("modification");

        let state = crate::state::AppState::new(Db::open_in_memory().expect("base"));
        let result = rollback(&state, &checkpoint).expect("rollback");
        assert!(result.contains("Rollback"));
        assert_eq!(
            std::fs::read_to_string(dir.path().join("file.txt")).expect("fichier"),
            "avant\n"
        );
    }

    #[test]
    fn detects_repository_root_and_write_tools() {
        let dir = tempfile::tempdir().expect("dossier");
        git_run(dir.path(), &["init", "-q", "-b", "main"]);
        assert_eq!(
            repository_root(&dir.path().to_string_lossy()),
            Some(dir.path().to_string_lossy().into_owned())
        );
        assert!(is_write_tool("edit_file", None));
        assert!(is_write_tool("run_command", Some("destructive")));
        assert!(!is_write_tool("run_command", Some("safe")));
    }
}
