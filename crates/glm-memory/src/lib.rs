//! Persistance locale : sessions et messages dans SQLite (WAL, clés étrangères).
//!
//! Le schéma évolue par migrations versionnées (`PRAGMA user_version`).
//! FTS5 et sqlite-vec arrivent au jalon M2.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: i64 = 1;
pub const DATABASE_FILE: &str = "glm.db";
pub const DEFAULT_SESSION_TITLE: &str = "Nouveau chat";

const MIGRATION_V1: &str = r#"
CREATE TABLE sessions (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    model       TEXT,
    dot_id      TEXT NOT NULL DEFAULT 'glm',
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE messages (
    id          TEXT PRIMARY KEY,
    session_id  TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    role        TEXT NOT NULL,
    content     TEXT NOT NULL,
    reasoning   TEXT,
    model       TEXT,
    tokens_in   INTEGER,
    tokens_out  INTEGER,
    created_at  INTEGER NOT NULL,
    seq         INTEGER NOT NULL
);

CREATE INDEX idx_messages_session ON messages(session_id, seq);
CREATE UNIQUE INDEX idx_messages_session_seq ON messages(session_id, seq);
"#;

#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("base de données : {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("session inconnue : {0}")]
    SessionNotFound(String),
    #[error("message inconnu : {0}")]
    MessageNotFound(String),
    #[error("accès concurrent à la base : {0}")]
    Poisoned(String),
    #[error("entrée invalide : {0}")]
    Invalid(String),
}

/// Session de conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub title: String,
    pub model: Option<String>,
    pub dot_id: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Message persisté.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub session_id: String,
    pub role: String,
    pub content: String,
    pub reasoning: Option<String>,
    pub model: Option<String>,
    pub tokens_in: Option<u32>,
    pub tokens_out: Option<u32>,
    pub created_at: i64,
    pub seq: i64,
}

/// Message à insérer.
#[derive(Debug, Clone)]
pub struct NewMessage<'a> {
    pub session_id: &'a str,
    pub role: &'a str,
    pub content: &'a str,
    pub reasoning: Option<&'a str>,
    pub model: Option<&'a str>,
}

/// Accès à la base SQLite locale.
pub struct Db {
    connection: Mutex<Connection>,
}

impl Db {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, MemoryError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                MemoryError::Invalid(format!("répertoire de données : {error}"))
            })?;
        }
        let connection = Connection::open(path)?;
        Self::prepare(connection)
    }

    pub fn open_in_memory() -> Result<Self, MemoryError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(connection: Connection) -> Result<Self, MemoryError> {
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        let db = Self {
            connection: Mutex::new(connection),
        };
        db.migrate()?;
        Ok(db)
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, MemoryError> {
        self.connection
            .lock()
            .map_err(|error| MemoryError::Poisoned(error.to_string()))
    }

    fn migrate(&self) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 1 {
            connection.execute_batch(MIGRATION_V1)?;
        }
        if version < SCHEMA_VERSION {
            connection.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        Ok(())
    }

    pub fn schema_version(&self) -> Result<i64, MemoryError> {
        let connection = self.lock()?;
        Ok(connection.query_row("PRAGMA user_version", [], |row| row.get(0))?)
    }

    // ---- Sessions -------------------------------------------------------

    pub fn list_sessions(&self) -> Result<Vec<Session>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, title, model, dot_id, created_at, updated_at
             FROM sessions
             ORDER BY updated_at DESC, created_at DESC, rowid DESC",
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
                "SELECT id, title, model, dot_id, created_at, updated_at FROM sessions WHERE id = ?1",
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
        dot_id: &str,
    ) -> Result<Session, MemoryError> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        let session = Session {
            id,
            title: title.trim().to_string(),
            model: model.map(str::to_string),
            dot_id: dot_id.to_string(),
            created_at: now,
            updated_at: now,
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO sessions (id, title, model, dot_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                session.id,
                session.title,
                session.model,
                session.dot_id,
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

    pub fn delete_session(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM sessions WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Messages -------------------------------------------------------

    pub fn list_messages(&self, session_id: &str) -> Result<Vec<Message>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, session_id, role, content, reasoning, model, tokens_in, tokens_out, created_at, seq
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
                "SELECT id, session_id, role, content, reasoning, model, tokens_in, tokens_out, created_at, seq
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
            created_at: now,
            seq: next_seq,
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
            &original.dot_id,
        )?;

        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        {
            let mut statement = transaction.prepare(
                "SELECT role, content, reasoning, model, tokens_in, tokens_out, created_at, seq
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
                ))
            })?;
            for row in rows {
                let (role, content, reasoning, model, tokens_in, tokens_out, created_at, seq) =
                    row?;
                transaction.execute(
                    "INSERT INTO messages
                        (id, session_id, role, content, reasoning, model, tokens_in, tokens_out, created_at, seq)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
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
                        seq
                    ],
                )?;
            }
        }
        transaction.commit()?;

        Ok(branch)
    }
}

