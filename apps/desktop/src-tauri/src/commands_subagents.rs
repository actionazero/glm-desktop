//! Commandes Tauri : sous-agents.

use tauri::State;

use crate::state::AppState;
use crate::subagents::SubagentView;

#[tauri::command]
pub async fn subagents_list(state: State<'_, AppState>) -> Result<Vec<SubagentView>, String> {
    Ok(state.subagents.list().await)
}

#[tauri::command]
pub fn subagent_cancel(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    Ok(state.subagents.cancel(&id))
}
