//! Commandes Tauri : checkpoints Git et rollback.

use tauri::State;

use crate::checkpoints::{self, CheckpointView};
use crate::state::AppState;

#[tauri::command(async)]
pub fn checkpoint_latest(state: State<'_, AppState>, session_id: String) -> Option<CheckpointView> {
    checkpoints::latest(&session_id, &state).map(CheckpointView::from)
}

#[tauri::command(async)]
pub fn checkpoint_rollback(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<String, String> {
    let checkpoint = checkpoints::latest(&session_id, &state)
        .ok_or_else(|| "Aucun checkpoint pour cette session.".to_string())?;
    if checkpoint.rolled_back {
        return Err("Ce checkpoint a déjà été restauré.".into());
    }
    checkpoints::rollback(&state, &checkpoint)
}
