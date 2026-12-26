//! Coffre age local : export/import des secrets applicatifs (hors clés de
//! signature) dans un fichier `.glmvault` chiffré **age** (phrase secrète
//! scrypt ou destinataire `age1…`).
//!
//! Le format est volontairement minimal : un JSON `glm-desktop-vault` v1
//! contenant les comptes et valeurs, entièrement chiffré dans une enveloppe
//! age. Le coffre local réside dans `<data_dir>/vault.glmvault` (permissions
//! 0600). Les secrets restent dans le Secret Service ; le coffre sert de
//! sauvegarde portable ou de restauration sur une nouvelle machine.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use glm_memory::{now_ms, Db};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::backups::{self, SecretEntry};
use crate::secrets;
use crate::state::AppState;

pub const VAULT_FORMAT: &str = "glm-desktop-vault";
pub const VAULT_FORMAT_VERSION: u32 = 1;
pub const VAULT_EXTENSION: &str = "glmvault";
pub const VAULT_LOCAL_FILE: &str = "vault.glmvault";
const MAX_VAULT_BYTES: u64 = 4 * 1024 * 1024;
const MAX_VAULT_FILE_BYTES: u64 = MAX_VAULT_BYTES + 64 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VaultEnvelope {
    format: String,
    version: u32,
    app_version: String,
    created_at: i64,
    accounts: Vec<SecretEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultExportResult {
    pub path: String,
    pub bytes: u64,
    pub accounts: usize,
    pub encrypted: bool,
    /// `passphrase` (scrypt) ou `recipient` (clé publique `age1…`).
    pub mode: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultInspectResult {
    pub path: String,
    pub bytes: u64,
    pub encrypted: bool,
    pub mode: String,
    pub format: String,
    pub version: u32,
    pub app_version: String,
    pub created_at: i64,
    /// Noms des comptes uniquement : aucune valeur de secret n'est exposée.
    pub accounts: Vec<String>,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultImportResult {
    pub path: String,
    pub imported: usize,
    /// Comptes refusés (clés de signature, noms invalides ou inconnus).
    pub skipped: Vec<String>,
    pub accounts: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatus {
    pub path: String,
    pub exists: bool,
    pub bytes: u64,
    pub modified_at: Option<i64>,
    pub encrypted: bool,
    /// `passphrase`, `recipient`, `none` ou `unknown`.
    pub mode: String,
    pub last_export_at: Option<i64>,
    pub last_import_at: Option<i64>,
    pub last_path: Option<String>,
}

pub fn local_vault_path(data_dir: &Path) -> PathBuf {
    data_dir.join(VAULT_LOCAL_FILE)
}

fn setting_i64(db: &Db, key: &str) -> Option<i64> {
    db.get_setting(key)
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<i64>().ok())
}

fn valid_account_syntax(account: &str) -> bool {
    !account.is_empty()
        && account.len() <= 120
        && !account.starts_with("signing/")
        && !account.starts_with("backup/")
        && !account.contains("..")
        && account.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-' | '/' | ':')
        })
}

fn write_vault_with_entries(
    target: &Path,
    entries: Vec<SecretEntry>,
    passphrase: Option<&str>,
    recipient: Option<&str>,
) -> Result<VaultExportResult, String> {
    if target.as_os_str().is_empty() {
        return Err("Chemin du coffre vide.".into());
    }
    let recipient = recipient.map(str::trim).filter(|value| !value.is_empty());
    let passphrase = passphrase.map(str::trim).filter(|value| !value.is_empty());
    let mode = if recipient.is_some() {
        "recipient"
    } else {
        let passphrase = passphrase.ok_or_else(|| {
            "Phrase secrète requise pour chiffrer le coffre (age), ou destinataire age1… configuré."
                .to_string()
        })?;
        backups::validate_passphrase(passphrase)?;
        "passphrase"
    };
    let envelope = VaultEnvelope {
        format: VAULT_FORMAT.into(),
        version: VAULT_FORMAT_VERSION,
        app_version: glm_core::APP_VERSION.into(),
        created_at: now_ms(),
        accounts: entries,
    };
    let json = serde_json::to_vec_pretty(&envelope).map_err(|error| error.to_string())?;
    if json.len() as u64 > MAX_VAULT_BYTES {
        return Err("Coffre trop volumineux.".into());
    }
    let temp_dir = tempfile::tempdir().map_err(|error| error.to_string())?;
    let plain_path = temp_dir.path().join("vault.json");
    std::fs::write(&plain_path, &json).map_err(|error| error.to_string())?;
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
    }
    let temporary = target.with_extension(format!("{VAULT_EXTENSION}.part"));
    let _ = std::fs::remove_file(&temporary);
    let encrypted = if let Some(recipient) = recipient {
        let recipients = backups::parse_age_recipients(recipient)?;
        backups::encrypt_age_file_to_recipients(&plain_path, &temporary, &recipients)
    } else {
        backups::encrypt_age_file(&plain_path, &temporary, passphrase.unwrap_or_default())
    };
    if let Err(error) = encrypted {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o600));
    }
    if let Err(error) = std::fs::rename(&temporary, target) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error.to_string());
    }
    let bytes = std::fs::metadata(target)
        .map_err(|error| error.to_string())?
        .len();
    let sha256 = backups::sha256_file(target)?;
    Ok(VaultExportResult {
        path: target.to_string_lossy().into_owned(),
        bytes,
        accounts: envelope.accounts.len(),
        encrypted: true,
        mode: mode.into(),
        sha256,
    })
}

