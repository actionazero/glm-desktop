//! Commandes Tauri : bibliothèque de prompts réutilisables (M13).

use tauri::State;

use crate::state::AppState;

#[tauri::command(async)]
pub fn prompts_list(state: State<'_, AppState>) -> Result<Vec<glm_memory::Prompt>, String> {
    state.db.list_prompts().map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn prompt_save(
    state: State<'_, AppState>,
    prompt: glm_memory::PromptInput,
) -> Result<glm_memory::Prompt, String> {
    state
        .db
        .save_prompt(&prompt)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn prompt_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state
        .db
        .delete_prompt(&id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn prompt_duplicate(
    state: State<'_, AppState>,
    id: String,
) -> Result<glm_memory::Prompt, String> {
    state
        .db
        .duplicate_prompt(&id)
        .map_err(|error| error.to_string())
}

/// Exporte toute la bibliothèque en JSON (sans secret : il n'y en a pas).
#[tauri::command(async)]
pub fn prompts_export(state: State<'_, AppState>) -> Result<String, String> {
    let prompts = state.db.list_prompts().map_err(|error| error.to_string())?;
    serde_json::to_string_pretty(&prompts).map_err(|error| error.to_string())
}

/// Importe un tableau JSON de prompts ; les identifiants sont régénérés.
#[tauri::command(async)]
pub fn prompts_import(
    state: State<'_, AppState>,
    json: String,
) -> Result<Vec<glm_memory::Prompt>, String> {
    if json.len() > 2 * 1024 * 1024 {
        return Err("Fichier d'import trop volumineux (2 Mio maximum).".into());
    }
    let inputs: Vec<glm_memory::PromptInput> =
        serde_json::from_str(&json).map_err(|error| format!("JSON invalide : {error}"))?;
    state
        .db
        .import_prompts(&inputs)
        .map_err(|error| error.to_string())
}
