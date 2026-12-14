//! Commandes Tauri : import de conversations (ChatGPT, Claude, GLM) — M14.

use std::path::Path;

use glm_memory::{ImportFormat, ImportPreview, ImportReport};
use serde::Serialize;
use tauri::State;

use crate::state::AppState;

const MAX_IMPORT_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreviewResponse {
    pub file: String,
    pub format: String,
    pub items: Vec<ImportPreview>,
    pub total: usize,
    pub duplicates: usize,
    pub new_count: usize,
}

fn format_or_auto(value: Option<&str>) -> Result<ImportFormat, String> {
    let value = value.unwrap_or("auto");
    ImportFormat::parse(value)
        .ok_or_else(|| format!("Format inconnu : {value} (auto, chatgpt, claude, glm)"))
}

fn read_export(path: &str) -> Result<String, String> {
    let path = Path::new(path);
    if !path.is_file() {
        return Err(format!("Fichier introuvable : {}", path.display()));
    }
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("Fichier inaccessible : {error}"))?;
    if metadata.len() > MAX_IMPORT_BYTES {
        return Err(format!(
            "Fichier trop volumineux ({} Mio maximum).",
            MAX_IMPORT_BYTES / 1024 / 1024
        ));
    }
    std::fs::read_to_string(path).map_err(|error| format!("Lecture impossible : {error}"))
}

fn parse_file(
    path: &str,
    format: Option<&str>,
) -> Result<(Vec<glm_memory::ImportedConversation>, String), String> {
    let format = format_or_auto(format)?;
    let text = read_export(path)?;
    let conversations = glm_memory::parse_export(&text, format)
        .map_err(|error| format!("Import impossible : {error}"))?;
    let detected = conversations
        .first()
        .map(|conversation| conversation.source.clone())
        .unwrap_or_else(|| format.as_str().to_string());
    Ok((conversations, detected))
}

#[tauri::command(async)]
pub fn conversations_preview(
    state: State<'_, AppState>,
    path: String,
    format: Option<String>,
) -> Result<ImportPreviewResponse, String> {
    let (conversations, detected) = parse_file(&path, format.as_deref())?;
    let items = state
        .db
        .import_preview(&conversations)
        .map_err(|error| error.to_string())?;
    let duplicates = items.iter().filter(|item| item.duplicate).count();
    Ok(ImportPreviewResponse {
        file: path,
        format: detected,
        total: items.len(),
        duplicates,
        new_count: items.len().saturating_sub(duplicates),
        items,
    })
}

#[tauri::command(async)]
pub fn conversations_import(
    state: State<'_, AppState>,
    path: String,
    format: Option<String>,
) -> Result<ImportReport, String> {
    let (conversations, _) = parse_file(&path, format.as_deref())?;
    state
        .db
        .import_conversations(&conversations)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHATGPT: &str = r#"[{
      "id": "conv-ui-1",
      "title": "Test UI",
      "create_time": 1714550400.0,
      "update_time": 1714550500.0,
      "current_node": "a",
      "mapping": {
        "u": {"id": "u", "parent": null, "children": ["a"], "message": {
          "author": {"role": "user"}, "content": {"content_type": "text", "parts": ["Bonjour"]},
          "create_time": 1714550400.0}},
        "a": {"id": "a", "parent": "u", "children": [], "message": {
          "author": {"role": "assistant"}, "content": {"content_type": "text", "parts": ["Salut"]},
          "create_time": 1714550500.0}}
      }
    }]"#;

    #[test]
    fn parses_files_and_rejects_invalid_paths() {
        let directory = tempfile::tempdir().expect("répertoire");
        let file = directory.path().join("conversations.json");
        std::fs::write(&file, CHATGPT).expect("écriture");
        let (conversations, format) =
            parse_file(file.to_str().expect("UTF-8"), Some("auto")).expect("analyse");
        assert_eq!(format, "chatgpt");
        assert_eq!(conversations.len(), 1);
        assert_eq!(conversations[0].messages.len(), 2);
        assert!(parse_file("/chemin/absent/glm.json", None).is_err());
        assert!(format_or_auto(Some("inconnu")).is_err());
    }

    #[test]
    fn rejects_oversized_files() {
        let directory = tempfile::tempdir().expect("répertoire");
        let file = directory.path().join("gros.json");
        let handle = std::fs::File::create(&file).expect("création");
        handle.set_len(MAX_IMPORT_BYTES + 1).expect("taille");
        let error = read_export(file.to_str().expect("UTF-8")).expect_err("trop gros");
        assert!(error.contains("trop volumineux"));
    }
}
