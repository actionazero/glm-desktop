//! Commandes Tauri du panneau terminal.

use tauri::{AppHandle, State};

use crate::state::AppState;
use crate::terminal::TerminalView;

#[tauri::command(async)]
pub fn terminal_create(
    app: AppHandle,
    state: State<'_, AppState>,
    cwd: Option<String>,
    cols: u16,
    rows: u16,
) -> Result<TerminalView, String> {
    state.terminal.create(app, cwd, cols, rows)
}

#[tauri::command(async)]
pub fn terminal_write(state: State<'_, AppState>, id: String, data: String) -> Result<(), String> {
    state.terminal.write(&id, &data)
}

#[tauri::command(async)]
pub fn terminal_resize(
    state: State<'_, AppState>,
    id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    state.terminal.resize(&id, cols, rows)
}

#[tauri::command(async)]
pub fn terminal_close(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.terminal.close(&id);
    Ok(())
}

#[tauri::command(async)]
pub fn terminal_cwd(state: State<'_, AppState>, id: String) -> Option<String> {
    state.terminal.cwd(&id)
}
