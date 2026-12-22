//! Compteurs, pièces jointes, appels d'outils, approbations et liste noire.

use super::*;

impl Db {
    pub fn counts(&self) -> Result<(i64, i64, i64, i64), MemoryError> {
        let connection = self.lock()?;
        let sessions =
            connection.query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))?;
        let messages =
            connection.query_row("SELECT COUNT(*) FROM messages", [], |row| row.get(0))?;
        let attachments =
            connection.query_row("SELECT COUNT(*) FROM attachments", [], |row| row.get(0))?;
        let memories =
            connection.query_row("SELECT COUNT(*) FROM memories", [], |row| row.get(0))?;
        Ok((sessions, messages, attachments, memories))
    }

    pub fn delete_all_attachments(&self) -> Result<Vec<String>, MemoryError> {
        let mut connection = self.lock()?;
        let paths = {
            let mut statement = connection.prepare("SELECT path FROM attachments")?;
            let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let transaction = connection.transaction()?;
        transaction.execute("DELETE FROM attachment_chunks", [])?;
        transaction.execute("DELETE FROM attachments", [])?;
        transaction.commit()?;
        Ok(paths)
    }

    // ---- Appels d'outils -------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn add_tool_call(
        &self,
        message_id: &str,
        name: &str,
        arguments: &str,
        result: &str,
        status: &str,
        duration_ms: Option<u64>,
        auto_approved: bool,
        security: Option<&str>,
        error_class: Option<&str>,
        injection_severity: Option<u8>,
        injection_excerpt: Option<&str>,
    ) -> Result<ToolCallRecord, MemoryError> {
        let record = ToolCallRecord {
            id: uuid::Uuid::new_v4().to_string(),
            message_id: message_id.to_string(),
            name: name.to_string(),
            arguments: arguments.to_string(),
            result: result.to_string(),
            status: status.to_string(),
            duration_ms,
            auto_approved,
            security: security.map(str::to_string),
            error_class: error_class.map(str::to_string),
            injection_severity,
            injection_excerpt: injection_excerpt.map(str::to_string),
            created_at: now_ms(),
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO tool_calls
                (id, message_id, name, arguments, result, status, duration_ms,
                 auto_approved, security, error_class, injection_severity,
                 injection_excerpt, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                record.id,
                record.message_id,
                record.name,
                record.arguments,
                record.result,
                record.status,
                record.duration_ms.map(|value| value as i64),
                record.auto_approved as i64,
                record.security,
                record.error_class,
                record.injection_severity.map(|value| value as i64),
                record.injection_excerpt,
                record.created_at
            ],
        )?;
        Ok(record)
    }

    pub fn list_tool_calls(&self, session_id: &str) -> Result<Vec<ToolCallRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT t.id, t.message_id, t.name, t.arguments, t.result, t.status,
                    t.duration_ms, t.auto_approved, t.security, t.created_at, t.error_class,
                    t.injection_severity, t.injection_excerpt
             FROM tool_calls t JOIN messages m ON m.id = t.message_id
             WHERE m.session_id = ?1 ORDER BY t.created_at ASC",
        )?;
        let rows = statement.query_map([session_id], |row| {
            Ok(ToolCallRecord {
                id: row.get(0)?,
                message_id: row.get(1)?,
                name: row.get(2)?,
                arguments: row.get(3)?,
                result: row.get(4)?,
                status: row.get(5)?,
                duration_ms: row.get::<_, Option<i64>>(6)?.map(|value| value as u64),
                auto_approved: row.get::<_, i64>(7)? != 0,
                security: row.get(8)?,
                created_at: row.get(9)?,
                error_class: row.get(10)?,
                injection_severity: row
                    .get::<_, Option<i64>>(11)?
                    .map(|value| value.clamp(0, 100) as u8),
                injection_excerpt: row.get(12)?,
            })
        })?;
        let mut calls = Vec::new();
        for row in rows {
            calls.push(row?);
        }
        Ok(calls)
    }

    // ---- Approbations persistantes d'outils ------------------------------

    pub fn list_tool_approvals(&self) -> Result<Vec<ToolApprovalRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT tool_name, scope, created_at, times_used, last_used_at
             FROM tool_approvals ORDER BY created_at ASC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(ToolApprovalRecord {
                tool_name: row.get(0)?,
                scope: row.get(1)?,
                created_at: row.get(2)?,
                times_used: row.get(3)?,
                last_used_at: row.get(4)?,
            })
        })?;
        let mut approvals = Vec::new();
        for row in rows {
            approvals.push(row?);
        }
        Ok(approvals)
    }

    pub fn get_tool_approval(
        &self,
        tool_name: &str,
    ) -> Result<Option<ToolApprovalRecord>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT tool_name, scope, created_at, times_used, last_used_at
                 FROM tool_approvals WHERE tool_name = ?1",
                [tool_name],
                |row| {
                    Ok(ToolApprovalRecord {
                        tool_name: row.get(0)?,
                        scope: row.get(1)?,
                        created_at: row.get(2)?,
                        times_used: row.get(3)?,
                        last_used_at: row.get(4)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn upsert_tool_approval(
        &self,
        tool_name: &str,
        scope: &str,
    ) -> Result<ToolApprovalRecord, MemoryError> {
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO tool_approvals (tool_name, scope, created_at, times_used)
             VALUES (?1, ?2, ?3, 0)
             ON CONFLICT(tool_name) DO UPDATE SET scope = excluded.scope",
            params![tool_name, scope, now],
        )?;
        drop(connection);
        self.get_tool_approval(tool_name)?
            .ok_or_else(|| MemoryError::Invalid("approbation introuvable".into()))
    }

    pub fn touch_tool_approval(&self, tool_name: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE tool_approvals
             SET times_used = times_used + 1, last_used_at = ?2
             WHERE tool_name = ?1",
            params![tool_name, now_ms()],
        )?;
        Ok(())
    }

    pub fn delete_tool_approval(&self, tool_name: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "DELETE FROM tool_approvals WHERE tool_name = ?1",
            [tool_name],
        )?;
        Ok(())
    }

    pub fn clear_tool_approvals(&self) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM tool_approvals", [])?;
        Ok(())
    }

    /// Surcharges explicites de la liste noire (seules les lignes modifiées).
    pub fn list_tool_blacklist(&self) -> Result<Vec<(String, bool)>, MemoryError> {
        let connection = self.lock()?;
        let mut statement =
            connection.prepare("SELECT tool_name, blacklisted FROM tool_approval_blacklist")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? != 0))
        })?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?);
        }
        Ok(entries)
    }

    pub fn get_tool_blacklist_override(
        &self,
        tool_name: &str,
    ) -> Result<Option<bool>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT blacklisted FROM tool_approval_blacklist WHERE tool_name = ?1",
                [tool_name],
                |row| Ok(row.get::<_, i64>(0)? != 0),
            )
            .optional()?)
    }

    pub fn set_tool_blacklist(
        &self,
        tool_name: &str,
        blacklisted: bool,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO tool_approval_blacklist (tool_name, blacklisted, created_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(tool_name) DO UPDATE SET blacklisted = excluded.blacklisted",
            params![tool_name, blacklisted as i64, now_ms()],
        )?;
        Ok(())
    }
}
