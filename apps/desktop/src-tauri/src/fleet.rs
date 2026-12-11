//! Exécution de la flotte : worktrees isolés, processus d'agents, diffs.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use glm_agents::{compute_diff, prepare_worktree, AgentKind};
use glm_memory::AgentRun;
use serde_json::Value;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::state::AppState;

pub const EVENT_UPDATE: &str = "fleet://update";
const MAX_OUTPUT_CHARS: usize = 150_000;
const FLUSH_INTERVAL: Duration = Duration::from_millis(800);

/// Suivi des exécutions en cours (jetons d'annulation).
#[derive(Default)]
pub struct FleetManager {
    cancels: Mutex<HashMap<String, CancellationToken>>,
}

impl FleetManager {
    pub fn insert(&self, run_id: String, token: CancellationToken) {
        if let Ok(mut cancels) = self.cancels.lock() {
            cancels.insert(run_id, token);
        }
    }

    pub fn cancel(&self, run_id: &str) -> bool {
        self.cancels
            .lock()
            .ok()
            .and_then(|cancels| cancels.get(run_id).cloned())
            .map(|token| {
                token.cancel();
                true
            })
            .unwrap_or(false)
    }

    pub fn cancel_all(&self) {
        if let Ok(cancels) = self.cancels.lock() {
            for token in cancels.values() {
                token.cancel();
            }
        }
    }

    pub fn remove(&self, run_id: &str) {
        if let Ok(mut cancels) = self.cancels.lock() {
            cancels.remove(run_id);
        }
    }
}

/// Prépare un worktree par agent puis lance les processus en parallèle.
pub fn start_fleet(
    app: AppHandle,
    state: &AppState,
    repo: &str,
    task: &str,
    agents: &[String],
) -> Result<Vec<AgentRun>, String> {
    let task = task.trim();
    if task.is_empty() {
        return Err("La mission est vide.".into());
    }

    let mut kinds = Vec::new();
    for agent in agents {
        let kind = AgentKind::from_id(agent).ok_or_else(|| format!("Agent inconnu : {agent}"))?;
        kinds.push(kind);
    }
    if kinds.is_empty() {
        return Err("Sélectionnez au moins un agent.".into());
    }

    let root =
        glm_agents::adapter::repository_root(Path::new(repo)).map_err(|error| error.to_string())?;
    let root_text = root.to_string_lossy().into_owned();

    let mut runs = Vec::new();
    for kind in kinds {
        let run = state
            .db
            .create_agent_run(&root_text, kind.id(), task, "", "")
            .map_err(|error| error.to_string())?;

        let worktree = match prepare_worktree(&root, &run.id) {
            Ok(worktree) => worktree,
            Err(error) => {
                let _ = state.db.delete_agent_run(&run.id);
                return Err(format!(
                    "Impossible de créer le worktree pour {} : {error}",
                    kind.name()
                ));
            }
        };
        state
            .db
            .set_agent_run_worktree(&run.id, &worktree.path.to_string_lossy(), &worktree.branch)
            .map_err(|error| error.to_string())?;
        let run = state
            .db
            .get_agent_run(&run.id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "Exécution introuvable.".to_string())?;

        spawn_run(app.clone(), state.clone(), run.clone(), kind);
        runs.push(run);
    }

    Ok(runs)
}

fn spawn_run(app: AppHandle, state: AppState, run: AgentRun, kind: AgentKind) {
    let cancel = CancellationToken::new();
    state.fleet.insert(run.id.clone(), cancel.clone());

    tauri::async_runtime::spawn(async move {
        let _ = state.db.set_agent_run_status(&run.id, "running");
        emit_run(&app, &state, &run.id);

        let (binary, args) = kind.build_command(&run.task);
        let mut command = Command::new(&binary);
        command
            .args(&args)
            .current_dir(&run.worktree)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                let message = format!("Lancement impossible ({binary}) : {error}");
                finish(&state, &app, &run, "failed", None, &message);
                return;
            }
        };

        let (sender, mut receiver) = mpsc::unbounded_channel::<String>();
        if let Some(stdout) = child.stdout.take() {
            let sender = sender.clone();
            tokio::spawn(read_lines(stdout, sender));
        }
        if let Some(stderr) = child.stderr.take() {
            let sender = sender.clone();
            tokio::spawn(read_lines(stderr, sender));
        }
        drop(sender);

        let mut output = String::new();
        let mut stopped = false;
        let mut last_flush = Instant::now();

        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    stopped = true;
                    let _ = child.start_kill();
                    break;
                }
                line = receiver.recv() => {
                    match line {
                        Some(line) => {
                            let text = display_line(&line);
                            if let Some(text) = text {
                                output.push_str(&text);
                                output.push('\n');
                                truncate_output(&mut output);
                            }
                            if last_flush.elapsed() >= FLUSH_INTERVAL {
                                let _ = state.db.update_agent_run_output(&run.id, &output);
                                last_flush = Instant::now();
                            }
                        }
                        None => break,
                    }
                }
            }
        }

        let exit_code = child.wait().await.ok().and_then(|status| status.code());
        let diff = compute_diff(Path::new(&run.worktree)).unwrap_or_default();
        let status = if stopped {
            "stopped"
        } else if exit_code == Some(0) {
            "done"
        } else {
            "failed"
        };

        let _ = state.db.finish_agent_run(
            &run.id,
            status,
            exit_code,
            &output,
            &diff.text,
            diff.files_changed,
            diff.insertions,
            diff.deletions,
        );
        state.fleet.remove(&run.id);
        crate::notifications::notify_if_enabled(
            &state.db,
            "Agent terminé",
            &format!("{} · {}", agent_label(status), run.agent),
        );
        emit_run(&app, &state, &run.id);
    });
}

