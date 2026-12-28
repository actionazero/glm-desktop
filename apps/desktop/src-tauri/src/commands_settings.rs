//! Commandes Tauri : réglages, données, doctor.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use serde::Serialize;
use tauri::State;

use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbStats {
    pub database_bytes: u64,
    pub sessions: i64,
    pub messages: i64,
    pub attachments: i64,
    pub memories: i64,
    pub data_dir: String,
}

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Clés SQLite du dossier de travail et de l'historique des dossiers.
pub const WORKING_DIR_KEY: &str = "workspace.workingDir";
pub const RECENT_DIRS_KEY: &str = "workspace.recentDirs";
pub const MAX_RECENT_DIRS: usize = 5;

/// Valide un dossier et renvoie son chemin canonique (normalisé).
fn normalize_directory(path: &str) -> Result<String, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Chemin vide.".into());
    }
    let canonical = std::fs::canonicalize(trimmed)
        .map_err(|error| format!("Dossier introuvable : {trimmed} ({error})"))?;
    if !canonical.is_dir() {
        return Err(format!("Ce n'est pas un répertoire : {trimmed}"));
    }
    Ok(canonical.to_string_lossy().into_owned())
}

fn read_recent_dirs(db: &glm_memory::Db) -> Result<Vec<String>, String> {
    let Some(raw) = db.get_setting(RECENT_DIRS_KEY).map_err(failure)? else {
        return Ok(Vec::new());
    };
    Ok(serde_json::from_str::<Vec<String>>(&raw).unwrap_or_default())
}

fn push_recent_dir(recents: &mut Vec<String>, directory: &str) {
    recents.retain(|entry| entry != directory);
    recents.insert(0, directory.to_string());
    recents.truncate(MAX_RECENT_DIRS);
}

fn store_working_dir(db: &glm_memory::Db, directory: &str) -> Result<(), String> {
    let mut recents = read_recent_dirs(db)?;
    push_recent_dir(&mut recents, directory);
    let recents = serde_json::to_string(&recents).map_err(failure)?;
    db.set_setting(WORKING_DIR_KEY, directory)
        .map_err(failure)?;
    db.set_setting(RECENT_DIRS_KEY, &recents).map_err(failure)
}

pub(crate) fn load_working_dir(db: &glm_memory::Db) -> Result<Option<String>, String> {
    Ok(db
        .get_setting(WORKING_DIR_KEY)
        .map_err(failure)?
        .filter(|value| !value.trim().is_empty()))
}

#[tauri::command(async)]
pub fn get_working_dir(state: State<'_, AppState>) -> Result<Option<String>, String> {
    load_working_dir(&state.db)
}

#[tauri::command(async)]
pub fn set_working_dir(state: State<'_, AppState>, path: String) -> Result<String, String> {
    let directory = normalize_directory(&path)?;
    store_working_dir(&state.db, &directory)?;
    Ok(directory)
}

#[tauri::command(async)]
pub fn list_recent_dirs(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    read_recent_dirs(&state.db)
}

#[tauri::command(async)]
pub fn clear_working_dir(state: State<'_, AppState>) -> Result<(), String> {
    state.db.set_setting(WORKING_DIR_KEY, "").map_err(failure)
}

#[tauri::command(async)]
pub fn get_settings(state: State<'_, AppState>) -> Result<BTreeMap<String, String>, String> {
    state.db.all_settings().map_err(failure)
}

/// Préfixes des clés de réglage modifiables depuis l'interface.
/// Doit couvrir toutes les clés envoyées par `set_setting` (réglages,
/// galerie d'images, vision, contexte Ollama par provider, etc.).
const SETTING_PREFIXES: [&str; 25] = [
    "general.",
    "security.",
    "computer.",
    "appearance.",
    "voice.",
    "providers.",
    "privacy.",
    "integrations.",
    "fleet.",
    "shortcuts.",
    "models.",
    "notifications.",
    "memory.",
    "update.",
    "skills.",
    "connections.",
    "tools.",
    "agent.",
    "documents.",
    "server.",
    "images.",
    "vision.",
    "ollama.",
    "missions.",
    "backup.",
];

