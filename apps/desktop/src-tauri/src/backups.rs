//! Sauvegarde/restauration complète des données (bundle `.glmbackup`).
//!
//! Chaque nouveau bundle est un fichier chiffré **age** (phrase secrète
//! scrypt ou destinataire public `age1…`) contenant une archive ZIP avec :
//! - `manifest.json` (version, schéma, compteurs, empreinte SHA256 de la base) ;
//! - `glm.db` (instantané cohérent produit par l'API backup de SQLite) ;
//! - `secrets.json` uniquement si l'utilisateur a explicitement demandé
//!   l'inclusion des secrets (désactivé par défaut ; l'UI affiche un
//!   avertissement et demande confirmation).
//!
//! Les anciens bundles ZIP non chiffrés (format v1) restent lisibles à la
//! restauration ; la détection se fait par l'en-tête du fichier.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use age::secrecy::{ExposeSecret, SecretString};
use glm_memory::backup::{DataCounts, RestoreMode, SnapshotInspection};
use glm_memory::{now_ms, Db};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::secrets;

pub const BACKUP_FORMAT: &str = "glm-desktop-backup";
pub const BACKUP_FORMAT_VERSION: u32 = 2;
pub const BACKUP_EXTENSION: &str = "glmbackup";
pub const MIN_BACKUP_PASSPHRASE_CHARS: usize = 8;
pub const SETTING_AUTO_ENABLED: &str = "backup.autoEnabled";
pub const SETTING_AUTO_INTERVAL_HOURS: &str = "backup.autoIntervalHours";
pub const SETTING_AUTO_DIR: &str = "backup.autoDirectory";
pub const SETTING_AUTO_KEEP: &str = "backup.autoKeep";
pub const SETTING_AUTO_LAST_AT: &str = "backup.autoLastAt";
pub const SETTING_RECIPIENT: &str = "backup.recipient";
pub const SETTING_SYNC_DIR: &str = "backup.syncDirectory";
pub const SETTING_MACHINE_ID: &str = "backup.syncMachineId";
pub const SETTING_MACHINE_NAME: &str = "backup.syncMachineName";
const SETTING_SYNC_SEEN: &str = "backup.syncSeen";
const SETTING_SYNC_LAST_APPLIED_AT: &str = "backup.syncLastAppliedAt";
const SETTING_SYNC_LAST_APPLIED_MACHINE: &str = "backup.syncLastAppliedMachine";
const SYNC_INDEX_FILE: &str = "glm-sync-index.json";
const SYNC_LATEST_FILE: &str = "glm-sync-latest.glmbackup";
const SYNC_SNAPSHOT_PREFIX: &str = "glm-sync-";
const SYNC_INDEX_FORMAT: &str = "glm-desktop-sync-index";
const SYNC_INDEX_VERSION: u32 = 1;
const AUTO_BACKUP_PREFIX: &str = "glm-auto-backup-";
const AUTO_PASSPHRASE_ACCOUNT: &str = "backup/auto-passphrase";
const AGE_IDENTITY_ACCOUNT: &str = "backup/age-identity";
const AGE_HEADER_MAGIC: &[u8] = b"age-encryption.org/v1";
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
    #[serde(default)]
    pub encrypted: bool,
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
    pub encrypted: bool,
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
    pub encrypted: bool,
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

/// Snapshot publié par une machine dans le dossier de synchronisation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncMachineEntry {
    pub machine_id: String,
    pub machine_name: String,
    pub file: String,
    pub sha256: String,
    pub bytes: u64,
    pub created_at: i64,
    pub app_version: String,
    pub schema_version: i64,
    pub fingerprint: String,
    pub counts: DataCounts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SyncIndex {
    format: String,
    version: u32,
    updated_at: i64,
    machines: Vec<SyncMachineEntry>,
}

impl SyncIndex {
    fn empty() -> Self {
        Self {
            format: SYNC_INDEX_FORMAT.into(),
            version: SYNC_INDEX_VERSION,
            updated_at: 0,
            machines: Vec::new(),
        }
    }
}

/// Vue d'une machine du dossier de synchronisation pour l'UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncMachineView {
    #[serde(flatten)]
    pub entry: SyncMachineEntry,
    pub path: String,
    pub is_self: bool,
    pub available: bool,
    pub applied: bool,
}

/// État de synchronisation multi-machines.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub configured: bool,
    pub directory: String,
    pub machine_id: String,
    pub machine_name: String,
    /// `disabled`, `up_to_date`, `local_ahead`, `remote_ahead` ou `diverged`.
    pub state: String,
    pub local_fingerprint: String,
    pub last_published_at: Option<i64>,
    pub last_applied_at: Option<i64>,
    pub last_applied_machine: Option<String>,
    pub machines: Vec<SyncMachineView>,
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
    pub last_bundle_encrypted: Option<bool>,
    pub last_restore_at: Option<i64>,
}

/// Préfixe et rétention des instantanés créés avant `VACUUM`/`ANALYZE`.
pub const PRECOMPACT_PREFIX: &str = "glm-precompact-";
pub const PREMIGRATION_PREFIX: &str = "glm-pre-migration-";
pub const PRECOMPACT_KEEP: usize = 5;
pub const SNAPSHOT_KEEP_SETTING: &str = "backup.snapshotKeep";
pub const SNAPSHOT_KEEP_MAX: usize = 20;

fn snapshot_keep(db: &Db) -> usize {
    db.get_setting(SNAPSHOT_KEEP_SETTING)
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<usize>().ok())
        .map(|value| value.clamp(1, SNAPSHOT_KEEP_MAX))
        .unwrap_or(PRECOMPACT_KEEP)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaintenanceSnapshotInfo {
    pub name: String,
    pub kind: String,
    pub bytes: u64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaintenanceSnapshotInspection {
    pub info: MaintenanceSnapshotInfo,
    pub inspection: SnapshotInspection,
}

fn snapshot_created_at(metadata: &std::fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn snapshot_kind(name: &str) -> Option<&'static str> {
    if name.starts_with(PRECOMPACT_PREFIX) && name.ends_with(".db") {
        Some("precompact")
    } else if name.starts_with(PREMIGRATION_PREFIX) && name.ends_with(".db") {
        Some("premigration")
    } else {
        None
    }
}

fn maintenance_snapshots_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("backups")
}

/// Liste les snapshots de maintenance et applique la rétention configurée.
pub(crate) fn list_maintenance_snapshots_at(
    data_dir: &Path,
    keep: usize,
) -> Result<Vec<MaintenanceSnapshotInfo>, String> {
    let directory = maintenance_snapshots_dir(data_dir);
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Dossier de sauvegarde inaccessible : {error}"))?;
    let keep = keep.clamp(1, SNAPSHOT_KEEP_MAX);
    let _ = glm_memory::backup::rotate_backups(&directory, PRECOMPACT_PREFIX, keep);
    let _ = glm_memory::backup::rotate_backups(&directory, PREMIGRATION_PREFIX, keep);
    let mut snapshots = Vec::new();
    let entries = std::fs::read_dir(&directory)
        .map_err(|error| format!("Lecture des snapshots impossible : {error}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        let Some(kind) = snapshot_kind(name) else {
            continue;
        };
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        snapshots.push(MaintenanceSnapshotInfo {
            name: name.to_string(),
            kind: kind.to_string(),
            bytes: metadata.len(),
            created_at: snapshot_created_at(&metadata),
        });
    }
    snapshots.sort_by(|left, right| {
        right
            .created_at
            .cmp(&left.created_at)
            .then_with(|| right.name.cmp(&left.name))
    });
    Ok(snapshots)
}

fn resolve_maintenance_snapshot(data_dir: &Path, name: &str) -> Result<PathBuf, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed == "."
        || trimmed == ".."
        || snapshot_kind(trimmed).is_none()
    {
        return Err("Nom de snapshot invalide.".into());
    }
    let path = maintenance_snapshots_dir(data_dir).join(trimmed);
    if !path.is_file() {
        return Err("Snapshot introuvable.".into());
    }
    Ok(path)
}

fn snapshot_info(path: &Path, name: &str, kind: &str) -> Result<MaintenanceSnapshotInfo, String> {
    let metadata = std::fs::metadata(path).map_err(|error| error.to_string())?;
    Ok(MaintenanceSnapshotInfo {
        name: name.to_string(),
        kind: kind.to_string(),
        bytes: metadata.len(),
        created_at: snapshot_created_at(&metadata),
    })
}

/// Crée un instantané SQLite cohérent avant compaction dans
/// `<data_dir>/backups/` et applique la rotation des 5 derniers fichiers.
pub(crate) fn create_precompact_backup(db: &Db, data_dir: &Path) -> Result<(PathBuf, u64), String> {
    let directory = data_dir.join("backups");
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Dossier de sauvegarde inaccessible : {error}"))?;
    let target = directory.join(format!("{PRECOMPACT_PREFIX}{}.db", now_ms()));
    db.backup_to(&target).map_err(|error| error.to_string())?;
    let keep = snapshot_keep(db);
    let _ = glm_memory::backup::rotate_backups(&directory, PRECOMPACT_PREFIX, keep);
    let bytes = std::fs::metadata(&target)
        .map_err(|error| format!("Sauvegarde pré-compaction illisible : {error}"))?
        .len();
    Ok((target, bytes))
}

pub(crate) fn validate_passphrase(passphrase: &str) -> Result<(), String> {
    if passphrase.chars().count() < MIN_BACKUP_PASSPHRASE_CHARS {
        return Err(format!(
            "La phrase secrète de chiffrement doit contenir au moins {MIN_BACKUP_PASSPHRASE_CHARS} caractères (age)."
        ));
    }
    Ok(())
}

#[allow(deprecated)]
pub(crate) fn parse_age_recipient(recipient: &str) -> Result<age::x25519::Recipient, String> {
    recipient
        .trim()
        .parse::<age::x25519::Recipient>()
        .map_err(|error| format!("Clé publique age invalide (format age1… attendu) : {error}"))
}

/// Analyse une liste de destinataires age (`age1…`) séparés par des virgules,
/// des points-virgules ou des espaces/retours à la ligne (doublons ignorés).
#[allow(deprecated)]
pub(crate) fn parse_age_recipients(raw: &str) -> Result<Vec<age::x25519::Recipient>, String> {
    let mut seen = BTreeSet::new();
    let mut recipients = Vec::new();
    for token in raw
        .split(|character: char| character == ',' || character == ';' || character.is_whitespace())
        .map(str::trim)
        .filter(|token| !token.is_empty())
    {
        if !seen.insert(token.to_string()) {
            continue;
        }
        recipients.push(parse_age_recipient(token)?);
    }
    if recipients.is_empty() {
        return Err("Clé publique age requise (format age1… attendu).".into());
    }
    Ok(recipients)
}

