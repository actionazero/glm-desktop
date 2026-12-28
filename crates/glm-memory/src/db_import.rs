//! Import de conversations.

use super::*;

impl Db {
    /// Indique si une conversation a déjà été importée (source ou empreinte).
    fn import_exists(
        connection: &Connection,
        conversation: &ImportedConversation,
    ) -> Result<bool, MemoryError> {
        let count: i64 = connection.query_row(
            "SELECT COUNT(*) FROM imported_conversations
             WHERE source = ?1 AND (source_id = ?2 OR fingerprint = ?3)",
            params![
                conversation.source,
                conversation.source_id,
                conversation.fingerprint
            ],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    fn preview_item(conversation: &ImportedConversation, duplicate: bool) -> ImportPreview {
        let excerpt = conversation
            .messages
            .iter()
            .find(|message| message.role == "user")
            .or_else(|| conversation.messages.first())
            .map(|message| {
                let cleaned = message
                    .content
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                cleaned.chars().take(140).collect::<String>()
            })
            .unwrap_or_default();
        ImportPreview {
            title: conversation.title.clone(),
            source: conversation.source.clone(),
            source_id: conversation.source_id.clone(),
            message_count: conversation.messages.len(),
            created_at: conversation.created_at,
            updated_at: conversation.updated_at,
            duplicate,
            excerpt,
        }
    }

    /// Aperçu (avec détection de doublons) sans rien écrire.
    pub fn import_preview(
        &self,
        conversations: &[ImportedConversation],
    ) -> Result<Vec<ImportPreview>, MemoryError> {
        let connection = self.lock()?;
        let mut previews = Vec::with_capacity(conversations.len());
        for conversation in conversations {
            let duplicate = Self::import_exists(&connection, conversation)?;
            previews.push(Self::preview_item(conversation, duplicate));
        }
        Ok(previews)
    }

    /// Importe les conversations inconnues et ignore les doublons.
    pub fn import_conversations(
        &self,
        conversations: &[ImportedConversation],
    ) -> Result<ImportReport, MemoryError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let now = now_ms();
        let mut imported = 0usize;
        let mut skipped = 0usize;
        let mut messages = 0usize;
        let mut sessions = Vec::new();
        let mut items = Vec::with_capacity(conversations.len());
        let mut sources: Vec<String> = Vec::new();

        for conversation in conversations {
            if Self::import_exists(&transaction, conversation)? {
                skipped += 1;
                items.push(Self::preview_item(conversation, true));
                continue;
            }
            let session_id = uuid::Uuid::new_v4().to_string();
            let created_at = if conversation.created_at > 0 {
                conversation.created_at
            } else {
                now
            };
            let updated_at = conversation.updated_at.max(created_at);
            transaction.execute(
                "INSERT INTO sessions (id, title, model, bot_id, created_at, updated_at)
                 VALUES (?1, ?2, NULL, ?3, ?4, ?5)",
                params![
                    session_id,
                    conversation.title.trim(),
                    glm_core::DEFAULT_BOT_ID,
                    created_at,
                    updated_at
                ],
            )?;
            for (index, message) in conversation.messages.iter().enumerate() {
                let message_created_at = message.created_at.unwrap_or(created_at + index as i64);
                transaction.execute(
                    "INSERT INTO messages
                        (id, session_id, role, content, reasoning, model, tokens_in,
                         tokens_out, provider_id, cost_usd, created_at, seq)
                     VALUES (?1, ?2, ?3, ?4, NULL, NULL, NULL, NULL, NULL, NULL, ?5, ?6)",
                    params![
                        uuid::Uuid::new_v4().to_string(),
                        session_id,
                        message.role,
                        message.content.trim(),
                        message_created_at,
                        index as i64 + 1
                    ],
                )?;
            }
            transaction.execute(
                "INSERT INTO imported_conversations
                    (id, source, source_id, session_id, title, message_count,
                     fingerprint, imported_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    conversation.source,
                    conversation.source_id,
                    session_id,
                    conversation.title,
                    conversation.messages.len() as i64,
                    conversation.fingerprint,
                    now
                ],
            )?;
            if !sources.contains(&conversation.source) {
                sources.push(conversation.source.clone());
            }
            imported += 1;
            messages += conversation.messages.len();
            sessions.push(session_id);
            items.push(Self::preview_item(conversation, false));
        }
        transaction.commit()?;

        let source = match sources.as_slice() {
            [] => "none".to_string(),
            [single] => single.clone(),
            _ => "mixed".to_string(),
        };
        Ok(ImportReport {
            imported,
            skipped,
            messages,
            source,
            sessions,
            items,
        })
    }

    /// Nombre de conversations importées, par source.
    pub fn import_counts(&self) -> Result<Vec<(String, i64)>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT source, COUNT(*) FROM imported_conversations GROUP BY source ORDER BY source",
        )?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut counts = Vec::new();
        for row in rows {
            counts.push(row?);
        }
        Ok(counts)
    }

    // ---- Sessions -------------------------------------------------------
}

