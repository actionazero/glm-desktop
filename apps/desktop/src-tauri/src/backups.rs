//! Sauvegarde/restauration complète des données (bundle `.glmbackup`).
//!
//! Le bundle est une archive ZIP contenant :
//! - `manifest.json` (version, schéma, compteurs, empreinte SHA256 de la base) ;
//! - `glm.db` (instantané cohérent produit par l'API backup de SQLite) ;
//! - `secrets.json` uniquement si l'utilisateur a explicitement demandé
//!   l'inclusion des secrets (désactivé par défaut, valeurs en clair dans le
//!   ZIP : l'UI affiche un avertissement et demande confirmation).

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use glm_memory::backup::{DataCounts, RestoreMode, SnapshotInspection};
use glm_memory::{now_ms, Db};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::secrets;

pub const BACKUP_FORMAT: &str = "glm-desktop-backup";
pub const BACKUP_FORMAT_VERSION: u32 = 1;
pub const BACKUP_EXTENSION: &str = "glmbackup";
const MAX_BUNDLE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_SECRETS_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub format: String,
    pub format_version: u32,
    pub app_version: String,
    pub schema_version: i64,
    pub created_at: i64,
    pub includes_secrets: bool,
    pub counts: DataCounts,
    pub database_sha256: String,
    #[serde(default)]
    pub secrets_accounts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SecretEntry {
    pub account: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupExportResult {
    pub path: String,
    pub bytes: u64,
    pub counts: DataCounts,
    pub includes_secrets: bool,
    pub secrets_exported: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInspectResult {
    pub path: String,
    pub bytes: u64,
    pub manifest: BackupManifest,
    pub inspection: SnapshotInspection,
    pub current_counts: DataCounts,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRestoreResult {
    pub path: String,
    pub mode: RestoreMode,
    pub schema_version: i64,
    pub counts: DataCounts,
    pub counts_match: Option<bool>,
    pub pre_restore_backup: Option<String>,
    pub secrets_restored: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFileInfo {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub created_at: i64,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataDoctorReport {
    pub database_bytes: u64,
    pub integrity_ok: bool,
    pub schema_version: i64,
    pub counts: DataCounts,
    pub data_dir: String,
    pub backups_dir: String,
    pub backups: Vec<BackupFileInfo>,
    pub last_backup: Option<BackupFileInfo>,
    pub last_export_at: Option<i64>,
    pub last_export_path: Option<String>,
    pub last_bundle_integrity: Option<bool>,
    pub last_restore_at: Option<i64>,
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Comptes de secrets connus de l'application (jamais la clé de signature).
fn secret_accounts(db: &Db) -> Vec<String> {
    let mut accounts: BTreeSet<String> = [
        "server-token",
        "deepseek",
        "integration-deepseek",
        "integration-tavily",
        "integration-brave",
        "integration-superwhisper",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    if let Ok(providers) = db.list_providers() {
        for provider in providers {
            accounts.insert(provider.id);
        }
    }
    if let Ok(connections) = db.list_connections() {
        for connection in connections {
            accounts.insert(format!("connection/{}", connection.id));
        }
    }
    accounts.into_iter().collect()
}

fn collect_secrets(db: &Db) -> Vec<SecretEntry> {
    secret_accounts(db)
        .into_iter()
        .filter_map(|account| {
            secrets::load(&account)
                .ok()
                .flatten()
                .map(|value| SecretEntry { account, value })
        })
        .collect()
}

fn write_bundle(
    db: &Db,
    target: &Path,
    include_secrets: bool,
) -> Result<BackupExportResult, String> {
    write_bundle_with_entries(db, target, include_secrets, None)
}

fn write_bundle_with_entries(
    db: &Db,
    target: &Path,
    include_secrets: bool,
    secrets_override: Option<Vec<SecretEntry>>,
) -> Result<BackupExportResult, String> {
    if target.as_os_str().is_empty() {
        return Err("Chemin d'export vide.".into());
    }
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
    }
    let temp_dir = tempfile::tempdir().map_err(|error| error.to_string())?;
    let snapshot = temp_dir.path().join("glm.db");
    db.backup_to(&snapshot).map_err(|error| error.to_string())?;
    let database_sha256 = sha256_file(&snapshot)?;
    let counts = db.data_counts().map_err(|error| error.to_string())?;
    let schema_version = db.schema_version().map_err(|error| error.to_string())?;
    let entries = match secrets_override {
        Some(entries) if include_secrets => entries,
        _ if include_secrets => collect_secrets(db),
        _ => Vec::new(),
    };
    let manifest = BackupManifest {
        format: BACKUP_FORMAT.into(),
        format_version: BACKUP_FORMAT_VERSION,
        app_version: glm_core::APP_VERSION.into(),
        schema_version,
        created_at: now_ms(),
        includes_secrets: include_secrets,
        counts: counts.clone(),
        database_sha256,
        secrets_accounts: entries.iter().map(|entry| entry.account.clone()).collect(),
    };
    let manifest_json =
        serde_json::to_string_pretty(&manifest).map_err(|error| error.to_string())?;
    let temporary = target.with_extension(format!("{BACKUP_EXTENSION}.part"));
    let _ = std::fs::remove_file(&temporary);
    {
        let file = std::fs::File::create(&temporary).map_err(|error| error.to_string())?;
        let mut writer = ZipWriter::new(file);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        writer
            .start_file("manifest.json", options)
            .map_err(|error| error.to_string())?;
        writer
            .write_all(manifest_json.as_bytes())
            .map_err(|error| error.to_string())?;
        writer
            .start_file("glm.db", options)
            .map_err(|error| error.to_string())?;
        let mut snapshot_file =
            std::fs::File::open(&snapshot).map_err(|error| error.to_string())?;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = snapshot_file
                .read(&mut buffer)
                .map_err(|error| error.to_string())?;
            if read == 0 {
                break;
            }
            writer
                .write_all(&buffer[..read])
                .map_err(|error| error.to_string())?;
        }
        if include_secrets {
            writer
                .start_file("secrets.json", options)
                .map_err(|error| error.to_string())?;
            let json = serde_json::to_vec_pretty(&entries).map_err(|error| error.to_string())?;
            writer.write_all(&json).map_err(|error| error.to_string())?;
        }
        writer.finish().map_err(|error| error.to_string())?;
    }
    std::fs::rename(&temporary, target).map_err(|error| error.to_string())?;
    let bytes = std::fs::metadata(target)
        .map_err(|error| error.to_string())?
        .len();
    let _ = db.set_setting("backup.lastExportAt", &now_ms().to_string());
    let _ = db.set_setting("backup.lastExportPath", &target.to_string_lossy());
    Ok(BackupExportResult {
        path: target.to_string_lossy().into_owned(),
        bytes,
        counts,
        includes_secrets: include_secrets,
        secrets_exported: entries.len(),
    })
}

fn read_limited<R: Read>(reader: R, limit: u64, label: &str) -> Result<Vec<u8>, String> {
    let mut buffer = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut buffer)
        .map_err(|error| format!("Lecture {label} impossible : {error}"))?;
    if buffer.len() as u64 > limit {
        return Err(format!("{label} dépasse la taille maximale autorisée."));
    }
    Ok(buffer)
}

struct ExtractedBundle {
    manifest: BackupManifest,
    database_path: PathBuf,
    secrets: Vec<SecretEntry>,
    _temp_dir: tempfile::TempDir,
}

fn extract_bundle(path: &Path) -> Result<ExtractedBundle, String> {
    let file =
        std::fs::File::open(path).map_err(|error| format!("Fichier introuvable : {error}"))?;
    let metadata = file.metadata().map_err(|error| error.to_string())?;
    if metadata.len() > MAX_BUNDLE_BYTES {
        return Err("Sauvegarde trop volumineuse.".into());
    }
    let mut archive =
        ZipArchive::new(file).map_err(|error| format!("Archive invalide : {error}"))?;
    let manifest_bytes = {
        let mut entry = archive
            .by_name("manifest.json")
            .map_err(|_| "Manifeste absent de la sauvegarde.".to_string())?;
        read_limited(&mut entry, MAX_MANIFEST_BYTES, "du manifeste")?
    };
    let manifest: BackupManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|error| format!("Manifeste invalide : {error}"))?;
    if manifest.format != BACKUP_FORMAT {
        return Err(format!(
            "Format de sauvegarde inconnu : {}",
            manifest.format
        ));
    }
    if manifest.format_version > BACKUP_FORMAT_VERSION {
        return Err(format!(
            "Sauvegarde créée par une version plus récente du format (v{}).",
            manifest.format_version
        ));
    }
    if !manifest.includes_secrets && !manifest.secrets_accounts.is_empty() {
        return Err("Manifeste incohérent : secrets annoncés sans option active.".into());
    }
    let temp_dir = tempfile::tempdir().map_err(|error| error.to_string())?;
    let database_path = temp_dir.path().join("glm.db");
    {
        let mut entry = archive
            .by_name("glm.db")
            .map_err(|_| "Base de données absente de la sauvegarde.".to_string())?;
        let mut output =
            std::fs::File::create(&database_path).map_err(|error| error.to_string())?;
        let mut hasher = Sha256::new();
        let mut total: u64 = 0;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = entry
                .read(&mut buffer)
                .map_err(|error| format!("Lecture de la base impossible : {error}"))?;
            if read == 0 {
                break;
            }
            total += read as u64;
            if total > MAX_BUNDLE_BYTES {
                return Err("Base de la sauvegarde trop volumineuse.".into());
            }
            hasher.update(&buffer[..read]);
            output
                .write_all(&buffer[..read])
                .map_err(|error| error.to_string())?;
        }
        let actual = format!("{:x}", hasher.finalize());
        if !actual.eq_ignore_ascii_case(&manifest.database_sha256) {
            return Err("Empreinte SHA256 de la base invalide : sauvegarde corrompue.".into());
        }
    }
    let mut secrets_entries = Vec::new();
    if let Ok(mut entry) = archive.by_name("secrets.json") {
        let bytes = read_limited(&mut entry, MAX_SECRETS_BYTES, "des secrets")?;
        if !manifest.includes_secrets {
            return Err("Secrets présents alors que l'option n'est pas déclarée.".into());
        }
        secrets_entries = serde_json::from_slice(&bytes)
            .map_err(|error| format!("Secrets invalides : {error}"))?;
    }
    Ok(ExtractedBundle {
        manifest,
        database_path,
        secrets: secrets_entries,
        _temp_dir: temp_dir,
    })
}

fn inspect_bundle(db: &Db, path: &Path) -> Result<BackupInspectResult, String> {
    let bytes = std::fs::metadata(path)
        .map_err(|error| format!("Fichier introuvable : {error}"))?
        .len();
    let bundle = extract_bundle(path)?;
    let inspection = db
        .inspect_snapshot(&bundle.database_path)
        .map_err(|error| error.to_string())?;
    let current_counts = db.data_counts().map_err(|error| error.to_string())?;
    let mut warnings = Vec::new();
    if !inspection.integrity_ok {
        warnings.push("La base de la sauvegarde est corrompue.".into());
    }
    if inspection.newer_schema {
        warnings.push(format!(
            "Schéma v{} plus récent que cette application (v{}).",
            inspection.schema_version, inspection.current_schema_version
        ));
    }
    if inspection.older_schema {
        warnings.push(format!(
            "Schéma v{} plus ancien : la restauration le migrera vers v{}.",
            inspection.schema_version, inspection.current_schema_version
        ));
    }
    if inspection.conflicts.total() > 0 {
        warnings.push(format!(
            "{} identifiant(s) en conflit avec les données actuelles.",
            inspection.conflicts.total()
        ));
    }
    if bundle.manifest.includes_secrets {
        warnings.push(
            "Ce bundle contient des secrets en clair : ne le partagez pas et confirmez leur restauration."
                .into(),
        );
    }
    Ok(BackupInspectResult {
        path: path.to_string_lossy().into_owned(),
        bytes,
        manifest: bundle.manifest,
        inspection,
        current_counts,
        warnings,
    })
}

fn restore_bundle(
    db: &Db,
    data_dir: &Path,
    path: &Path,
    mode: RestoreMode,
    restore_secrets: bool,
) -> Result<BackupRestoreResult, String> {
    restore_bundle_with_store(
        db,
        data_dir,
        path,
        mode,
        restore_secrets,
        &|account, value| {
            secrets::store(
                account,
                &format!("GLM Desktop — secret restauré ({account})"),
                value,
            )
        },
    )
}

fn restore_bundle_with_store(
    db: &Db,
    data_dir: &Path,
    path: &Path,
    mode: RestoreMode,
    restore_secrets: bool,
    store_secret: &dyn Fn(&str, &str) -> Result<(), String>,
) -> Result<BackupRestoreResult, String> {
    let bundle = extract_bundle(path)?;
    let inspection = db
        .inspect_snapshot(&bundle.database_path)
        .map_err(|error| error.to_string())?;
    if !inspection.integrity_ok {
        return Err("La base de la sauvegarde est corrompue.".into());
    }
    let backups_dir = data_dir.join("backups");
    std::fs::create_dir_all(&backups_dir).map_err(|error| error.to_string())?;
    let pre_restore = backups_dir.join(format!("glm-pre-restore-{}.db", now_ms()));
    db.backup_to(&pre_restore)
        .map_err(|error| format!("Sauvegarde préalable impossible : {error}"))?;
    let _ = glm_memory::backup::rotate_backups(&backups_dir, "glm-pre-restore-", 3);
    let summary = db
        .restore_snapshot(&bundle.database_path, mode)
        .map_err(|error| error.to_string())?;
    let mut warnings = Vec::new();
    if inspection.older_schema && mode == RestoreMode::Overwrite {
        warnings.push(format!(
            "Base migrée de v{} vers v{} après restauration.",
            inspection.schema_version, summary.schema_version
        ));
    }
    let mut secrets_restored = 0usize;
    if bundle.manifest.includes_secrets && restore_secrets {
        let allowed: BTreeSet<String> = secret_accounts(db).into_iter().collect();
        for entry in bundle.secrets {
            if entry.account.starts_with("signing/") {
                warnings.push(format!("Secret refusé : {}", entry.account));
                continue;
            }
            if !allowed.contains(&entry.account) {
                warnings.push(format!("Secret inconnu ignoré : {}", entry.account));
                continue;
            }
            store_secret(&entry.account, &entry.value)?;
            secrets_restored += 1;
        }
    } else if bundle.manifest.includes_secrets {
        warnings
            .push("Secrets présents dans le bundle mais non restaurés (option décochée).".into());
    }
    let counts_match =
        (mode == RestoreMode::Overwrite).then_some(summary.counts == bundle.manifest.counts);
    if counts_match == Some(false) {
        warnings.push("Les compteurs restaurés diffèrent du manifeste.".into());
    }
    let _ = db.set_setting("backup.lastRestoreAt", &now_ms().to_string());
    let _ = db.set_setting(
        "backup.lastRestoreMode",
        &format!("{mode:?}").to_lowercase(),
    );
    let _ = db.set_setting(
        "backup.lastPreRestoreBackup",
        &pre_restore.to_string_lossy(),
    );
    Ok(BackupRestoreResult {
        path: path.to_string_lossy().into_owned(),
        mode,
        schema_version: summary.schema_version,
        counts: summary.counts,
        counts_match,
        pre_restore_backup: Some(pre_restore.to_string_lossy().into_owned()),
        secrets_restored,
        warnings,
    })
}

fn list_backup_files(directory: &Path) -> Vec<BackupFileInfo> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut files: Vec<BackupFileInfo> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("db"))
        .filter_map(|path| {
            let metadata = std::fs::metadata(&path).ok()?;
            let name = path.file_name()?.to_string_lossy().into_owned();
            let kind = if name.starts_with("glm-pre-migration") {
                "migration"
            } else if name.starts_with("glm-pre-restore") {
                "restore"
            } else {
                "manual"
            };
            let created_at = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_millis() as i64)
                .unwrap_or(0);
            Some(BackupFileInfo {
                name,
                path: path.to_string_lossy().into_owned(),
                bytes: metadata.len(),
                created_at,
                kind: kind.into(),
            })
        })
        .collect();
    files.sort_by(|left, right| right.name.cmp(&left.name));
    files
}

