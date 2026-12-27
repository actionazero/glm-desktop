//! Politique de rétention et purge des données anciennes.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::*;

/// Durées de conservation par catégorie (en jours ; 0 = illimité).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RetentionPolicy {
    pub sessions_days: u32,
    pub audit_days: u32,
    pub webhook_days: u32,
    pub requests_days: u32,
    pub images_days: u32,
}

impl RetentionPolicy {
    pub fn is_enabled(&self) -> bool {
        self.sessions_days > 0
            || self.audit_days > 0
            || self.webhook_days > 0
            || self.requests_days > 0
            || self.images_days > 0
    }
}

/// Volumes concernés par une politique (aperçu ou résultat de purge).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionCounts {
    pub sessions: usize,
    pub messages: usize,
    pub audit_events: usize,
    pub webhook_deliveries: usize,
    pub mission_requests: usize,
    pub images: usize,
}

impl RetentionCounts {
    pub fn total(&self) -> usize {
        self.sessions
            + self.messages
            + self.audit_events
            + self.webhook_deliveries
            + self.mission_requests
            + self.images
    }
}

fn cutoff(days: u32) -> Option<i64> {
    if days == 0 {
        None
    } else {
        let days = i64::from(days.min(36_500));
        Some(now_ms().saturating_sub(days * 86_400_000))
    }
}

fn count_before(
    connection: &Connection,
    before: Option<i64>,
    query: &str,
) -> Result<usize, MemoryError> {
    let Some(before) = before else {
        return Ok(0);
    };
    let count: i64 = connection.query_row(query, [before], |row| row.get(0))?;
    Ok(count.max(0) as usize)
}

fn preview_on(
    connection: &Connection,
    policy: &RetentionPolicy,
) -> Result<RetentionCounts, MemoryError> {
    Ok(RetentionCounts {
        sessions: count_before(
            connection,
            cutoff(policy.sessions_days),
            "SELECT COUNT(*) FROM sessions WHERE updated_at < ?1",
        )?,
        messages: count_before(
            connection,
            cutoff(policy.sessions_days),
            "SELECT COUNT(*) FROM messages WHERE session_id IN (SELECT id FROM sessions WHERE updated_at < ?1)",
        )?,
        audit_events: count_before(
            connection,
            cutoff(policy.audit_days),
            "SELECT COUNT(*) FROM audit_events WHERE created_at < ?1",
        )?,
        webhook_deliveries: count_before(
            connection,
            cutoff(policy.webhook_days),
            "SELECT COUNT(*) FROM webhook_deliveries WHERE created_at < ?1",
        )?,
        mission_requests: count_before(
            connection,
            cutoff(policy.requests_days),
            "SELECT COUNT(*) FROM mission_requests WHERE status != 'queued' AND created_at < ?1",
        )?,
        images: count_before(
            connection,
            cutoff(policy.images_days),
            "SELECT COUNT(*) FROM images WHERE created_at < ?1",
        )?,
    })
}

impl Db {
    /// Aperçu des volumes qui seraient supprimés par la politique.
    pub fn retention_preview(
        &self,
        policy: &RetentionPolicy,
    ) -> Result<RetentionCounts, MemoryError> {
        let connection = self.lock()?;
        preview_on(&connection, policy)
    }

