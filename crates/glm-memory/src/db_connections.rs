//! Connecteurs, journaux et conversations synchronisées.

use super::*;

impl Db {
    pub fn connection_events_since(
        &self,
        connection_id: &str,
        since: i64,
        limit: u32,
    ) -> Result<Vec<ConnectionEvent>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, connection_id, kind, title, body, created_at
             FROM connection_events
             WHERE connection_id = ?1 AND created_at > ?2
             ORDER BY created_at ASC LIMIT ?3",
        )?;
        let rows = statement.query_map(
            params![connection_id, since, limit.clamp(1, 200) as i64],
            map_connection_event,
        )?;
        let mut events = Vec::new();
        for row in rows {
            events.push(row?);
        }
        Ok(events)
    }

    // ---- Connexions applicatives ---------------------------------------

    pub fn ensure_connection(&self, id: &str) -> Result<ConnectionRecord, MemoryError> {
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT OR IGNORE INTO connections
                (id, enabled, send_allowed, config, state, created_at, updated_at)
             VALUES (?1, 1, 0, '{}', 'needs-auth', ?2, ?2)",
            params![id, now],
        )?;
        connection
            .query_row(
                "SELECT id, enabled, send_allowed, config, state, message, error_code,
                        retry_count, next_retry_at, last_sync, last_sync_items,
                        last_test, created_at, updated_at
                 FROM connections WHERE id = ?1",
                [id],
                map_connection,
            )
            .map_err(Into::into)
    }

    pub fn list_connections(&self) -> Result<Vec<ConnectionRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, enabled, send_allowed, config, state, message, error_code,
                    retry_count, next_retry_at, last_sync, last_sync_items,
                    last_test, created_at, updated_at
             FROM connections ORDER BY id ASC",
        )?;
        let rows = statement.query_map([], map_connection)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn get_connection(&self, id: &str) -> Result<Option<ConnectionRecord>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, enabled, send_allowed, config, state, message, error_code,
                        retry_count, next_retry_at, last_sync, last_sync_items,
                        last_test, created_at, updated_at
                 FROM connections WHERE id = ?1",
                [id],
                map_connection,
            )
            .optional()?)
    }

    pub fn update_connection_config(&self, id: &str, config: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE connections SET config = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, config, now_ms()],
        )?;
        Ok(())
    }

    pub fn set_connection_enabled(&self, id: &str, enabled: bool) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE connections SET enabled = ?2, state = CASE WHEN ?2 = 0 THEN 'disabled' ELSE state END,
                    updated_at = ?3 WHERE id = ?1",
            params![id, i64::from(enabled), now_ms()],
        )?;
        Ok(())
    }

    pub fn set_connection_send_allowed(&self, id: &str, allowed: bool) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE connections SET send_allowed = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, i64::from(allowed), now_ms()],
        )?;
        Ok(())
    }

    pub fn set_connection_state(
        &self,
        id: &str,
        state: &str,
        message: Option<&str>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE connections SET state = ?2, message = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, state, message, now_ms()],
        )?;
        Ok(())
    }

    pub fn mark_connection_synced(&self, id: &str) -> Result<(), MemoryError> {
        self.mark_connection_synced_items(id, 0)
    }

    pub fn mark_connection_synced_items(&self, id: &str, items: i64) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE connections
             SET last_sync = ?2, last_sync_items = ?3, updated_at = ?2
             WHERE id = ?1",
            params![id, now_ms(), items.max(0)],
        )?;
        Ok(())
    }

    pub fn mark_connection_tested(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE connections SET last_test = ?2, updated_at = ?2 WHERE id = ?1",
            params![id, now_ms()],
        )?;
        Ok(())
    }

    /// Enregistre une erreur structurée et planifie la prochaine tentative.
    #[allow(clippy::too_many_arguments)]
    pub fn set_connection_failure(
        &self,
        id: &str,
        message: &str,
        error_code: Option<&str>,
        retry_count: i64,
        next_retry_at: Option<i64>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE connections
             SET state = 'error', message = ?2, error_code = ?3,
                 retry_count = ?4, next_retry_at = ?5, updated_at = ?6
             WHERE id = ?1",
            params![
                id,
                message.chars().take(400).collect::<String>(),
                error_code,
                retry_count.max(0),
                next_retry_at,
                now_ms()
            ],
        )?;
        Ok(())
    }

    /// Repasse en attente d'authentification (déconnexion ou jeton non vérifié).
    pub fn set_connection_needs_auth(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE connections
             SET state = 'needs-auth', message = NULL, error_code = NULL,
                 retry_count = 0, next_retry_at = NULL, updated_at = ?2
             WHERE id = ?1",
            params![id, now_ms()],
        )?;
        Ok(())
    }

    /// Repasse en connecté et efface l'état d'erreur/reprise.
    pub fn set_connection_healthy(&self, id: &str, tested: bool) -> Result<(), MemoryError> {
        let now = now_ms();
        let connection = self.lock()?;
        if tested {
            connection.execute(
                "UPDATE connections
                 SET state = 'connected', message = NULL, error_code = NULL,
                     retry_count = 0, next_retry_at = NULL, last_test = ?2,
                     updated_at = ?2
                 WHERE id = ?1",
                params![id, now],
            )?;
        } else {
            connection.execute(
                "UPDATE connections
                 SET state = 'connected', message = NULL, error_code = NULL,
                     retry_count = 0, next_retry_at = NULL, updated_at = ?2
                 WHERE id = ?1",
                params![id, now],
            )?;
        }
        Ok(())
    }

    pub fn add_connection_log(
        &self,
        connection_id: &str,
        level: &str,
        message: &str,
    ) -> Result<(), MemoryError> {
        self.add_connection_log_with(connection_id, level, message, 0, "event")
    }

    pub fn add_connection_log_with(
        &self,
        connection_id: &str,
        level: &str,
        message: &str,
        items: i64,
        kind: &str,
    ) -> Result<(), MemoryError> {
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO connection_logs
                (id, connection_id, level, message, items, kind, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                uuid::Uuid::new_v4().to_string(),
                connection_id,
                level,
                message,
                items.max(0),
                kind,
                now
            ],
        )?;
        connection.execute(
            "DELETE FROM connection_logs WHERE connection_id = ?1 AND id NOT IN (
                SELECT id FROM connection_logs WHERE connection_id = ?1
                ORDER BY created_at DESC LIMIT 100
             )",
            [connection_id],
        )?;
        Ok(())
    }

    pub fn connection_logs(
        &self,
        connection_id: &str,
        limit: u32,
    ) -> Result<Vec<ConnectionLog>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, connection_id, level, message, items, kind, created_at
             FROM connection_logs WHERE connection_id = ?1
             ORDER BY created_at DESC, rowid DESC LIMIT ?2",
        )?;
        let rows = statement.query_map(params![connection_id, limit], map_connection_log)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn connection_sync_logs(
        &self,
        connection_id: &str,
        limit: u32,
    ) -> Result<Vec<ConnectionLog>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, connection_id, level, message, items, kind, created_at
             FROM connection_logs
             WHERE connection_id = ?1 AND kind = 'sync'
             ORDER BY created_at DESC, rowid DESC LIMIT ?2",
        )?;
        let rows = statement.query_map(params![connection_id, limit], map_connection_log)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn add_connection_event(
        &self,
        connection_id: &str,
        kind: &str,
        title: &str,
        body: &str,
    ) -> Result<(), MemoryError> {
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO connection_events (id, connection_id, kind, title, body, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                uuid::Uuid::new_v4().to_string(),
                connection_id,
                kind,
                title,
                body,
                now
            ],
        )?;
        connection.execute(
            "DELETE FROM connection_events WHERE id NOT IN (
                SELECT id FROM connection_events ORDER BY created_at DESC LIMIT 200
             )",
            [],
        )?;
        Ok(())
    }

    pub fn connection_events(&self, limit: u32) -> Result<Vec<ConnectionEvent>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, connection_id, kind, title, body, created_at
             FROM connection_events ORDER BY created_at DESC, rowid DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], map_connection_event)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn upsert_connection_conversation(
        &self,
        connection_id: &str,
        external_id: &str,
        title: &str,
        last_sender: Option<&str>,
        last_message: &str,
        last_message_at: i64,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO connection_conversations
                (connection_id, external_id, title, last_sender, last_message,
                 last_message_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(connection_id, external_id) DO UPDATE SET
                title = CASE WHEN excluded.title <> '' THEN excluded.title ELSE connection_conversations.title END,
                last_sender = excluded.last_sender,
                last_message = excluded.last_message,
                last_message_at = excluded.last_message_at,
                updated_at = excluded.updated_at",
            params![
                connection_id,
                external_id,
                title,
                last_sender,
                last_message.chars().take(2000).collect::<String>(),
                last_message_at,
                now_ms()
            ],
        )?;
        Ok(())
    }

    pub fn connection_conversations(
        &self,
        connection_id: &str,
        limit: u32,
    ) -> Result<Vec<ConnectionConversation>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT connection_id, external_id, title, last_sender, last_message,
                    last_message_at, updated_at
             FROM connection_conversations
             WHERE connection_id = ?1
             ORDER BY last_message_at DESC, updated_at DESC LIMIT ?2",
        )?;
        let rows = statement.query_map(
            params![connection_id, limit.clamp(1, 100)],
            map_connection_conversation,
        )?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn purge_connection_data(&self, connection_id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "DELETE FROM connection_logs WHERE connection_id = ?1",
            [connection_id],
        )?;
        connection.execute(
            "DELETE FROM connection_events WHERE connection_id = ?1",
            [connection_id],
        )?;
        connection.execute(
            "DELETE FROM connection_conversations WHERE connection_id = ?1",
            [connection_id],
        )?;
        Ok(())
    }

    // ---- Exécutions d'agents --------------------------------------------
}