fn collect_data_doctor(db: &Db, data_dir: &Path) -> Result<DataDoctorReport, String> {
    let counts = db.data_counts().map_err(|error| error.to_string())?;
    let integrity_ok = db.integrity_ok().map_err(|error| error.to_string())?;
    let schema_version = db.schema_version().map_err(|error| error.to_string())?;
    let database_bytes = std::fs::metadata(data_dir.join(glm_memory::DATABASE_FILE))
        .map(|meta| meta.len())
        .unwrap_or(0);
    let backups_dir = data_dir.join("backups");
    let backups = list_backup_files(&backups_dir);
    let last_backup = backups.first().cloned();
    let last_export_at = db
        .get_setting("backup.lastExportAt")
        .ok()
        .flatten()
        .and_then(|value| value.parse::<i64>().ok());
    let last_export_path = db.get_setting("backup.lastExportPath").ok().flatten();
    let last_bundle_integrity = last_export_path.as_ref().map(|path| {
        let path = Path::new(path);
        if path.is_file() {
            extract_bundle(path).is_ok()
        } else {
            false
        }
    });
    let last_restore_at = db
        .get_setting("backup.lastRestoreAt")
        .ok()
        .flatten()
        .and_then(|value| value.parse::<i64>().ok());
    Ok(DataDoctorReport {
        database_bytes,
        integrity_ok,
        schema_version,
        counts,
        data_dir: data_dir.to_string_lossy().into_owned(),
        backups_dir: backups_dir.to_string_lossy().into_owned(),
        backups: backups.into_iter().take(5).collect(),
        last_backup,
        last_export_at,
        last_export_path,
        last_bundle_integrity,
        last_restore_at,
    })
}

