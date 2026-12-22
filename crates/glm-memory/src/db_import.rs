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