    /// Applique la politique de rétention et renvoie les volumes supprimés.
    pub fn apply_retention(
        &self,
        policy: &RetentionPolicy,
    ) -> Result<RetentionCounts, MemoryError> {
        let base_dir = self
            .path
            .as_deref()
            .and_then(|path| path.parent().map(Path::to_path_buf));
        let mut image_paths: Vec<String> = Vec::new();
        let counts = {
            let mut connection = self.lock()?;
            let transaction = connection.transaction()?;
            let mut counts = RetentionCounts::default();
            if let Some(before) = cutoff(policy.sessions_days) {
                counts.messages = transaction.execute(
                    "DELETE FROM messages WHERE session_id IN (SELECT id FROM sessions WHERE updated_at < ?1)",
                    [before],
                )?;
                counts.sessions =
                    transaction.execute("DELETE FROM sessions WHERE updated_at < ?1", [before])?;
            }
            if let Some(before) = cutoff(policy.audit_days) {
                counts.audit_events = transaction
                    .execute("DELETE FROM audit_events WHERE created_at < ?1", [before])?;
            }
            if let Some(before) = cutoff(policy.webhook_days) {
                counts.webhook_deliveries = transaction.execute(
                    "DELETE FROM webhook_deliveries WHERE created_at < ?1",
                    [before],
                )?;
            }
            if let Some(before) = cutoff(policy.requests_days) {
                counts.mission_requests = transaction.execute(
                    "DELETE FROM mission_requests WHERE status != 'queued' AND created_at < ?1",
                    [before],
                )?;
            }
            if let Some(before) = cutoff(policy.images_days) {
                {
                    let mut statement =
                        transaction.prepare("SELECT path FROM images WHERE created_at < ?1")?;
                    let rows = statement.query_map([before], |row| row.get::<_, String>(0))?;
                    for row in rows {
                        image_paths.push(row?);
                    }
                }
                counts.images =
                    transaction.execute("DELETE FROM images WHERE created_at < ?1", [before])?;
            }
            transaction.commit()?;
            counts
        };
        if let Some(base) = base_dir {
            let base = base.canonicalize().unwrap_or(base);
            for raw in image_paths {
                let path = PathBuf::from(&raw);
                let Ok(canonical) = path.canonicalize() else {
                    continue;
                };
                if canonical.starts_with(&base) {
                    let _ = std::fs::remove_file(canonical);
                }
            }
        }
        Ok(counts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retention_preview_and_apply_preserve_recent_and_queued_data() {
        let db = Db::open_in_memory().expect("db");
        let old = now_ms() - 60 * 86_400_000;
        let recent = now_ms();
        {
            let connection = db.lock().expect("lock");
            connection
                .execute(
                    "INSERT INTO sessions (id, title, model, created_at, updated_at) VALUES ('s-old', 'Ancienne', NULL, ?1, ?1)",
                    [old],
                )
                .expect("session old");
            connection
                .execute(
                    "INSERT INTO sessions (id, title, model, created_at, updated_at) VALUES ('s-new', 'Récente', NULL, ?1, ?1)",
                    [recent],
                )
                .expect("session new");
            connection
                .execute(
                    "INSERT INTO messages (id, session_id, role, content, created_at, seq) VALUES ('m-old', 's-old', 'user', 'x', ?1, 0)",
                    [old],
                )
                .expect("message old");
            connection
                .execute(
                    "INSERT INTO messages (id, session_id, role, content, created_at, seq) VALUES ('m-new', 's-new', 'user', 'y', ?1, 0)",
                    [recent],
                )
                .expect("message new");
            connection
                .execute(
                    "INSERT INTO audit_events (id, category, action, detail, created_at, prev_hash, hash) VALUES ('a-old', 'test', 'old', 'x', ?1, 'GENESIS', 'h')",
                    [old],
                )
                .expect("audit old");
            connection
                .execute(
                    "INSERT INTO images (id, path, prompt, provider, model, created_at) VALUES ('img-old', '/tmp/not-removed.png', '', '', '', ?1)",
                    [old],
                )
                .expect("image old");
        }
        let old_request = db
            .enqueue_mission_request("/repo", "Ancienne", "", None, None)
            .expect("enqueue old");
        db.finish_mission_request(&old_request.id, "failed", None, Some("err"))
            .expect("finish old");
        let queued = db
            .enqueue_mission_request("/repo", "En file", "", None, None)
            .expect("enqueue queued");
        let old_delivery = db
            .record_webhook_delivery("auto", 202, true, None, None, 1, 1, None, None)
            .expect("delivery");
        {
            let connection = db.lock().expect("lock");
            connection
                .execute(
                    "UPDATE mission_requests SET created_at = ?2 WHERE id = ?1",
                    params![old_request.id, old],
                )
                .expect("age request");
            connection
                .execute(
                    "UPDATE mission_requests SET created_at = ?2 WHERE id = ?1",
                    params![queued.id, old],
                )
                .expect("age queued");
            connection
                .execute(
                    "UPDATE webhook_deliveries SET created_at = ?2 WHERE id = ?1",
                    params![old_delivery.id, old],
                )
                .expect("age delivery");
        }
        let policy = RetentionPolicy {
            sessions_days: 30,
            audit_days: 30,
            webhook_days: 30,
            requests_days: 30,
            images_days: 30,
        };
        let preview = db.retention_preview(&policy).expect("preview");
        assert_eq!(preview.sessions, 1);
        assert_eq!(preview.messages, 1);
        assert_eq!(preview.audit_events, 1);
        assert_eq!(preview.webhook_deliveries, 1);
        assert_eq!(preview.mission_requests, 1);
        assert_eq!(preview.images, 1);
        assert!(preview.total() >= 6);
        let applied = db.apply_retention(&policy).expect("apply");
        assert_eq!(applied.sessions, 1);
        assert_eq!(applied.messages, 1);
        assert_eq!(applied.audit_events, 1);
        assert_eq!(applied.webhook_deliveries, 1);
        assert_eq!(applied.mission_requests, 1);
        assert_eq!(applied.images, 1);
        assert!(db
            .get_mission_request(&old_request.id)
            .expect("get")
            .is_none());
        assert!(db
            .get_mission_request(&queued.id)
            .expect("get queued")
            .is_some());
        let remaining = db.retention_preview(&policy).expect("preview after");
        assert_eq!(remaining.total(), 0);
        assert!(
            db.apply_retention(&RetentionPolicy::default())
                .expect("off")
                .total()
                == 0
        );
    }
}