// ---- Archives complètes (.zip) -----------------------------------------

impl Db {
    /// Indique si une archive de conversation a déjà été importée.
    pub fn archive_exists(&self, source_id: &str, fingerprint: &str) -> Result<bool, MemoryError> {
        let connection = self.lock()?;
        let count: i64 = connection.query_row(
            "SELECT COUNT(*) FROM imported_conversations
             WHERE source = 'glm-archive' AND (source_id = ?1 OR fingerprint = ?2)",
            params![source_id, fingerprint],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    /// Restaure une conversation complète (messages, raisonnement, appels
    /// d'outils) après détection de doublon. Renvoie l'identifiant de la
    /// nouvelle session, ou `None` si l'archive est un doublon ignoré.
    pub fn import_archive(
        &self,
        input: &ArchiveConversationInput,
        allow_duplicate: bool,
    ) -> Result<Option<String>, MemoryError> {
        let mut connection = self.lock()?;
        let duplicate = connection.query_row(
            "SELECT COUNT(*) FROM imported_conversations
             WHERE source = 'glm-archive' AND (source_id = ?1 OR fingerprint = ?2)",
            params![input.source_id, input.fingerprint],
            |row| row.get::<_, i64>(0),
        )? > 0;
        if duplicate && !allow_duplicate {
            return Ok(None);
        }
        let now = now_ms();
        let title = {
            let trimmed = input.title.trim();
            if trimmed.is_empty() {
                "Conversation GLM"
            } else {
                trimmed
            }
        };
        let created_at = if input.created_at > 0 {
            input.created_at
        } else {
            now
        };
        let updated_at = input.updated_at.max(created_at);
        let session_id = uuid::Uuid::new_v4().to_string();
        let source_id = if duplicate {
            format!("{}#{}", input.source_id, &session_id[..8])
        } else {
            input.source_id.clone()
        };
        let bot_id = input
            .bot_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(glm_core::DEFAULT_BOT_ID);
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO sessions (id, title, model, bot_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                session_id,
                title,
                input.model,
                bot_id,
                created_at,
                updated_at
            ],
        )?;
        let mut messages: Vec<ArchiveMessageInput> = input.messages.clone();
        messages.sort_by_key(|message| message.seq);
        for (index, message) in messages.iter().enumerate() {
            let role = match message.role.trim() {
                "user" => "user",
                "system" => "system",
                _ => "assistant",
            };
            let message_id = uuid::Uuid::new_v4().to_string();
            let seq = if message.seq > 0 {
                message.seq
            } else {
                index as i64 + 1
            };
            let created = if message.created_at > 0 {
                message.created_at
            } else {
                created_at + index as i64
            };
            let skills_json = if message.skills.is_empty() {
                None
            } else {
                Some(
                    serde_json::to_string(&message.skills)
                        .map_err(|error| MemoryError::Invalid(error.to_string()))?,
                )
            };
            transaction.execute(
                "INSERT INTO messages
                    (id, session_id, role, content, reasoning, model, tokens_in, tokens_out,
                     provider_id, cost_usd, created_at, seq, skills)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    message_id,
                    session_id,
                    role,
                    message.content,
                    message.reasoning,
                    message.model,
                    message.tokens_in.map(i64::from),
                    message.tokens_out.map(i64::from),
                    message.provider_id,
                    message.cost_usd,
                    created,
                    seq,
                    skills_json
                ],
            )?;
            for call in &message.tool_calls {
                transaction.execute(
                    "INSERT INTO tool_calls
                        (id, message_id, name, arguments, result, status, duration_ms,
                         auto_approved, security, error_class, injection_severity,
                         injection_excerpt, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                    params![
                        uuid::Uuid::new_v4().to_string(),
                        message_id,
                        call.name.chars().take(160).collect::<String>(),
                        call.arguments,
                        call.result,
                        call.status,
                        call.duration_ms.map(|value| value as i64),
                        call.auto_approved as i64,
                        call.security,
                        call.error_class,
                        call.injection_severity
                            .map(|value| i64::from(value.min(100))),
                        call.injection_excerpt,
                        call.created_at.unwrap_or(created)
                    ],
                )?;
            }
        }
        transaction.execute(
            "INSERT INTO imported_conversations
                (id, source, source_id, session_id, title, message_count, fingerprint, imported_at)
             VALUES (?1, 'glm-archive', ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                uuid::Uuid::new_v4().to_string(),
                source_id,
                session_id,
                title,
                input.messages.len() as i64,
                input.fingerprint,
                now
            ],
        )?;
        transaction.commit()?;
        Ok(Some(session_id))
    }
}