#[tauri::command(async)]
pub fn export_backup(
    state: tauri::State<'_, crate::state::AppState>,
    path: String,
    include_secrets: Option<bool>,
) -> Result<BackupExportResult, String> {
    write_bundle(
        &state.db,
        Path::new(&path),
        include_secrets.unwrap_or(false),
    )
}

#[tauri::command(async)]
pub fn backup_inspect(
    state: tauri::State<'_, crate::state::AppState>,
    path: String,
) -> Result<BackupInspectResult, String> {
    inspect_bundle(&state.db, Path::new(&path))
}

#[tauri::command(async)]
pub fn backup_restore(
    state: tauri::State<'_, crate::state::AppState>,
    path: String,
    mode: String,
    restore_secrets: Option<bool>,
) -> Result<BackupRestoreResult, String> {
    let mode = RestoreMode::parse(&mode)
        .ok_or_else(|| "Mode de restauration inconnu (overwrite, merge, duplicate).".to_string())?;
    let data_dir = glm_core::data_dir();
    let result = restore_bundle(
        &state.db,
        &data_dir,
        Path::new(&path),
        mode,
        restore_secrets.unwrap_or(false),
    )?;
    Ok(result)
}

#[tauri::command(async)]
pub fn data_doctor(
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<DataDoctorReport, String> {
    collect_data_doctor(&state.db, &glm_core::data_dir())
}

/// Testabilité sans Tauri : export/import dans un répertoire donné.
#[cfg(test)]
pub fn roundtrip_for_tests(
    db: &Db,
    target: &Path,
    include_secrets: bool,
) -> Result<BackupExportResult, String> {
    write_bundle(db, target, include_secrets)
}

#[cfg(test)]
pub fn inspect_for_tests(db: &Db, path: &Path) -> Result<BackupInspectResult, String> {
    inspect_bundle(db, path)
}

#[cfg(test)]
pub fn restore_for_tests(
    db: &Db,
    data_dir: &Path,
    path: &Path,
    mode: RestoreMode,
    restore_secrets: bool,
) -> Result<BackupRestoreResult, String> {
    restore_bundle(db, data_dir, path, mode, restore_secrets)
}

#[cfg(test)]
pub fn roundtrip_with_secrets_for_tests(
    db: &Db,
    target: &Path,
    entries: Vec<SecretEntry>,
) -> Result<BackupExportResult, String> {
    write_bundle_with_entries(db, target, true, Some(entries))
}

#[cfg(test)]
pub fn restore_collecting_secrets_for_tests(
    db: &Db,
    data_dir: &Path,
    path: &Path,
    mode: RestoreMode,
    restore_secrets: bool,
) -> Result<(BackupRestoreResult, Vec<(String, String)>), String> {
    let stored = std::cell::RefCell::new(Vec::new());
    let result = restore_bundle_with_store(
        db,
        data_dir,
        path,
        mode,
        restore_secrets,
        &|account, value| {
            stored
                .borrow_mut()
                .push((account.to_string(), value.to_string()));
            Ok(())
        },
    )?;
    Ok((result, stored.into_inner()))
}

#[cfg(test)]
pub fn doctor_for_tests(db: &Db, data_dir: &Path) -> Result<DataDoctorReport, String> {
    collect_data_doctor(db, data_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_memory::{AutomationInput, Db, NewMessage, PromptInput};

    fn seed(db: &Db) {
        let session = db
            .create_session("Sauvegarde test", None, "glm")
            .expect("session");
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "Bonjour sauvegarde",
            reasoning: None,
            model: None,
        })
        .expect("message");
        db.save_prompt(&PromptInput {
            id: None,
            title: "Prompt sauvegardé".into(),
            content: "Contenu".into(),
            tags: vec!["test".into()],
            category: "demo".into(),
            favorite: false,
        })
        .expect("prompt");
        db.save_automation(&AutomationInput {
            id: None,
            name: "Auto sauvegarde".into(),
            description: "".into(),
            prompt: "Résume".into(),
            profile_id: None,
            trigger_kind: "cron".into(),
            trigger_config: serde_json::json!({"expr": "0 9 * * *"}),
            enabled: true,
            next_run_at: None,
        })
        .expect("automation");
    }

    #[test]
    fn exports_inspects_and_restores_in_all_modes() {
        let dir = tempfile::tempdir().expect("dir");
        let source_path = dir.path().join("source.db");
        let source = Db::open(&source_path).expect("source");
        seed(&source);
        let bundle = dir.path().join("export.glmbackup");
        let exported = roundtrip_for_tests(&source, &bundle, false).expect("export");
        assert!(!exported.includes_secrets);
        assert_eq!(exported.secrets_exported, 0);
        assert_eq!(exported.counts.sessions, 1);
        assert_eq!(exported.counts.prompts, 1);
        assert_eq!(exported.counts.automations, 1);
        let raw = std::fs::read(&bundle).expect("bundle");
        assert!(raw.starts_with(b"PK"));

        // Dry-run sur une base neuve : compteurs et conflits lus sans écrire.
        let target_dir = dir.path().join("target");
        std::fs::create_dir_all(&target_dir).expect("dir");
        let target_path = target_dir.join("glm.db");
        let target = Db::open(&target_path).expect("target");
        let inspected = inspect_for_tests(&target, &bundle).expect("inspect");
        assert!(inspected.inspection.integrity_ok);
        assert_eq!(inspected.manifest.counts.sessions, 1);
        assert_eq!(inspected.manifest.counts.prompts, 1);
        assert_eq!(inspected.inspection.conflicts.prompts, 0);
        assert_eq!(inspected.current_counts.sessions, 0);

        // Fusion : ajoute le prompt sans écraser l'existant.
        let merged = restore_for_tests(&target, &target_dir, &bundle, RestoreMode::Merge, false)
            .expect("merge");
        assert_eq!(merged.counts.sessions, 1);
        assert_eq!(merged.counts.prompts, 1);
        assert!(merged
            .pre_restore_backup
            .as_ref()
            .map(|p| Path::new(p).is_file())
            .unwrap_or(false));
        assert_eq!(merged.counts_match, None);

        // Duplication : insère une copie avec de nouveaux identifiants.
        let duplicated =
            restore_for_tests(&target, &target_dir, &bundle, RestoreMode::Duplicate, false)
                .expect("duplicate");
        assert_eq!(duplicated.counts.sessions, 2);
        assert_eq!(duplicated.counts.prompts, 2);
        assert_eq!(duplicated.counts.messages, 2);

        // Écrasement : restaure exactement l'instantané et vérifie les compteurs.
        let overwritten =
            restore_for_tests(&target, &target_dir, &bundle, RestoreMode::Overwrite, false)
                .expect("overwrite");
        assert_eq!(overwritten.counts_match, Some(true));
        assert_eq!(overwritten.counts.sessions, 1);
        assert_eq!(overwritten.counts.messages, 1);
        assert_eq!(overwritten.counts.prompts, 1);

        let doctor = doctor_for_tests(&target, &target_dir).expect("doctor");
        assert!(doctor.integrity_ok);
        assert!(doctor.last_backup.is_some());
        let source_doctor = doctor_for_tests(&source, dir.path()).expect("doctor source");
        assert_eq!(source_doctor.last_bundle_integrity, Some(true));
    }

    #[test]
    fn rejects_corrupted_or_foreign_bundles() {
        let dir = tempfile::tempdir().expect("dir");
        let db = Db::open(dir.path().join("glm.db")).expect("db");
        let bundle = dir.path().join("valid.glmbackup");
        roundtrip_for_tests(&db, &bundle, false).expect("export");
        // Altère un octet de la base dans le ZIP : l'empreinte SHA256 doit échouer.
        let mut bytes = std::fs::read(&bundle).expect("read");
        let position = bytes.len() / 2;
        bytes[position] ^= 0xff;
        let corrupted = dir.path().join("corrupted.glmbackup");
        std::fs::write(&corrupted, bytes).expect("write");
        assert!(inspect_for_tests(&db, &corrupted).is_err());
        // Fichier quelconque.
        let text = dir.path().join("texte.glmbackup");
        std::fs::write(&text, b"pas un zip").expect("write");
        assert!(inspect_for_tests(&db, &text).is_err());
        // Mode inconnu.
        assert!(RestoreMode::parse("inconnu").is_none());
    }

    #[test]
    fn bundle_secrets_are_opt_in_and_filtered_on_restore() {
        let dir = tempfile::tempdir().expect("dir");
        let source = Db::open(dir.path().join("source.db")).expect("source");
        seed(&source);
        let bundle = dir.path().join("avec-secrets.glmbackup");
        let entries = vec![
            SecretEntry {
                account: "deepseek".into(),
                value: "sk-test-deepseek".into(),
            },
            SecretEntry {
                account: "server-token".into(),
                value: "sk-glm-server".into(),
            },
            SecretEntry {
                account: "signing/updater-key".into(),
                value: "ne-doit-jamais-sortir".into(),
            },
            SecretEntry {
                account: "inconnu".into(),
                value: "ignore".into(),
            },
        ];
        let exported = roundtrip_with_secrets_for_tests(&source, &bundle, entries)
            .expect("export avec secrets");
        assert!(exported.includes_secrets);
        assert_eq!(exported.secrets_exported, 4);
        let extracted = extract_bundle(&bundle).expect("extraction");
        assert!(extracted.manifest.includes_secrets);
        assert_eq!(extracted.manifest.secrets_accounts.len(), 4);
        assert_eq!(extracted.secrets.len(), 4);
        let inspected = inspect_for_tests(&source, &bundle).expect("inspect");
        assert!(inspected
            .warnings
            .iter()
            .any(|warning| warning.contains("secrets en clair")));

        // Sans option : aucun secrets.json, aucun secret exporté.
        let plain = dir.path().join("sans-secrets.glmbackup");
        let exported_plain =
            roundtrip_for_tests(&source, &plain, false).expect("export sans secrets");
        assert!(!exported_plain.includes_secrets);
        assert_eq!(exported_plain.secrets_exported, 0);
        let extracted_plain = extract_bundle(&plain).expect("extraction sans secrets");
        assert!(extracted_plain.secrets.is_empty());
        assert!(!extracted_plain.manifest.includes_secrets);

        // Restauration sans demande : secrets présents mais non restaurés.
        let target_dir = dir.path().join("target");
        std::fs::create_dir_all(&target_dir).expect("target dir");
        let target = Db::open(target_dir.join("glm.db")).expect("target");
        let (outcome, stored) = restore_collecting_secrets_for_tests(
            &target,
            &target_dir,
            &bundle,
            RestoreMode::Overwrite,
            false,
        )
        .expect("restauration sans secrets");
        assert_eq!(outcome.secrets_restored, 0);
        assert!(stored.is_empty());
        assert!(outcome
            .warnings
            .iter()
            .any(|warning| warning.contains("non restaurés")));

        // Restauration avec option : seuls les comptes connus et autorisés sont écrits.
        let (outcome, stored) = restore_collecting_secrets_for_tests(
            &target,
            &target_dir,
            &bundle,
            RestoreMode::Overwrite,
            true,
        )
        .expect("restauration avec secrets");
        assert_eq!(outcome.secrets_restored, 2);
        let accounts: Vec<&str> = stored.iter().map(|(account, _)| account.as_str()).collect();
        assert!(accounts.contains(&"deepseek"));
        assert!(accounts.contains(&"server-token"));
        assert!(!accounts.contains(&"signing/updater-key"));
        assert!(!accounts.contains(&"inconnu"));
        assert_eq!(
            stored
                .iter()
                .find(|(account, _)| account == "deepseek")
                .map(|(_, value)| value.as_str()),
            Some("sk-test-deepseek")
        );
        assert!(outcome
            .warnings
            .iter()
            .any(|warning| warning.contains("Secret refusé : signing/updater-key")));
        assert!(outcome
            .warnings
            .iter()
            .any(|warning| warning.contains("Secret inconnu ignoré : inconnu")));
    }

    #[test]
    fn conflicts_and_counts_cover_artcraft_tables() {
        let dir = tempfile::tempdir().expect("dir");
        let source = Db::open(dir.path().join("source.db")).expect("source");
        seed(&source);
        let tool = |path: &str| glm_memory::ExternalTool {
            id: "photocraft".into(),
            name: "PhotoCraft".into(),
            kind: "craft".into(),
            app_path: Some(path.into()),
            cli_path: Some("/usr/bin/photocraft-cli".into()),
            desktop_path: None,
            version: Some("0.24.6".into()),
            interface: "mcp".into(),
            status: "installed".into(),
            roots_required: true,
            last_error: None,
            tools_json: None,
            last_checked: 1,
            updated_at: 1,
        };
        source
            .upsert_external_tool(&tool("/usr/bin/photocraft-source"))
            .expect("source tool");
        source
            .record_artcraft_artifact("photocraft", "doc_save", "/source/photo.png", None)
            .expect("source artifact");
        source
            .insert_artcraft_artifact(
                "art-fixed",
                "photocraft",
                "doc_save",
                "/source/fixed.png",
                None,
                1,
            )
            .expect("artefact fixe source");

        let target_dir = dir.path().join("target");
        std::fs::create_dir_all(&target_dir).expect("target dir");
        let target = Db::open(target_dir.join("glm.db")).expect("target");
        target
            .upsert_external_tool(&tool("/usr/bin/photocraft-target"))
            .expect("target tool");
        target
            .insert_artcraft_artifact(
                "art-fixed",
                "photocraft",
                "doc_save",
                "/target/fixed.png",
                None,
                1,
            )
            .expect("artefact fixe cible");

        let bundle = dir.path().join("artcraft.glmbackup");
        let exported = roundtrip_for_tests(&source, &bundle, false).expect("export");
        assert_eq!(exported.counts.external_tools, 1);
        assert_eq!(exported.counts.artcraft_artifacts, 2);

        let inspected = inspect_for_tests(&target, &bundle).expect("inspect");
        assert_eq!(inspected.inspection.counts.external_tools, 1);
        assert_eq!(inspected.inspection.counts.artcraft_artifacts, 2);
        assert_eq!(inspected.inspection.conflicts.external_tools, 1);
        assert_eq!(inspected.inspection.conflicts.artcraft_artifacts, 1);
        assert!(inspected.inspection.conflicts.total() >= 2);

        // Fusion : l'existant n'est pas écrasé, seuls les éléments absents sont ajoutés.
        let merged = restore_for_tests(&target, &target_dir, &bundle, RestoreMode::Merge, false)
            .expect("merge");
        assert_eq!(merged.counts.external_tools, 1);
        assert_eq!(merged.counts.artcraft_artifacts, 2);
        let stored_tool = target
            .get_external_tool("photocraft")
            .expect("outil")
            .expect("présent");
        assert_eq!(
            stored_tool.app_path.as_deref(),
            Some("/usr/bin/photocraft-target")
        );
        let stored_fixed = target
            .get_artcraft_artifact("art-fixed")
            .expect("artefact")
            .expect("présent");
        assert_eq!(stored_fixed.path, "/target/fixed.png");

        // Écrasement : compteurs complets vérifiés et données source restaurées.
        let overwritten =
            restore_for_tests(&target, &target_dir, &bundle, RestoreMode::Overwrite, false)
                .expect("overwrite");
        assert_eq!(overwritten.counts_match, Some(true));
        assert_eq!(overwritten.counts.external_tools, 1);
        assert_eq!(overwritten.counts.artcraft_artifacts, 2);
        let restored_tool = target
            .get_external_tool("photocraft")
            .expect("outil")
            .expect("présent");
        assert_eq!(
            restored_tool.app_path.as_deref(),
            Some("/usr/bin/photocraft-source")
        );
        let restored_fixed = target
            .get_artcraft_artifact("art-fixed")
            .expect("artefact")
            .expect("présent");
        assert_eq!(restored_fixed.path, "/source/fixed.png");
    }
}