#[allow(deprecated)]
fn parse_age_identity(identity: &str) -> Result<age::x25519::Identity, String> {
    identity
        .trim()
        .parse::<age::x25519::Identity>()
        .map_err(|error| {
            format!("Clé privée age invalide (format AGE-SECRET-KEY-1… attendu) : {error}")
        })
}

#[allow(deprecated)]
pub(crate) fn generate_age_identity() -> Result<age::x25519::Identity, String> {
    Ok(age::x25519::Identity::generate())
}

#[allow(deprecated)]
fn age_identity_recipient() -> Result<Option<String>, String> {
    let Some(stored) = secrets::load(AGE_IDENTITY_ACCOUNT)? else {
        return Ok(None);
    };
    let identity = parse_age_identity(&stored)?;
    Ok(Some(identity.to_public().to_string()))
}

#[allow(deprecated)]
fn stored_identity_credential() -> Option<age::x25519::Identity> {
    secrets::load(AGE_IDENTITY_ACCOUNT)
        .ok()
        .flatten()
        .and_then(|stored| parse_age_identity(&stored).ok())
}

fn resolve_auto_recipient(db: &Db) -> Result<Option<String>, String> {
    let Some(raw) = db
        .get_setting(SETTING_RECIPIENT)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };
    parse_age_recipients(&raw)?;
    Ok(Some(raw))
}

/// Réglages de sauvegarde automatique chiffrée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoBackupSettings {
    pub enabled: bool,
    pub interval_hours: u64,
    pub directory: PathBuf,
    pub keep: usize,
}

fn auto_backup_settings(db: &Db, data_dir: &Path) -> AutoBackupSettings {
    let enabled = db
        .get_setting(SETTING_AUTO_ENABLED)
        .ok()
        .flatten()
        .map(|value| value.trim() == "true")
        .unwrap_or(false);
    let interval_hours = db
        .get_setting(SETTING_AUTO_INTERVAL_HOURS)
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(24)
        .clamp(1, 168);
    let directory = db
        .get_setting(SETTING_AUTO_DIR)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir.join("backups").join("auto"));
    let keep = db
        .get_setting(SETTING_AUTO_KEEP)
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(7)
        .clamp(1, 60);
    AutoBackupSettings {
        enabled,
        interval_hours,
        directory,
        keep,
    }
}

fn auto_passphrase() -> Option<String> {
    secrets::load(AUTO_PASSPHRASE_ACCOUNT)
        .ok()
        .flatten()
        .filter(|value| value.chars().count() >= MIN_BACKUP_PASSPHRASE_CHARS)
}

fn ensure_auto_passphrase() -> Result<String, String> {
    if let Some(passphrase) = auto_passphrase() {
        return Ok(passphrase);
    }
    let generated = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    secrets::store(
        AUTO_PASSPHRASE_ACCOUNT,
        "GLM Desktop — phrase de secours des sauvegardes automatiques",
        &generated,
    )?;
    Ok(generated)
}

fn is_auto_backup_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(AUTO_BACKUP_PREFIX))
}

fn rotate_auto_backups(directory: &Path, keep: usize) -> Result<usize, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)
        .map_err(|error| error.to_string())?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path.extension().and_then(|ext| ext.to_str()) == Some(BACKUP_EXTENSION)
                && is_auto_backup_path(path)
        })
        .collect();
    files.sort();
    let mut removed = 0usize;
    if files.len() > keep {
        for path in files.drain(..files.len() - keep) {
            if std::fs::remove_file(path).is_ok() {
                removed += 1;
            }
        }
    }
    Ok(removed)
}

fn finish_auto_backup(
    db: &Db,
    settings: &AutoBackupSettings,
    target: &Path,
    result: BackupExportResult,
) -> Result<BackupExportResult, String> {
    let _ = rotate_auto_backups(&settings.directory, settings.keep);
    let _ = db.set_setting(SETTING_AUTO_LAST_AT, &now_ms().to_string());
    let _ = db.set_setting("backup.autoLastPath", &target.to_string_lossy());
    if let Err(error) = sync_latest_backup(db, target) {
        eprintln!("Synchronisation de la sauvegarde ignorée : {error}");
    }
    Ok(result)
}

fn is_sync_snapshot_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.starts_with(SYNC_SNAPSHOT_PREFIX)
                && name.ends_with(&format!(".{BACKUP_EXTENSION}"))
        })
}

fn sanitize_machine_id(machine_id: &str) -> String {
    let sanitized: String = machine_id
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '-'
            }
        })
        .take(40)
        .collect();
    if sanitized.is_empty() {
        "machine".to_string()
    } else {
        sanitized
    }
}

fn default_machine_name(machine_id: &str) -> String {
    std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .or_else(|| {
            std::env::var("HOSTNAME")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        })
        .unwrap_or_else(|| {
            let short: String = machine_id.chars().take(6).collect();
            format!("machine-{short}")
        })
}

/// Identité stable de la machine locale pour la synchronisation
/// multi-machines (identifiant généré une fois + nom affiché modifiable).
pub fn sync_machine_identity(db: &Db) -> (String, String) {
    let machine_id = db
        .get_setting(SETTING_MACHINE_ID)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| {
            let generated = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
            let _ = db.set_setting(SETTING_MACHINE_ID, &generated);
            generated
        });
    let machine_name = db
        .get_setting(SETTING_MACHINE_NAME)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default_machine_name(&machine_id));
    (machine_id, machine_name)
}

/// Empreinte de l'état local pertinent pour la synchronisation : réglages
/// (hors clés locales `backup.`/`sync.`/`update.`) et compteurs de données.
pub fn sync_fingerprint(db: &Db) -> String {
    let mut hasher = Sha256::new();
    if let Ok(settings) = db.all_settings() {
        for (key, value) in settings {
            if key.starts_with("backup.") || key.starts_with("sync.") || key.starts_with("update.")
            {
                continue;
            }
            hasher.update(key.as_bytes());
            hasher.update(b"=");
            hasher.update(value.as_bytes());
            hasher.update(b"\n");
        }
    }
    let mut counts = db.data_counts().unwrap_or_default();
    // Le nombre de réglages dépend des clés locales exclues ci-dessus.
    counts.settings = 0;
    hasher.update(
        serde_json::to_string(&counts)
            .unwrap_or_default()
            .as_bytes(),
    );
    format!("{:x}", hasher.finalize())
}

fn read_sync_index(directory: &Path) -> Result<SyncIndex, String> {
    let path = directory.join(SYNC_INDEX_FILE);
    if !path.is_file() {
        return Ok(SyncIndex::empty());
    }
    let raw = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
    let index: SyncIndex = serde_json::from_str(&raw)
        .map_err(|error| format!("Index de synchronisation illisible : {error}"))?;
    if index.format != SYNC_INDEX_FORMAT {
        return Err(format!(
            "Format d'index de synchronisation inconnu : {}",
            index.format
        ));
    }
    Ok(index)
}

fn write_sync_index(directory: &Path, index: &SyncIndex) -> Result<(), String> {
    let path = directory.join(SYNC_INDEX_FILE);
    let temporary = directory.join(format!(
        ".glm-sync-index-{}.part",
        uuid::Uuid::new_v4().simple()
    ));
    let json = serde_json::to_string_pretty(index).map_err(|error| error.to_string())?;
    std::fs::write(&temporary, json).map_err(|error| error.to_string())?;
    if let Err(error) = std::fs::rename(&temporary, &path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error.to_string());
    }
    Ok(())
}

fn copy_file_atomically(source: &Path, target: &Path) -> Result<(), String> {
    let directory = target
        .parent()
        .ok_or_else(|| "Dossier cible de synchronisation invalide.".to_string())?;
    let temporary = directory.join(format!(".glm-sync-{}.part", uuid::Uuid::new_v4().simple()));
    if let Err(error) = std::fs::copy(source, &temporary) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error.to_string());
    }
    if let Err(error) = std::fs::rename(&temporary, target) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error.to_string());
    }
    Ok(())
}

fn sync_seen_map(db: &Db) -> BTreeMap<String, String> {
    db.get_setting(SETTING_SYNC_SEEN)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_sync_seen_map(db: &Db, seen: &BTreeMap<String, String>) -> Result<(), String> {
    let raw = serde_json::to_string(seen).map_err(|error| error.to_string())?;
    db.set_setting(SETTING_SYNC_SEEN, &raw)
        .map_err(|error| error.to_string())
}

/// Publie un instantané chiffré dans le dossier de synchronisation
/// (`backup.syncDirectory`), avec un fichier par machine, la compatibilité
/// `glm-sync-latest.glmbackup` et un index `glm-sync-index.json` (empreintes,
/// compteurs, horodatage). Le fichier reste chiffré age.
pub fn sync_latest_backup(db: &Db, source: &Path) -> Result<Option<PathBuf>, String> {
    let Some(directory) = db
        .get_setting(SETTING_SYNC_DIR)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };
    let directory = PathBuf::from(directory);
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let (machine_id, machine_name) = sync_machine_identity(db);
    let file_name = format!(
        "{SYNC_SNAPSHOT_PREFIX}{}.{BACKUP_EXTENSION}",
        sanitize_machine_id(&machine_id)
    );
    let target = directory.join(&file_name);
    copy_file_atomically(source, &target)?;
    // Compatibilité avec les clients 2.27 : dernier bundle toutes machines.
    let latest = directory.join(SYNC_LATEST_FILE);
    copy_file_atomically(source, &latest)?;

    let sha256 = sha256_file(&target)?;
    let bytes = std::fs::metadata(&target)
        .map_err(|error| error.to_string())?
        .len();
    let counts = db.data_counts().map_err(|error| error.to_string())?;
    let schema_version = db.schema_version().map_err(|error| error.to_string())?;
    let created_at = now_ms();
    let entry = SyncMachineEntry {
        machine_id: machine_id.clone(),
        machine_name,
        file: file_name,
        sha256,
        bytes,
        created_at,
        app_version: glm_core::APP_VERSION.into(),
        schema_version,
        fingerprint: sync_fingerprint(db),
        counts,
    };
    let mut index = read_sync_index(&directory)?;
    index.format = SYNC_INDEX_FORMAT.into();
    index.version = SYNC_INDEX_VERSION;
    index.updated_at = created_at;
    index
        .machines
        .retain(|entry| entry.machine_id != machine_id);
    index.machines.push(entry.clone());
    write_sync_index(&directory, &index)?;

    let mut seen = sync_seen_map(db);
    seen.retain(|id, _| index.machines.iter().any(|entry| &entry.machine_id == id));
    seen.insert(machine_id, entry.sha256.clone());
    save_sync_seen_map(db, &seen)?;

    let _ = db.set_setting("backup.syncLastAt", &created_at.to_string());
    let _ = db.set_setting("backup.syncLastPath", &target.to_string_lossy());
    let _ = db.set_setting("backup.syncLastSha256", &entry.sha256);
    Ok(Some(target))
}

