//! Journal d'audit : événements système (catalogue, approbations) et appels
//! d'outils récents toutes sessions confondues.

use super::*;

/// Nombre d'événements système conservés (les plus récents).
pub const AUDIT_EVENTS_KEEP: i64 = 500;

impl Db {
    /// Enregistre un événement d'audit et élague les plus anciens.
    pub fn record_audit_event(
        &self,
        category: &str,
        action: &str,
        detail: &str,
    ) -> Result<AuditEvent, MemoryError> {
        let event = AuditEvent {
            id: uuid::Uuid::new_v4().to_string(),
            category: category.to_string(),
            action: action.to_string(),
            detail: detail.to_string(),
            created_at: now_ms(),
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO audit_events (id, category, action, detail, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                event.id,
                event.category,
                event.action,
                event.detail,
                event.created_at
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
            "SELECT id, category, action, detail, created_at
             FROM audit_events ORDER BY created_at DESC, rowid DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], |row| {
            Ok(AuditEvent {
                id: row.get(0)?,
                category: row.get(1)?,
                action: row.get(2)?,
                detail: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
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
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }
}
