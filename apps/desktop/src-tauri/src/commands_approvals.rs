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
    approvals::revoke(&state, &tool)
}

#[tauri::command(async)]
pub fn approvals_revoke_all(state: State<'_, AppState>) -> Result<(), String> {
    approvals::revoke_all(&state)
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
        .map_err(|error| error.to_string())
}