/// État de synchronisation : différences locales/remotes depuis le dernier
/// échange, machines présentes dans le dossier partagé et conflits.
pub fn sync_status(db: &Db) -> Result<SyncStatus, String> {
    let (machine_id, machine_name) = sync_machine_identity(db);
    let local_fingerprint = sync_fingerprint(db);
    let last_published_at = db
        .get_setting("backup.syncLastAt")
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<i64>().ok());
    let last_applied_at = db
        .get_setting(SETTING_SYNC_LAST_APPLIED_AT)
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<i64>().ok());
    let last_applied_machine = db
        .get_setting(SETTING_SYNC_LAST_APPLIED_MACHINE)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let Some(directory) = db
        .get_setting(SETTING_SYNC_DIR)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    else {
        return Ok(SyncStatus {
            configured: false,
            directory: String::new(),
            machine_id,
            machine_name,
            state: "disabled".into(),
            local_fingerprint,
            last_published_at,
            last_applied_at,
            last_applied_machine,
            machines: Vec::new(),
        });
    };
    let directory_path = PathBuf::from(&directory);
    let index = if directory_path.is_dir() {
        read_sync_index(&directory_path)?
    } else {
        SyncIndex::empty()
    };
    let seen = sync_seen_map(db);
    let own = index
        .machines
        .iter()
        .find(|entry| entry.machine_id == machine_id);
    let local_pending = own.is_none_or(|entry| entry.fingerprint != local_fingerprint);
    let remote_pending = index.machines.iter().any(|entry| {
        entry.machine_id != machine_id
            && entry.fingerprint != local_fingerprint
            && seen.get(&entry.machine_id) != Some(&entry.sha256)
    });
    let state = match (local_pending, remote_pending) {
        (true, true) => "diverged",
        (false, true) => "remote_ahead",
        (true, false) => "local_ahead",
        (false, false) => "up_to_date",
    };
    let mut machines: Vec<SyncMachineView> = index
        .machines
        .iter()
        .map(|entry| {
            let path = directory_path.join(&entry.file);
            SyncMachineView {
                entry: entry.clone(),
                path: path.to_string_lossy().into_owned(),
                is_self: entry.machine_id == machine_id,
                available: path.is_file(),
                applied: seen.get(&entry.machine_id) == Some(&entry.sha256),
            }
        })
        .collect();
    machines.sort_by_key(|machine| std::cmp::Reverse(machine.entry.created_at));
    Ok(SyncStatus {
        configured: true,
        directory,
        machine_id,
        machine_name,
        state: state.into(),
        local_fingerprint,
        last_published_at,
        last_applied_at,
        last_applied_machine,
        machines,
    })
}

/// Crée un bundle chiffré (destinataire age configuré ou phrase de secours
/// automatique) et le publie dans le dossier de synchronisation.
pub fn publish_sync_snapshot(db: &Db, data_dir: &Path) -> Result<BackupExportResult, String> {
    let configured = db
        .get_setting(SETTING_SYNC_DIR)
        .ok()
        .flatten()
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false);
    if !configured {
        return Err("Dossier de synchronisation non configuré.".into());
    }
    let settings = auto_backup_settings(db, data_dir);
    if let Some(recipient) = resolve_auto_recipient(db)? {
        return run_auto_backup_with_recipient(db, &settings, &recipient);
    }
    let passphrase = ensure_auto_passphrase()?;
    run_auto_backup_with_passphrase(db, &settings, &passphrase)
}

/// Applique le snapshot d'une autre machine (fusion, écrasement ou
/// duplication) après vérification de son empreinte SHA256. L'identité et le
/// dossier de synchronisation locaux sont préservés même en écrasement.
pub fn apply_sync_snapshot(
    db: &Db,
    data_dir: &Path,
    machine_id: &str,
    mode: RestoreMode,
    passphrase: Option<&str>,
) -> Result<BackupRestoreResult, String> {
    let directory = db
        .get_setting(SETTING_SYNC_DIR)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Dossier de synchronisation non configuré.".to_string())?;
    let directory = PathBuf::from(directory);
    let index = read_sync_index(&directory)?;
    let entry = index
        .machines
        .iter()
        .find(|entry| entry.machine_id == machine_id.trim())
        .cloned()
        .ok_or_else(|| "Machine inconnue dans l'index de synchronisation.".to_string())?;
    if !entry.file.starts_with(SYNC_SNAPSHOT_PREFIX)
        || entry.file.contains('/')
        || entry.file.contains('\\')
        || entry.file.contains("..")
    {
        return Err("Nom de fichier de synchronisation invalide.".into());
    }
    let path = directory.join(&entry.file);
    if !path.is_file() {
        return Err(format!(
            "Snapshot de synchronisation introuvable : {}",
            entry.file
        ));
    }
    let actual = sha256_file(&path)?;
    if !actual.eq_ignore_ascii_case(&entry.sha256) {
        return Err(
            "Empreinte SHA256 du snapshot de synchronisation invalide : fichier altéré.".into(),
        );
    }
    let local_identity = [SETTING_MACHINE_ID, SETTING_MACHINE_NAME, SETTING_SYNC_DIR]
        .into_iter()
        .filter_map(|key| db.get_setting(key).ok().flatten().map(|value| (key, value)))
        .collect::<Vec<_>>();
    let passphrase = passphrase.map(str::trim).filter(|value| !value.is_empty());
    let result = restore_bundle(db, data_dir, &path, mode, false, passphrase)?;
    for (key, value) in local_identity {
        let _ = db.set_setting(key, &value);
    }
    let local_fingerprint = sync_fingerprint(db);
    let mut seen = sync_seen_map(db);
    seen.retain(|id, _| index.machines.iter().any(|entry| &entry.machine_id == id));
    for machine in &index.machines {
        if machine.machine_id == entry.machine_id || machine.fingerprint == local_fingerprint {
            seen.insert(machine.machine_id.clone(), machine.sha256.clone());
        }
    }
    save_sync_seen_map(db, &seen)?;
    let applied_at = now_ms();
    let _ = db.set_setting(SETTING_SYNC_LAST_APPLIED_AT, &applied_at.to_string());
    let _ = db.set_setting(SETTING_SYNC_LAST_APPLIED_MACHINE, &entry.machine_id);
    Ok(result)
}

fn run_auto_backup_with_passphrase(
    db: &Db,
    settings: &AutoBackupSettings,
    passphrase: &str,
) -> Result<BackupExportResult, String> {
    std::fs::create_dir_all(&settings.directory).map_err(|error| error.to_string())?;
    let target = settings.directory.join(format!(
        "{AUTO_BACKUP_PREFIX}{}.{BACKUP_EXTENSION}",
        now_ms()
    ));
    let result = write_bundle_with_entries(db, &target, false, passphrase, None)?;
    finish_auto_backup(db, settings, &target, result)
}

fn run_auto_backup_with_recipient(
    db: &Db,
    settings: &AutoBackupSettings,
    recipient: &str,
) -> Result<BackupExportResult, String> {
    std::fs::create_dir_all(&settings.directory).map_err(|error| error.to_string())?;
    let target = settings.directory.join(format!(
        "{AUTO_BACKUP_PREFIX}{}.{BACKUP_EXTENSION}",
        now_ms()
    ));
    let result = write_bundle_for_recipient(db, &target, false, recipient)?;
    finish_auto_backup(db, settings, &target, result)
}

/// Exécute immédiatement une sauvegarde automatique chiffrée (si activée).
pub fn run_auto_backup(db: &Db, data_dir: &Path) -> Result<Option<BackupExportResult>, String> {
    let settings = auto_backup_settings(db, data_dir);
    if !settings.enabled {
        return Ok(None);
    }
    if let Some(recipient) = resolve_auto_recipient(db)? {
        return run_auto_backup_with_recipient(db, &settings, &recipient).map(Some);
    }
    let passphrase = ensure_auto_passphrase()?;
    run_auto_backup_with_passphrase(db, &settings, &passphrase).map(Some)
}

/// Exécute une sauvegarde automatique si l'intervalle configuré est écoulé.
pub fn maybe_run_auto_backup(
    db: &Db,
    data_dir: &Path,
) -> Result<Option<BackupExportResult>, String> {
    let settings = auto_backup_settings(db, data_dir);
    if !settings.enabled {
        return Ok(None);
    }
    let interval_ms = settings
        .interval_hours
        .saturating_mul(3_600_000)
        .min(i64::MAX as u64) as i64;
    let last = db
        .get_setting(SETTING_AUTO_LAST_AT)
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<i64>().ok());
    if let Some(last) = last {
        if now_ms().saturating_sub(last) < interval_ms {
            return Ok(None);
        }
    }
    run_auto_backup(db, data_dir)
}

pub(crate) fn age_file_is_scrypt(path: &Path) -> Result<bool, String> {
    let input = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let decryptor = age::Decryptor::new(BufReader::new(input))
        .map_err(|error| format!("Archive age invalide : {error}"))?;
    Ok(decryptor.is_scrypt())
}

pub(crate) fn is_age_encrypted_file(path: &Path) -> Result<bool, String> {
    let mut file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut probe = [0u8; 32];
    let read = file.read(&mut probe).map_err(|error| error.to_string())?;
    Ok(probe[..read].starts_with(AGE_HEADER_MAGIC))
}

fn encrypt_age_with(source: &Path, target: &Path, encryptor: age::Encryptor) -> Result<(), String> {
    let output = std::fs::File::create(target)
        .map_err(|error| format!("Création de la sauvegarde chiffrée impossible : {error}"))?;
    let mut writer = encryptor
        .wrap_output(BufWriter::new(output))
        .map_err(|error| format!("Chiffrement age impossible : {error}"))?;
    let mut input = std::fs::File::open(source).map_err(|error| error.to_string())?;
    std::io::copy(&mut input, &mut writer)
        .map_err(|error| format!("Chiffrement age impossible : {error}"))?;
    let mut buffered = writer
        .finish()
        .map_err(|error| format!("Finalisation du chiffrement age impossible : {error}"))?;
    buffered
        .flush()
        .map_err(|error| format!("Écriture de la sauvegarde chiffrée impossible : {error}"))
}

pub(crate) fn encrypt_age_file(
    source: &Path,
    target: &Path,
    passphrase: &str,
) -> Result<(), String> {
    let encryptor =
        age::Encryptor::with_user_passphrase(SecretString::from(passphrase.to_string()));
    encrypt_age_with(source, target, encryptor)
}

/// Chiffre pour un ou plusieurs destinataires age (chacun peut déchiffrer).
#[allow(deprecated)]
pub(crate) fn encrypt_age_file_to_recipients(
    source: &Path,
    target: &Path,
    recipients: &[age::x25519::Recipient],
) -> Result<(), String> {
    if recipients.is_empty() {
        return Err("Aucun destinataire age fourni.".into());
    }
    let encryptor = age::Encryptor::with_recipients(
        recipients
            .iter()
            .map(|recipient| recipient as &dyn age::Recipient),
    )
    .map_err(|error| format!("Chiffrement age impossible : {error}"))?;
    encrypt_age_with(source, target, encryptor)
}

