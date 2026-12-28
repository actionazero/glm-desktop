//! Commandes Tauri : bibliothèque de documents (ingestion, recherche, quota).

use std::path::Path;

use glm_memory::{Document, DocumentHit, DocumentStats};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::documents::{self, EmbeddingConfig};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentIngestReport {
    pub documents: Vec<Document>,
    pub failed: Vec<String>,
}

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

#[tauri::command(async)]
pub fn documents_list(state: State<'_, AppState>) -> Result<Vec<Document>, String> {
    state.db.list_documents().map_err(failure)
}

#[tauri::command(async)]
pub fn documents_stats(state: State<'_, AppState>) -> Result<DocumentStats, String> {
    documents::stats(&state.db)
}

/// Ingère une liste de fichiers, séquentiellement, avec un événement de
/// progression par document (`documents://progress`).
#[tauri::command]
pub async fn documents_ingest(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<DocumentIngestReport, String> {
    let guard = state.documents_lock.lock().await;
    let config = EmbeddingConfig::load(&state.db);
    let total = paths.len();
    let mut documents = Vec::new();
    let mut failed = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        match documents::ingest_path(
            &state.db,
            Path::new(path),
            &config,
            Some(&app),
            index,
            total,
        )
        .await
        {
            Ok(document) => documents.push(document),
            Err(error) => {
                documents::mark_failed(Some(&app), &file_name(path), &error, index, total);
                failed.push(format!("{} : {error}", file_name(path)));
            }
        }
    }
    drop(guard);
    Ok(DocumentIngestReport { documents, failed })
}

/// Réindexe un document ou tout le corpus.
#[tauri::command]
pub async fn documents_reindex(
    app: AppHandle,
    state: State<'_, AppState>,
    document_id: Option<String>,
    document_ids: Option<Vec<String>>,
) -> Result<DocumentIngestReport, String> {
    let guard = state.documents_lock.lock().await;
    let config = EmbeddingConfig::load(&state.db);
    let all = state.db.list_documents().map_err(failure)?;
    let selected_ids: Option<std::collections::HashSet<String>> =
        document_ids.map(|ids| ids.into_iter().collect());
    let selected: Vec<Document> = all
        .into_iter()
        .filter(|document| match &selected_ids {
            Some(ids) => ids.contains(&document.id),
            None => document_id.as_deref().is_none_or(|id| id == document.id),
        })
        .collect();
    let total = selected.len();
    let mut documents = Vec::new();
    let mut failed = Vec::new();
    for (index, document) in selected.iter().enumerate() {
        match documents::ingest_path(
            &state.db,
            Path::new(&document.path),
            &config,
            Some(&app),
            index,
            total,
        )
        .await
        {
            Ok(updated) => documents.push(updated),
            Err(error) => {
                let _ = state.db.fail_document(&document.id, &error);
                documents::mark_failed(Some(&app), &document.name, &error, index, total);
                failed.push(format!("{} : {error}", document.name));
            }
        }
    }
    drop(guard);
    Ok(DocumentIngestReport { documents, failed })
}

#[tauri::command(async)]
pub fn documents_delete(state: State<'_, AppState>, document_id: String) -> Result<(), String> {
    let Some(document) = state.db.get_document(&document_id).map_err(failure)? else {
        return Err("Document introuvable.".into());
    };
    state.db.delete_document(&document_id).map_err(failure)?;
    documents::remove_web_snapshot(&document);
    Ok(())
}

/// Supprime plusieurs documents et leurs index en une seule opération.
#[tauri::command(async)]
pub fn documents_delete_many(
    state: State<'_, AppState>,
    document_ids: Vec<String>,
) -> Result<usize, String> {
    let mut deleted = 0usize;
    for id in document_ids {
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        let Some(document) = state.db.get_document(id).map_err(failure)? else {
            continue;
        };
        state.db.delete_document(id).map_err(failure)?;
        documents::remove_web_snapshot(&document);
        deleted += 1;
    }
    Ok(deleted)
}

#[tauri::command]
pub async fn documents_search(
    state: State<'_, AppState>,
    query: String,
    top_k: Option<u32>,
    document_id: Option<String>,
    kind: Option<String>,
    tag: Option<String>,
) -> Result<Vec<DocumentHit>, String> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let config = EmbeddingConfig::load(&state.db);
    let limit = top_k
        .unwrap_or_else(|| documents::top_k(&state.db))
        .clamp(1, 50);
    let document_id = document_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let kind = kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let tag = tag
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    documents::search_filtered_collection(&state.db, &query, limit, &config, document_id, kind, tag)
        .await
}

#[tauri::command(async)]
pub fn documents_tags_list(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    state.db.list_all_document_tags().map_err(failure)
}

#[tauri::command(async)]
pub fn documents_set_tags(
    state: State<'_, AppState>,
    document_id: String,
    tags: Vec<String>,
) -> Result<Vec<String>, String> {
    state
        .db
        .set_document_tags(&document_id, &tags)
        .map_err(failure)
}