fn map_session(row: &rusqlite::Row<'_>) -> rusqlite::Result<Session> {
    Ok(Session {
        id: row.get(0)?,
        title: row.get(1)?,
        model: row.get(2)?,
        dot_id: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn map_message(row: &rusqlite::Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        id: row.get(0)?,
        session_id: row.get(1)?,
        role: row.get(2)?,
        content: row.get(3)?,
        reasoning: row.get(4)?,
        model: row.get(5)?,
        tokens_in: row.get(6)?,
        tokens_out: row.get(7)?,
        created_at: row.get(8)?,
        seq: row.get(9)?,
    })
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Db {
        Db::open_in_memory().expect("base mémoire")
    }

    #[test]
    fn migrates_to_current_version() {
        let db = db();
        assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
    }

    #[test]
    fn creates_and_lists_sessions() {
        let db = db();
        let session = db
            .create_session(DEFAULT_SESSION_TITLE, None, "glm")
            .expect("création");
        let sessions = db.list_sessions().expect("liste");
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, session.id);
        assert_eq!(sessions[0].title, DEFAULT_SESSION_TITLE);
    }

    #[test]
    fn renames_and_deletes_session() {
        let db = db();
        let session = db.create_session("titre", None, "glm").expect("création");
        db.rename_session(&session.id, "nouveau titre")
            .expect("renommage");
        assert_eq!(
            db.require_session(&session.id).expect("session").title,
            "nouveau titre"
        );
        db.delete_session(&session.id).expect("suppression");
        assert!(db.list_sessions().expect("liste").is_empty());
    }

    #[test]
    fn appends_messages_in_order_and_cascades() {
        let db = db();
        let session = db.create_session("chat", None, "glm").expect("création");
        let first = db
            .append_message(NewMessage {
                session_id: &session.id,
                role: "user",
                content: "bonjour",
                reasoning: None,
                model: None,
            })
            .expect("message 1");
        let second = db
            .append_message(NewMessage {
                session_id: &session.id,
                role: "assistant",
                content: "salut",
                reasoning: Some("pensée"),
                model: Some("qwen"),
            })
            .expect("message 2");

        assert_eq!(first.seq, 1);
        assert_eq!(second.seq, 2);
        assert_eq!(db.list_messages(&session.id).expect("liste").len(), 2);

        db.delete_session(&session.id).expect("suppression");
        assert!(db.list_messages(&session.id).expect("liste").is_empty());
    }

    #[test]
    fn updates_message_and_truncates_after() {
        let db = db();
        let session = db.create_session("chat", None, "glm").expect("création");
        for (role, content) in [("user", "un"), ("assistant", "deux"), ("user", "trois")] {
            db.append_message(NewMessage {
                session_id: &session.id,
                role,
                content,
                reasoning: None,
                model: None,
            })
            .expect("message");
        }
        let messages = db.list_messages(&session.id).expect("liste");
        db.update_message(
            &messages[1].id,
            "deux bis",
            Some("raison"),
            Some(1),
            Some(2),
        )
        .expect("mise à jour");
        db.delete_messages_after(&session.id, messages[1].seq)
            .expect("troncature");

        let remaining = db.list_messages(&session.id).expect("liste");
        assert_eq!(remaining.len(), 2);
        assert_eq!(remaining[1].content, "deux bis");
        assert_eq!(remaining[1].reasoning.as_deref(), Some("raison"));
    }

    #[test]
    fn branches_session_up_to_message() {
        let db = db();
        let session = db
            .create_session("original", None, "glm")
            .expect("création");
        for content in ["un", "deux", "trois"] {
            db.append_message(NewMessage {
                session_id: &session.id,
                role: "user",
                content,
                reasoning: None,
                model: None,
            })
            .expect("message");
        }
        let messages = db.list_messages(&session.id).expect("liste");
        let branch = db
            .branch_session(&session.id, &messages[1].id)
            .expect("branche");

        assert!(branch.title.starts_with("Branche — "));
        let copied = db.list_messages(&branch.id).expect("liste branche");
        assert_eq!(copied.len(), 2);
        assert_eq!(copied[1].content, "deux");
        assert_eq!(db.list_messages(&session.id).expect("original").len(), 3);
    }

    #[test]
    fn persists_across_reopen() {
        let directory = tempfile::tempdir().expect("répertoire temporaire");
        let path = directory.path().join(DATABASE_FILE);
        {
            let db = Db::open(&path).expect("ouverture");
            let session = db
                .create_session("persistante", None, "glm")
                .expect("création");
            db.append_message(NewMessage {
                session_id: &session.id,
                role: "user",
                content: "toujours là",
                reasoning: None,
                model: None,
            })
            .expect("message");
        }
        let db = Db::open(&path).expect("réouverture");
        let sessions = db.list_sessions().expect("liste");
        assert_eq!(sessions.len(), 1);
        assert_eq!(
            db.list_messages(&sessions[0].id).expect("messages")[0].content,
            "toujours là"
        );
    }

    #[test]
    fn rejects_unknown_session() {
        let db = db();
        assert!(matches!(
            db.require_session("absente"),
            Err(MemoryError::SessionNotFound(_))
        ));
    }
}