struct ExtractedVault {
    envelope: VaultEnvelope,
    mode: String,
}

fn extract_vault(path: &Path, passphrase: Option<&str>) -> Result<ExtractedVault, String> {
    if !path.is_file() {
        return Err(format!("Coffre introuvable : {}", path.display()));
    }
    let file_bytes = std::fs::metadata(path)
        .map_err(|error| error.to_string())?
        .len();
    if file_bytes > MAX_VAULT_FILE_BYTES {
        return Err("Coffre trop volumineux.".into());
    }
    if !backups::is_age_encrypted_file(path)? {
        return Err("Coffre refusé : chiffrement age requis (.glmvault).".into());
    }
    let mode = if backups::age_file_is_scrypt(path)? {
        "passphrase"
    } else {
        "recipient"
    };
    let temp_dir = tempfile::tempdir().map_err(|error| error.to_string())?;
    let plain_path = temp_dir.path().join("vault.json");
    backups::decrypt_age_file(path, &plain_path, passphrase)
        .map_err(|error| error.replace("Sauvegarde", "Coffre"))?;
    let plain_bytes = std::fs::read(&plain_path).map_err(|error| error.to_string())?;
    if plain_bytes.len() as u64 > MAX_VAULT_BYTES {
        return Err("Coffre déchiffré trop volumineux.".into());
    }
    let envelope: VaultEnvelope = serde_json::from_slice(&plain_bytes)
        .map_err(|error| format!("Coffre invalide : {error}"))?;
    if envelope.format != VAULT_FORMAT {
        return Err(format!("Format de coffre inconnu : {}", envelope.format));
    }
    if envelope.version > VAULT_FORMAT_VERSION {
        return Err(format!(
            "Coffre créé par une version plus récente (v{}, cette version gère v{VAULT_FORMAT_VERSION}).",
            envelope.version
        ));
    }
    Ok(ExtractedVault {
        envelope,
        mode: mode.into(),
    })
}

/// Exporte les secrets connus de l'application (hors clés de signature) dans
/// un coffre age, par destinataire `age1…` ou phrase secrète.
pub fn export_vault(
    db: &Db,
    target: &Path,
    passphrase: Option<&str>,
    recipient: Option<&str>,
) -> Result<VaultExportResult, String> {
    let entries = backups::collect_secrets(db);
    if entries.is_empty() {
        return Err("Aucun secret enregistré dans le Secret Service à exporter.".into());
    }
    let result = write_vault_with_entries(target, entries, passphrase, recipient)?;
    let now = now_ms();
    let _ = db.set_setting("vault.lastExportAt", &now.to_string());
    let _ = db.set_setting("vault.lastExportPath", &result.path);
    let _ = db.set_setting("vault.lastExportSha256", &result.sha256);
    Ok(result)
}

