//! Dossiers locaux surveillés : scan récursif et indexation incrémentale dans
//! la bibliothèque de documents (ajouts, modifications, suppressions).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use glm_memory::{Document, WatchedFolder};
use serde::Serialize;
use tauri::AppHandle;

use crate::attachments;
use crate::documents::{self, EmbeddingConfig};
use crate::state::AppState;

/// Réglage de l'intervalle de scan automatique (en minutes).
pub const SETTING_WATCH_INTERVAL_MIN: &str = "documents.watchIntervalMin";
pub const DEFAULT_WATCH_INTERVAL_MIN: u64 = 15;
/// Plafond de fichiers analysés par dossier et par passe.
const MAX_FILES_PER_SCAN: usize = 500;
const MAX_DEPTH: usize = 8;
const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    "__pycache__",
    ".venv",
    "venv",
    ".cache",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchScanResult {
    pub folder_id: String,
    pub path: String,
    pub added: u32,
    pub updated: u32,
    pub removed: u32,
    pub failed: u32,
    pub skipped: u32,
    pub truncated: bool,
    pub error: Option<String>,
}

impl WatchScanResult {
    fn empty(folder: &WatchedFolder) -> Self {
        Self {
            folder_id: folder.id.clone(),
            path: folder.path.clone(),
            added: 0,
            updated: 0,
            removed: 0,
            failed: 0,
            skipped: 0,
            truncated: false,
            error: None,
        }
    }
}

/// Intervalle de scan automatique configuré (en secondes), borné à 1–1440 min.
pub fn watch_interval_secs(db: &glm_memory::Db) -> u64 {
    db.get_setting(SETTING_WATCH_INTERVAL_MIN)
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(DEFAULT_WATCH_INTERVAL_MIN)
        .clamp(1, 1440)
        * 60
}

fn supported_extension(path: &Path) -> bool {
    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let kind = attachments::kind_for(&extension);
    kind != "unknown" && kind != "image"
}