pub fn setting_key_allowed(key: &str) -> bool {
    SETTING_PREFIXES
        .iter()
        .any(|prefix| key.starts_with(prefix))
}

#[tauri::command(async)]
pub fn set_setting(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    key: String,
    value: String,
) -> Result<(), String> {
    if !setting_key_allowed(&key) {
        return Err(format!("Clé de réglage inconnue : {key}"));
    }
    let embedding_change = key.starts_with("documents.embed");
    let before = if embedding_change {
        Some(crate::documents::EmbeddingConfig::load(&state.db))
    } else {
        None
    };
    state.db.set_setting(&key, &value).map_err(failure)?;
    if let Some(before) = before {
        let after = crate::documents::EmbeddingConfig::load(&state.db);
        if before != after {
            crate::documents::schedule_reindex_on_config_change(app, state.inner().clone());
            crate::memory::spawn_backfill(state.db.clone());
        }
    }
    Ok(())
}

#[tauri::command(async)]
pub fn db_stats(state: State<'_, AppState>) -> Result<DbStats, String> {
    let (sessions, messages, attachments, memories) = state.db.counts().map_err(failure)?;
    let data_dir = glm_core::data_dir();
    let database_bytes = std::fs::metadata(data_dir.join(glm_memory::DATABASE_FILE))
        .map(|meta| meta.len())
        .unwrap_or(0);
    Ok(DbStats {
        database_bytes,
        sessions,
        messages,
        attachments,
        memories,
        data_dir: data_dir.to_string_lossy().into_owned(),
    })
}

fn run_cli(args: &[&str]) -> Result<String, String> {
    let candidates = ["glm", "/usr/bin/glm"];
    let mut last_error = String::new();
    for candidate in candidates {
        match Command::new(candidate).args(args).output() {
            Ok(output) => {
                let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
                text.push_str(&String::from_utf8_lossy(&output.stderr));
                return Ok(text);
            }
            Err(error) => last_error = error.to_string(),
        }
    }
    Err(format!("CLI glm introuvable : {last_error}"))
}

// Le doctor lance le CLI `glm doctor` (plusieurs secondes) : pool bloquant.
#[tauri::command]
pub async fn run_doctor() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| run_cli(&["doctor"]))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn run_benchmark() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| run_cli(&["doctor", "benchmark"]))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command(async)]
pub fn export_data(state: State<'_, AppState>) -> Result<String, String> {
    let settings = state.db.all_settings().map_err(failure)?;
    let providers = state.db.list_providers().map_err(failure)?;
    let bots = state.db.list_bots().map_err(failure)?;
    let memories = state.db.list_memories(10_000).map_err(failure)?;
    let sessions = state.db.list_sessions().map_err(failure)?;
    let mut conversations = Vec::new();
    for session in &sessions {
        let messages = state.db.list_messages(&session.id).map_err(failure)?;
        conversations.push(serde_json::json!({
            "session": session,
            "messages": messages,
        }));
    }
    let export = serde_json::json!({
        "app": "GLM Desktop",
        "version": glm_core::APP_VERSION,
        "exportedAt": glm_memory::now_ms(),
        "settings": settings,
        "providers": providers,
        "bots": bots,
        "memories": memories,
        "conversations": conversations,
    });
    serde_json::to_string_pretty(&export).map_err(failure)
}

