//! Verrouillage de l'application : phrase secrète dans le Secret Service,
//! verrouillage manuel/automatique et vérification avec limitation des essais.

use std::time::Duration;

use serde::Serialize;
use tauri::State;

use crate::state::AppState;

pub const PASS_ACCOUNT: &str = "app-lock/passphrase";
pub const ENABLED_KEY: &str = "security.appLockEnabled";
pub const IDLE_KEY: &str = "security.appLockIdleMin";
pub const MIN_PASSPHRASE_CHARS: usize = 8;
pub const MAX_PASSPHRASE_CHARS: usize = 128;
pub const MAX_IDLE_MINUTES: u32 = 120;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LockStatus {
    pub enabled: bool,
    pub configured: bool,
    pub idle_minutes: u32,
}

fn normalize_passphrase(passphrase: &str) -> &str {
    passphrase.trim()
}

pub fn validate_passphrase(passphrase: &str) -> Result<&str, String> {
    let value = normalize_passphrase(passphrase);
    let count = value.chars().count();
    if count < MIN_PASSPHRASE_CHARS {
        return Err(format!(
            "La phrase secrète doit contenir au moins {MIN_PASSPHRASE_CHARS} caractères."
        ));
    }
    if count > MAX_PASSPHRASE_CHARS {
        return Err(format!(
            "La phrase secrète ne doit pas dépasser {MAX_PASSPHRASE_CHARS} caractères."
        ));
    }
    Ok(value)
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right.iter())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

pub fn verify_passphrase(stored: Option<&str>, attempt: &str) -> bool {
    let Some(stored) = stored.map(normalize_passphrase) else {
        return false;
    };
    if stored.is_empty() {
        return false;
    }
    constant_time_eq(stored.as_bytes(), normalize_passphrase(attempt).as_bytes())
}

fn stored_passphrase() -> Option<String> {
    crate::secrets::load(PASS_ACCOUNT)
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
}

pub fn idle_minutes(db: &glm_memory::Db) -> u32 {
    db.get_setting(IDLE_KEY)
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .unwrap_or(15)
        .clamp(1, MAX_IDLE_MINUTES)
}

fn status(db: &glm_memory::Db, configured: bool) -> LockStatus {
    let enabled = configured
        && db
            .get_setting(ENABLED_KEY)
            .ok()
            .flatten()
            .map(|value| value.trim().eq_ignore_ascii_case("true"))
            .unwrap_or(false);
    LockStatus {
        enabled,
        configured,
        idle_minutes: idle_minutes(db),
    }
}

#[tauri::command(async)]
pub fn app_lock_status(state: State<'_, AppState>) -> Result<LockStatus, String> {
    let configured = stored_passphrase().is_some();
    Ok(status(&state.db, configured))
}

#[tauri::command(async)]
pub fn app_lock_enable(
    state: State<'_, AppState>,
    passphrase: String,
    idle_minutes: u32,
) -> Result<LockStatus, String> {
    if stored_passphrase().is_some() && status(&state.db, true).enabled {
        return Err(
            "Le verrouillage est déjà activé : désactivez-le avant de définir une nouvelle phrase."
                .into(),
        );
    }
    let value = validate_passphrase(&passphrase)?;
    let idle = idle_minutes.clamp(1, MAX_IDLE_MINUTES);
    crate::secrets::store(
        PASS_ACCOUNT,
        "GLM Desktop — phrase secrète de verrouillage",
        value,
    )?;
    state
        .db
        .set_setting(ENABLED_KEY, "true")
        .map_err(|error| error.to_string())?;
    state
        .db
        .set_setting(IDLE_KEY, &idle.to_string())
        .map_err(|error| error.to_string())?;
    if let Ok(mut failures) = state.lock_failures.lock() {
        *failures = 0;
    }
    Ok(status(&state.db, true))
}

#[tauri::command(async)]
pub fn app_lock_disable(
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<LockStatus, String> {
    let stored = stored_passphrase().ok_or_else(|| "Verrouillage non configuré.".to_string())?;
    if !verify_passphrase(Some(&stored), &passphrase) {
        return Err("Phrase secrète incorrecte.".into());
    }
    crate::secrets::delete(PASS_ACCOUNT)?;
    state
        .db
        .set_setting(ENABLED_KEY, "false")
        .map_err(|error| error.to_string())?;
    if let Ok(mut failures) = state.lock_failures.lock() {
        *failures = 0;
    }
    Ok(status(&state.db, false))
}

/// Vérifie la phrase secrète ; les tentatives répétées sont ralenties.
#[tauri::command]
pub async fn app_lock_verify(
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<bool, String> {
    let stored = stored_passphrase().ok_or_else(|| "Verrouillage non configuré.".to_string())?;
    let failures = state.lock_failures.lock().map(|value| *value).unwrap_or(0);
    if failures >= 5 {
        let seconds = (failures - 4).min(5) as u64;
        tokio::time::sleep(Duration::from_secs(seconds)).await;
    }
    if verify_passphrase(Some(&stored), &passphrase) {
        if let Ok(mut counter) = state.lock_failures.lock() {
            *counter = 0;
        }
        return Ok(true);
    }
    if let Ok(mut counter) = state.lock_failures.lock() {
        *counter = counter.saturating_add(1);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_passphrases_and_compares_constant_time() {
        assert!(validate_passphrase("court").is_err());
        assert_eq!(
            validate_passphrase("  phrase-solide  ").expect("valide"),
            "phrase-solide"
        );
        assert!(validate_passphrase(&"x".repeat(MAX_PASSPHRASE_CHARS + 1)).is_err());
        assert!(verify_passphrase(Some("phrase-solide"), "phrase-solide"));
        assert!(verify_passphrase(Some("phrase-solide"), "  phrase-solide "));
        assert!(!verify_passphrase(Some("phrase-solide"), "autre-phrase"));
        assert!(!verify_passphrase(None, "phrase-solide"));
        assert!(!verify_passphrase(Some(""), ""));
    }

    #[test]
    fn status_requires_secret_and_enabled_setting() {
        let db = glm_memory::Db::open_in_memory().expect("base");
        assert_eq!(
            status(&db, false),
            LockStatus {
                enabled: false,
                configured: false,
                idle_minutes: 15
            }
        );
        db.set_setting(IDLE_KEY, "999").expect("idle");
        db.set_setting(ENABLED_KEY, "true").expect("enabled");
        let enabled = status(&db, true);
        assert!(enabled.enabled);
        assert_eq!(enabled.idle_minutes, MAX_IDLE_MINUTES);
        assert!(!status(&db, false).enabled);
    }
}