/// Enregistre le coffre local `vault.glmvault` dans `<data_dir>`.
pub fn save_local_vault(
    db: &Db,
    data_dir: &Path,
    passphrase: Option<&str>,
    recipient: Option<&str>,
) -> Result<VaultExportResult, String> {
    let result = export_vault(db, &local_vault_path(data_dir), passphrase, recipient)?;
    let _ = db.set_setting("vault.lastLocalSaveAt", &now_ms().to_string());
    Ok(result)
}

/// Inspecte un coffre sans exposer les valeurs (noms de comptes seulement).
pub fn inspect_vault(path: &Path, passphrase: Option<&str>) -> Result<VaultInspectResult, String> {
    let extracted = extract_vault(path, passphrase)?;
    let bytes = std::fs::metadata(path)
        .map_err(|error| error.to_string())?
        .len();
    let sha256 = backups::sha256_file(path)?;
    Ok(VaultInspectResult {
        path: path.to_string_lossy().into_owned(),
        bytes,
        encrypted: true,
        mode: extracted.mode,
        format: extracted.envelope.format,
        version: extracted.envelope.version,
        app_version: extracted.envelope.app_version,
        created_at: extracted.envelope.created_at,
        accounts: extracted
            .envelope
            .accounts
            .iter()
            .map(|entry| entry.account.clone())
            .collect(),
        sha256,
    })
}

/// Re-chiffre un coffre existant vers une nouvelle phrase secrète ou de
/// nouveaux destinataires age, en conservant exactement ses comptes.
pub fn reencrypt_vault(
    path: &Path,
    old_passphrase: Option<&str>,
    new_passphrase: Option<&str>,
    recipient: Option<&str>,
) -> Result<VaultExportResult, String> {
    let extracted = extract_vault(path, old_passphrase)?;
    write_vault_with_entries(path, extracted.envelope.accounts, new_passphrase, recipient)
}

pub fn reencrypt_local_vault(
    db: &Db,
    data_dir: &Path,
    old_passphrase: Option<&str>,
    new_passphrase: Option<&str>,
    recipient: Option<&str>,
) -> Result<VaultExportResult, String> {
    let result = reencrypt_vault(
        &local_vault_path(data_dir),
        old_passphrase,
        new_passphrase,
        recipient,
    )?;
    let _ = db.set_setting("vault.lastLocalSaveAt", &now_ms().to_string());
    Ok(result)
}

fn allowed_import_account(db: &Db, account: &str) -> bool {
    if !valid_account_syntax(account) {
        return false;
    }
    backups::secret_accounts(db)
        .iter()
        .any(|known| known == account)
        || account.starts_with("integration-")
        || account.starts_with("connection/")
}

fn import_vault_with_store(
    db: &Db,
    path: &Path,
    passphrase: Option<&str>,
    store: &dyn Fn(&str, &str) -> Result<(), String>,
) -> Result<VaultImportResult, String> {
    let extracted = extract_vault(path, passphrase)?;
    let mut imported = 0usize;
    let mut skipped = Vec::new();
    let mut accounts = Vec::new();
    for entry in extracted.envelope.accounts {
        let account = entry.account.trim().to_string();
        if entry.value.is_empty() || !allowed_import_account(db, &account) {
            skipped.push(if account.is_empty() {
                "(compte vide)".to_string()
            } else {
                account
            });
            continue;
        }
        store(&account, &entry.value)
            .map_err(|error| format!("Import du secret « {account} » impossible : {error}"))?;
        imported += 1;
        accounts.push(account);
    }
    let now = now_ms();
    let _ = db.set_setting("vault.lastImportAt", &now.to_string());
    let _ = db.set_setting("vault.lastImportPath", &path.to_string_lossy());
    Ok(VaultImportResult {
        path: path.to_string_lossy().into_owned(),
        imported,
        skipped,
        accounts,
    })
}

/// Importe (ou met à jour) les secrets d'un coffre dans le Secret Service.
pub fn import_vault(
    db: &Db,
    path: &Path,
    passphrase: Option<&str>,
) -> Result<VaultImportResult, String> {
    import_vault_with_store(db, path, passphrase, &|account, value| {
        secrets::store(
            account,
            &format!("GLM Desktop — secret du coffre ({account})"),
            value,
        )
    })
}