#[tauri::command(async)]
pub fn purge_attachments(state: State<'_, AppState>) -> Result<usize, String> {
    let paths = state.db.delete_all_attachments().map_err(failure)?;
    let mut removed = 0;
    for path in paths {
        if std::fs::remove_file(PathBuf::from(path)).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

#[tauri::command(async)]
pub fn cleanup_fleet_worktrees(state: State<'_, AppState>) -> Result<usize, String> {
    let runs = state.db.list_agent_runs().map_err(failure)?;
    let mut cleaned = 0;
    for run in runs {
        if matches!(run.status.as_str(), "done" | "failed" | "stopped") && !run.worktree.is_empty()
        {
            glm_agents::remove_worktree(
                std::path::Path::new(&run.repo),
                std::path::Path::new(&run.worktree),
                &run.branch,
            );
            state.db.delete_agent_run(&run.id).map_err(failure)?;
            cleaned += 1;
        }
    }
    Ok(cleaned)
}

#[tauri::command(async)]
pub fn set_integration_key(name: String, key: String) -> Result<(), String> {
    if key.trim().is_empty() {
        return crate::secrets::delete(&format!("integration-{name}"));
    }
    crate::secrets::store(
        &format!("integration-{name}"),
        &format!("GLM Desktop — intégration {name}"),
        key.trim(),
    )
}

#[tauri::command(async)]
pub fn clear_integration_key(name: String) -> Result<(), String> {
    crate::secrets::delete(&format!("integration-{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_settings_keys_used_by_gallery_vision_and_ollama() {
        for key in [
            "images.provider",
            "images.providerId",
            "images.cloudEnabled",
            "images.model",
            "images.width",
            "vision.provider",
            "vision.model",
            "ollama.numCtx",
            "ollama.numCtx.ollama-local",
            "documents.autoRag",
            "providers.budgetDaily",
            "update.lastAutoCheck",
        ] {
            assert!(setting_key_allowed(key), "clé refusée : {key}");
        }
        for key in ["inconnu.cle", "images", "image.provider", ""] {
            assert!(!setting_key_allowed(key), "clé acceptée à tort : {key}");
        }
    }

    #[test]
    fn rejects_missing_or_file_paths() {
        assert!(normalize_directory("   ").is_err());
        assert!(normalize_directory("/chemin/absent/glm-desktop").is_err());
        let file = tempfile::NamedTempFile::new().expect("fichier");
        assert!(normalize_directory(file.path().to_str().expect("UTF-8")).is_err());
    }

    #[test]
    fn normalizes_directories() {
        let directory = tempfile::tempdir().expect("répertoire");
        let normalized =
            normalize_directory(directory.path().to_str().expect("UTF-8")).expect("validation");
        let canonical = std::fs::canonicalize(directory.path()).expect("canonique");
        assert_eq!(normalized, canonical.to_string_lossy());
    }

    #[test]
    fn recent_directories_are_deduplicated_and_capped() {
        let mut recents = Vec::new();
        for index in 0..7 {
            push_recent_dir(&mut recents, &format!("/tmp/dossier-{index}"));
        }
        assert_eq!(recents.len(), MAX_RECENT_DIRS);
        assert_eq!(recents[0], "/tmp/dossier-6");
        push_recent_dir(&mut recents, "/tmp/dossier-4");
        assert_eq!(recents[0], "/tmp/dossier-4");
        assert_eq!(
            recents
                .iter()
                .filter(|entry| *entry == "/tmp/dossier-4")
                .count(),
            1
        );
    }

    #[test]
    fn working_directory_survives_a_reopen() {
        let data = tempfile::tempdir().expect("données");
        let database = data.path().join("glm.db");
        let target = tempfile::tempdir().expect("dossier de travail");
        let target = std::fs::canonicalize(target.path())
            .expect("canonique")
            .to_string_lossy()
            .into_owned();
        {
            let db = glm_memory::Db::open(&database).expect("base");
            store_working_dir(&db, &target).expect("enregistrement");
            assert_eq!(
                load_working_dir(&db).expect("lecture"),
                Some(target.clone())
            );
        }
        let db = glm_memory::Db::open(&database).expect("réouverture");
        assert_eq!(
            load_working_dir(&db).expect("lecture après redémarrage"),
            Some(target.clone())
        );
        assert_eq!(read_recent_dirs(&db).expect("récents"), vec![target]);
    }
}
