//! Commandes Tauri : pièces jointes (ingestion et gestion).

use std::path::Path;

use glm_memory::Attachment;
use tauri::State;

use crate::attachments;
use crate::state::AppState;

#[tauri::command]
pub fn ingest_attachment(
    state: State<'_, AppState>,
    session_id: String,
    path: String,
) -> Result<Attachment, String> {
    let file = Path::new(&path);
    let metadata = std::fs::metadata(file).map_err(|error| error.to_string())?;
    let (kind, text) = attachments::extract(file)?;
    let name = file
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "fichier".to_string());

    state
        .db
        .add_attachment(&session_id, &name, &path, &kind, metadata.len(), &text)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn list_attachments(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<Attachment>, String> {
    state
        .db
        .list_attachments(&session_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn delete_attachment(state: State<'_, AppState>, attachment_id: String) -> Result<(), String> {
    state
        .db
        .delete_attachment(&attachment_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn attachment_text(
    state: State<'_, AppState>,
    attachment_id: String,
) -> Result<String, String> {
    state
        .db
        .attachment_text(&attachment_id)
        .map_err(|error| error.to_string())
}