/// Preuve manuelle sur une copie de la base réelle (jamais la base vivante) :
/// `GLM_REAL_DB=/tmp/opencode/glm-copie.db cargo test -p glm-desktop manual_backup_real_db_proof -- --ignored --nocapture`.
#[cfg(test)]
mod real_db_proof {
    use super::*;
    use glm_memory::backup::RestoreMode;

    #[test]
    #[ignore]
    fn manual_backup_real_db_proof() {
        let source =
            std::env::var("GLM_REAL_DB").expect("GLM_REAL_DB doit pointer une COPIE de la base");
        let source = PathBuf::from(source);
        assert!(source.is_file(), "copie introuvable");
        let dir = tempfile::tempdir().expect("dir");
        let work_db = dir.path().join("glm.db");
        std::fs::copy(&source, &work_db).expect("copie");
        let db = Db::open(&work_db).expect("ouverture copie");
        // S'assure que le registre ArtCraft et un artefact sont présents dans
        // la copie pour prouver leur round-trip même si la base réelle n'a pas
        // encore exécuté d'action ArtCraft.
        if db.list_external_tools().expect("outils").is_empty() {
            db.upsert_external_tool(&glm_memory::ExternalTool {
                id: "photocraft".into(),
                name: "PhotoCraft".into(),
                kind: "craft".into(),
                app_path: Some("/usr/bin/photocraft".into()),
                cli_path: Some("/usr/bin/photocraft-cli".into()),
                desktop_path: None,
                version: Some("0.24.6".into()),
                interface: "mcp".into(),
                status: "installed".into(),
                roots_required: true,
                last_error: None,
                tools_json: None,
                last_checked: 1,
                updated_at: 1,
            })
            .expect("outil preuve");
        }
        if db.list_artcraft_artifacts(1).expect("artefacts").is_empty() {
            db.record_artcraft_artifact(
                "photocraft",
                "doc_save",
                "/tmp/opencode/preuve-artcraft.png",
                None,
            )
            .expect("artefact preuve");
        }
        let before = db.data_counts().expect("counts");
        assert!(db.integrity_ok().expect("integrity"));
        let bundle = dir.path().join("reel.glmbackup");
        let exported = roundtrip_for_tests(&db, &bundle, false).expect("export");
        let inspected = inspect_for_tests(&db, &bundle).expect("inspect");
        assert!(inspected.inspection.integrity_ok);
        assert!(!inspected.manifest.includes_secrets);
        assert_eq!(inspected.manifest.counts, before);
        let overwritten =
            restore_for_tests(&db, dir.path(), &bundle, RestoreMode::Overwrite, false)
                .expect("restore overwrite");
        assert_eq!(overwritten.counts_match, Some(true));
        let pre_restore = overwritten
            .pre_restore_backup
            .clone()
            .expect("sauvegarde pré-restauration");
        assert!(Path::new(&pre_restore).is_file());
        let backup_ok = glm_memory::backup::sqlite_integrity_ok(Path::new(&pre_restore))
            .expect("intégrité pré-restauration");
        assert!(backup_ok);
        let backup_integrity = if backup_ok { "ok" } else { "ko" };
        let after = db.data_counts().expect("counts after");
        assert_eq!(after, before);
        println!(
            "PREUVE backup reel: schema=v{} sessions={} messages={} bots={} templates={} agents={} docs={} chunks={} automations={} prompts={} settings={} connections={} providers={} images={} memories={} user_memories={} runs={} external_tools={} artcraft_artifacts={} bundle={} octets restauration=overwrite compteurs_identiques={} pre_restore_integrite={}",
            db.schema_version().expect("version"),
            after.sessions,
            after.messages,
            after.bots,
            after.subagent_templates,
            after.custom_agents,
            after.documents,
            after.document_chunks,
            after.automations,
            after.prompts,
            after.settings,
            after.connections,
            after.providers,
            after.images,
            after.memories,
            after.user_memories,
            after.agent_runs,
            after.external_tools,
            after.artcraft_artifacts,
            exported.bytes,
            after == before,
            backup_integrity
        );
    }
}