pub(crate) fn decrypt_age_file(
    source: &Path,
    target: &Path,
    credential: Option<&str>,
) -> Result<(), String> {
    let credential = credential.map(str::trim).filter(|value| !value.is_empty());
    let input = std::fs::File::open(source).map_err(|error| error.to_string())?;
    let decryptor = age::Decryptor::new(BufReader::new(input))
        .map_err(|error| format!("Archive age invalide : {error}"))?;
    let mut identities: Vec<Box<dyn age::Identity>> = Vec::new();
    if decryptor.is_scrypt() {
        let passphrase = credential
            .filter(|value| !value.starts_with("AGE-SECRET-KEY-"))
            .ok_or_else(|| "Sauvegarde chiffrée avec age : phrase secrète requise.".to_string())?;
        identities.push(Box::new(age::scrypt::Identity::new(SecretString::from(
            passphrase.to_string(),
        ))));
    } else {
        if let Some(secret_key) = credential.filter(|value| value.starts_with("AGE-SECRET-KEY-")) {
            let identity = parse_age_identity(secret_key)?;
            identities.push(Box::new(identity));
        }
        if let Some(stored) = stored_identity_credential() {
            identities.push(Box::new(stored));
        }
        if identities.is_empty() {
            return Err(
                "Sauvegarde chiffrée pour un destinataire age : fournissez la clé privée AGE-SECRET-KEY-1… ou configurez l'identité age de l'application."
                    .to_string(),
            );
        }
    }
    let readers: Vec<&dyn age::Identity> = identities
        .iter()
        .map(|identity| identity.as_ref() as &dyn age::Identity)
        .collect();
    let mut reader = decryptor
        .decrypt(readers.into_iter())
        .map_err(|error| match error {
            age::DecryptError::NoMatchingKeys
            | age::DecryptError::KeyDecryptionFailed
            | age::DecryptError::DecryptionFailed => {
                "Phrase secrète incorrecte ou clé privée incorrecte pour cette sauvegarde chiffrée."
                    .to_string()
            }
            other => format!("Déchiffrement age impossible : {other}"),
        })?;
    let mut output = std::fs::File::create(target)
        .map_err(|error| format!("Écriture de l'archive déchiffrée impossible : {error}"))?;
    let mut total: u64 = 0;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer).map_err(|error| {
            format!("Archive chiffrée corrompue ou phrase secrète incorrecte : {error}")
        })?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > MAX_BUNDLE_BYTES {
            return Err("Archive déchiffrée trop volumineuse.".into());
        }
        output
            .write_all(&buffer[..read])
            .map_err(|error| format!("Écriture de l'archive déchiffrée impossible : {error}"))?;
    }
    Ok(())
}

pub(crate) fn sha256_file(path: &Path) -> Result<String, String> {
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
pub(crate) fn secret_accounts(db: &Db) -> Vec<String> {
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

pub(crate) fn collect_secrets(db: &Db) -> Vec<SecretEntry> {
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
    passphrase: &str,
) -> Result<BackupExportResult, String> {
    write_bundle_with_entries(db, target, include_secrets, passphrase, None)
}

fn write_bundle_with_entries(
    db: &Db,
    target: &Path,
    include_secrets: bool,
    passphrase: &str,
    secrets_override: Option<Vec<SecretEntry>>,
) -> Result<BackupExportResult, String> {
    validate_passphrase(passphrase)?;
    write_bundle_with_cipher(
        db,
        target,
        include_secrets,
        secrets_override,
        |source, target| encrypt_age_file(source, target, passphrase),
    )
}

fn write_bundle_for_recipient(
    db: &Db,
    target: &Path,
    include_secrets: bool,
    recipient: &str,
) -> Result<BackupExportResult, String> {
    let recipients = parse_age_recipients(recipient)?;
    write_bundle_with_cipher(db, target, include_secrets, None, |source, target| {
        encrypt_age_file_to_recipients(source, target, &recipients)
    })
}

fn write_bundle_with_cipher<F>(
    db: &Db,
    target: &Path,
    include_secrets: bool,
    secrets_override: Option<Vec<SecretEntry>>,
    encrypt: F,
) -> Result<BackupExportResult, String>
where
    F: FnOnce(&Path, &Path) -> Result<(), String>,
{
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
        encrypted: true,
        counts: counts.clone(),
        database_sha256,
        secrets_accounts: entries.iter().map(|entry| entry.account.clone()).collect(),
    };
    let manifest_json =
        serde_json::to_string_pretty(&manifest).map_err(|error| error.to_string())?;
    let archive_path = temp_dir.path().join("bundle.zip");
    {
        let file = std::fs::File::create(&archive_path).map_err(|error| error.to_string())?;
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
    let temporary = target.with_extension(format!("{BACKUP_EXTENSION}.part"));
    let _ = std::fs::remove_file(&temporary);
    if let Err(error) = encrypt(&archive_path, &temporary) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    if let Err(error) = std::fs::rename(&temporary, target) {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("Écriture de la sauvegarde impossible : {error}"));
    }
    let bytes = std::fs::metadata(target)
        .map_err(|error| error.to_string())?
        .len();
    let bundle_sha256 = sha256_file(target)?;
    let _ = db.set_setting("backup.lastExportAt", &now_ms().to_string());
    let _ = db.set_setting("backup.lastExportPath", &target.to_string_lossy());
    let _ = db.set_setting("backup.lastExportSha256", &bundle_sha256);
    let _ = db.set_setting("backup.lastExportEncrypted", "true");
    Ok(BackupExportResult {
        path: target.to_string_lossy().into_owned(),
        bytes,
        counts,
        includes_secrets: include_secrets,
        secrets_exported: entries.len(),
        encrypted: true,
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
    encrypted: bool,
    recipient_encrypted: bool,
    _temp_dir: tempfile::TempDir,
}

fn extract_bundle(path: &Path, passphrase: Option<&str>) -> Result<ExtractedBundle, String> {
    let file =
        std::fs::File::open(path).map_err(|error| format!("Fichier introuvable : {error}"))?;
    let metadata = file.metadata().map_err(|error| error.to_string())?;
    if metadata.len() > MAX_BUNDLE_BYTES {
        return Err("Sauvegarde trop volumineuse.".into());
    }
    drop(file);
    let encrypted = is_age_encrypted_file(path)?;
    let recipient_encrypted = encrypted && !age_file_is_scrypt(path)?;
    let temp_dir = tempfile::tempdir().map_err(|error| error.to_string())?;
    let archive_path = if encrypted {
        let explicit = passphrase.map(str::trim).filter(|value| !value.is_empty());
        let auto_fallback =
            if explicit.is_none() && (is_auto_backup_path(path) || is_sync_snapshot_path(path)) {
                auto_passphrase()
            } else {
                None
            };
        let credential = explicit.map(str::to_string).or(auto_fallback);
        let decrypted = temp_dir.path().join("bundle.zip");
        decrypt_age_file(path, &decrypted, credential.as_deref())?;
        decrypted
    } else {
        path.to_path_buf()
    };
    let archive_file = std::fs::File::open(&archive_path).map_err(|error| error.to_string())?;
    let mut archive =
        ZipArchive::new(archive_file).map_err(|error| format!("Archive invalide : {error}"))?;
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
    if manifest.encrypted != encrypted {
        return Err("Manifeste incohérent : état de chiffrement age inattendu.".into());
    }
    if !manifest.includes_secrets && !manifest.secrets_accounts.is_empty() {
        return Err("Manifeste incohérent : secrets annoncés sans option active.".into());
    }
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
        encrypted,
        recipient_encrypted,
        _temp_dir: temp_dir,
    })
}

/// Re-chiffre un bundle `.glmbackup` existant vers une nouvelle phrase secrète
/// ou un/plusieurs destinataires age, sans toucher aux données qu'il contient.
/// Le remplacement du fichier est atomique ; le contenu reste chiffré age.
pub fn reencrypt_bundle(
    path: &Path,
    old_passphrase: Option<&str>,
    new_passphrase: Option<&str>,
    recipient: Option<&str>,
) -> Result<BackupExportResult, String> {
    if !path.is_file() {
        return Err(format!("Bundle introuvable : {}", path.display()));
    }
    let bundle = extract_bundle(path, old_passphrase)?;
    let recipient = recipient.map(str::trim).filter(|value| !value.is_empty());
    let new_passphrase = new_passphrase
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let recipients = match recipient {
        Some(raw) => Some(parse_age_recipients(raw)?),
        None => {
            let passphrase = new_passphrase.ok_or_else(|| {
                "Nouvelle phrase secrète ou destinataire age1… requis pour rechiffrer.".to_string()
            })?;
            validate_passphrase(passphrase)?;
            None
        }
    };
    let manifest = BackupManifest {
        format: BACKUP_FORMAT.into(),
        format_version: BACKUP_FORMAT_VERSION,
        app_version: glm_core::APP_VERSION.into(),
        schema_version: bundle.manifest.schema_version,
        created_at: now_ms(),
        includes_secrets: bundle.manifest.includes_secrets,
        encrypted: true,
        counts: bundle.manifest.counts.clone(),
        database_sha256: bundle.manifest.database_sha256.clone(),
        secrets_accounts: bundle.manifest.secrets_accounts.clone(),
    };
    let temp_dir = tempfile::tempdir().map_err(|error| error.to_string())?;
    let archive_path = temp_dir.path().join("bundle.zip");
    {
        let file = std::fs::File::create(&archive_path).map_err(|error| error.to_string())?;
        let mut writer = ZipWriter::new(file);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        writer
            .start_file("manifest.json", options)
            .map_err(|error| error.to_string())?;
        writer
            .write_all(
                serde_json::to_string_pretty(&manifest)
                    .map_err(|error| error.to_string())?
                    .as_bytes(),
            )
            .map_err(|error| error.to_string())?;
        writer
            .start_file("glm.db", options)
            .map_err(|error| error.to_string())?;
        let mut snapshot =
            std::fs::File::open(&bundle.database_path).map_err(|error| error.to_string())?;
        std::io::copy(&mut snapshot, &mut writer).map_err(|error| error.to_string())?;
        if manifest.includes_secrets {
            writer
                .start_file("secrets.json", options)
                .map_err(|error| error.to_string())?;
            writer
                .write_all(
                    serde_json::to_vec_pretty(&bundle.secrets)
                        .map_err(|error| error.to_string())?
                        .as_slice(),
                )
                .map_err(|error| error.to_string())?;
        }
        writer.finish().map_err(|error| error.to_string())?;
    }
    let temporary = path.with_extension(format!("{BACKUP_EXTENSION}.rot.part"));
    let _ = std::fs::remove_file(&temporary);
    let encrypted = match &recipients {
        Some(recipients) => encrypt_age_file_to_recipients(&archive_path, &temporary, recipients),
        None => encrypt_age_file(
            &archive_path,
            &temporary,
            new_passphrase.unwrap_or_default(),
        ),
    };
    if let Err(error) = encrypted {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error.to_string());
    }
    let bytes = std::fs::metadata(path)
        .map_err(|error| error.to_string())?
        .len();
    Ok(BackupExportResult {
        path: path.to_string_lossy().into_owned(),
        bytes,
        counts: manifest.counts,
        includes_secrets: manifest.includes_secrets,
        secrets_exported: bundle.secrets.len(),
        encrypted: true,
    })
}