/// Ajoute, retire ou remplace des collections sur une sélection de documents.
#[tauri::command(async)]
pub fn documents_bulk_tag(
    state: State<'_, AppState>,
    document_ids: Vec<String>,
    tags: Vec<String>,
    action: String,
) -> Result<usize, String> {
    match action.as_str() {
        "add" => state
            .db
            .add_document_tags(&document_ids, &tags)
            .map_err(failure),
        "remove" => state
            .db
            .remove_document_tags(&document_ids, &tags)
            .map_err(failure),
        "replace" => {
            let normalized = glm_memory::normalize_document_tags(&tags);
            let mut affected = 0usize;
            for id in &document_ids {
                if state.db.get_document(id).map_err(failure)?.is_some() {
                    state
                        .db
                        .set_document_tags(id, &normalized)
                        .map_err(failure)?;
                    affected += 1;
                }
            }
            Ok(affected)
        }
        other => Err(format!("Action d'étiquetage inconnue : {other}")),
    }
}

/// Contenu d'un chunk cité (document + seq).
#[tauri::command(async)]
pub fn documents_chunk(
    state: State<'_, AppState>,
    document_id: String,
    seq: u32,
) -> Result<Option<String>, String> {
    state
        .db
        .document_chunk_content(&document_id, seq)
        .map_err(failure)
}

/// Ouvre un document du corpus avec l'application par défaut du bureau./// Ouvre un document du corpus avec l'application par défaut du bureau.
#[tauri::command(async)]
pub fn documents_open_path(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let canonical = documents::open_document(&state.db, &path)?;
    std::process::Command::new("xdg-open")
        .arg(&canonical)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| format!("Ouverture impossible : {error}"))?;
    Ok(())
}

// ---- Dossiers surveillés ---------------------------------------------------

#[tauri::command(async)]
pub fn documents_watch_list(
    state: State<'_, AppState>,
) -> Result<Vec<glm_memory::WatchedFolder>, String> {
    state.db.list_watched_folders().map_err(failure)
}

#[tauri::command(async)]
pub fn documents_watch_add(
    state: State<'_, AppState>,
    path: String,
) -> Result<glm_memory::WatchedFolder, String> {
    let raw = path.trim();
    if raw.is_empty() {
        return Err("Chemin vide.".into());
    }
    let canonical = std::fs::canonicalize(raw)
        .map_err(|error| format!("Dossier introuvable : {raw} ({error})"))?;
    if !canonical.is_dir() {
        return Err(format!("Ce n'est pas un répertoire : {raw}"));
    }
    state
        .db
        .add_watched_folder(&canonical.to_string_lossy())
        .map_err(failure)
}

#[tauri::command(async)]
pub fn documents_watch_remove(state: State<'_, AppState>, folder_id: String) -> Result<(), String> {
    state.db.remove_watched_folder(&folder_id).map_err(failure)
}

#[tauri::command(async)]
pub fn documents_watch_set_enabled(
    state: State<'_, AppState>,
    folder_id: String,
    enabled: bool,
) -> Result<glm_memory::WatchedFolder, String> {
    state
        .db
        .set_watched_folder_enabled(&folder_id, enabled)
        .map_err(failure)
}

#[tauri::command]
pub async fn documents_watch_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    folder_id: Option<String>,
) -> Result<Vec<crate::watched_folders::WatchScanResult>, String> {
    Ok(
        crate::watched_folders::scan_enabled_folders(&state, Some(&app), folder_id.as_deref())
            .await,
    )
}

/// Capture une page web (texte lisible + snapshot Markdown local) et l'indexe
/// dans la bibliothèque de documents.
#[tauri::command]
pub async fn documents_ingest_url(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
) -> Result<Document, String> {
    let url = documents::validate_web_url(&url)?;
    let page = crate::web::fetch_page_with_limit(&state, &url, Some(200_000)).await?;
    let text = page.text.trim();
    if text.is_empty() {
        return Err("Cette page ne contient aucun texte exploitable.".into());
    }
    let title = page.title.trim();
    let display_name: String = if title.is_empty() {
        url::Url::parse(&url)
            .ok()
            .and_then(|parsed| parsed.host_str().map(str::to_string))
            .unwrap_or_else(|| "Page web".to_string())
    } else {
        title.chars().take(140).collect()
    };
    let data_dir = glm_core::data_dir();
    let snapshot = documents::web_snapshot_path(&data_dir, &url);
    if let Some(parent) = snapshot.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Dossier des pages web inaccessible : {error}"))?;
    }
    let markdown = format!(
        "# {display_name}\n\nSource : {url}\n\n{}\n",
        text.chars().take(390_000).collect::<String>()
    );
    std::fs::write(&snapshot, markdown)
        .map_err(|error| format!("Écriture du snapshot web impossible : {error}"))?;
    let guard = state.documents_lock.lock().await;
    let config = EmbeddingConfig::load(&state.db);
    let document =
        match documents::ingest_path(&state.db, &snapshot, &config, Some(&app), 0, 1).await {
            Ok(document) => document,
            Err(error) => {
                let _ = std::fs::remove_file(&snapshot);
                return Err(error);
            }
        };
    state
        .db
        .set_document_source_metadata(&document.id, &display_name, Some(&url))
        .map_err(failure)?;
    drop(guard);
    state
        .db
        .get_document(&document.id)
        .map_err(failure)?
        .ok_or_else(|| "Document introuvable après capture.".to_string())
}