fn collect_files(dir: &Path, depth: usize, files: &mut Vec<PathBuf>, truncated: &mut bool) {
    if files.len() >= MAX_FILES_PER_SCAN {
        *truncated = true;
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    for path in paths {
        if files.len() >= MAX_FILES_PER_SCAN {
            *truncated = true;
            return;
        }
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let Ok(file_type) = std::fs::symlink_metadata(&path).map(|meta| meta.file_type()) else {
            continue;
        };
        if file_type.is_dir() {
            if depth < MAX_DEPTH && !SKIP_DIRS.contains(&name) {
                collect_files(&path, depth + 1, files, truncated);
            }
        } else if file_type.is_file() && supported_extension(&path) {
            files.push(path);
        }
    }
}

fn modified_ms(metadata: &std::fs::Metadata) -> Option<i64> {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
}

fn document_in_folder(document: &Document, root: &Path) -> bool {
    let root_text = root.to_string_lossy();
    let prefix = format!("{}/", root_text.trim_end_matches('/'));
    document.path.starts_with(&prefix)
}

fn short_error(error: &str) -> String {
    let compact = error.replace('\n', " ");
    let mut value: String = compact.chars().take(300).collect();
    if compact.chars().count() > 300 {
        value.push('…');
    }
    value
}

/// Scanne un dossier surveillé et met à jour la bibliothèque. L'appelant doit
/// détenir `state.documents_lock` pour sérialiser les ingestions.
pub async fn scan_folder(
    state: &AppState,
    app: Option<&AppHandle>,
    folder: &WatchedFolder,
) -> WatchScanResult {
    let mut result = WatchScanResult::empty(folder);
    let root = match std::fs::canonicalize(&folder.path) {
        Ok(root) if root.is_dir() => root,
        Ok(_) => {
            let error = format!("Ce n'est pas un répertoire : {}", folder.path);
            let _ = state
                .db
                .record_watched_folder_scan(&folder.id, 0, 0, 0, 0, Some(&error));
            result.error = Some(error);
            return result;
        }
        Err(error) => {
            let message = format!("Dossier introuvable : {} ({error})", folder.path);
            let _ = state
                .db
                .record_watched_folder_scan(&folder.id, 0, 0, 0, 0, Some(&message));
            result.error = Some(message);
            return result;
        }
    };

    let mut files = Vec::new();
    let mut truncated = false;
    collect_files(&root, 0, &mut files, &mut truncated);
    result.truncated = truncated;

    let documents = state.db.list_documents().unwrap_or_default();
    let existing_under_root: Vec<Document> = documents
        .into_iter()
        .filter(|document| document_in_folder(document, &root))
        .collect();
    let existing_by_path: std::collections::HashMap<String, Document> = existing_under_root
        .iter()
        .cloned()
        .map(|document| (document.path.clone(), document))
        .collect();
    let disk_paths: HashSet<String> = files
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();

    // Documents supprimés du disque (un fichier hors plafond de scan mais
    // toujours présent n'est jamais retiré de la bibliothèque).
    for document in &existing_under_root {
        if !disk_paths.contains(&document.path) && !Path::new(&document.path).is_file() {
            match state.db.delete_document(&document.id) {
                Ok(()) => result.removed += 1,
                Err(_) => result.failed += 1,
            }
        }
    }

    // Détermine les fichiers à indexer.
    struct Candidate {
        path: PathBuf,
        existing: Option<Document>,
    }
    let mut candidates = Vec::new();
    for path in &files {
        let Ok(metadata) = std::fs::metadata(path) else {
            result.failed += 1;
            continue;
        };
        let key = path.to_string_lossy().into_owned();
        let existing = existing_by_path.get(&key).cloned();
        let needs_index = match &existing {
            None => true,
            Some(document) => {
                let mtime_changed = modified_ms(&metadata)
                    .map(|mtime| mtime > document.updated_at + 1_000)
                    .unwrap_or(false);
                let changed = document.size != metadata.len() || mtime_changed;
                if document.status == "ready" || document.status == "failed" {
                    changed
                } else {
                    true
                }
            }
        };
        if needs_index {
            candidates.push(Candidate {
                path: path.clone(),
                existing,
            });
        } else {
            result.skipped += 1;
        }
    }

    let config = EmbeddingConfig::load(&state.db);
    let total = candidates.len();
    let mut first_error: Option<String> = None;
    for (index, candidate) in candidates.iter().enumerate() {
        match documents::ingest_path(&state.db, &candidate.path, &config, app, index, total).await {
            Ok(_) => {
                if candidate.existing.is_some() {
                    result.updated += 1;
                } else {
                    result.added += 1;
                }
            }
            Err(error) => {
                result.failed += 1;
                if first_error.is_none() {
                    first_error = Some(short_error(&error));
                }
                if let Some(document) = &candidate.existing {
                    let _ = state.db.fail_document(&document.id, &error);
                }
                let name = candidate
                    .path
                    .file_name()
                    .map(|value| value.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "document".to_string());
                documents::mark_failed(app, &name, &error, index, total);
            }
        }
    }

    let mut summary_error =
        first_error.map(|error| format!("{} fichier(s) en échec — {error}", result.failed));
    if result.truncated {
        let truncated_message =
            format!("Scan limité aux {MAX_FILES_PER_SCAN} premiers fichiers du dossier.");
        summary_error = Some(match summary_error {
            Some(existing) => format!("{existing} · {truncated_message}"),
            None => truncated_message,
        });
    }
    if let Err(error) = state.db.record_watched_folder_scan(
        &folder.id,
        result.added,
        result.updated,
        result.removed,
        result.failed,
        summary_error.as_deref(),
    ) {
        result.error = Some(error.to_string());
    } else {
        result.error = summary_error;
    }
    result
}

/// Scanne les dossiers activés (ou un seul identifiant), en sérialisant avec
/// les autres ingestions de documents.
pub async fn scan_enabled_folders(
    state: &AppState,
    app: Option<&AppHandle>,
    only_id: Option<&str>,
) -> Vec<WatchScanResult> {
    let guard = state.documents_lock.lock().await;
    let folders = match state.db.list_watched_folders() {
        Ok(folders) => folders,
        Err(error) => {
            return vec![WatchScanResult {
                folder_id: String::new(),
                path: String::new(),
                added: 0,
                updated: 0,
                removed: 0,
                failed: 0,
                skipped: 0,
                truncated: false,
                error: Some(error.to_string()),
            }];
        }
    };
    let mut results = Vec::new();
    for folder in folders {
        if only_id.is_some_and(|id| id != folder.id) {
            continue;
        }
        if !folder.enabled {
            continue;
        }
        results.push(scan_folder(state, app, &folder).await);
    }
    drop(guard);
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;

    fn temp_dir() -> PathBuf {
        let directory = std::env::temp_dir().join(format!("glm-watch-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).expect("dossier temporaire");
        directory
    }

    fn test_state() -> AppState {
        AppState::new(glm_memory::Db::open_in_memory().expect("base"))
    }

    #[tokio::test]
    async fn scan_indexes_adds_updates_and_removes_files() {
        let directory = temp_dir();
        std::fs::write(directory.join("notes.md"), "Premier contenu de test").expect("écriture");
        std::fs::create_dir_all(directory.join("sous")).expect("sous-dossier");
        std::fs::write(
            directory.join("sous").join("code.rs"),
            "fn main() { println!(\"ok\"); }",
        )
        .expect("écriture code");
        std::fs::write(directory.join("image.png"), [0u8, 1, 2]).expect("image ignorée");
        let state = test_state();
        let folder = state
            .db
            .add_watched_folder(&directory.to_string_lossy())
            .expect("dossier");
        let first = scan_enabled_folders(&state, None, Some(&folder.id)).await;
        assert_eq!(first.len(), 1);
        let summary = &first[0];
        assert_eq!(summary.added, 2, "erreur: {:?}", summary.error);
        assert_eq!(summary.updated, 0);
        assert_eq!(summary.removed, 0);
        assert_eq!(summary.failed, 0);
        assert!(summary.error.is_none());

        // Deuxième passe sans changement : rien à faire.
        let second = scan_enabled_folders(&state, None, Some(&folder.id)).await;
        assert_eq!(second[0].added, 0);
        assert_eq!(second[0].updated, 0);
        assert_eq!(second[0].skipped, 2);

        // Modification de taille détectée puis suppression.
        std::fs::write(
            directory.join("notes.md"),
            "Contenu modifié et nettement plus long pour changer la taille",
        )
        .expect("modification");
        let third = scan_enabled_folders(&state, None, Some(&folder.id)).await;
        assert_eq!(third[0].updated, 1);
        std::fs::remove_file(directory.join("notes.md")).expect("suppression");
        let fourth = scan_enabled_folders(&state, None, Some(&folder.id)).await;
        assert_eq!(fourth[0].removed, 1);
        let listed = state.db.list_watched_folders().expect("liste");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].last_removed, 1);
        std::fs::remove_dir_all(&directory).expect("nettoyage");
    }

    #[tokio::test]
    async fn scan_records_missing_folder_error() {
        let state = test_state();
        let folder = state
            .db
            .add_watched_folder("/tmp/glm-dossier-inexistant-xyz")
            .expect("dossier");
        let results = scan_enabled_folders(&state, None, Some(&folder.id)).await;
        assert_eq!(results.len(), 1);
        assert!(results[0].error.is_some());
        let listed = state.db.list_watched_folders().expect("liste");
        assert!(listed[0].last_error.is_some());
    }
}