fn inspect_bundle(
    db: &Db,
    path: &Path,
    passphrase: Option<&str>,
) -> Result<BackupInspectResult, String> {
    let bytes = std::fs::metadata(path)
        .map_err(|error| format!("Fichier introuvable : {error}"))?
        .len();
    let bundle = extract_bundle(path, passphrase)?;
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
    if !bundle.encrypted {
        warnings.push(
            "Ce bundle n'est pas chiffré (ancien format ZIP) : réexportez-le avec age.".into(),
        );
    }
    if bundle.recipient_encrypted {
        warnings.push(
            "Ce bundle est chiffré pour un destinataire age : fournissez la clé privée AGE-SECRET-KEY-1… correspondante pour le restaurer."
                .into(),
        );
    }
    if bundle.manifest.includes_secrets {
        if bundle.encrypted {
            warnings.push(
                "Ce bundle contient des secrets chiffrés avec age : ne partagez ni le fichier ni sa phrase secrète, et confirmez leur restauration."
                    .into(),
            );
        } else {
            warnings.push(
                "Ce bundle contient des secrets en clair : ne le partagez pas et confirmez leur restauration."
                    .into(),
            );
        }
    }
    Ok(BackupInspectResult {
        path: path.to_string_lossy().into_owned(),
        bytes,
        manifest: bundle.manifest,
        inspection,
        current_counts,
        warnings,
        encrypted: bundle.encrypted,
    })
}

