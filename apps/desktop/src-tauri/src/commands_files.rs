//! Commandes Tauri : pièces jointes (ingestion et gestion).

use std::path::{Path, PathBuf};
use std::process::Command;

use glm_memory::Attachment;
use tauri::State;

use crate::attachments;
use crate::state::AppState;

#[tauri::command(async)]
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

#[tauri::command(async)]
pub fn list_attachments(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<Attachment>, String> {
    state
        .db
        .list_attachments(&session_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn delete_attachment(state: State<'_, AppState>, attachment_id: String) -> Result<(), String> {
    state
        .db
        .delete_attachment(&attachment_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn attachment_text(
    state: State<'_, AppState>,
    attachment_id: String,
) -> Result<String, String> {
    state
        .db
        .attachment_text(&attachment_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn paste_clipboard_image(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Option<Attachment>, String> {
    let types = match Command::new("wl-paste").arg("--list-types").output() {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).into_owned()
        }
        _ => return Ok(None),
    };
    let mime = ["image/png", "image/jpeg"]
        .into_iter()
        .find(|candidate| types.lines().any(|line| line.trim() == *candidate));
    let Some(mime) = mime else {
        return Ok(None);
    };

    let output = Command::new("wl-paste")
        .arg("--type")
        .arg(mime)
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() || output.stdout.is_empty() {
        return Ok(None);
    }

    let directory = glm_core::data_dir().join("attachments");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let extension = if mime == "image/png" { "png" } else { "jpg" };
    let name = format!("collage-{}.{extension}", glm_memory::now_ms());
    let path = directory.join(&name);
    std::fs::write(&path, &output.stdout).map_err(|error| error.to_string())?;

    let (kind, text) = attachments::extract(&path)?;
    state
        .db
        .add_attachment(
            &session_id,
            &name,
            &path.to_string_lossy(),
            &kind,
            output.stdout.len() as u64,
            &text,
        )
        .map(Some)
        .map_err(|error| error.to_string())
}

/// Écrit un fichier texte (export d'artifact) sous le répertoire personnel.
#[tauri::command(async)]
pub fn save_text_file(path: String, content: String) -> Result<String, String> {
    let requested = PathBuf::from(path);
    let Some(file_name) = requested.file_name() else {
        return Err("Nom de fichier invalide.".into());
    };
    let parent = requested
        .parent()
        .ok_or_else(|| "Dossier invalide.".to_string())?;
    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let parent = std::fs::canonicalize(parent).map_err(|error| error.to_string())?;

    let home = std::env::var_os("HOME").map(PathBuf::from);
    if let Some(home) = home {
        let home = std::fs::canonicalize(home).unwrap_or_else(|_| PathBuf::from("/"));
        if !parent.starts_with(&home) {
            return Err("Export autorisé uniquement dans votre répertoire personnel.".into());
        }
    }

    let target = parent.join(file_name);
    std::fs::write(&target, content).map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().into_owned())
}

/// Résout une mention `@chemin` du composer : fichier relatif au domicile,
/// absolu ou avec `~`, en restant dans le répertoire personnel.
#[tauri::command(async)]
pub fn resolve_mention_path(token: String) -> Option<String> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let cleaned = token.trim().trim_start_matches('@');
    if cleaned.is_empty() {
        return None;
    }
    let candidate = if let Some(rest) = cleaned.strip_prefix("~/") {
        home.join(rest)
    } else if cleaned.starts_with('/') {
        PathBuf::from(cleaned)
    } else {
        home.join(cleaned)
    };
    let canonical = candidate.canonicalize().ok()?;
    if !canonical.starts_with(&home) || !canonical.is_file() {
        return None;
    }
    Some(canonical.to_string_lossy().into_owned())
}
