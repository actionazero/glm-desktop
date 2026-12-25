//! Journal d'audit : événements système (catalogue, approbations) et appels
//! d'outils récents toutes sessions confondues.

use super::*;
use sha2::{Digest, Sha256};

/// Nombre d'événements système conservés (les plus récents).
pub const AUDIT_EVENTS_KEEP: i64 = 500;

const AUDIT_GENESIS: &str = "GENESIS";

fn hex_digest(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Hash SHA256 d'un événement chaîné au précédent.
pub(crate) fn compute_audit_hash(
    prev_hash: &str,
    id: &str,
    category: &str,
    action: &str,
    detail: &str,
    created_at: i64,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(prev_hash.as_bytes());
    hasher.update(b"|");
    hasher.update(id.as_bytes());
    hasher.update(b"|");
    hasher.update(category.as_bytes());
    hasher.update(b"|");
    hasher.update(action.as_bytes());
    hasher.update(b"|");
    hasher.update(detail.as_bytes());
    hasher.update(b"|");
    hasher.update(created_at.to_string().as_bytes());
    hex_digest(&hasher.finalize())
}

impl Db {
    /// Enregistre un événement d'audit et élague les plus anciens.
    pub fn record_audit_event(
        &self,
        category: &str,
        action: &str,
        detail: &str,
    ) -> Result<AuditEvent, MemoryError> {
        let connection = self.lock()?;
        let prev_hash = connection
            .query_row(
                "SELECT hash FROM audit_events ORDER BY rowid DESC LIMIT 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .ok()
            .filter(|hash| !hash.is_empty())
            .unwrap_or_else(|| AUDIT_GENESIS.to_string());
        let id = uuid::Uuid::new_v4().to_string();
        let created_at = now_ms();
        let detail = glm_core::secrets::redact_sensitive(detail);
        let hash = compute_audit_hash(&prev_hash, &id, category, action, &detail, created_at);
        let event = AuditEvent {
            id,
            category: category.to_string(),
            action: action.to_string(),
            detail,
            created_at,
            prev_hash,
            hash,
        };
        connection.execute(
            "INSERT INTO audit_events (id, category, action, detail, created_at, prev_hash, hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                event.id,
                event.category,
                event.action,
                event.detail,
                event.created_at,
                event.prev_hash,
                event.hash
            ],
        )?;
        connection.execute(
            "DELETE FROM audit_events WHERE id NOT IN (
                SELECT id FROM audit_events ORDER BY created_at DESC, rowid DESC LIMIT ?1
             )",
            params![AUDIT_EVENTS_KEEP],
        )?;
        Ok(event)
    }

    /// Liste les événements d'audit, du plus récent au plus ancien.
    pub fn list_audit_events(&self, limit: u32) -> Result<Vec<AuditEvent>, MemoryError> {
        let limit = limit.clamp(1, AUDIT_EVENTS_KEEP as u32) as i64;
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, category, action, detail, created_at, prev_hash, hash
             FROM audit_events ORDER BY created_at DESC, rowid DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], |row| {
            Ok(AuditEvent {
                id: row.get(0)?,
                category: row.get(1)?,
                action: row.get(2)?,
                detail: row.get(3)?,
                created_at: row.get(4)?,
                prev_hash: row.get(5)?,
                hash: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Vérifie l'intégrité de la chaîne d'audit (hash et liens précédents).
    pub fn verify_audit_chain(&self) -> Result<AuditChainReport, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, category, action, detail, created_at, prev_hash, hash
             FROM audit_events ORDER BY rowid ASC",
        )?;
        let mut rows = statement.query([])?;
        let mut events = 0usize;
        let mut expected_prev: Option<String> = None;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let category: String = row.get(1)?;
            let action: String = row.get(2)?;
            let detail: String = row.get(3)?;
            let created_at: i64 = row.get(4)?;
            let prev_hash: String = row.get(5)?;
            let hash: String = row.get(6)?;
            let computed =
                compute_audit_hash(&prev_hash, &id, &category, &action, &detail, created_at);
            if hash.is_empty() || computed != hash {
                return Ok(AuditChainReport {
                    ok: false,
                    events,
                    broken_at: Some(id.clone()),
                    message: format!(
                        "Événement d'audit altéré ou hash invalide : {id} ({category}/{action})."
                    ),
                });
            }
            if let Some(expected) = expected_prev.as_deref() {
                if prev_hash != expected {
                    return Ok(AuditChainReport {
                        ok: false,
                        events,
                        broken_at: Some(id.clone()),
                        message: format!(
                            "Chaîne d'audit rompue avant l'événement {id} ({category}/{action})."
                        ),
                    });
                }
            }
            expected_prev = Some(hash);
            events += 1;
        }
        Ok(AuditChainReport {
            ok: true,
            events,
            broken_at: None,
            message: format!("Chaîne d'audit vérifiée : {events} événement(s) intègre(s)."),
        })
    }

    /// Liste les appels d'outils récents, toutes sessions confondues.
    pub fn list_recent_tool_calls(&self, limit: u32) -> Result<Vec<AuditToolCall>, MemoryError> {
        let limit = limit.clamp(1, 500) as i64;
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT t.id, m.session_id, COALESCE(s.title, ''), t.name,
                    t.arguments, t.result, t.status, t.duration_ms,
                    t.auto_approved, t.security, t.error_class,
                    t.injection_severity, t.created_at
             FROM tool_calls t
             JOIN messages m ON m.id = t.message_id
             LEFT JOIN sessions s ON s.id = m.session_id
             ORDER BY t.created_at DESC, t.rowid DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], |row| {
            Ok(AuditToolCall {
                id: row.get(0)?,
                session_id: row.get(1)?,
                session_title: row.get(2)?,
                name: row.get(3)?,
                arguments: row.get(4)?,
                result: row.get(5)?,
                status: row.get(6)?,
                duration_ms: row.get::<_, Option<i64>>(7)?.map(|value| value as u64),
                auto_approved: row.get::<_, i64>(8)? != 0,
                security: row.get(9)?,
                error_class: row.get(10)?,
                injection_severity: row
                    .get::<_, Option<i64>>(11)?
                    .map(|value| value.clamp(0, 100) as u8),
                created_at: row.get(12)?,
            })
        })?;
        let mut calls: Vec<AuditToolCall> = rows.collect::<Result<Vec<_>, _>>()?;
        for call in &mut calls {
            call.arguments = glm_core::secrets::redact_sensitive(&call.arguments);
            call.result = glm_core::secrets::redact_sensitive(&call.result);
        }
        Ok(calls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_chain_detects_tampering_and_preserves_order() {
        let db = Db::open_in_memory().expect("db");
        assert!(db.verify_audit_chain().expect("vide").ok);
        for index in 0..3 {
            db.record_audit_event("test", &format!("evt-{index}"), "détail")
                .expect("event");
        }
        let report = db.verify_audit_chain().expect("verify");
        assert!(report.ok, "{:?}", report.message);
        assert_eq!(report.events, 3);
        let listed = db.list_audit_events(10).expect("list");
        assert!(!listed[0].hash.is_empty());
        assert!(!listed[0].prev_hash.is_empty());

        db.lock()
            .expect("lock")
            .execute(
                "UPDATE audit_events SET detail = 'falsifié' WHERE action = 'evt-1'",
                [],
            )
            .expect("tamper");
        let report = db.verify_audit_chain().expect("verify");
        assert!(!report.ok);
        assert!(report.broken_at.is_some());
        assert!(report.message.contains("hash invalide") || report.message.contains("rompue"));
    }
}