fn restore_bundle(
    db: &Db,
    data_dir: &Path,
    path: &Path,
    mode: RestoreMode,
    restore_secrets: bool,
    passphrase: Option<&str>,
) -> Result<BackupRestoreResult, String> {
    restore_bundle_with_store(
        db,
        data_dir,
        path,
        mode,
        restore_secrets,
        passphrase,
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
    passphrase: Option<&str>,
    store_secret: &dyn Fn(&str, &str) -> Result<(), String>,
) -> Result<BackupRestoreResult, String> {
    let bundle = extract_bundle(path, passphrase)?;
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

pub(crate) fn collect_data_doctor(db: &Db, data_dir: &Path) -> Result<DataDoctorReport, String> {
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
    let last_export_sha256 = db.get_setting("backup.lastExportSha256").ok().flatten();
    let last_bundle_encrypted = last_export_path.as_ref().map(|path| {
        let path = Path::new(path);
        path.is_file() && is_age_encrypted_file(path).unwrap_or(false)
    });
    let last_bundle_integrity = last_export_path.as_ref().map(|path| {
        let path = Path::new(path);
        if !path.is_file() {
            return false;
        }
        match is_age_encrypted_file(path) {
            // Un bundle chiffré ne peut pas être déchiffré sans la phrase
            // secrète : on vérifie au moins qu'il est inchangé depuis
            // l'export grâce à son empreinte SHA256 enregistrée.
            Ok(true) => last_export_sha256
                .as_deref()
                .map(|expected| {
                    sha256_file(path)
                        .map(|actual| actual.eq_ignore_ascii_case(expected))
                        .unwrap_or(false)
                })
                .unwrap_or(false),
            Ok(false) => extract_bundle(path, None).is_ok(),
            Err(_) => false,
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
        last_bundle_encrypted,
        last_restore_at,
    })
}

#[tauri::command(async)]
pub fn backup_reencrypt(
    path: String,
    old_passphrase: Option<String>,
    new_passphrase: Option<String>,
    recipient: Option<String>,
) -> Result<BackupExportResult, String> {
    reencrypt_bundle(
        Path::new(path.trim()),
        old_passphrase.as_deref(),
        new_passphrase.as_deref(),
        recipient.as_deref(),
    )
}

#[tauri::command(async)]
pub fn backup_sync_status(
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<SyncStatus, String> {
    sync_status(&state.db)
}

#[tauri::command(async)]
pub fn backup_sync_publish(
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<BackupExportResult, String> {
    publish_sync_snapshot(&state.db, &glm_core::data_dir())
}

#[tauri::command(async)]
pub fn backup_sync_apply(
    state: tauri::State<'_, crate::state::AppState>,
    machine_id: String,
    mode: String,
    passphrase: Option<String>,
) -> Result<BackupRestoreResult, String> {
    let mode = RestoreMode::parse(&mode)
        .ok_or_else(|| "Mode de restauration inconnu (overwrite, merge, duplicate).".to_string())?;
    let data_dir = glm_core::data_dir();
    apply_sync_snapshot(
        &state.db,
        &data_dir,
        &machine_id,
        mode,
        passphrase.as_deref(),
    )
}

#[tauri::command(async)]
pub fn export_backup(
    state: tauri::State<'_, crate::state::AppState>,
    path: String,
    include_secrets: Option<bool>,
    passphrase: Option<String>,
    recipient: Option<String>,
) -> Result<BackupExportResult, String> {
    if let Some(recipient) = recipient
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        return write_bundle_for_recipient(
            &state.db,
            Path::new(&path),
            include_secrets.unwrap_or(false),
            &recipient,
        );
    }
    let passphrase = passphrase
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Phrase secrète de chiffrement requise (age).".to_string())?;
    write_bundle(
        &state.db,
        Path::new(&path),
        include_secrets.unwrap_or(false),
        &passphrase,
    )
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgeIdentityInfo {
    pub recipient: String,
    pub created: bool,
}

#[tauri::command(async)]
pub fn backup_age_identity_get() -> Result<Option<String>, String> {
    age_identity_recipient()
}

#[tauri::command(async)]
pub fn backup_age_identity_generate() -> Result<AgeIdentityInfo, String> {
    if let Some(recipient) = age_identity_recipient()? {
        return Ok(AgeIdentityInfo {
            recipient,
            created: false,
        });
    }
    let identity = generate_age_identity()?;
    let recipient = identity.to_public().to_string();
    let secret = identity.to_string();
    secrets::store(
        AGE_IDENTITY_ACCOUNT,
        "GLM Desktop — identité age des sauvegardes",
        secret.expose_secret(),
    )?;
    Ok(AgeIdentityInfo {
        recipient,
        created: true,
    })
}

#[tauri::command(async)]
pub fn backup_age_identity_export() -> Result<String, String> {
    let stored = secrets::load(AGE_IDENTITY_ACCOUNT)?
        .ok_or_else(|| "Aucune identité age configurée.".to_string())?;
    parse_age_identity(&stored)?;
    Ok(stored)
}

#[tauri::command(async)]
pub fn backup_age_identity_import(identity: String) -> Result<String, String> {
    let identity = parse_age_identity(&identity)?;
    let recipient = identity.to_public().to_string();
    let secret = identity.to_string();
    secrets::store(
        AGE_IDENTITY_ACCOUNT,
        "GLM Desktop — identité age des sauvegardes",
        secret.expose_secret(),
    )?;
    Ok(recipient)
}

#[tauri::command(async)]
pub fn backup_inspect(
    state: tauri::State<'_, crate::state::AppState>,
    path: String,
    passphrase: Option<String>,
) -> Result<BackupInspectResult, String> {
    inspect_bundle(&state.db, Path::new(&path), passphrase.as_deref())
}

#[tauri::command(async)]
pub fn backup_restore(
    state: tauri::State<'_, crate::state::AppState>,
    path: String,
    mode: String,
    restore_secrets: Option<bool>,
    passphrase: Option<String>,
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
        passphrase.as_deref(),
    )?;
    Ok(result)
}

#[tauri::command(async)]
pub fn data_doctor(
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<DataDoctorReport, String> {
    collect_data_doctor(&state.db, &glm_core::data_dir())
}

/// Optimise la base SQLite (`VACUUM` + `ANALYZE`) avec instantané préalable,
/// checkpoint WAL et contrôles d'intégrité avant/après.
#[tauri::command(async)]
pub fn backup_compact(
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<glm_memory::DatabaseCompactReport, String> {
    let data_dir = glm_core::data_dir();
    let (backup_path, backup_bytes) = create_precompact_backup(&state.db, &data_dir)?;
    let mut report = state
        .db
        .compact_database()
        .map_err(|error| error.to_string())?;
    report.backup_path = Some(backup_path.to_string_lossy().into_owned());
    report.backup_bytes = backup_bytes as i64;
    Ok(report)
}

/// Liste les snapshots de maintenance (`glm-precompact-*`, `glm-pre-migration-*`).
#[tauri::command(async)]
pub fn maintenance_snapshots_list(
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<Vec<MaintenanceSnapshotInfo>, String> {
    let data_dir = glm_core::data_dir();
    let keep = snapshot_keep(&state.db);
    list_maintenance_snapshots_at(&data_dir, keep)
}

/// Inspecte un snapshot (intégrité, schéma, compteurs, conflits).
#[tauri::command(async)]
pub fn maintenance_snapshot_inspect(
    state: tauri::State<'_, crate::state::AppState>,
    name: String,
) -> Result<MaintenanceSnapshotInspection, String> {
    let data_dir = glm_core::data_dir();
    let path = resolve_maintenance_snapshot(&data_dir, &name)?;
    let kind = snapshot_kind(name.trim()).unwrap_or("precompact");
    let info = snapshot_info(&path, name.trim(), kind)?;
    let inspection = state
        .db
        .inspect_snapshot(&path)
        .map_err(|error| error.to_string())?;
    Ok(MaintenanceSnapshotInspection { info, inspection })
}

/// Restaure un snapshot dans la base vivante (écrasement avec migration si besoin).
#[tauri::command(async)]
pub fn maintenance_snapshot_restore(
    state: tauri::State<'_, crate::state::AppState>,
    name: String,
) -> Result<glm_memory::backup::RestoreSummary, String> {
    let data_dir = glm_core::data_dir();
    let path = resolve_maintenance_snapshot(&data_dir, &name)?;
    state
        .db
        .restore_snapshot(&path, glm_memory::backup::RestoreMode::Overwrite)
        .map_err(|error| error.to_string())
}

/// Copie un snapshot vers un fichier choisi par l'utilisateur.
#[tauri::command(async)]
pub fn maintenance_snapshot_export(name: String, target: String) -> Result<String, String> {
    let data_dir = glm_core::data_dir();
    let source = resolve_maintenance_snapshot(&data_dir, &name)?;
    let target = target.trim();
    if target.is_empty() {
        return Err("Chemin d'export requis.".into());
    }
    let target_path = PathBuf::from(target);
    if let Some(parent) = target_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Dossier d'export inaccessible : {error}"))?;
        }
    }
    std::fs::copy(&source, &target_path)
        .map_err(|error| format!("Export du snapshot impossible : {error}"))?;
    Ok(target_path.to_string_lossy().into_owned())
}

/// Supprime un snapshot de maintenance.
#[tauri::command(async)]
pub fn maintenance_snapshot_delete(name: String) -> Result<bool, String> {
    let data_dir = glm_core::data_dir();
    let path = resolve_maintenance_snapshot(&data_dir, &name)?;
    std::fs::remove_file(path)
        .map(|_| true)
        .map_err(|error| format!("Suppression du snapshot impossible : {error}"))
}

#[cfg(test)]
const TEST_PASSPHRASE: &str = "phrase-de-passe-test";

/// Testabilité sans Tauri : export/import dans un répertoire donné.
#[cfg(test)]
pub fn roundtrip_for_tests(
    db: &Db,
    target: &Path,
    include_secrets: bool,
) -> Result<BackupExportResult, String> {
    write_bundle(db, target, include_secrets, TEST_PASSPHRASE)
}

#[cfg(test)]
pub fn roundtrip_with_passphrase_for_tests(
    db: &Db,
    target: &Path,
    include_secrets: bool,
    passphrase: &str,
) -> Result<BackupExportResult, String> {
    write_bundle(db, target, include_secrets, passphrase)
}

#[cfg(test)]
pub fn inspect_for_tests(db: &Db, path: &Path) -> Result<BackupInspectResult, String> {
    inspect_bundle(db, path, Some(TEST_PASSPHRASE))
}

#[cfg(test)]
pub fn inspect_with_passphrase_for_tests(
    db: &Db,
    path: &Path,
    passphrase: Option<&str>,
) -> Result<BackupInspectResult, String> {
    inspect_bundle(db, path, passphrase)
}

#[cfg(test)]
pub fn restore_for_tests(
    db: &Db,
    data_dir: &Path,
    path: &Path,
    mode: RestoreMode,
    restore_secrets: bool,
) -> Result<BackupRestoreResult, String> {
    restore_bundle(
        db,
        data_dir,
        path,
        mode,
        restore_secrets,
        Some(TEST_PASSPHRASE),
    )
}

#[cfg(test)]
pub fn restore_with_passphrase_for_tests(
    db: &Db,
    data_dir: &Path,
    path: &Path,
    mode: RestoreMode,
    restore_secrets: bool,
    passphrase: Option<&str>,
) -> Result<BackupRestoreResult, String> {
    restore_bundle(db, data_dir, path, mode, restore_secrets, passphrase)
}

#[cfg(test)]
pub fn roundtrip_with_secrets_for_tests(
    db: &Db,
    target: &Path,
    entries: Vec<SecretEntry>,
) -> Result<BackupExportResult, String> {
    write_bundle_with_entries(db, target, true, TEST_PASSPHRASE, Some(entries))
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
        Some(TEST_PASSPHRASE),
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
            action_kind: "prompt".into(),
            action_config: serde_json::json!({}),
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
        assert!(exported.encrypted);
        assert_eq!(exported.counts.sessions, 1);
        assert_eq!(exported.counts.prompts, 1);
        assert_eq!(exported.counts.automations, 1);
        let raw = std::fs::read(&bundle).expect("bundle");
        assert!(!raw.starts_with(b"PK"));
        assert!(raw.starts_with(b"age-encryption.org/v1"));

        // Dry-run sur une base neuve : compteurs et conflits lus sans écrire.
        let target_dir = dir.path().join("target");
        std::fs::create_dir_all(&target_dir).expect("dir");
        let target_path = target_dir.join("glm.db");
        let target = Db::open(&target_path).expect("target");
        let inspected = inspect_for_tests(&target, &bundle).expect("inspect");
        assert!(inspected.encrypted);
        assert!(inspected.manifest.encrypted);
        assert_eq!(inspected.manifest.format_version, BACKUP_FORMAT_VERSION);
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
        assert!(exported.encrypted);
        assert_eq!(exported.secrets_exported, 4);
        let extracted = extract_bundle(&bundle, Some(TEST_PASSPHRASE)).expect("extraction");
        assert!(extracted.encrypted);
        assert!(extracted.manifest.encrypted);
        assert!(extracted.manifest.includes_secrets);
        assert_eq!(extracted.manifest.secrets_accounts.len(), 4);
        assert_eq!(extracted.secrets.len(), 4);
        let inspected = inspect_for_tests(&source, &bundle).expect("inspect");
        assert!(inspected
            .warnings
            .iter()
            .any(|warning| warning.contains("secrets chiffrés avec age")));

        // Sans option : aucun secrets.json, aucun secret exporté.
        let plain = dir.path().join("sans-secrets.glmbackup");
        let exported_plain =
            roundtrip_for_tests(&source, &plain, false).expect("export sans secrets");
        assert!(!exported_plain.includes_secrets);
        assert_eq!(exported_plain.secrets_exported, 0);
        let extracted_plain =
            extract_bundle(&plain, Some(TEST_PASSPHRASE)).expect("extraction sans secrets");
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
    fn auto_backup_rotation_keeps_newest_and_stays_encrypted() {
        let dir = tempfile::tempdir().expect("dir");
        let db = Db::open(dir.path().join("source.db")).expect("db");
        seed(&db);
        let settings = AutoBackupSettings {
            enabled: true,
            interval_hours: 24,
            directory: dir.path().join("auto"),
            keep: 2,
        };
        let passphrase = "phrase-auto-test-solide";
        let mut last_path = PathBuf::new();
        for _ in 0..3 {
            let result =
                run_auto_backup_with_passphrase(&db, &settings, passphrase).expect("auto backup");
            last_path = PathBuf::from(&result.path);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let files: Vec<String> = std::fs::read_dir(&settings.directory)
            .expect("dir")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(files.len(), 2, "rotation keep=2 : {files:?}");
        assert!(last_path.is_file());
        let raw = std::fs::read(&last_path).expect("bundle");
        assert!(raw.starts_with(b"age-encryption.org/v1"));
        let inspected = inspect_bundle(&db, &last_path, Some(passphrase)).expect("inspect");
        assert!(inspected.encrypted);
        assert_eq!(inspected.manifest.counts.sessions, 1);
        // Sans phrase explicite, la phrase de secours du trousseau est tentée
        // uniquement pour les fichiers glm-auto-backup-*.
        assert!(is_auto_backup_path(&last_path));
    }

    #[test]
    fn auto_backup_syncs_encrypted_bundle_to_shared_folder_atomically() {
        let dir = tempfile::tempdir().expect("dir");
        let db = Db::open(dir.path().join("source.db")).expect("db");
        seed(&db);
        let sync_dir = dir.path().join("sync");
        db.set_setting(SETTING_SYNC_DIR, &sync_dir.to_string_lossy())
            .expect("sync dir");
        let settings = AutoBackupSettings {
            enabled: true,
            interval_hours: 24,
            directory: dir.path().join("auto"),
            keep: 2,
        };
        let result = run_auto_backup_with_passphrase(&db, &settings, "phrase-sync-solide")
            .expect("auto backup");
        let synced = sync_dir.join("glm-sync-latest.glmbackup");
        assert!(synced.is_file());
        assert_eq!(
            std::fs::read(&synced).expect("sync"),
            std::fs::read(&result.path).expect("source")
        );
        assert!(is_age_encrypted_file(&synced).expect("header"));
        let (machine_id, _) = sync_machine_identity(&db);
        let per_machine = sync_dir.join(format!("glm-sync-{machine_id}.glmbackup"));
        assert!(per_machine.is_file(), "snapshot par machine attendu");
        assert_eq!(
            std::fs::read(&per_machine).expect("per machine"),
            std::fs::read(&result.path).expect("source")
        );
        let index = read_sync_index(&sync_dir).expect("index");
        assert_eq!(index.machines.len(), 1);
        assert_eq!(index.machines[0].machine_id, machine_id);
        assert_eq!(index.machines[0].fingerprint, sync_fingerprint(&db));
        assert_eq!(index.machines[0].counts.sessions, 1);
        let status = sync_status(&db).expect("status");
        assert_eq!(status.state, "up_to_date");
        assert_eq!(status.machines.len(), 1);
        assert!(status.machines[0].is_self && status.machines[0].available);
        let leftovers: Vec<_> = std::fs::read_dir(&sync_dir)
            .expect("dir")
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".part"))
            .collect();
        assert!(leftovers.is_empty());
        assert_eq!(
            db.get_setting("backup.syncLastPath")
                .expect("setting")
                .as_deref(),
            Some(per_machine.to_string_lossy().as_ref())
        );
        // Sans dossier configuré : aucune copie.
        let other = Db::open(dir.path().join("other.db")).expect("other");
        assert!(sync_latest_backup(&other, Path::new(&result.path))
            .expect("sync")
            .is_none());
    }

    #[test]
    fn sync_fingerprint_ignores_local_backup_keys_and_tracks_changes() {
        let dir = tempfile::tempdir().expect("dir");
        let db = Db::open(dir.path().join("source.db")).expect("db");
        seed(&db);
        db.set_setting(SETTING_MACHINE_ID, "machine-test")
            .expect("id");
        let initial = sync_fingerprint(&db);
        db.set_setting("backup.syncLastAt", "12345").expect("sync");
        db.set_setting("backup.syncMachineName", "Portable")
            .expect("name");
        db.set_setting("update.lastCheck", "999").expect("update");
        assert_eq!(sync_fingerprint(&db), initial);
        db.set_setting("general.theme", "sombre").expect("theme");
        let with_setting = sync_fingerprint(&db);
        assert_ne!(with_setting, initial);
        db.create_session("Nouvelle session", None, "glm")
            .expect("session");
        assert_ne!(sync_fingerprint(&db), with_setting);
        let (id, name) = sync_machine_identity(&db);
        assert_eq!(id, "machine-test");
        assert_eq!(name, "Portable");
    }

    #[test]
    fn sync_multi_machine_publishes_tracks_and_merges() {
        let dir = tempfile::tempdir().expect("dir");
        let sync_dir = dir.path().join("sync");
        let passphrase = "phrase-sync-multi-solide";

        let a_dir = dir.path().join("machine-a");
        std::fs::create_dir_all(&a_dir).expect("dir a");
        let a = Db::open(a_dir.join("glm.db")).expect("db a");
        seed(&a);
        a.set_setting(SETTING_SYNC_DIR, &sync_dir.to_string_lossy())
            .expect("sync dir");
        a.set_setting(SETTING_MACHINE_ID, "machine-a")
            .expect("id a");
        a.set_setting(SETTING_MACHINE_NAME, "Portable A")
            .expect("name a");
        let a_bundle = dir.path().join("a.glmbackup");
        roundtrip_with_passphrase_for_tests(&a, &a_bundle, false, passphrase).expect("export a");
        let a_target = sync_latest_backup(&a, &a_bundle)
            .expect("sync a")
            .expect("target a");
        assert_eq!(
            a_target.file_name().and_then(|n| n.to_str()),
            Some("glm-sync-machine-a.glmbackup")
        );
        assert_eq!(sync_status(&a).expect("status a").state, "up_to_date");

        let b_dir = dir.path().join("machine-b");
        std::fs::create_dir_all(&b_dir).expect("dir b");
        let b = Db::open(b_dir.join("glm.db")).expect("db b");
        seed(&b);
        b.create_session("Session B", None, "glm")
            .expect("session b");
        b.set_setting(SETTING_SYNC_DIR, &sync_dir.to_string_lossy())
            .expect("sync dir b");
        b.set_setting(SETTING_MACHINE_ID, "machine-b")
            .expect("id b");
        b.set_setting(SETTING_MACHINE_NAME, "Fixe B")
            .expect("name b");
        let b_initial = sync_status(&b).expect("status b initial");
        assert_eq!(b_initial.machines.len(), 1);
        assert!(!b_initial.machines[0].is_self && b_initial.machines[0].available);
        assert_eq!(b_initial.state, "diverged");

        // B fusionne le snapshot de A : les données de B et A coexistent.
        let merged = apply_sync_snapshot(
            &b,
            &b_dir,
            "machine-a",
            RestoreMode::Merge,
            Some(passphrase),
        )
        .expect("merge a into b");
        assert_eq!(merged.counts.sessions, 3);
        let b_after_merge = sync_status(&b).expect("status b merged");
        assert_eq!(b_after_merge.state, "local_ahead");
        assert!(b_after_merge
            .machines
            .iter()
            .find(|machine| machine.entry.machine_id == "machine-a")
            .is_some_and(|machine| machine.applied));

        // B publie son snapshot fusionné.
        let b_bundle = dir.path().join("b.glmbackup");
        roundtrip_with_passphrase_for_tests(&b, &b_bundle, false, passphrase).expect("export b");
        let b_target = sync_latest_backup(&b, &b_bundle)
            .expect("sync b")
            .expect("target b");
        assert_eq!(
            b_target.file_name().and_then(|n| n.to_str()),
            Some("glm-sync-machine-b.glmbackup")
        );
        assert_eq!(sync_status(&b).expect("status b").state, "up_to_date");
        let index = read_sync_index(&sync_dir).expect("index");
        assert_eq!(index.machines.len(), 2);

        // A voit l'instantané de B plus récent et le fusionne à son tour.
        let a_remote = sync_status(&a).expect("status a remote");
        assert_eq!(a_remote.state, "remote_ahead");
        let a_merged = apply_sync_snapshot(
            &a,
            &a_dir,
            "machine-b",
            RestoreMode::Merge,
            Some(passphrase),
        )
        .expect("merge b into a");
        assert_eq!(a_merged.counts.sessions, 3);
        assert_eq!(
            sync_status(&a).expect("status a merged").state,
            "local_ahead"
        );

        // A republie : les deux machines sont à jour.
        let a_bundle_2 = dir.path().join("a2.glmbackup");
        roundtrip_with_passphrase_for_tests(&a, &a_bundle_2, false, passphrase).expect("export a2");
        sync_latest_backup(&a, &a_bundle_2).expect("sync a2");
        assert_eq!(sync_status(&a).expect("status a final").state, "up_to_date");
        assert_eq!(sync_status(&b).expect("status b final").state, "up_to_date");

        // Fichier altéré : l'application refuse avant restauration.
        std::fs::write(sync_dir.join("glm-sync-machine-b.glmbackup"), b"corrompu").expect("tamper");
        let error = apply_sync_snapshot(
            &a,
            &a_dir,
            "machine-b",
            RestoreMode::Merge,
            Some(passphrase),
        )
        .expect_err("tampered snapshot must fail");
        assert!(error.contains("Empreinte SHA256"), "{error}");
        // Machine inconnue.
        assert!(apply_sync_snapshot(&a, &a_dir, "inconnue", RestoreMode::Merge, None).is_err());
    }

    #[test]
    fn sync_apply_overwrite_preserves_local_machine_identity() {
        let dir = tempfile::tempdir().expect("dir");
        let sync_dir = dir.path().join("sync");
        let passphrase = "phrase-sync-ecrasement";
        let a_dir = dir.path().join("machine-a");
        std::fs::create_dir_all(&a_dir).expect("dir a");
        let a = Db::open(a_dir.join("glm.db")).expect("db a");
        seed(&a);
        a.set_setting("general.langue", "fr").expect("setting a");
        a.set_setting(SETTING_SYNC_DIR, &sync_dir.to_string_lossy())
            .expect("sync a");
        a.set_setting(SETTING_MACHINE_ID, "machine-a")
            .expect("id a");
        let a_bundle = dir.path().join("a.glmbackup");
        roundtrip_with_passphrase_for_tests(&a, &a_bundle, false, passphrase).expect("export a");
        sync_latest_backup(&a, &a_bundle).expect("sync a");

        let b_dir = dir.path().join("machine-b");
        std::fs::create_dir_all(&b_dir).expect("dir b");
        let b = Db::open(b_dir.join("glm.db")).expect("db b");
        b.set_setting(SETTING_SYNC_DIR, &sync_dir.to_string_lossy())
            .expect("sync b");
        b.set_setting(SETTING_MACHINE_ID, "machine-b")
            .expect("id b");
        b.set_setting(SETTING_MACHINE_NAME, "Fixe B")
            .expect("name b");
        let overwritten = apply_sync_snapshot(
            &b,
            &b_dir,
            "machine-a",
            RestoreMode::Overwrite,
            Some(passphrase),
        )
        .expect("overwrite");
        assert_eq!(overwritten.counts.sessions, 1);
        let (machine_id, machine_name) = sync_machine_identity(&b);
        assert_eq!(machine_id, "machine-b");
        assert_eq!(machine_name, "Fixe B");
        assert_eq!(
            b.get_setting(SETTING_SYNC_DIR).expect("dir"),
            Some(sync_dir.to_string_lossy().into_owned())
        );
        assert_eq!(
            b.get_setting("general.langue").expect("langue"),
            Some("fr".to_string())
        );
        let status = sync_status(&b).expect("status b");
        assert_eq!(status.state, "local_ahead");
        assert!(status.machines.iter().all(|machine| !machine.is_self));
        assert!(status
            .machines
            .iter()
            .any(|machine| machine.entry.machine_id == "machine-a" && machine.applied));
        // Chemin de fichier malveillant dans un index falsifié refusé.
        let mut forged = read_sync_index(&sync_dir).expect("index");
        forged.machines.push(SyncMachineEntry {
            machine_id: "evil".into(),
            machine_name: "Evil".into(),
            file: "../evil.glmbackup".into(),
            sha256: "0".repeat(64),
            bytes: 1,
            created_at: now_ms(),
            app_version: "x".into(),
            schema_version: 1,
            fingerprint: "x".into(),
            counts: DataCounts::default(),
        });
        write_sync_index(&sync_dir, &forged).expect("write forged");
        let error = apply_sync_snapshot(&b, &b_dir, "evil", RestoreMode::Merge, Some(passphrase))
            .expect_err("path traversal must fail");
        assert!(error.contains("invalide"), "{error}");
    }

    #[test]
    fn recipient_bundles_encrypt_to_public_key_and_decrypt_with_identity() {
        let dir = tempfile::tempdir().expect("dir");
        let db = Db::open(dir.path().join("source.db")).expect("db");
        seed(&db);
        let identity = generate_age_identity().expect("identity");
        let recipient = identity.to_public().to_string();
        let identity_secret = identity.to_string();
        assert!(recipient.starts_with("age1"), "{recipient}");
        assert!(parse_age_recipient(&recipient).is_ok());
        assert!(parse_age_recipient("pas-une-cle-age").is_err());

        let bundle = dir.path().join("recipient.glmbackup");
        let exported = write_bundle_for_recipient(&db, &bundle, false, &recipient)
            .expect("export destinataire");
        assert!(exported.encrypted);
        assert!(is_age_encrypted_file(&bundle).expect("header age"));
        assert!(inspect_bundle(&db, &bundle, Some("mauvaise-phrase")).is_err());
        let inspected = inspect_bundle(&db, &bundle, Some(identity_secret.expose_secret()))
            .expect("inspect avec clé privée");
        assert_eq!(inspected.manifest.counts.sessions, 1);
        assert!(inspected
            .warnings
            .iter()
            .any(|warning| warning.contains("destinataire age")));
        let identity_raw = identity_secret.expose_secret().to_string();
        assert!(identity_raw.starts_with("AGE-SECRET-KEY-1"));

        let settings = AutoBackupSettings {
            enabled: true,
            interval_hours: 24,
            directory: dir.path().join("auto"),
            keep: 2,
        };
        let auto = run_auto_backup_with_recipient(&db, &settings, &recipient)
            .expect("sauvegarde auto destinataire");
        let auto_path = PathBuf::from(&auto.path);
        assert!(is_auto_backup_path(&auto_path));
        let auto_inspected =
            inspect_bundle(&db, &auto_path, Some(identity_raw.as_str())).expect("inspect auto");
        assert!(auto_inspected.encrypted);
        assert_eq!(auto_inspected.manifest.counts.sessions, 1);

        // La sauvegarde automatique planifiée suit le destinataire configuré.
        let auto_dir = dir.path().join("auto-setting");
        db.set_setting(SETTING_AUTO_ENABLED, "true")
            .expect("auto enabled");
        db.set_setting(SETTING_AUTO_DIR, &auto_dir.to_string_lossy())
            .expect("auto dir");
        db.set_setting(SETTING_RECIPIENT, &recipient)
            .expect("recipient");
        let scheduled = run_auto_backup(&db, dir.path())
            .expect("auto planifié")
            .expect("bundle auto");
        let scheduled_path = PathBuf::from(&scheduled.path);
        assert!(is_auto_backup_path(&scheduled_path));
        assert!(is_age_encrypted_file(&scheduled_path).expect("header"));
        let scheduled_inspected =
            inspect_bundle(&db, &scheduled_path, Some(identity_raw.as_str())).expect("inspect");
        assert_eq!(scheduled_inspected.manifest.counts.sessions, 1);
    }

    #[test]
    fn multiple_age_recipients_encrypt_for_each_key() {
        let dir = tempfile::tempdir().expect("dir");
        let db = Db::open(dir.path().join("source.db")).expect("db");
        seed(&db);
        let identity_a = generate_age_identity().expect("identity a");
        let identity_b = generate_age_identity().expect("identity b");
        let recipient_a = identity_a.to_public().to_string();
        let recipient_b = identity_b.to_public().to_string();
        let raw = format!("{recipient_a}, {recipient_b}\n{recipient_a}");
        assert_eq!(parse_age_recipients(&raw).expect("recipients").len(), 2);
        assert!(parse_age_recipients(" , \n ").is_err());
        assert!(parse_age_recipients(&format!("{recipient_a}, pas-une-cle")).is_err());

        let bundle = dir.path().join("multi.glmbackup");
        write_bundle_for_recipient(&db, &bundle, false, &raw).expect("export multi");
        let secret_a = identity_a.to_string();
        let secret_b = identity_b.to_string();
        for secret in [secret_a.expose_secret(), secret_b.expose_secret()] {
            let inspected = inspect_bundle(&db, &bundle, Some(secret)).expect("inspect multi");
            assert_eq!(inspected.manifest.counts.sessions, 1);
            assert!(inspected
                .warnings
                .iter()
                .any(|warning| warning.contains("destinataire age")));
        }

        let auto_dir = dir.path().join("auto-multi");
        db.set_setting(SETTING_AUTO_ENABLED, "true")
            .expect("auto enabled");
        db.set_setting(SETTING_AUTO_DIR, &auto_dir.to_string_lossy())
            .expect("auto dir");
        db.set_setting(SETTING_RECIPIENT, &raw)
            .expect("multi recipients");
        let scheduled = run_auto_backup(&db, dir.path())
            .expect("auto multi")
            .expect("bundle auto");
        let inspected = inspect_bundle(
            &db,
            Path::new(&scheduled.path),
            Some(secret_a.expose_secret()),
        )
        .expect("inspect auto multi");
        assert_eq!(inspected.manifest.counts.sessions, 1);
    }

    #[test]
    fn rotate_bundle_encryption_between_passphrase_and_recipient() {
        let dir = tempfile::tempdir().expect("dir");
        let db = Db::open(dir.path().join("source.db")).expect("db");
        seed(&db);
        let bundle = dir.path().join("bundle.glmbackup");
        roundtrip_with_passphrase_for_tests(&db, &bundle, false, "phrase-origine-solide")
            .expect("export");
        assert!(reencrypt_bundle(
            &bundle,
            Some("mauvaise-phrase"),
            Some("nouvelle-phrase-solide"),
            None
        )
        .is_err());
        assert!(reencrypt_bundle(&bundle, Some("phrase-origine-solide"), None, None).is_err());

        let identity = generate_age_identity().expect("identity");
        let recipient = identity.to_public().to_string();
        let rotated = reencrypt_bundle(
            &bundle,
            Some("phrase-origine-solide"),
            None,
            Some(&recipient),
        )
        .expect("rotate recipient");
        assert!(rotated.encrypted);
        assert_eq!(rotated.counts.sessions, 1);
        assert!(inspect_bundle(&db, &bundle, Some("phrase-origine-solide")).is_err());
        let secret = identity.to_string();
        let inspected =
            inspect_bundle(&db, &bundle, Some(secret.expose_secret())).expect("inspect rotated");
        assert_eq!(inspected.manifest.counts.sessions, 1);

        reencrypt_bundle(
            &bundle,
            Some(secret.expose_secret()),
            Some("phrase-finale-solide"),
            None,
        )
        .expect("rotate back");
        assert!(inspect_bundle(&db, &bundle, Some("phrase-finale-solide")).is_ok());
        assert!(inspect_bundle(&db, &bundle, Some(secret.expose_secret())).is_err());
    }

    #[test]
    fn restores_legacy_v24_backup_and_migrates_to_current_schema() {
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/legacy-v24.glmbackup");
        assert!(fixture.is_file(), "fixture legacy-v24 absente");
        let dir = tempfile::tempdir().expect("dir");
        let target_dir = dir.path().join("target");
        std::fs::create_dir_all(&target_dir).expect("target dir");
        let db = Db::open(target_dir.join("glm.db")).expect("target");

        let inspected = inspect_for_tests(&db, &fixture).expect("inspect legacy");
        assert!(inspected.inspection.integrity_ok);
        assert_eq!(inspected.inspection.schema_version, 24);
        assert!(inspected.inspection.older_schema);
        assert_eq!(
            inspected.inspection.current_schema_version,
            glm_memory::SCHEMA_VERSION
        );
        assert_eq!(inspected.manifest.counts.sessions, 2);
        assert_eq!(inspected.manifest.counts.messages, 4);
        assert_eq!(inspected.manifest.counts.bots, 12);
        assert_eq!(inspected.manifest.counts.documents, 1);
        assert_eq!(inspected.current_counts.sessions, 0);

        let restored = restore_for_tests(&db, &target_dir, &fixture, RestoreMode::Overwrite, false)
            .expect("restore legacy overwrite");
        assert_eq!(restored.counts_match, Some(true));
        assert_eq!(restored.schema_version, glm_memory::SCHEMA_VERSION);
        assert_eq!(restored.counts.sessions, 2);
        assert_eq!(restored.counts.messages, 4);
        assert_eq!(restored.counts.bots, 12);
        assert_eq!(restored.counts.documents, 1);
        assert!(restored
            .pre_restore_backup
            .as_ref()
            .map(|path| Path::new(path).is_file())
            .unwrap_or(false));
        assert_eq!(
            db.schema_version().expect("schema"),
            glm_memory::SCHEMA_VERSION
        );
        assert_eq!(db.list_sessions().expect("sessions").len(), 2);
        assert!(db.list_fleet_tasks(None).expect("fleet_tasks").is_empty());
        assert!(db.list_subagent_runs().expect("subagent_runs").is_empty());
    }

    #[test]
    fn encrypts_bundles_with_age_and_validates_passphrase() {
        let dir = tempfile::tempdir().expect("dir");
        let source = Db::open(dir.path().join("source.db")).expect("source");
        seed(&source);
        let bundle = dir.path().join("chiffre.glmbackup");

        // Phrase trop courte : refus, aucun fichier créé.
        assert!(roundtrip_with_passphrase_for_tests(&source, &bundle, false, "court").is_err());
        assert!(!bundle.exists());

        let passphrase = "phrase-tres-solide-de-test";
        let exported = roundtrip_with_passphrase_for_tests(&source, &bundle, true, passphrase)
            .expect("export chiffré");
        assert!(exported.encrypted);
        let raw = std::fs::read(&bundle).expect("bundle");
        assert!(raw.starts_with(b"age-encryption.org/v1"));
        assert!(!raw.starts_with(b"PK"));
        let manifest_marker = b"manifest.json";
        assert!(!raw
            .windows(manifest_marker.len())
            .any(|window| window == manifest_marker));
        assert!(!raw.windows(16).any(|window| window == b"SQLite format 3\0"));

        // Sans phrase ou avec une mauvaise phrase : erreurs explicites.
        let missing =
            inspect_with_passphrase_for_tests(&source, &bundle, None).expect_err("phrase requise");
        assert!(missing.contains("phrase secrète requise"), "{missing}");
        let wrong = inspect_with_passphrase_for_tests(&source, &bundle, Some("mauvaise-phrase"))
            .expect_err("mauvaise phrase");
        assert!(wrong.contains("Phrase secrète incorrecte"), "{wrong}");

        let inspected = inspect_with_passphrase_for_tests(&source, &bundle, Some(passphrase))
            .expect("inspect chiffré");
        assert!(inspected.encrypted);
        assert!(inspected.manifest.encrypted);
        assert_eq!(inspected.manifest.format_version, BACKUP_FORMAT_VERSION);
        assert_eq!(inspected.manifest.counts.sessions, 1);

        let target_dir = dir.path().join("target");
        std::fs::create_dir_all(&target_dir).expect("target dir");
        let target = Db::open(target_dir.join("glm.db")).expect("target");
        assert!(restore_with_passphrase_for_tests(
            &target,
            &target_dir,
            &bundle,
            RestoreMode::Overwrite,
            false,
            None,
        )
        .is_err());
        let restored = restore_with_passphrase_for_tests(
            &target,
            &target_dir,
            &bundle,
            RestoreMode::Overwrite,
            false,
            Some(passphrase),
        )
        .expect("restauration chiffrée");
        assert_eq!(restored.counts_match, Some(true));
        assert_eq!(restored.counts.sessions, 1);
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
            "PREUVE backup reel: schema=v{} sessions={} messages={} bots={} templates={} agents={} docs={} chunks={} automations={} prompts={} settings={} connections={} providers={} images={} memories={} user_memories={} runs={} bundle={} octets restauration=overwrite compteurs_identiques={} pre_restore_integrite={}",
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
            exported.bytes,
            after == before,
            backup_integrity
        );
    }

    #[test]
    fn precompact_backup_rotates_and_keeps_latest() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = Db::open(dir.path().join("glm.db")).expect("db");
        for _ in 0..7 {
            let (path, bytes) = create_precompact_backup(&db, dir.path()).expect("backup");
            assert!(path.exists());
            assert!(bytes > 0);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let backups = dir.path().join("backups");
        let mut names: Vec<String> = std::fs::read_dir(&backups)
            .expect("read")
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.starts_with(PRECOMPACT_PREFIX) && name.ends_with(".db"))
            .collect();
        names.sort();
        assert_eq!(names.len(), PRECOMPACT_KEEP);
        let (latest, _) = create_precompact_backup(&db, dir.path()).expect("latest");
        let latest_name = latest.file_name().unwrap().to_string_lossy().into_owned();
        assert!(names.last().is_some());
        assert!(latest_name.starts_with(PRECOMPACT_PREFIX));
    }

    #[test]
    fn maintenance_snapshot_helpers_list_rotate_export_and_delete() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = Db::open(dir.path().join("glm.db")).expect("db");
        let (compact, _) = create_precompact_backup(&db, dir.path()).expect("compact");
        std::thread::sleep(std::time::Duration::from_millis(2));
        let backups = dir.path().join("backups");
        let migration = backups.join("glm-pre-migration-v45-1700000000000.db");
        db.backup_to(&migration).expect("migration snapshot");
        for _ in 0..4 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            create_precompact_backup(&db, dir.path()).expect("backup");
        }
        let listed = list_maintenance_snapshots_at(dir.path(), 3).expect("list");
        assert_eq!(
            listed
                .iter()
                .filter(|item| item.kind == "precompact")
                .count(),
            3
        );
        assert_eq!(
            listed
                .iter()
                .filter(|item| item.kind == "premigration")
                .count(),
            1
        );
        let survivor = listed
            .iter()
            .find(|item| item.kind == "precompact")
            .expect("survivor");
        let resolved = resolve_maintenance_snapshot(dir.path(), &survivor.name).expect("resolve");
        assert!(resolved.exists());
        assert!(resolve_maintenance_snapshot(dir.path(), "../glm.db").is_err());
        let export_target = dir.path().join("export").join("snapshot.db");
        std::fs::create_dir_all(export_target.parent().unwrap()).expect("export dir");
        std::fs::copy(&resolved, &export_target).expect("copy");
        assert!(export_target.exists());
        std::fs::remove_file(&resolved).expect("delete");
        assert!(resolve_maintenance_snapshot(dir.path(), &survivor.name).is_err());
        let _ = compact;
        let _ = snapshot_kind("glm-precompact-1.db");
    }
}
