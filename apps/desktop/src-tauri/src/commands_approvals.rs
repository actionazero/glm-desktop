//! Commandes Tauri : approbations « Toujours autoriser ».

use tauri::State;

use crate::approvals::{self, ApprovalsView};
use crate::state::AppState;

#[tauri::command(async)]
pub fn approvals_list(state: State<'_, AppState>) -> Result<ApprovalsView, String> {
    approvals::view(&state)
}

#[tauri::command(async)]
pub fn approvals_revoke(state: State<'_, AppState>, tool: String) -> Result<(), String> {
    approvals::revoke(&state, &tool)?;
    let _ = state.db.record_audit_event("approval", "revoke", &tool);
    Ok(())
}

#[tauri::command(async)]
pub fn approvals_revoke_all(state: State<'_, AppState>) -> Result<(), String> {
    approvals::revoke_all(&state)?;
    let _ = state
        .db
        .record_audit_event("approval", "revoke_all", "toutes les approbations");
    Ok(())
}

#[tauri::command(async)]
pub fn approvals_set_blacklist(
    state: State<'_, AppState>,
    tool: String,
    blacklisted: bool,
) -> Result<(), String> {
    state
        .db
        .set_tool_blacklist(&tool, blacklisted)
        .map_err(|error| error.to_string())?;
    let action = if blacklisted {
        "blacklist_on"
    } else {
        "blacklist_off"
    };
    let _ = state.db.record_audit_event("approval", action, &tool);
    Ok(())
}
