//! Commandes Tauri : instructions de projet (`AGENTS.md` / `.glm/AGENTS.md`).

use std::path::PathBuf;

use tauri::State;

use crate::project_instructions::{self, ProjectInstructionsView};
use crate::state::AppState;

fn resolve_directory(
    state: &AppState,
    directory: Option<String>,
) -> Result<Option<PathBuf>, String> {
    let raw = match directory
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        Some(value) => Some(value),
        None => crate::commands_settings::load_working_dir(&state.db)?,
    };
    let Some(raw) = raw else {
        return Ok(None);
    };
    let canonical = std::fs::canonicalize(&raw)
        .map_err(|error| format!("Dossier introuvable : {raw} ({error})"))?;
    if !canonical.is_dir() {
        return Err(format!("Ce n'est pas un répertoire : {raw}"));
    }
    Ok(Some(canonical))
}

#[tauri::command(async)]
pub fn project_instructions_get(
    state: State<'_, AppState>,
    directory: Option<String>,
) -> Result<Option<ProjectInstructionsView>, String> {
    let Some(directory) = resolve_directory(&state, directory)? else {
        return Ok(None);
    };
    project_instructions::view_for_directory(&directory).map(Some)
}

#[tauri::command(async)]
pub fn project_instructions_save(
    state: State<'_, AppState>,
    directory: Option<String>,
    content: String,
) -> Result<ProjectInstructionsView, String> {
    let directory = resolve_directory(&state, directory)?
        .ok_or_else(|| "Aucun dossier de travail sélectionné.".to_string())?;
    project_instructions::save_for_directory(&directory, &content)
}