fn agent_label(status: &str) -> &str {
    match status {
        "done" => "Mission réussie",
        "stopped" => "Mission arrêtée",
        _ => "Mission en échec",
    }
}

fn finish(
    state: &AppState,
    app: &AppHandle,
    run: &AgentRun,
    status: &str,
    exit_code: Option<i32>,
    output: &str,
) {
    let _ = state
        .db
        .finish_agent_run(&run.id, status, exit_code, output, "", 0, 0, 0);
    state.fleet.remove(&run.id);
    emit_run(app, state, &run.id);
}

async fn read_lines<R: AsyncRead + Unpin>(reader: R, sender: mpsc::UnboundedSender<String>) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if sender.send(line).is_err() {
            break;
        }
    }
}

fn emit_run(app: &AppHandle, state: &AppState, run_id: &str) {
    if let Ok(Some(run)) = state.db.get_agent_run(run_id) {
        let _ = app.emit(EVENT_UPDATE, run);
    }
}

/// Transforme une ligne de sortie (souvent du JSON) en texte lisible.
fn display_line(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        match value.get("type").and_then(Value::as_str) {
            Some("text") => {
                return value
                    .pointer("/part/text")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .filter(|text| !text.trim().is_empty());
            }
            Some("tool_use") => {
                let tool = value
                    .pointer("/part/tool")
                    .and_then(Value::as_str)
                    .unwrap_or("outil");
                return Some(format!("[outil] {tool}"));
            }
            Some("step_finish") => {
                let tokens = value
                    .pointer("/part/tokens")
                    .cloned()
                    .unwrap_or(Value::Null);
                let cost = value
                    .pointer("/part/cost")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let input = tokens.get("input").and_then(Value::as_u64).unwrap_or(0);
                let output = tokens.get("output").and_then(Value::as_u64).unwrap_or(0);
                if input == 0 && output == 0 && cost == 0.0 {
                    return None;
                }
                return Some(format!(
                    "[tokens {input} entrée / {output} sortie · {cost:.4} $]"
                ));
            }
            Some("error") => {
                let message = value
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .unwrap_or("erreur");
                return Some(format!("[erreur] {message}"));
            }
            Some("step_start") => return None,
            _ => {}
        }
    }
    Some(trimmed.to_string())
}

fn truncate_output(output: &mut String) {
    if output.chars().count() <= MAX_OUTPUT_CHARS {
        return;
    }
    let keep: String = output
        .chars()
        .skip(output.chars().count() - MAX_OUTPUT_CHARS / 2)
        .collect();
    *output = keep;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_opencode_events() {
        let text = display_line(r#"{"type":"text","part":{"text":"Bonjour"}}"#).expect("texte");
        assert_eq!(text, "Bonjour");

        let tool = display_line(r#"{"type":"tool_use","part":{"tool":"write"}}"#).expect("outil");
        assert!(tool.contains("write"));

        let usage = display_line(
            r#"{"type":"step_finish","part":{"cost":0.0042,"tokens":{"input":120,"output":40}}}"#,
        )
        .expect("usage");
        assert!(usage.contains("120"));
        assert!(usage.contains("0.0042"));
    }

    #[test]
    fn keeps_plain_output() {
        assert_eq!(display_line("hello"), Some("hello".into()));
        assert_eq!(display_line("   "), None);
    }
}
