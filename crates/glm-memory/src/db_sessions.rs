//! Sessions et messages.

use super::*;

impl Db {
    pub fn list_sessions(&self) -> Result<Vec<Session>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, title, model, bot_id, created_at, updated_at, pinned_at, archived_at
             FROM sessions
             ORDER BY (pinned_at IS NULL) ASC, pinned_at DESC, updated_at DESC, created_at DESC, rowid DESC",
        )?;
        let rows = statement.query_map([], map_session)?;
        let mut sessions = Vec::new();
        for row in rows {
            sessions.push(row?);
        }
        Ok(sessions)
    }

    pub fn get_session(&self, id: &str) -> Result<Option<Session>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, title, model, bot_id, created_at, updated_at, pinned_at, archived_at
                 FROM sessions WHERE id = ?1",
                [id],
                map_session,
            )
            .optional()?)
    }

    pub fn require_session(&self, id: &str) -> Result<Session, MemoryError> {
        self.get_session(id)?
            .ok_or_else(|| MemoryError::SessionNotFound(id.to_string()))
    }

    pub fn create_session(
        &self,
        title: &str,
        model: Option<&str>,
        bot_id: &str,
    ) -> Result<Session, MemoryError> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        let session = Session {
            id,
            title: title.trim().to_string(),
            model: model.map(str::to_string),
            bot_id: bot_id.to_string(),
            created_at: now,
            updated_at: now,
            pinned_at: None,
            archived_at: None,
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO sessions (id, title, model, bot_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                session.id,
                session.title,
                session.model,
                session.bot_id,
                session.created_at,
                session.updated_at
            ],
        )?;
        Ok(session)
    }

    pub fn rename_session(&self, id: &str, title: &str) -> Result<(), MemoryError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(MemoryError::Invalid("titre vide".into()));
        }
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE sessions SET title = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, title, now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::SessionNotFound(id.to_string()));
        }
        Ok(())
    }

    pub fn touch_session(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE sessions SET updated_at = ?2 WHERE id = ?1",
            params![id, now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::SessionNotFound(id.to_string()));
        }
        Ok(())
    }

    pub fn set_session_pinned(&self, id: &str, pinned: bool) -> Result<Session, MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE sessions SET pinned_at = CASE WHEN ?2 = 1 THEN ?3 ELSE NULL END WHERE id = ?1",
            params![id, if pinned { 1 } else { 0 }, now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::SessionNotFound(id.to_string()));
        }
        drop(connection);
        self.require_session(id)
    }

    pub fn set_session_archived(&self, id: &str, archived: bool) -> Result<Session, MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE sessions SET archived_at = CASE WHEN ?2 = 1 THEN ?3 ELSE NULL END WHERE id = ?1",
            params![id, if archived { 1 } else { 0 }, now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::SessionNotFound(id.to_string()));
        }
        drop(connection);
        self.require_session(id)
    }

    pub fn delete_session(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM sessions WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Messages -------------------------------------------------------

    pub fn list_messages(&self, session_id: &str) -> Result<Vec<Message>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, session_id, role, content, reasoning, model, tokens_in, tokens_out,
                    created_at, seq, provider_id, cost_usd, skills
             FROM messages WHERE session_id = ?1 ORDER BY seq ASC",
        )?;
        let rows = statement.query_map([session_id], map_message)?;
        let mut messages = Vec::new();
        for row in rows {
            messages.push(row?);
        }
        Ok(messages)
    }

    pub fn get_message(&self, id: &str) -> Result<Option<Message>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, session_id, role, content, reasoning, model, tokens_in, tokens_out,
                        created_at, seq, provider_id, cost_usd, skills
                 FROM messages WHERE id = ?1",
                [id],
                map_message,
            )
            .optional()?)
    }

    pub fn append_message(&self, message: NewMessage<'_>) -> Result<Message, MemoryError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let next_seq: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM messages WHERE session_id = ?1",
            [message.session_id],
            |row| row.get(0),
        )?;
        let now = now_ms();
        let id = uuid::Uuid::new_v4().to_string();
        transaction.execute(
            "INSERT INTO messages
                (id, session_id, role, content, reasoning, model, tokens_in, tokens_out, created_at, seq)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, NULL, ?7, ?8)",
            params![
                id,
                message.session_id,
                message.role,
                message.content,
                message.reasoning,
                message.model,
                now,
                next_seq
            ],
        )?;
        transaction.execute(
            "UPDATE sessions SET updated_at = ?2 WHERE id = ?1",
            params![message.session_id, now],
        )?;
        transaction.commit()?;

        Ok(Message {
            id,
            session_id: message.session_id.to_string(),
            role: message.role.to_string(),
            content: message.content.to_string(),
            reasoning: message.reasoning.map(str::to_string),
            model: message.model.map(str::to_string),
            tokens_in: None,
            tokens_out: None,
            provider_id: None,
            cost_usd: None,
            created_at: now,
            seq: next_seq,
            skills: Vec::new(),
        })
    }

    pub fn update_message(
        &self,
        id: &str,
        content: &str,
        reasoning: Option<&str>,
        tokens_in: Option<u32>,
        tokens_out: Option<u32>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE messages SET content = ?2, reasoning = ?3, tokens_in = ?4, tokens_out = ?5
             WHERE id = ?1",
            params![id, content, reasoning, tokens_in, tokens_out],
        )?;
        if updated == 0 {
            return Err(MemoryError::MessageNotFound(id.to_string()));
        }
        Ok(())
    }

    pub fn set_message_provider_cost(
        &self,
        id: &str,
        provider_id: Option<&str>,
        cost_usd: Option<f64>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE messages SET provider_id = ?2, cost_usd = ?3 WHERE id = ?1",
            params![id, provider_id, cost_usd],
        )?;
        Ok(())
    }

    pub fn update_message_content(&self, id: &str, content: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE messages SET content = ?2 WHERE id = ?1",
            params![id, content],
        )?;
        if updated == 0 {
            return Err(MemoryError::MessageNotFound(id.to_string()));
        }
        Ok(())
    }

    /// Supprime les messages dont `seq` est strictement supérieur à `seq`.
    /// Enregistre les compétences injectées dans un message utilisateur.
    pub fn set_message_skills(&self, id: &str, skills: &[MessageSkill]) -> Result<(), MemoryError> {
        let raw = if skills.is_empty() {
            None
        } else {
            Some(
                serde_json::to_string(skills)
                    .map_err(|error| MemoryError::Invalid(format!("compétences : {error}")))?,
            )
        };
        let connection = self.lock()?;
        connection.execute(
            "UPDATE messages SET skills = ?2 WHERE id = ?1",
            params![id, raw],
        )?;
        Ok(())
    }

    pub fn delete_messages_after(&self, session_id: &str, seq: i64) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "DELETE FROM messages WHERE session_id = ?1 AND seq > ?2",
            params![session_id, seq],
        )?;
        Ok(())
    }

    pub fn delete_message(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM messages WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Crée une nouvelle session contenant les messages jusqu'à `message_id` inclus.
    pub fn branch_session(
        &self,
        session_id: &str,
        message_id: &str,
    ) -> Result<Session, MemoryError> {
        let original = self.require_session(session_id)?;
        let target = self
            .get_message(message_id)?
            .ok_or_else(|| MemoryError::MessageNotFound(message_id.to_string()))?;
        if target.session_id != session_id {
            return Err(MemoryError::Invalid(
                "le message n'appartient pas à cette session".into(),
            ));
        }

        let branch = self.create_session(
            &format!("Branche — {}", original.title),
            original.model.as_deref(),
            &original.bot_id,
        )?;

        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        {
            let mut statement = transaction.prepare(
                "SELECT role, content, reasoning, model, tokens_in, tokens_out, created_at, seq, skills
                 FROM messages WHERE session_id = ?1 AND seq <= ?2 ORDER BY seq ASC",
            )?;
            let rows = statement.query_map(params![session_id, target.seq], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<u32>>(4)?,
                    row.get::<_, Option<u32>>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, Option<String>>(8)?,
                ))
            })?;
            for row in rows {
                let (
                    role,
                    content,
                    reasoning,
                    model,
                    tokens_in,
                    tokens_out,
                    created_at,
                    seq,
                    skills,
                ) = row?;
                transaction.execute(
                    "INSERT INTO messages
                        (id, session_id, role, content, reasoning, model, tokens_in, tokens_out, created_at, seq, skills)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        uuid::Uuid::new_v4().to_string(),
                        branch.id,
                        role,
                        content,
                        reasoning,
                        model,
                        tokens_in,
                        tokens_out,
                        created_at,
                        seq,
                        skills
                    ],
                )?;
            }
        }
        transaction.commit()?;

        Ok(branch)
    }
    // ---- Bots -----------------------------------------------------------
}