/// Restaure le coffre local `vault.glmvault` dans le Secret Service.
pub fn import_local_vault(
    db: &Db,
    data_dir: &Path,
    passphrase: Option<&str>,
) -> Result<VaultImportResult, String> {
    import_vault(db, &local_vault_path(data_dir), passphrase)
}

pub fn collect_vault_status(db: &Db, data_dir: &Path) -> Result<VaultStatus, String> {
    let path = local_vault_path(data_dir);
    let exists = path.is_file();
    let (bytes, modified_at, encrypted, mode) = if exists {
        let metadata = std::fs::metadata(&path).map_err(|error| error.to_string())?;
        let modified_at = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as i64);
        let encrypted = backups::is_age_encrypted_file(&path).unwrap_or(false);
        let mode = if encrypted {
            if backups::age_file_is_scrypt(&path).unwrap_or(true) {
                "passphrase".to_string()
            } else {
                "recipient".to_string()
            }
        } else {
            "unknown".to_string()
        };
        (metadata.len(), modified_at, encrypted, mode)
    } else {
        (0, None, false, "none".to_string())
    };
    Ok(VaultStatus {
        path: path.to_string_lossy().into_owned(),
        exists,
        bytes,
        modified_at,
        encrypted,
        mode,
        last_export_at: setting_i64(db, "vault.lastExportAt"),
        last_import_at: setting_i64(db, "vault.lastImportAt"),
        last_path: db.get_setting("vault.lastExportPath").ok().flatten(),
    })
}

#[tauri::command(async)]
pub fn vault_reencrypt(
    path: String,
    old_passphrase: Option<String>,
    new_passphrase: Option<String>,
    recipient: Option<String>,
) -> Result<VaultExportResult, String> {
    reencrypt_vault(
        Path::new(path.trim()),
        old_passphrase.as_deref(),
        new_passphrase.as_deref(),
        recipient.as_deref(),
    )
}

#[tauri::command(async)]
pub fn vault_local_reencrypt(
    state: State<'_, AppState>,
    old_passphrase: Option<String>,
    new_passphrase: Option<String>,
    recipient: Option<String>,
) -> Result<VaultExportResult, String> {
    reencrypt_local_vault(
        &state.db,
        &glm_core::data_dir(),
        old_passphrase.as_deref(),
        new_passphrase.as_deref(),
        recipient.as_deref(),
    )
}

#[tauri::command(async)]
pub fn vault_status(state: State<'_, AppState>) -> Result<VaultStatus, String> {
    collect_vault_status(&state.db, &glm_core::data_dir())
}

#[tauri::command(async)]
pub fn vault_export(
    state: State<'_, AppState>,
    path: String,
    passphrase: Option<String>,
    recipient: Option<String>,
) -> Result<VaultExportResult, String> {
    let target = Path::new(path.trim());
    export_vault(
        &state.db,
        target,
        passphrase.as_deref(),
        recipient.as_deref(),
    )
}

#[tauri::command(async)]
pub fn vault_inspect(
    path: String,
    passphrase: Option<String>,
) -> Result<VaultInspectResult, String> {
    inspect_vault(Path::new(path.trim()), passphrase.as_deref())
}

#[tauri::command(async)]
pub fn vault_import(
    state: State<'_, AppState>,
    path: String,
    passphrase: Option<String>,
) -> Result<VaultImportResult, String> {
    import_vault(&state.db, Path::new(path.trim()), passphrase.as_deref())
}

#[tauri::command(async)]
pub fn vault_local_save(
    state: State<'_, AppState>,
    passphrase: Option<String>,
    recipient: Option<String>,
) -> Result<VaultExportResult, String> {
    save_local_vault(
        &state.db,
        &glm_core::data_dir(),
        passphrase.as_deref(),
        recipient.as_deref(),
    )
}

