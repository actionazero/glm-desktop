//! Commandes Tauri : mémoire persistante de l'utilisateur (conversations).
//!
//! Distincte de la mémoire FTS5 des Dots (`memories`) : celle-ci est globale,
//! gérée par l'utilisateur ou extraite automatiquement des échanges.

use glm_memory::UserMemory;
use tauri::State;

use crate::state::AppState;

const AUTO_KEY: &str = "memory.autoExtract";
const INJECT_KEY: &str = "memory.inject";

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[tauri::command(async)]
pub fn user_memory_list(
    state: State<'_, AppState>,
    search: Option<String>,
) -> Result<Vec<UserMemory>, String> {
    let search = search.filter(|value| !value.trim().is_empty());
    state
        .db
        .user_memory_list(search.as_deref())
        .map_err(failure)
}

#[tauri::command(async)]
pub fn user_memory_upsert(
    state: State<'_, AppState>,
    content: String,
    category: Option<String>,
    importance: Option<i64>,
    source: Option<String>,
) -> Result<UserMemory, String> {
    let item = state
        .db
        .user_memory_upsert(
            &content,
            category.as_deref().unwrap_or("fact"),
            importance.unwrap_or(3),
            source.as_deref().unwrap_or("manual"),
        )
        .map_err(failure)?;
    crate::memory::spawn_embedding(state.db.clone(), item.id.clone(), item.content.clone());
    Ok(item)
}

/// Souvenirs utilisateur injectés lors de la dernière génération de la
/// session (affichés en chips au-dessus du composer).
#[tauri::command(async)]
pub fn session_injected_memories(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<UserMemory>, String> {
    Ok(state.injected_memories_for(&session_id))
}

#[tauri::command(async)]
pub fn user_memory_delete(state: State<'_, AppState>, memory_id: String) -> Result<(), String> {
    state.db.user_memory_delete(&memory_id).map_err(failure)
}

#[tauri::command(async)]
pub fn user_memory_toggle_pin(
    state: State<'_, AppState>,
    memory_id: String,
) -> Result<bool, String> {
    state.db.user_memory_toggle_pin(&memory_id).map_err(failure)
}

#[tauri::command(async)]
pub fn user_memory_clear(state: State<'_, AppState>) -> Result<usize, String> {
    state.db.user_memory_clear().map_err(failure)
}

/// Active/désactive l'auto-mémorisation (`kind = "auto"`) ou l'injection
/// (`kind = "inject"`). Le choix est persisté dans les réglages.
#[tauri::command(async)]
pub fn user_memory_set_enabled(
    state: State<'_, AppState>,
    kind: String,
    enabled: bool,
) -> Result<(), String> {
    let key = match kind.as_str() {
        "auto" => AUTO_KEY,
        "inject" => INJECT_KEY,
        other => return Err(format!("Réglage de mémoire inconnu : {other}")),
    };
    state
        .db
        .set_setting(key, if enabled { "true" } else { "false" })
        .map_err(failure)
}

/// Vrai si l'auto-mémorisation est active (ON par défaut).
pub fn auto_extract_enabled(db: &glm_memory::Db) -> bool {
    db.get_setting(AUTO_KEY)
        .ok()
        .flatten()
        .map(|value| value != "false")
        .unwrap_or(true)
}

/// Vrai si l'injection est active (ON par défaut).
pub fn injection_enabled(db: &glm_memory::Db) -> bool {
    db.get_setting(INJECT_KEY)
        .ok()
        .flatten()
        .map(|value| value != "false")
        .unwrap_or(true)
}
