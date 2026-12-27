//! Commandes Tauri : rétention et purge des données anciennes.

use glm_memory::{Db, RetentionCounts, RetentionPolicy};
use tauri::State;

use crate::state::AppState;

pub const SESSIONS_DAYS_KEY: &str = "privacy.retention.sessionsDays";
pub const AUDIT_DAYS_KEY: &str = "privacy.retention.auditDays";
pub const WEBHOOK_DAYS_KEY: &str = "privacy.retention.webhookDays";
pub const REQUESTS_DAYS_KEY: &str = "privacy.retention.requestsDays";
pub const IMAGES_DAYS_KEY: &str = "privacy.retention.imagesDays";

fn setting_days(db: &Db, key: &str) -> u32 {
    db.get_setting(key)
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .unwrap_or(0)
        .min(36_500)
}

pub fn retention_policy_from_db(db: &Db) -> RetentionPolicy {
    RetentionPolicy {
        sessions_days: setting_days(db, SESSIONS_DAYS_KEY),
        audit_days: setting_days(db, AUDIT_DAYS_KEY),
        webhook_days: setting_days(db, WEBHOOK_DAYS_KEY),
        requests_days: setting_days(db, REQUESTS_DAYS_KEY),
        images_days: setting_days(db, IMAGES_DAYS_KEY),
    }
}

/// Purge automatique au démarrage selon les réglages persistés.
pub fn apply_startup_retention(db: &Db) -> usize {
    let policy = retention_policy_from_db(db);
    if !policy.is_enabled() {
        return 0;
    }
    db.apply_retention(&policy)
        .map(|counts| counts.total())
        .unwrap_or(0)
}

#[tauri::command(async)]
pub fn retention_preview(
    state: State<'_, AppState>,
    policy: RetentionPolicy,
) -> Result<RetentionCounts, String> {
    state
        .db
        .retention_preview(&policy)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn retention_purge(
    state: State<'_, AppState>,
    policy: RetentionPolicy,
) -> Result<RetentionCounts, String> {
    state
        .db
        .apply_retention(&policy)
        .map_err(|error| error.to_string())
}