#[tauri::command(async)]
pub fn vault_local_import(
    state: State<'_, AppState>,
    passphrase: Option<String>,
) -> Result<VaultImportResult, String> {
    import_local_vault(&state.db, &glm_core::data_dir(), passphrase.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use age::secrecy::ExposeSecret;

    fn entry(account: &str, value: &str) -> SecretEntry {
        SecretEntry {
            account: account.into(),
            value: value.into(),
        }
    }

    #[test]
    fn passphrase_vault_roundtrips_without_leaking_values_in_inspect() {
        let dir = tempfile::tempdir().expect("dir");
        let target = dir.path().join("vault.glmvault");
        let entries = vec![
            entry("deepseek", "sk-secret-deepseek"),
            entry("server-token", "jeton-serveur-tres-long"),
        ];
        let exported =
            write_vault_with_entries(&target, entries.clone(), Some("phrase-coffre-solide"), None)
                .expect("export");
        assert!(exported.encrypted);
        assert_eq!(exported.mode, "passphrase");
        assert_eq!(exported.accounts, 2);
        let raw = std::fs::read(&target).expect("raw");
        assert!(raw.starts_with(b"age-encryption.org/v1"));
        assert!(!String::from_utf8_lossy(&raw).contains("sk-secret-deepseek"));

        let inspected = inspect_vault(&target, Some("phrase-coffre-solide")).expect("inspect");
        assert_eq!(inspected.mode, "passphrase");
        assert_eq!(inspected.format, VAULT_FORMAT);
        assert_eq!(inspected.version, VAULT_FORMAT_VERSION);
        assert_eq!(inspected.accounts, vec!["deepseek", "server-token"]);
        let serialized = serde_json::to_string(&inspected).expect("json");
        assert!(!serialized.contains("sk-secret-deepseek"));
        assert!(!serialized.contains("jeton-serveur-tres-long"));

        assert!(inspect_vault(&target, Some("mauvaise-phrase")).is_err());
        assert!(inspect_vault(&target, None).is_err());

        let db = Db::open_in_memory().expect("db");
        let stored = std::cell::RefCell::new(Vec::new());
        let imported = import_vault_with_store(
            &db,
            &target,
            Some("phrase-coffre-solide"),
            &|account, value| {
                stored
                    .borrow_mut()
                    .push((account.to_string(), value.to_string()));
                Ok(())
            },
        )
        .expect("import");
        assert_eq!(imported.imported, 2);
        assert_eq!(imported.accounts, vec!["deepseek", "server-token"]);
        assert!(imported.skipped.is_empty());
        let stored = stored.into_inner();
        assert_eq!(
            stored
                .iter()
                .find(|(account, _)| account == "deepseek")
                .map(|(_, value)| value.as_str()),
            Some("sk-secret-deepseek")
        );

        // Fichier altéré / non chiffré refusé.
        let plain = dir.path().join("clair.glmvault");
        std::fs::write(&plain, b"{}").expect("plain");
        assert!(inspect_vault(&plain, None).is_err());
        std::fs::write(&target, b"corrompu").expect("tamper");
        assert!(inspect_vault(&target, Some("phrase-coffre-solide")).is_err());
    }

    #[test]
    #[allow(deprecated)]
    fn recipient_vault_encrypts_to_age_public_key() {
        let dir = tempfile::tempdir().expect("dir");
        let target = dir.path().join("vault-recipient.glmvault");
        let identity = backups::generate_age_identity().expect("identity");
        let recipient = identity.to_public().to_string();
        let identity_secret = identity.to_string();
        let entries = vec![entry("deepseek", "sk-recipient-secret")];
        let exported = write_vault_with_entries(&target, entries, None, Some(recipient.as_str()))
            .expect("export recipient");
        assert_eq!(exported.mode, "recipient");
        let inspected =
            inspect_vault(&target, Some(identity_secret.expose_secret())).expect("inspect");
        assert_eq!(inspected.mode, "recipient");
        assert_eq!(inspected.accounts, vec!["deepseek"]);
        assert!(inspect_vault(&target, Some("mauvaise-phrase")).is_err());
        // Plusieurs destinataires : chacun peut déchiffrer.
        let identity_b = backups::generate_age_identity().expect("identity b");
        let secret_b = identity_b.to_string();
        let both = format!("{recipient}, {}", identity_b.to_public());
        write_vault_with_entries(
            &target,
            vec![entry("deepseek", "sk-multi")],
            None,
            Some(&both),
        )
        .expect("export multi");
        for secret in [identity_secret.expose_secret(), secret_b.expose_secret()] {
            let multi = inspect_vault(&target, Some(secret)).expect("inspect multi");
            assert_eq!(multi.accounts, vec!["deepseek"]);
        }
        assert!(write_vault_with_entries(&target, vec![], None, Some(&recipient)).is_ok());
        // Sans destinataire ni phrase : refus.
        assert!(write_vault_with_entries(&target, vec![], None, None).is_err());
        assert!(write_vault_with_entries(&target, vec![], Some("court"), None).is_err());
    }

    #[test]
    fn import_skips_signing_and_unknown_accounts_and_status_reports_local_vault() {
        let dir = tempfile::tempdir().expect("dir");
        let target = dir.path().join("vault.glmvault");
        let entries = vec![
            entry("signing/updater-key", "ne-doit-pas-fuiter"),
            entry("../evil", "x"),
            entry("compte-inconnu", "valeur"),
            entry("integration-github", "ghp_test_token"),
            entry("deepseek", "sk-vault-ok"),
            entry("deepseek-vide", ""),
        ];
        write_vault_with_entries(&target, entries, Some("phrase-coffre-solide"), None)
            .expect("export");
        let db = Db::open_in_memory().expect("db");
        let stored = std::cell::RefCell::new(Vec::new());
        let imported = import_vault_with_store(
            &db,
            &target,
            Some("phrase-coffre-solide"),
            &|account, value| {
                stored
                    .borrow_mut()
                    .push((account.to_string(), value.to_string()));
                Ok(())
            },
        )
        .expect("import");
        assert_eq!(imported.imported, 2);
        assert_eq!(imported.accounts, vec!["integration-github", "deepseek"]);
        assert!(imported
            .skipped
            .contains(&"signing/updater-key".to_string()));
        assert!(imported.skipped.contains(&"../evil".to_string()));
        assert!(imported.skipped.contains(&"compte-inconnu".to_string()));
        let stored = stored.into_inner();
        assert!(!stored
            .iter()
            .any(|(account, _)| account.starts_with("signing/")));

        let data_dir = dir.path().join("data");
        std::fs::create_dir_all(&data_dir).expect("data dir");
        let missing = collect_vault_status(&db, &data_dir).expect("status missing");
        assert!(!missing.exists);
        assert_eq!(missing.mode, "none");
        assert_eq!(missing.path, local_vault_path(&data_dir).to_string_lossy());

        let local = local_vault_path(&data_dir);
        write_vault_with_entries(
            &local,
            vec![entry("deepseek", "sk-local")],
            Some("phrase-coffre-solide"),
            None,
        )
        .expect("local vault");
        let status = collect_vault_status(&db, &data_dir).expect("status");
        assert!(status.exists);
        assert!(status.encrypted);
        assert_eq!(status.mode, "passphrase");
        assert!(status.bytes > 0);
        assert!(status.modified_at.is_some());
    }

    #[test]
    fn rotate_vault_encryption_and_recipients() {
        let dir = tempfile::tempdir().expect("dir");
        let target = dir.path().join("vault.glmvault");
        write_vault_with_entries(
            &target,
            vec![entry("deepseek", "sk-rotate")],
            Some("phrase-origine-solide"),
            None,
        )
        .expect("export");
        assert!(reencrypt_vault(
            &target,
            Some("mauvaise"),
            Some("nouvelle-phrase-solide"),
            None
        )
        .is_err());
        let rotated = reencrypt_vault(
            &target,
            Some("phrase-origine-solide"),
            Some("nouvelle-phrase-solide"),
            None,
        )
        .expect("rotate passphrase");
        assert_eq!(rotated.accounts, 1);
        assert!(inspect_vault(&target, Some("phrase-origine-solide")).is_err());
        assert_eq!(
            inspect_vault(&target, Some("nouvelle-phrase-solide"))
                .expect("inspect new")
                .accounts,
            vec!["deepseek"]
        );
        let identity = backups::generate_age_identity().expect("identity");
        let recipient = identity.to_public().to_string();
        reencrypt_vault(
            &target,
            Some("nouvelle-phrase-solide"),
            None,
            Some(&recipient),
        )
        .expect("rotate recipient");
        let secret = identity.to_string();
        assert!(inspect_vault(&target, Some(secret.expose_secret())).is_ok());
        assert!(reencrypt_vault(&target, Some("mauvaise"), Some("x"), None).is_err());
    }
}
