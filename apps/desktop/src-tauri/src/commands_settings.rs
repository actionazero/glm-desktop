//! Commandes Tauri : réglages, données, doctor.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use serde::Serialize;
use tauri::State;

use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbStats {
    pub database_bytes: u64,
    pub sessions: i64,
    pub messages: i64,
    pub attachments: i64,
    pub memories: i64,
    pub data_dir: String,
}

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<BTreeMap<String, String>, String> {
    state.db.all_settings().map_err(failure)
}

#[tauri::command]
pub fn set_setting(state: State<'_, AppState>, key: String, value: String) -> Result<(), String> {
    const PREFIXES: [&str; 10] = [
        "general.",
        "appearance.",
        "voice.",
        "providers.",
        "privacy.",
        "integrations.",
        "fleet.",
        "shortcuts.",
        "models.",
        "notifications.",
    ];
    if !PREFIXES.iter().any(|prefix| key.starts_with(prefix)) {
        return Err(format!("Clé de réglage inconnue : {key}"));
    }
    state.db.set_setting(&key, &value).map_err(failure)
}

#[tauri::command]
pub fn db_stats(state: State<'_, AppState>) -> Result<DbStats, String> {
    let (sessions, messages, attachments, memories) = state.db.counts().map_err(failure)?;
    let data_dir = glm_core::data_dir();
    let database_bytes = std::fs::metadata(data_dir.join(glm_memory::DATABASE_FILE))
        .map(|meta| meta.len())
        .unwrap_or(0);
    Ok(DbStats {
        database_bytes,
        sessions,
        messages,
        attachments,
        memories,
        data_dir: data_dir.to_string_lossy().into_owned(),
    })
}

fn run_cli(args: &[&str]) -> Result<String, String> {
    let candidates = ["glm", "/usr/bin/glm"];
    let mut last_error = String::new();
    for candidate in candidates {
        match Command::new(candidate).args(args).output() {
            Ok(output) => {
                let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
                text.push_str(&String::from_utf8_lossy(&output.stderr));
                return Ok(text);
            }
            Err(error) => last_error = error.to_string(),
        }
    }
    Err(format!("CLI glm introuvable : {last_error}"))
}

#[tauri::command]
pub fn run_doctor() -> Result<String, String> {
    run_cli(&["doctor"])
}

#[tauri::command]
pub fn run_benchmark() -> Result<String, String> {
    run_cli(&["doctor", "benchmark"])
}

#[tauri::command]
pub fn export_data(state: State<'_, AppState>) -> Result<String, String> {
    let settings = state.db.all_settings().map_err(failure)?;
    let providers = state.db.list_providers().map_err(failure)?;
    let bots = state.db.list_bots().map_err(failure)?;
    let memories = state.db.list_memories(10_000).map_err(failure)?;
    let sessions = state.db.list_sessions().map_err(failure)?;
    let mut conversations = Vec::new();
    for session in &sessions {
        let messages = state.db.list_messages(&session.id).map_err(failure)?;
        conversations.push(serde_json::json!({
            "session": session,
            "messages": messages,
        }));
    }
    let export = serde_json::json!({
        "app": "GLM Desktop",
        "version": glm_core::APP_VERSION,
        "exportedAt": glm_memory::now_ms(),
        "settings": settings,
        "providers": providers,
        "bots": bots,
        "memories": memories,
        "conversations": conversations,
    });
    serde_json::to_string_pretty(&export).map_err(failure)
}

#[tauri::command]
pub fn purge_attachments(state: State<'_, AppState>) -> Result<usize, String> {
    let paths = state.db.delete_all_attachments().map_err(failure)?;
    let mut removed = 0;
    for path in paths {
        if std::fs::remove_file(PathBuf::from(path)).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

#[tauri::command]
pub fn cleanup_fleet_worktrees(state: State<'_, AppState>) -> Result<usize, String> {
    let runs = state.db.list_agent_runs().map_err(failure)?;
    let mut cleaned = 0;
    for run in runs {
        if matches!(run.status.as_str(), "done" | "failed" | "stopped") && !run.worktree.is_empty()
        {
            glm_agents::remove_worktree(
                std::path::Path::new(&run.repo),
                std::path::Path::new(&run.worktree),
                &run.branch,
            );
            state.db.delete_agent_run(&run.id).map_err(failure)?;
            cleaned += 1;
        }
    }
    Ok(cleaned)
}

#[tauri::command]
pub fn set_integration_key(name: String, key: String) -> Result<(), String> {
    if key.trim().is_empty() {
        return crate::secrets::delete(&format!("integration-{name}"));
    }
    crate::secrets::store(
        &format!("integration-{name}"),
        &format!("GLM Desktop — intégration {name}"),
        key.trim(),
    )
}

#[tauri::command]
pub fn clear_integration_key(name: String) -> Result<(), String> {
    crate::secrets::delete(&format!("integration-{name}"))
}
