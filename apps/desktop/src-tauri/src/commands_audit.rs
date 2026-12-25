//! Commandes Tauri : journal d'audit (événements système et appels d'outils).

use glm_memory::{AuditChainReport, AuditEvent, AuditToolCall};
use tauri::State;

use crate::state::AppState;

#[tauri::command(async)]
pub fn audit_events(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<AuditEvent>, String> {
    state
        .db
        .list_audit_events(limit.unwrap_or(100))
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn audit_tool_calls(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<AuditToolCall>, String> {
    state
        .db
        .list_recent_tool_calls(limit.unwrap_or(200))
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn audit_verify(state: State<'_, AppState>) -> Result<AuditChainReport, String> {
    state
        .db
        .verify_audit_chain()
        .map_err(|error| error.to_string())
}
