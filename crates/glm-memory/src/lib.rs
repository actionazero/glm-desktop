//! Persistance locale : sessions et messages dans SQLite (WAL, clés étrangères).
//!
//! Le schéma évolue par migrations versionnées (`PRAGMA user_version`).
//! FTS5 et sqlite-vec arrivent au jalon M2.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

mod rag;
pub use rag::{
    blob_to_vector, chunk_document, cosine_similarity, local_embedding, normalize_terms,
    reciprocal_rank_fusion, vector_to_blob, TextChunk, CHUNK_OVERLAP_CHARS, CHUNK_TARGET_CHARS,
    LOCAL_EMBEDDING_DIM, LOCAL_EMBEDDING_MODEL, RRF_K,
};

pub const SCHEMA_VERSION: i64 = 16;
pub const DATABASE_FILE: &str = "glm.db";
/// Longueur maximale d'un souvenir utilisateur (extrait ou manuel).
pub const USER_MEMORY_MAX_CHARS: usize = 300;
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

const MIGRATION_V2: &str = r#"
CREATE TABLE bots (
    id             TEXT PRIMARY KEY,
    name           TEXT NOT NULL,
    persona        TEXT NOT NULL,
    avatar_seed    TEXT NOT NULL,
    avatar_palette TEXT,
    model          TEXT,
    tools          TEXT NOT NULL DEFAULT '[]',
    skills         TEXT NOT NULL DEFAULT '[]',
    memory_scope   TEXT NOT NULL DEFAULT 'session',
    is_preset      INTEGER NOT NULL DEFAULT 0,
    created_at     INTEGER NOT NULL,
    updated_at     INTEGER NOT NULL
);

ALTER TABLE sessions RENAME COLUMN dot_id TO bot_id;
CREATE INDEX IF NOT EXISTS idx_sessions_bot ON sessions(bot_id);

CREATE VIRTUAL TABLE messages_fts USING fts5(
    content,
    content='messages',
    content_rowid='rowid',
    tokenize="unicode61 remove_diacritics 2"
);

CREATE TRIGGER messages_fts_ai AFTER INSERT ON messages BEGIN
    INSERT INTO messages_fts(rowid, content) VALUES (new.rowid, new.content);
END;

CREATE TRIGGER messages_fts_ad AFTER DELETE ON messages BEGIN
    INSERT INTO messages_fts(messages_fts, rowid, content)
    VALUES ('delete', old.rowid, old.content);
END;

CREATE TRIGGER messages_fts_au AFTER UPDATE OF content ON messages BEGIN
    INSERT INTO messages_fts(messages_fts, rowid, content)
    VALUES ('delete', old.rowid, old.content);
    INSERT INTO messages_fts(rowid, content) VALUES (new.rowid, new.content);
END;

INSERT INTO messages_fts(rowid, content) SELECT rowid, content FROM messages;

CREATE TABLE memories (
    id         TEXT PRIMARY KEY,
    content    TEXT NOT NULL,
    scope      TEXT NOT NULL DEFAULT 'global',
    bot_id     TEXT,
    session_id TEXT,
    created_at INTEGER NOT NULL
);

CREATE VIRTUAL TABLE memories_fts USING fts5(
    content,
    content='memories',
    content_rowid='rowid',
    tokenize="unicode61 remove_diacritics 2"
);

CREATE TRIGGER memories_fts_ai AFTER INSERT ON memories BEGIN
    INSERT INTO memories_fts(rowid, content) VALUES (new.rowid, new.content);
END;

CREATE TRIGGER memories_fts_ad AFTER DELETE ON memories BEGIN
    INSERT INTO memories_fts(memories_fts, rowid, content)
    VALUES ('delete', old.rowid, old.content);
END;

CREATE TRIGGER memories_fts_au AFTER UPDATE OF content ON memories BEGIN
    INSERT INTO memories_fts(memories_fts, rowid, content)
    VALUES ('delete', old.rowid, old.content);
    INSERT INTO memories_fts(rowid, content) VALUES (new.rowid, new.content);
END;
"#;

const MIGRATION_V3: &str = r#"
CREATE TABLE mcp_servers (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    command    TEXT NOT NULL,
    args       TEXT NOT NULL DEFAULT '[]',
    env        TEXT NOT NULL DEFAULT '{}',
    transport  TEXT NOT NULL DEFAULT 'stdio',
    enabled    INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL
);

CREATE TABLE attachments (
    id         TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    path       TEXT NOT NULL,
    kind       TEXT NOT NULL,
    size       INTEGER NOT NULL,
    chars      INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX idx_attachments_session ON attachments(session_id);

CREATE TABLE attachment_chunks (
    id            TEXT PRIMARY KEY,
    attachment_id TEXT NOT NULL REFERENCES attachments(id) ON DELETE CASCADE,
    seq           INTEGER NOT NULL,
    content       TEXT NOT NULL
);
CREATE INDEX idx_chunks_attachment ON attachment_chunks(attachment_id, seq);

CREATE VIRTUAL TABLE attachment_chunks_fts USING fts5(
    content,
    content='attachment_chunks',
    content_rowid='rowid',
    tokenize="unicode61 remove_diacritics 2"
);

CREATE TRIGGER attachment_chunks_ai AFTER INSERT ON attachment_chunks BEGIN
    INSERT INTO attachment_chunks_fts(rowid, content) VALUES (new.rowid, new.content);
END;

CREATE TRIGGER attachment_chunks_ad AFTER DELETE ON attachment_chunks BEGIN
    INSERT INTO attachment_chunks_fts(attachment_chunks_fts, rowid, content)
    VALUES ('delete', old.rowid, old.content);
END;

CREATE TRIGGER attachment_chunks_au AFTER UPDATE OF content ON attachment_chunks BEGIN
    INSERT INTO attachment_chunks_fts(attachment_chunks_fts, rowid, content)
    VALUES ('delete', old.rowid, old.content);
    INSERT INTO attachment_chunks_fts(rowid, content) VALUES (new.rowid, new.content);
END;
"#;

const MIGRATION_V4: &str = r#"
CREATE TABLE agent_runs (
    id            TEXT PRIMARY KEY,
    repo          TEXT NOT NULL,
    agent         TEXT NOT NULL,
    task          TEXT NOT NULL,
    worktree      TEXT NOT NULL,
    branch        TEXT NOT NULL,
    status        TEXT NOT NULL,
    exit_code     INTEGER,
    output        TEXT NOT NULL DEFAULT '',
    diff          TEXT NOT NULL DEFAULT '',
    files_changed INTEGER NOT NULL DEFAULT 0,
    insertions    INTEGER NOT NULL DEFAULT 0,
    deletions     INTEGER NOT NULL DEFAULT 0,
    created_at    INTEGER NOT NULL,
    updated_at    INTEGER NOT NULL
);
"#;

const MIGRATION_V5: &str = r#"
CREATE TABLE providers (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    protocol   TEXT NOT NULL,
    base_url   TEXT NOT NULL,
    enabled    INTEGER NOT NULL DEFAULT 1,
    is_builtin INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

INSERT OR IGNORE INTO providers
    (id, name, protocol, base_url, enabled, is_builtin, created_at, updated_at)
VALUES ('ollama-local', 'Ollama (local)', 'ollama', 'http://127.0.0.1:11434', 1, 1, 0, 0);

CREATE TABLE settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE model_pins (
    provider_id TEXT NOT NULL,
    model       TEXT NOT NULL,
    created_at  INTEGER NOT NULL,
    PRIMARY KEY (provider_id, model)
);

ALTER TABLE messages ADD COLUMN provider_id TEXT;
ALTER TABLE messages ADD COLUMN cost_usd REAL;
CREATE INDEX IF NOT EXISTS idx_messages_created ON messages(created_at);
"#;

const MIGRATION_V6: &str = r#"
CREATE TABLE tool_calls (
    id          TEXT PRIMARY KEY,
    message_id  TEXT NOT NULL,
    name        TEXT NOT NULL,
    arguments   TEXT NOT NULL,
    result      TEXT NOT NULL DEFAULT '',
    status      TEXT NOT NULL,
    duration_ms INTEGER,
    created_at  INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_tool_calls_message ON tool_calls(message_id);
"#;

const MIGRATION_V7: &str = r#"
CREATE TABLE user_memories (
    id           TEXT PRIMARY KEY,
    content      TEXT NOT NULL,
    normalized   TEXT NOT NULL DEFAULT '',
    category     TEXT NOT NULL DEFAULT 'fact',
    importance   INTEGER NOT NULL DEFAULT 3,
    pinned       INTEGER NOT NULL DEFAULT 0,
    source       TEXT NOT NULL DEFAULT 'manual',
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL,
    last_used_at INTEGER
);
CREATE INDEX idx_user_memories_score
    ON user_memories(pinned DESC, importance DESC, updated_at DESC);
CREATE INDEX idx_user_memories_normalized ON user_memories(normalized);
"#;

const MIGRATION_V8: &str = r#"
ALTER TABLE agent_runs ADD COLUMN mode TEXT NOT NULL DEFAULT 'worktree';
"#;

const MIGRATION_V9: &str = r#"
ALTER TABLE messages ADD COLUMN skills TEXT;
"#;

const MIGRATION_V10: &str = r#"
CREATE TABLE connections (
    id           TEXT PRIMARY KEY,
    enabled      INTEGER NOT NULL DEFAULT 1,
    send_allowed INTEGER NOT NULL DEFAULT 0,
    config       TEXT NOT NULL DEFAULT '{}',
    state        TEXT NOT NULL DEFAULT 'needs-auth',
    message      TEXT,
    last_sync    INTEGER,
    last_test    INTEGER,
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL
);

CREATE TABLE connection_logs (
    id            TEXT PRIMARY KEY,
    connection_id TEXT NOT NULL,
    level         TEXT NOT NULL,
    message       TEXT NOT NULL,
    created_at    INTEGER NOT NULL
);
CREATE INDEX idx_connection_logs ON connection_logs(connection_id, created_at DESC);

CREATE TABLE connection_events (
    id            TEXT PRIMARY KEY,
    connection_id TEXT NOT NULL,
    kind          TEXT NOT NULL,
    title         TEXT NOT NULL,
    body          TEXT NOT NULL DEFAULT '',
    created_at    INTEGER NOT NULL
);
CREATE INDEX idx_connection_events ON connection_events(created_at DESC);
"#;

const MIGRATION_V11: &str = r#"
CREATE TABLE tool_approvals (
    tool_name    TEXT PRIMARY KEY,
    scope        TEXT NOT NULL CHECK (scope IN ('persistent', 'session')),
    created_at   INTEGER NOT NULL,
    times_used   INTEGER NOT NULL DEFAULT 0,
    last_used_at INTEGER
);

CREATE TABLE tool_approval_blacklist (
    tool_name   TEXT PRIMARY KEY,
    blacklisted INTEGER NOT NULL,
    created_at  INTEGER NOT NULL
);

ALTER TABLE tool_calls ADD COLUMN auto_approved INTEGER NOT NULL DEFAULT 0;
"#;

const MIGRATION_V13: &str = r#"
ALTER TABLE tool_calls ADD COLUMN security TEXT;
"#;

const MIGRATION_V14: &str = r#"
CREATE TABLE agent_checkpoints (
    id          TEXT PRIMARY KEY,
    session_id  TEXT NOT NULL,
    message_id  TEXT NOT NULL,
    repo        TEXT NOT NULL,
    commit_sha  TEXT NOT NULL,
    created_at  INTEGER NOT NULL,
    rolled_back INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX idx_agent_checkpoints_session ON agent_checkpoints(session_id, created_at DESC);
"#;

/// v15 — bibliothèque de documents, extraits, vecteurs et cache d'embeddings.
///
/// Le stockage vectoriel reste en SQLite (BLOB `f32`) : sqlite-vec n'est pas
/// requis. Tous les objets sont créés avec `IF NOT EXISTS` pour rester
/// idempotents si la migration est rejouée après une interruption.
const MIGRATION_V15: &str = r#"
CREATE TABLE IF NOT EXISTS documents (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    path        TEXT NOT NULL UNIQUE,
    kind        TEXT NOT NULL,
    size        INTEGER NOT NULL,
    chars       INTEGER NOT NULL DEFAULT 0,
    pages       INTEGER,
    title       TEXT,
    status      TEXT NOT NULL DEFAULT 'pending',
    error       TEXT,
    chunk_count INTEGER NOT NULL DEFAULT 0,
    embed_model TEXT,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    indexed_at  INTEGER
);
CREATE INDEX IF NOT EXISTS idx_documents_status ON documents(status);
CREATE INDEX IF NOT EXISTS idx_documents_updated ON documents(updated_at DESC);

CREATE TABLE IF NOT EXISTS document_chunks (
    id          TEXT PRIMARY KEY,
    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    seq         INTEGER NOT NULL,
    content     TEXT NOT NULL,
    section     TEXT,
    page        INTEGER,
    chars       INTEGER NOT NULL,
    content_hash TEXT NOT NULL,
    embedding   BLOB,
    embed_model TEXT,
    created_at  INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_document_chunks_document
    ON document_chunks(document_id, seq);
CREATE INDEX IF NOT EXISTS idx_document_chunks_hash
    ON document_chunks(content_hash);

CREATE VIRTUAL TABLE IF NOT EXISTS document_chunks_fts USING fts5(
    content,
    content='document_chunks',
    content_rowid='rowid',
    tokenize="unicode61 remove_diacritics 2"
);

CREATE TRIGGER IF NOT EXISTS document_chunks_fts_ai AFTER INSERT ON document_chunks BEGIN
    INSERT INTO document_chunks_fts(rowid, content) VALUES (new.rowid, new.content);
END;

CREATE TRIGGER IF NOT EXISTS document_chunks_fts_ad AFTER DELETE ON document_chunks BEGIN
    INSERT INTO document_chunks_fts(document_chunks_fts, rowid, content)
    VALUES ('delete', old.rowid, old.content);
END;

CREATE TRIGGER IF NOT EXISTS document_chunks_fts_au AFTER UPDATE OF content ON document_chunks BEGIN
    INSERT INTO document_chunks_fts(document_chunks_fts, rowid, content)
    VALUES ('delete', old.rowid, old.content);
    INSERT INTO document_chunks_fts(rowid, content) VALUES (new.rowid, new.content);
END;

-- Cache d'embeddings : la clé (hash du texte, modèle) évite de recalculer un
-- extrait identique lors d'une réindexation. Aucun secret n'est stocké ici.
CREATE TABLE IF NOT EXISTS embedding_cache (
    content_hash TEXT NOT NULL,
    model        TEXT NOT NULL,
    dim          INTEGER NOT NULL,
    vector       BLOB NOT NULL,
    created_at   INTEGER NOT NULL,
    PRIMARY KEY (content_hash, model)
);
"#;

/// v16 — galerie d'images générées : métadonnées seulement, le PNG reste sur
/// disque dans `~/.local/share/glm-desktop/images/`. Aucun secret en base.
const MIGRATION_V16: &str = r#"
CREATE TABLE IF NOT EXISTS images (
    id         TEXT PRIMARY KEY,
    path       TEXT NOT NULL UNIQUE,
    prompt     TEXT NOT NULL DEFAULT '',
    provider   TEXT NOT NULL DEFAULT '',
    model      TEXT NOT NULL DEFAULT '',
    width      INTEGER NOT NULL DEFAULT 0,
    height     INTEGER NOT NULL DEFAULT 0,
    bytes      INTEGER NOT NULL DEFAULT 0,
    favorite   INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_images_created ON images(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_images_provider ON images(provider);
"#;

const MIGRATION_V12: &str = r#"
CREATE TABLE custom_agents (
    id                TEXT PRIMARY KEY,
    name              TEXT NOT NULL,
    avatar_seed       TEXT NOT NULL,
    detection_command TEXT NOT NULL,
    command_template  TEXT NOT NULL,
    output_format     TEXT NOT NULL DEFAULT 'plain',
    env               TEXT NOT NULL DEFAULT '{}',
    doc_url           TEXT NOT NULL DEFAULT '',
    created_at        INTEGER NOT NULL,
    updated_at        INTEGER NOT NULL
);
"#;

#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("base de données : {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("session inconnue : {0}")]
    SessionNotFound(String),
    #[error("message inconnu : {0}")]
    MessageNotFound(String),
    #[error("bot inconnu : {0}")]
    BotNotFound(String),
    #[error("mémoire inconnue : {0}")]
    MemoryNotFound(String),
    #[error("provider inconnu : {0}")]
    ProviderNotFound(String),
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
    pub bot_id: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Compétence injectée dans un message (instantané au moment de l'envoi).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageSkill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub content: String,
    pub score: f64,
}

/// Message persisté.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    pub provider_id: Option<String>,
    pub cost_usd: Option<f64>,
    pub created_at: i64,
    pub seq: i64,
    #[serde(default)]
    pub skills: Vec<MessageSkill>,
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

/// Bot compagnon (Dot) : persona, avatar déterministe et permissions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bot {
    pub id: String,
    pub name: String,
    pub persona: String,
    pub avatar_seed: String,
    pub avatar_palette: Option<String>,
    pub model: Option<String>,
    pub tools: Vec<String>,
    pub skills: Vec<String>,
    pub memory_scope: String,
    pub is_preset: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Fait mémorisé par l'utilisateur (mémoire sémantique).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryItem {
    pub id: String,
    pub content: String,
    pub scope: String,
    pub bot_id: Option<String>,
    pub session_id: Option<String>,
    pub created_at: i64,
}

/// Mémoire persistante de l'utilisateur (conversations), distincte des Dots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserMemory {
    pub id: String,
    pub content: String,
    pub category: String,
    pub importance: i64,
    pub pinned: bool,
    pub source: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_used_at: Option<i64>,
}

/// État non secret d'un connecteur applicatif.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionRecord {
    pub id: String,
    pub enabled: bool,
    pub send_allowed: bool,
    pub config: String,
    pub state: String,
    pub message: Option<String>,
    pub last_sync: Option<i64>,
    pub last_test: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionLog {
    pub id: String,
    pub connection_id: String,
    pub level: String,
    pub message: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionEvent {
    pub id: String,
    pub connection_id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub created_at: i64,
}

/// Serveur MCP configuré (stdio).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServer {
    pub id: String,
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: std::collections::BTreeMap<String, String>,
    pub transport: String,
    pub enabled: bool,
    pub created_at: i64,
}

/// Pièce jointe ingérée (texte extrait + découpage RAG).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub session_id: String,
    pub name: String,
    pub path: String,
    pub kind: String,
    pub size: u64,
    pub chars: u64,
    pub created_at: i64,
}

/// Extrait de pièce jointe trouvé par recherche plein texte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChunkHit {
    pub attachment_id: String,
    pub name: String,
    pub content: String,
}

/// Point de restauration Git créé avant une modification de l'agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCheckpoint {
    pub id: String,
    pub session_id: String,
    pub message_id: String,
    pub repo: String,
    pub commit_sha: String,
    pub created_at: i64,
    pub rolled_back: bool,
}

/// Profil d'agent personnalisé (CLI quelconque).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomAgent {
    pub id: String,
    pub name: String,
    pub avatar_seed: String,
    pub detection_command: String,
    pub command_template: String,
    pub output_format: String,
    pub env: String,
    pub doc_url: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Exécution d'un agent de code sur un worktree isolé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRun {
    pub id: String,
    pub repo: String,
    pub agent: String,
    pub task: String,
    pub worktree: String,
    pub branch: String,
    pub mode: String,
    pub status: String,
    pub exit_code: Option<i32>,
    pub output: String,
    pub diff: String,
    pub files_changed: u32,
    pub insertions: u32,
    pub deletions: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Provider configuré (local ou cloud). La clé vit dans Secret Service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub base_url: String,
    pub enabled: bool,
    pub is_builtin: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Appel d'outil exécuté pendant une génération.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallRecord {
    pub id: String,
    pub message_id: String,
    pub name: String,
    pub arguments: String,
    pub result: String,
    pub status: String,
    pub duration_ms: Option<u64>,
    pub auto_approved: bool,
    pub security: Option<String>,
    pub created_at: i64,
}

/// Approbation persistante « Toujours autoriser » d'un outil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolApprovalRecord {
    pub tool_name: String,
    pub scope: String,
    pub created_at: i64,
    pub times_used: i64,
    pub last_used_at: Option<i64>,
}

/// Document de la bibliothèque RAG (fichier indexé).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: String,
    pub name: String,
    pub path: String,
    pub kind: String,
    pub size: u64,
    pub chars: u64,
    pub pages: Option<u32>,
    pub title: Option<String>,
    pub status: String,
    pub error: Option<String>,
    pub chunk_count: u64,
    pub embed_model: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub indexed_at: Option<i64>,
}

/// Extrait prêt à être inséré (vecteur déjà calculé ou absent).
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentChunkDraft {
    pub content: String,
    pub section: Option<String>,
    pub page: Option<u32>,
    pub chars: u64,
    pub content_hash: String,
    pub embedding: Option<Vec<f32>>,
    pub embed_model: Option<String>,
}

/// Ligne brute de la recherche plein texte sur les extraits.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentChunkRow {
    pub chunk_id: String,
    pub document_id: String,
    pub name: String,
    pub path: String,
    pub seq: i64,
    pub content: String,
    pub section: Option<String>,
    pub page: Option<u32>,
    pub bm25: f32,
}

/// Extrait vectorisé chargé pour le calcul du cosinus en Rust.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentVectorRow {
    pub chunk_id: String,
    pub document_id: String,
    pub name: String,
    pub path: String,
    pub seq: i64,
    pub content: String,
    pub section: Option<String>,
    pub page: Option<u32>,
    pub embedding: Vec<f32>,
    pub embed_model: String,
}

/// Résultat de recherche hybride avec sa source de citation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentHit {
    pub chunk_id: String,
    pub document_id: String,
    pub name: String,
    pub path: String,
    pub seq: i64,
    pub content: String,
    pub section: Option<String>,
    pub page: Option<u32>,
    pub score: f32,
    pub cosine: Option<f32>,
    /// `hybride`, `plein-texte` ou `vecteur`.
    pub origin: String,
}

/// Statistiques du corpus, comparées au quota configuré.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentStats {
    pub documents: u64,
    pub chunks: u64,
    pub embedded_chunks: u64,
    pub corpus_bytes: u64,
    pub quota_bytes: u64,
    pub database_bytes: u64,
}

/// Image de la galerie locale (le PNG reste sur disque, la base ne garde que
/// les métadonnées utiles au filtrage et à l'affichage).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryImage {
    pub id: String,
    pub path: String,
    pub prompt: String,
    pub provider: String,
    pub model: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub favorite: bool,
    pub created_at: i64,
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
        db.seed_presets()?;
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
        if version < 2 {
            connection.execute_batch(MIGRATION_V2)?;
        }
        if version < 3 {
            connection.execute_batch(MIGRATION_V3)?;
        }
        if version < 4 {
            connection.execute_batch(MIGRATION_V4)?;
        }
        if version < 5 {
            connection.execute_batch(MIGRATION_V5)?;
        }
        if version < 6 {
            connection.execute_batch(MIGRATION_V6)?;
        }
        if version < 7 {
            connection.execute_batch(MIGRATION_V7)?;
        }
        if version < 8 {
            connection.execute_batch(MIGRATION_V8)?;
        }
        if version < 9 {
            connection.execute_batch(MIGRATION_V9)?;
        }
        if version < 10 {
            connection.execute_batch(MIGRATION_V10)?;
        }
        if version < 11 {
            connection.execute_batch(MIGRATION_V11)?;
        }
        if version < 12 {
            connection.execute_batch(MIGRATION_V12)?;
        }
        if version < 13 {
            connection.execute_batch(MIGRATION_V13)?;
        }
        if version < 14 {
            connection.execute_batch(MIGRATION_V14)?;
        }
        if version < 15 {
            connection.execute_batch(MIGRATION_V15)?;
        }
        if version < 16 {
            connection.execute_batch(MIGRATION_V16)?;
        }
        connection.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        Ok(())
    }

    /// Installe les bots prédéfinis manquants (idempotent).
    fn seed_presets(&self) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let now = now_ms();
        for preset in glm_core::PRESET_BOTS {
            connection.execute(
                "INSERT OR IGNORE INTO bots
                    (id, name, persona, avatar_seed, avatar_palette, model, tools, skills,
                     memory_scope, is_preset, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, NULL, NULL, '[]', '[]', 'session', 1, ?5, ?5)",
                params![
                    preset.id,
                    preset.name,
                    preset.persona,
                    preset.avatar_seed,
                    now
                ],
            )?;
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
            "SELECT id, title, model, bot_id, created_at, updated_at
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
                "SELECT id, title, model, bot_id, created_at, updated_at FROM sessions WHERE id = ?1",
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

    pub fn list_bots(&self) -> Result<Vec<Bot>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, persona, avatar_seed, avatar_palette, model, tools, skills,
                    memory_scope, is_preset, created_at, updated_at
             FROM bots ORDER BY is_preset DESC, created_at ASC, name ASC",
        )?;
        let rows = statement.query_map([], map_bot)?;
        let mut bots = Vec::new();
        for row in rows {
            bots.push(row?);
        }
        Ok(bots)
    }

    pub fn get_bot(&self, id: &str) -> Result<Option<Bot>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, persona, avatar_seed, avatar_palette, model, tools, skills,
                        memory_scope, is_preset, created_at, updated_at
                 FROM bots WHERE id = ?1",
                [id],
                map_bot,
            )
            .optional()?)
    }

    pub fn require_bot(&self, id: &str) -> Result<Bot, MemoryError> {
        self.get_bot(id)?
            .ok_or_else(|| MemoryError::BotNotFound(id.to_string()))
    }

    pub fn create_bot(
        &self,
        name: &str,
        persona: &str,
        avatar_seed: &str,
        model: Option<&str>,
    ) -> Result<Bot, MemoryError> {
        let name = name.trim();
        let persona = persona.trim();
        if name.is_empty() {
            return Err(MemoryError::Invalid("nom de bot vide".into()));
        }
        if persona.is_empty() {
            return Err(MemoryError::Invalid("persona vide".into()));
        }
        let now = now_ms();
        let bot = Bot {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            persona: persona.to_string(),
            avatar_seed: avatar_seed.trim().to_string(),
            avatar_palette: None,
            model: model.map(str::to_string),
            tools: Vec::new(),
            skills: Vec::new(),
            memory_scope: "session".into(),
            is_preset: false,
            created_at: now,
            updated_at: now,
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO bots
                (id, name, persona, avatar_seed, avatar_palette, model, tools, skills,
                 memory_scope, is_preset, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, ?10, ?10)",
            params![
                bot.id,
                bot.name,
                bot.persona,
                bot.avatar_seed,
                bot.avatar_palette,
                bot.model,
                serde_json::to_string(&bot.tools).unwrap_or_else(|_| "[]".into()),
                serde_json::to_string(&bot.skills).unwrap_or_else(|_| "[]".into()),
                bot.memory_scope,
                now
            ],
        )?;
        Ok(bot)
    }

    pub fn update_bot(
        &self,
        id: &str,
        name: &str,
        persona: &str,
        avatar_seed: &str,
        model: Option<&str>,
    ) -> Result<Bot, MemoryError> {
        let name = name.trim();
        let persona = persona.trim();
        if name.is_empty() {
            return Err(MemoryError::Invalid("nom de bot vide".into()));
        }
        if persona.is_empty() {
            return Err(MemoryError::Invalid("persona vide".into()));
        }
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE bots SET name = ?2, persona = ?3, avatar_seed = ?4, model = ?5, updated_at = ?6
             WHERE id = ?1",
            params![id, name, persona, avatar_seed.trim(), model, now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::BotNotFound(id.to_string()));
        }
        drop(connection);
        self.require_bot(id)
    }

    pub fn delete_bot(&self, id: &str) -> Result<(), MemoryError> {
        let bot = self.require_bot(id)?;
        if bot.is_preset {
            return Err(MemoryError::Invalid(
                "un bot prédéfini ne peut pas être supprimé".into(),
            ));
        }
        let connection = self.lock()?;
        connection.execute(
            "UPDATE sessions SET bot_id = ?2 WHERE bot_id = ?1",
            params![id, glm_core::DEFAULT_BOT_ID],
        )?;
        connection.execute("DELETE FROM bots WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn set_session_bot(&self, session_id: &str, bot_id: &str) -> Result<Session, MemoryError> {
        self.require_bot(bot_id)?;
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE sessions SET bot_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![session_id, bot_id, now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::SessionNotFound(session_id.to_string()));
        }
        drop(connection);
        self.require_session(session_id)
    }

    // ---- Mémoire --------------------------------------------------------

    pub fn add_memory(
        &self,
        content: &str,
        scope: &str,
        bot_id: Option<&str>,
        session_id: Option<&str>,
    ) -> Result<MemoryItem, MemoryError> {
        let content = content.trim();
        if content.is_empty() {
            return Err(MemoryError::Invalid("mémoire vide".into()));
        }
        let item = MemoryItem {
            id: uuid::Uuid::new_v4().to_string(),
            content: content.to_string(),
            scope: scope.to_string(),
            bot_id: bot_id.map(str::to_string),
            session_id: session_id.map(str::to_string),
            created_at: now_ms(),
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO memories (id, content, scope, bot_id, session_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                item.id,
                item.content,
                item.scope,
                item.bot_id,
                item.session_id,
                item.created_at
            ],
        )?;
        Ok(item)
    }

    pub fn list_memories(&self, limit: u32) -> Result<Vec<MemoryItem>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, content, scope, bot_id, session_id, created_at
             FROM memories ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], map_memory)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn delete_memory(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let deleted = connection.execute("DELETE FROM memories WHERE id = ?1", [id])?;
        if deleted == 0 {
            return Err(MemoryError::MemoryNotFound(id.to_string()));
        }
        Ok(())
    }

    /// Recherche les mémoires pertinentes (globales + celles du bot).
    pub fn search_memories(
        &self,
        query: &str,
        bot_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<MemoryItem>, MemoryError> {
        let Some(fts) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT m.id, m.content, m.scope, m.bot_id, m.session_id, m.created_at
             FROM memories_fts f JOIN memories m ON m.rowid = f.rowid
             WHERE memories_fts MATCH ?1
               AND (m.scope = 'global' OR m.bot_id = ?2)
             ORDER BY bm25(memories_fts) LIMIT ?3",
        )?;
        let rows = statement.query_map(params![fts, bot_id.unwrap_or(""), limit], map_memory)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    // ---- Mémoire persistante utilisateur ---------------------------------

    /// Liste les souvenirs de l'utilisateur (pinned d'abord, puis importance
    /// et récence), avec recherche insensible aux accents.
    pub fn user_memory_list(&self, search: Option<&str>) -> Result<Vec<UserMemory>, MemoryError> {
        let connection = self.lock()?;
        let needle = search.map(normalize_user_memory).unwrap_or_default();
        let mut statement = connection.prepare(
            "SELECT id, content, category, importance, pinned, source,
                    created_at, updated_at, last_used_at
             FROM user_memories
             WHERE (?1 = '' OR normalized LIKE '%' || ?1 || '%')
             ORDER BY pinned DESC, importance DESC, updated_at DESC",
        )?;
        let rows = statement.query_map([needle], map_user_memory)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Ajoute ou fusionne un souvenir. Les doublons exacts (contenu normalisé)
    /// et quasi identiques (Jaccard ≥ 0,8) sont fusionnés au lieu d'être
    /// dupliqués. Retourne l'entrée finale.
    pub fn user_memory_upsert(
        &self,
        content: &str,
        category: &str,
        importance: i64,
        source: &str,
    ) -> Result<UserMemory, MemoryError> {
        let content = content.trim();
        if content.is_empty() {
            return Err(MemoryError::Invalid("mémoire vide".into()));
        }
        if content.chars().count() > USER_MEMORY_MAX_CHARS {
            return Err(MemoryError::Invalid(format!(
                "mémoire trop longue (max {USER_MEMORY_MAX_CHARS} caractères)"
            )));
        }
        let category = normalize_category(category);
        let importance = importance.clamp(1, 5);
        let source = if source == "auto" { "auto" } else { "manual" };
        let normalized = normalize_user_memory(content);
        let now = now_ms();

        let connection = self.lock()?;
        let existing = connection
            .query_row(
                "SELECT id, content, category, importance, pinned, source,
                        created_at, updated_at, last_used_at
                 FROM user_memories WHERE normalized = ?1 LIMIT 1",
                [&normalized],
                map_user_memory,
            )
            .optional()?;

        let candidate = match existing {
            Some(item) => Some(item),
            None => {
                let mut statement = connection.prepare(
                    "SELECT id, content, category, importance, pinned, source,
                            created_at, updated_at, last_used_at
                     FROM user_memories",
                )?;
                let rows = statement.query_map([], map_user_memory)?;
                let mut best: Option<(f64, UserMemory)> = None;
                for row in rows {
                    let item = row?;
                    let score =
                        memory_similarity(&normalized, &normalize_user_memory(&item.content));
                    if score >= 0.8
                        && best
                            .as_ref()
                            .map(|(value, _)| score > *value)
                            .unwrap_or(true)
                    {
                        best = Some((score, item));
                    }
                }
                best.map(|(_, item)| item)
            }
        };

        if let Some(item) = candidate {
            let keep_longer = content.chars().count() > item.content.chars().count();
            let merged_content = if keep_longer {
                content.to_string()
            } else {
                item.content.clone()
            };
            let merged_category = if item.category == "fact" {
                category
            } else {
                item.category.clone()
            };
            connection.execute(
                "UPDATE user_memories
                 SET content = ?2, normalized = ?3, category = ?4, importance = ?5,
                     updated_at = ?6
                 WHERE id = ?1",
                params![
                    item.id,
                    merged_content,
                    normalize_user_memory(&merged_content),
                    merged_category,
                    item.importance.max(importance),
                    now
                ],
            )?;
            return connection
                .query_row(
                    "SELECT id, content, category, importance, pinned, source,
                            created_at, updated_at, last_used_at
                     FROM user_memories WHERE id = ?1",
                    [&item.id],
                    map_user_memory,
                )
                .map_err(Into::into);
        }

        let item = UserMemory {
            id: uuid::Uuid::new_v4().to_string(),
            content: content.to_string(),
            category,
            importance,
            pinned: false,
            source: source.to_string(),
            created_at: now,
            updated_at: now,
            last_used_at: None,
        };
        connection.execute(
            "INSERT INTO user_memories
                (id, content, normalized, category, importance, pinned, source,
                 created_at, updated_at, last_used_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?7, NULL)",
            params![
                item.id,
                item.content,
                normalized,
                item.category,
                item.importance,
                item.source,
                now
            ],
        )?;
        Ok(item)
    }

    pub fn user_memory_delete(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let deleted = connection.execute("DELETE FROM user_memories WHERE id = ?1", [id])?;
        if deleted == 0 {
            return Err(MemoryError::MemoryNotFound(id.to_string()));
        }
        Ok(())
    }

    pub fn user_memory_toggle_pin(&self, id: &str) -> Result<bool, MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE user_memories SET pinned = 1 - pinned, updated_at = ?2 WHERE id = ?1",
            params![id, now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::MemoryNotFound(id.to_string()));
        }
        let pinned: i64 = connection.query_row(
            "SELECT pinned FROM user_memories WHERE id = ?1",
            [id],
            |row| row.get(0),
        )?;
        Ok(pinned != 0)
    }

    pub fn user_memory_clear(&self) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        Ok(connection.execute("DELETE FROM user_memories", [])?)
    }

    /// Mémoires à injecter (pinned puis importance/récence), sous un budget
    /// approximatif en caractères (~4 caractères par token).
    pub fn user_memories_for_prompt(
        &self,
        max_chars: usize,
    ) -> Result<Vec<UserMemory>, MemoryError> {
        let items = self.user_memory_list(None)?;
        let mut selected = Vec::new();
        let mut used = 0usize;
        for item in items {
            let length = item.content.chars().count() + 3;
            if !selected.is_empty() && used + length > max_chars {
                break;
            }
            used += length;
            selected.push(item);
        }
        Ok(selected)
    }

    pub fn touch_user_memories(&self, ids: &[String]) -> Result<(), MemoryError> {
        if ids.is_empty() {
            return Ok(());
        }
        let now = now_ms();
        let connection = self.lock()?;
        for id in ids {
            connection.execute(
                "UPDATE user_memories SET last_used_at = ?2 WHERE id = ?1",
                params![id, now],
            )?;
        }
        Ok(())
    }

    /// Recherche plein texte dans l'historique des messages.
    pub fn search_messages(&self, query: &str, limit: u32) -> Result<Vec<Message>, MemoryError> {
        let Some(fts) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT m.id, m.session_id, m.role, m.content, m.reasoning, m.model,
                    m.tokens_in, m.tokens_out, m.created_at, m.seq, m.provider_id, m.cost_usd,
                    m.skills
             FROM messages_fts f JOIN messages m ON m.rowid = f.rowid
             WHERE messages_fts MATCH ?1
             ORDER BY bm25(messages_fts) LIMIT ?2",
        )?;
        let rows = statement.query_map(params![fts, limit], map_message)?;
        let mut messages = Vec::new();
        for row in rows {
            messages.push(row?);
        }
        Ok(messages)
    }

    /// Variante hybride de `search_messages` : les candidats BM25 sont
    /// reréordonnés par cosinus d'un embedding local déterministe, puis fusion
    /// RRF. Aucun embedding de message n'est persisté et l'API existante reste
    /// inchangée.
    pub fn search_messages_hybrid(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<Message>, MemoryError> {
        let candidates = self.search_messages(query, limit.saturating_mul(4).max(limit))?;
        if candidates.is_empty() {
            return Ok(Vec::new());
        }
        let query_vector = local_embedding(query);
        let mut scored: Vec<(String, f32)> = candidates
            .iter()
            .map(|message| {
                (
                    message.id.clone(),
                    cosine_similarity(&query_vector, &local_embedding(&message.content)),
                )
            })
            .collect();
        scored.sort_by(|left, right| {
            right
                .1
                .partial_cmp(&left.1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let fts_order: Vec<String> = candidates
            .iter()
            .map(|message| message.id.clone())
            .collect();
        let vector_order: Vec<String> = scored.into_iter().map(|(id, _)| id).collect();
        let fused = reciprocal_rank_fusion(&[fts_order, vector_order], limit as usize);
        let by_id: std::collections::HashMap<String, Message> = candidates
            .into_iter()
            .map(|message| (message.id.clone(), message))
            .collect();
        Ok(fused
            .into_iter()
            .filter_map(|(id, _)| by_id.get(&id).cloned())
            .collect())
    }
    // ---- Serveurs MCP ---------------------------------------------------

    pub fn list_mcp_servers(&self) -> Result<Vec<McpServer>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, command, args, env, transport, enabled, created_at
             FROM mcp_servers ORDER BY created_at ASC, name ASC",
        )?;
        let rows = statement.query_map([], map_mcp_server)?;
        let mut servers = Vec::new();
        for row in rows {
            servers.push(row?);
        }
        Ok(servers)
    }

    pub fn get_mcp_server(&self, id: &str) -> Result<Option<McpServer>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, command, args, env, transport, enabled, created_at
                 FROM mcp_servers WHERE id = ?1",
                [id],
                map_mcp_server,
            )
            .optional()?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_mcp_server(
        &self,
        id: Option<&str>,
        name: &str,
        command: &str,
        args: &[String],
        env: &std::collections::BTreeMap<String, String>,
        transport: &str,
        enabled: bool,
    ) -> Result<McpServer, MemoryError> {
        let name = name.trim();
        let command = command.trim();
        if name.is_empty() {
            return Err(MemoryError::Invalid("nom de serveur vide".into()));
        }
        if command.is_empty() {
            return Err(MemoryError::Invalid("commande vide".into()));
        }
        let id = id
            .map(str::to_string)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO mcp_servers (id, name, command, args, env, transport, enabled, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                command = excluded.command,
                args = excluded.args,
                env = excluded.env,
                transport = excluded.transport,
                enabled = excluded.enabled",
            params![
                id,
                name,
                command,
                serde_json::to_string(args).unwrap_or_else(|_| "[]".into()),
                serde_json::to_string(env).unwrap_or_else(|_| "{}".into()),
                transport,
                if enabled { 1 } else { 0 },
                now
            ],
        )?;
        drop(connection);
        self.get_mcp_server(&id)?
            .ok_or_else(|| MemoryError::Invalid("serveur introuvable".into()))
    }

    pub fn delete_mcp_server(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM mcp_servers WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Insère les deux serveurs par défaut s'ils n'existent pas.
    pub fn seed_mcp_defaults(&self, executable: &str, home: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let now = now_ms();
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('glm-builtin', 'GLM (intégré)', ?1, ?2, '{}', 'stdio', 1, ?3)",
            params![
                executable,
                serde_json::to_string(&["--mcp"]).unwrap_or_else(|_| "[]".into()),
                now
            ],
        )?;
        let args = serde_json::to_string(&["-y", "@modelcontextprotocol/server-filesystem", home])
            .unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('filesystem', 'Filesystem', 'npx', ?1, '{}', 'stdio', 1, ?2)",
            params![args, now],
        )?;
        let browser_args = serde_json::to_string(&["-y", "@playwright/mcp@latest"])
            .unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('playwright', 'Playwright (navigateur)', 'npx', ?1, '{}', 'stdio', 1, ?2)",
            params![browser_args, now],
        )?;
        Ok(())
    }

    // ---- Pièces jointes -------------------------------------------------

    pub fn add_attachment(
        &self,
        session_id: &str,
        name: &str,
        path: &str,
        kind: &str,
        size: u64,
        text: &str,
    ) -> Result<Attachment, MemoryError> {
        self.require_session(session_id)?;
        let attachment = Attachment {
            id: uuid::Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            name: name.to_string(),
            path: path.to_string(),
            kind: kind.to_string(),
            size,
            chars: text.chars().count() as u64,
            created_at: now_ms(),
        };
        let chunks = chunk_text(text);
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO attachments (id, session_id, name, path, kind, size, chars, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                attachment.id,
                attachment.session_id,
                attachment.name,
                attachment.path,
                attachment.kind,
                attachment.size as i64,
                attachment.chars as i64,
                attachment.created_at
            ],
        )?;
        for (seq, chunk) in chunks.iter().enumerate() {
            transaction.execute(
                "INSERT INTO attachment_chunks (id, attachment_id, seq, content)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    attachment.id,
                    seq as i64,
                    chunk
                ],
            )?;
        }
        transaction.commit()?;
        Ok(attachment)
    }

    pub fn list_attachments(&self, session_id: &str) -> Result<Vec<Attachment>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, session_id, name, path, kind, size, chars, created_at
             FROM attachments WHERE session_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = statement.query_map([session_id], map_attachment)?;
        let mut attachments = Vec::new();
        for row in rows {
            attachments.push(row?);
        }
        Ok(attachments)
    }

    pub fn delete_attachment(&self, id: &str) -> Result<(), MemoryError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM attachment_chunks WHERE attachment_id = ?1",
            [id],
        )?;
        transaction.execute("DELETE FROM attachments WHERE id = ?1", [id])?;
        transaction.commit()?;
        Ok(())
    }

    /// Texte complet d'une pièce jointe (concaténation des extraits).
    pub fn attachment_text(&self, id: &str) -> Result<String, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT content FROM attachment_chunks WHERE attachment_id = ?1 ORDER BY seq ASC",
        )?;
        let rows = statement.query_map([id], |row| row.get::<_, String>(0))?;
        let mut parts = Vec::new();
        for row in rows {
            parts.push(row?);
        }
        Ok(parts.join("\n"))
    }

    /// Recherche les extraits pertinents d'une session (RAG avec citation).
    pub fn search_attachment_chunks(
        &self,
        query: &str,
        session_id: &str,
        limit: u32,
    ) -> Result<Vec<ChunkHit>, MemoryError> {
        let Some(fts) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT a.id, a.name, c.content
             FROM attachment_chunks_fts f
             JOIN attachment_chunks c ON c.rowid = f.rowid
             JOIN attachments a ON a.id = c.attachment_id
             WHERE attachment_chunks_fts MATCH ?1 AND a.session_id = ?2
             ORDER BY bm25(attachment_chunks_fts) LIMIT ?3",
        )?;
        let rows = statement.query_map(params![fts, session_id, limit], |row| {
            Ok(ChunkHit {
                attachment_id: row.get(0)?,
                name: row.get(1)?,
                content: row.get(2)?,
            })
        })?;
        let mut hits = Vec::new();
        for row in rows {
            hits.push(row?);
        }
        Ok(hits)
    }

    // ---- Documents RAG ---------------------------------------------------

    pub fn list_documents(&self) -> Result<Vec<Document>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, path, kind, size, chars, pages, title, status, error,
                    chunk_count, embed_model, created_at, updated_at, indexed_at
             FROM documents ORDER BY updated_at DESC, name ASC",
        )?;
        let rows = statement.query_map([], map_document)?;
        let mut documents = Vec::new();
        for row in rows {
            documents.push(row?);
        }
        Ok(documents)
    }

    pub fn get_document(&self, id: &str) -> Result<Option<Document>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, path, kind, size, chars, pages, title, status, error,
                        chunk_count, embed_model, created_at, updated_at, indexed_at
                 FROM documents WHERE id = ?1",
                [id],
                map_document,
            )
            .optional()?)
    }

    pub fn document_by_path(&self, path: &str) -> Result<Option<Document>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, path, kind, size, chars, pages, title, status, error,
                        chunk_count, embed_model, created_at, updated_at, indexed_at
                 FROM documents WHERE path = ?1",
                [path],
                map_document,
            )
            .optional()?)
    }

    /// Crée ou met à jour la fiche d'un document et efface ses anciens
    /// extraits (la réindexation repart d'un état propre).
    #[allow(clippy::too_many_arguments)]
    pub fn upsert_document(
        &self,
        path: &str,
        name: &str,
        kind: &str,
        size: u64,
        chars: u64,
        pages: Option<u32>,
        title: Option<&str>,
    ) -> Result<Document, MemoryError> {
        let now = now_ms();
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let existing: Option<(String, i64)> = transaction
            .query_row(
                "SELECT id, created_at FROM documents WHERE path = ?1",
                [path],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let (id, created_at) = match existing {
            Some((id, created_at)) => (id, created_at),
            None => (uuid::Uuid::new_v4().to_string(), now),
        };
        transaction.execute(
            "INSERT INTO documents
                (id, name, path, kind, size, chars, pages, title, status, error,
                 chunk_count, embed_model, created_at, updated_at, indexed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'indexing', NULL, 0, NULL, ?9, ?10, NULL)
             ON CONFLICT(path) DO UPDATE SET
                name = excluded.name,
                kind = excluded.kind,
                size = excluded.size,
                chars = excluded.chars,
                pages = excluded.pages,
                title = excluded.title,
                status = 'indexing',
                error = NULL,
                chunk_count = 0,
                embed_model = NULL,
                updated_at = excluded.updated_at,
                indexed_at = NULL",
            params![
                id,
                name,
                path,
                kind,
                size as i64,
                chars as i64,
                pages.map(|value| value as i64),
                title,
                created_at,
                now
            ],
        )?;
        transaction.execute("DELETE FROM document_chunks WHERE document_id = ?1", [&id])?;
        transaction.commit()?;
        Ok(Document {
            id,
            name: name.to_string(),
            path: path.to_string(),
            kind: kind.to_string(),
            size,
            chars,
            pages,
            title: title.map(str::to_string),
            status: "indexing".to_string(),
            error: None,
            chunk_count: 0,
            embed_model: None,
            created_at,
            updated_at: now,
            indexed_at: None,
        })
    }

    /// Remplace tous les extraits d'un document et le marque prêt.
    pub fn replace_document_chunks(
        &self,
        document_id: &str,
        drafts: &[DocumentChunkDraft],
        embed_model: Option<&str>,
    ) -> Result<(), MemoryError> {
        let now = now_ms();
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM document_chunks WHERE document_id = ?1",
            [document_id],
        )?;
        for (seq, draft) in drafts.iter().enumerate() {
            let blob = draft.embedding.as_deref().map(vector_to_blob);
            transaction.execute(
                "INSERT INTO document_chunks
                    (id, document_id, seq, content, section, page, chars,
                     content_hash, embedding, embed_model, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    document_id,
                    seq as i64,
                    draft.content,
                    draft.section,
                    draft.page.map(|value| value as i64),
                    draft.chars as i64,
                    draft.content_hash,
                    blob,
                    draft.embed_model,
                    now
                ],
            )?;
        }
        transaction.execute(
            "UPDATE documents SET status = 'ready', error = NULL, chunk_count = ?2,
                    embed_model = ?3, indexed_at = ?4, updated_at = ?4
             WHERE id = ?1",
            params![document_id, drafts.len() as i64, embed_model, now],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn fail_document(&self, document_id: &str, message: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let now = now_ms();
        connection.execute(
            "UPDATE documents SET status = 'failed', error = ?2, updated_at = ?3,
                    indexed_at = NULL WHERE id = ?1",
            params![document_id, message, now],
        )?;
        Ok(())
    }

    pub fn delete_document(&self, document_id: &str) -> Result<(), MemoryError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM document_chunks WHERE document_id = ?1",
            [document_id],
        )?;
        transaction.execute("DELETE FROM documents WHERE id = ?1", [document_id])?;
        transaction.commit()?;
        Ok(())
    }

    /// Recherche plein texte (BM25) dans les extraits, tous documents confondus.
    pub fn search_document_chunks_fts(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<DocumentChunkRow>, MemoryError> {
        let Some(fts) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT c.id, d.id, d.name, d.path, c.seq, c.content, c.section, c.page,
                    bm25(document_chunks_fts)
             FROM document_chunks_fts f
             JOIN document_chunks c ON c.rowid = f.rowid
             JOIN documents d ON d.id = c.document_id
             WHERE document_chunks_fts MATCH ?1
             ORDER BY bm25(document_chunks_fts) LIMIT ?2",
        )?;
        let rows = statement.query_map(params![fts, limit], |row| {
            Ok(DocumentChunkRow {
                chunk_id: row.get(0)?,
                document_id: row.get(1)?,
                name: row.get(2)?,
                path: row.get(3)?,
                seq: row.get(4)?,
                content: row.get(5)?,
                section: row.get(6)?,
                page: row.get::<_, Option<i64>>(7)?.map(|value| value as u32),
                bm25: row.get::<_, f64>(8)? as f32,
            })
        })?;
        let mut hits = Vec::new();
        for row in rows {
            hits.push(row?);
        }
        Ok(hits)
    }

    /// Charge les extraits vectorisés (éventuellement filtrés par modèle).
    pub fn document_chunk_vectors(
        &self,
        model: Option<&str>,
    ) -> Result<Vec<DocumentVectorRow>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT c.id, d.id, d.name, d.path, c.seq, c.content, c.section, c.page,
                    c.embedding, c.embed_model
             FROM document_chunks c
             JOIN documents d ON d.id = c.document_id
             WHERE c.embedding IS NOT NULL
               AND (?1 IS NULL OR c.embed_model = ?1)
             ORDER BY c.document_id, c.seq",
        )?;
        let rows = statement.query_map([model], |row| {
            let blob: Vec<u8> = row.get(8)?;
            Ok(DocumentVectorRow {
                chunk_id: row.get(0)?,
                document_id: row.get(1)?,
                name: row.get(2)?,
                path: row.get(3)?,
                seq: row.get(4)?,
                content: row.get(5)?,
                section: row.get(6)?,
                page: row.get::<_, Option<i64>>(7)?.map(|value| value as u32),
                embedding: blob_to_vector(&blob),
                embed_model: row.get(9)?,
            })
        })?;
        let mut vectors = Vec::new();
        for row in rows {
            vectors.push(row?);
        }
        Ok(vectors)
    }

    /// Lit un vecteur du cache d'embeddings.
    pub fn embedding_cache_get(
        &self,
        content_hash: &str,
        model: &str,
    ) -> Result<Option<Vec<f32>>, MemoryError> {
        let connection = self.lock()?;
        let blob: Option<Vec<u8>> = connection
            .query_row(
                "SELECT vector FROM embedding_cache WHERE content_hash = ?1 AND model = ?2",
                params![content_hash, model],
                |row| row.get(0),
            )
            .optional()?;
        Ok(blob.map(|bytes| blob_to_vector(&bytes)))
    }

    /// Écrit un vecteur dans le cache (idempotent).
    pub fn embedding_cache_put(
        &self,
        content_hash: &str,
        model: &str,
        vector: &[f32],
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO embedding_cache (content_hash, model, dim, vector, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(content_hash, model) DO UPDATE SET
                dim = excluded.dim, vector = excluded.vector, created_at = excluded.created_at",
            params![
                content_hash,
                model,
                vector.len() as i64,
                vector_to_blob(vector),
                now_ms()
            ],
        )?;
        Ok(())
    }

    pub fn document_stats(&self, quota_bytes: u64) -> Result<DocumentStats, MemoryError> {
        let connection = self.lock()?;
        let documents: i64 =
            connection.query_row("SELECT COUNT(*) FROM documents", [], |row| row.get(0))?;
        let chunks: i64 =
            connection.query_row("SELECT COUNT(*) FROM document_chunks", [], |row| row.get(0))?;
        let embedded: i64 = connection.query_row(
            "SELECT COUNT(*) FROM document_chunks WHERE embedding IS NOT NULL",
            [],
            |row| row.get(0),
        )?;
        let corpus_bytes: i64 =
            connection.query_row("SELECT COALESCE(SUM(size), 0) FROM documents", [], |row| {
                row.get(0)
            })?;
        Ok(DocumentStats {
            documents: documents as u64,
            chunks: chunks as u64,
            embedded_chunks: embedded as u64,
            corpus_bytes: corpus_bytes as u64,
            quota_bytes,
            database_bytes: 0,
        })
    }

    // ---- Galerie d'images ----------------------------------------------

    /// Enregistre une image générée (métadonnées seulement, pas de secret).
    #[allow(clippy::too_many_arguments)]
    pub fn insert_image(
        &self,
        path: &str,
        prompt: &str,
        provider: &str,
        model: &str,
        width: u32,
        height: u32,
        bytes: u64,
    ) -> Result<GalleryImage, MemoryError> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO images
                (id, path, prompt, provider, model, width, height, bytes, favorite, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9)
             ON CONFLICT(path) DO UPDATE SET
                prompt = excluded.prompt,
                provider = excluded.provider,
                model = excluded.model,
                width = excluded.width,
                height = excluded.height,
                bytes = excluded.bytes",
            params![
                id,
                path,
                prompt,
                provider,
                model,
                width as i64,
                height as i64,
                bytes as i64,
                now
            ],
        )?;
        connection
            .query_row(
                &format!("SELECT {IMAGE_COLUMNS} FROM images WHERE path = ?1"),
                [path],
                map_image,
            )
            .map_err(Into::into)
    }

    pub fn list_images(&self, provider: Option<&str>) -> Result<Vec<GalleryImage>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {IMAGE_COLUMNS} FROM images
             WHERE (?1 IS NULL OR provider = ?1)
             ORDER BY favorite DESC, created_at DESC, rowid DESC"
        ))?;
        let rows = statement.query_map([provider], map_image)?;
        let mut images = Vec::new();
        for row in rows {
            images.push(row?);
        }
        Ok(images)
    }

    pub fn get_image(&self, id: &str) -> Result<Option<GalleryImage>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                &format!("SELECT {IMAGE_COLUMNS} FROM images WHERE id = ?1"),
                [id],
                map_image,
            )
            .optional()?)
    }

    pub fn image_by_path(&self, path: &str) -> Result<Option<GalleryImage>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                &format!("SELECT {IMAGE_COLUMNS} FROM images WHERE path = ?1"),
                [path],
                map_image,
            )
            .optional()?)
    }

    pub fn delete_image(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM images WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn set_image_favorite(&self, id: &str, favorite: bool) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE images SET favorite = ?2 WHERE id = ?1",
            params![id, favorite as i64],
        )?;
        Ok(())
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
                "SELECT id, enabled, send_allowed, config, state, message,
                        last_sync, last_test, created_at, updated_at
                 FROM connections WHERE id = ?1",
                [id],
                map_connection,
            )
            .map_err(Into::into)
    }

    pub fn list_connections(&self) -> Result<Vec<ConnectionRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, enabled, send_allowed, config, state, message,
                    last_sync, last_test, created_at, updated_at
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
                "SELECT id, enabled, send_allowed, config, state, message,
                        last_sync, last_test, created_at, updated_at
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
        let connection = self.lock()?;
        connection.execute(
            "UPDATE connections SET last_sync = ?2, updated_at = ?2 WHERE id = ?1",
            params![id, now_ms()],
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

    pub fn add_connection_log(
        &self,
        connection_id: &str,
        level: &str,
        message: &str,
    ) -> Result<(), MemoryError> {
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO connection_logs (id, connection_id, level, message, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                uuid::Uuid::new_v4().to_string(),
                connection_id,
                level,
                message,
                now
            ],
        )?;
        connection.execute(
            "DELETE FROM connection_logs WHERE connection_id = ?1 AND id NOT IN (
                SELECT id FROM connection_logs WHERE connection_id = ?1
                ORDER BY created_at DESC LIMIT 50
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
            "SELECT id, connection_id, level, message, created_at
             FROM connection_logs WHERE connection_id = ?1
             ORDER BY created_at DESC LIMIT ?2",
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
             FROM connection_events ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], map_connection_event)?;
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
        Ok(())
    }

    // ---- Exécutions d'agents --------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn create_agent_run(
        &self,
        repo: &str,
        agent: &str,
        task: &str,
        worktree: &str,
        branch: &str,
        mode: &str,
    ) -> Result<AgentRun, MemoryError> {
        let now = now_ms();
        let run = AgentRun {
            id: uuid::Uuid::new_v4().to_string(),
            repo: repo.to_string(),
            agent: agent.to_string(),
            task: task.to_string(),
            worktree: worktree.to_string(),
            branch: branch.to_string(),
            mode: mode.to_string(),
            status: "queued".into(),
            exit_code: None,
            output: String::new(),
            diff: String::new(),
            files_changed: 0,
            insertions: 0,
            deletions: 0,
            created_at: now,
            updated_at: now,
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO agent_runs
                (id, repo, agent, task, worktree, branch, mode, status, exit_code, output, diff,
                 files_changed, insertions, deletions, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'queued', NULL, '', '', 0, 0, 0, ?8, ?8)",
            params![
                run.id,
                run.repo,
                run.agent,
                run.task,
                run.worktree,
                run.branch,
                run.mode,
                now
            ],
        )?;
        Ok(run)
    }

    pub fn list_agent_runs(&self) -> Result<Vec<AgentRun>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, repo, agent, task, worktree, branch, mode, status, exit_code, output, diff,
                    files_changed, insertions, deletions, created_at, updated_at
             FROM agent_runs ORDER BY created_at DESC",
        )?;
        let rows = statement.query_map([], map_agent_run)?;
        let mut runs = Vec::new();
        for row in rows {
            runs.push(row?);
        }
        Ok(runs)
    }

    pub fn get_agent_run(&self, id: &str) -> Result<Option<AgentRun>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, repo, agent, task, worktree, branch, mode, status, exit_code, output, diff,
                        files_changed, insertions, deletions, created_at, updated_at
                 FROM agent_runs WHERE id = ?1",
                [id],
                map_agent_run,
            )
            .optional()?)
    }

    pub fn set_agent_run_worktree(
        &self,
        id: &str,
        worktree: &str,
        branch: &str,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_runs SET worktree = ?2, branch = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, worktree, branch, now_ms()],
        )?;
        Ok(())
    }

    pub fn set_agent_run_status(&self, id: &str, status: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_runs SET status = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, status, now_ms()],
        )?;
        Ok(())
    }

    pub fn update_agent_run_output(&self, id: &str, output: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_runs SET output = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, output, now_ms()],
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn finish_agent_run(
        &self,
        id: &str,
        status: &str,
        exit_code: Option<i32>,
        output: &str,
        diff: &str,
        files_changed: u32,
        insertions: u32,
        deletions: u32,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_runs
             SET status = ?2, exit_code = ?3, output = ?4, diff = ?5,
                 files_changed = ?6, insertions = ?7, deletions = ?8, updated_at = ?9
             WHERE id = ?1",
            params![
                id,
                status,
                exit_code,
                output,
                diff,
                files_changed as i64,
                insertions as i64,
                deletions as i64,
                now_ms()
            ],
        )?;
        Ok(())
    }

    pub fn delete_agent_run(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM agent_runs WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Agents personnalisés -------------------------------------------

    pub fn list_custom_agents(&self) -> Result<Vec<CustomAgent>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, avatar_seed, detection_command, command_template,
                    output_format, env, doc_url, created_at, updated_at
             FROM custom_agents ORDER BY created_at ASC",
        )?;
        let rows = statement.query_map([], map_custom_agent)?;
        let mut agents = Vec::new();
        for row in rows {
            agents.push(row?);
        }
        Ok(agents)
    }

    pub fn get_custom_agent(&self, id: &str) -> Result<Option<CustomAgent>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, avatar_seed, detection_command, command_template,
                        output_format, env, doc_url, created_at, updated_at
                 FROM custom_agents WHERE id = ?1",
                [id],
                map_custom_agent,
            )
            .optional()?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_custom_agent(
        &self,
        id: Option<&str>,
        name: &str,
        avatar_seed: &str,
        detection_command: &str,
        command_template: &str,
        output_format: &str,
        env: &str,
        doc_url: &str,
    ) -> Result<CustomAgent, MemoryError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(MemoryError::Invalid("Nom d'agent vide.".into()));
        }
        if command_template.trim().is_empty() {
            return Err(MemoryError::Invalid(
                "Template d'appel headless vide.".into(),
            ));
        }
        let now = now_ms();
        let connection = self.lock()?;
        let existing = match id {
            Some(id) => connection
                .query_row(
                    "SELECT created_at FROM custom_agents WHERE id = ?1",
                    [id],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?,
            None => None,
        };
        let id = id
            .map(str::to_string)
            .unwrap_or_else(|| format!("custom-{}", uuid::Uuid::new_v4()));
        let created_at = existing.unwrap_or(now);
        connection.execute(
            "INSERT INTO custom_agents
                (id, name, avatar_seed, detection_command, command_template,
                 output_format, env, doc_url, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                avatar_seed = excluded.avatar_seed,
                detection_command = excluded.detection_command,
                command_template = excluded.command_template,
                output_format = excluded.output_format,
                env = excluded.env,
                doc_url = excluded.doc_url,
                updated_at = excluded.updated_at",
            params![
                id,
                name,
                avatar_seed,
                detection_command,
                command_template,
                output_format,
                env,
                doc_url,
                created_at,
                now
            ],
        )?;
        drop(connection);
        self.get_custom_agent(&id)?
            .ok_or_else(|| MemoryError::Invalid("agent personnalisé introuvable".into()))
    }

    pub fn delete_custom_agent(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM custom_agents WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Checkpoints Git -------------------------------------------------

    pub fn create_agent_checkpoint(
        &self,
        session_id: &str,
        message_id: &str,
        repo: &str,
        commit_sha: &str,
    ) -> Result<AgentCheckpoint, MemoryError> {
        let checkpoint = AgentCheckpoint {
            id: uuid::Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            message_id: message_id.to_string(),
            repo: repo.to_string(),
            commit_sha: commit_sha.to_string(),
            created_at: now_ms(),
            rolled_back: false,
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO agent_checkpoints
                (id, session_id, message_id, repo, commit_sha, created_at, rolled_back)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
            params![
                checkpoint.id,
                checkpoint.session_id,
                checkpoint.message_id,
                checkpoint.repo,
                checkpoint.commit_sha,
                checkpoint.created_at
            ],
        )?;
        Ok(checkpoint)
    }

    pub fn latest_agent_checkpoint(
        &self,
        session_id: &str,
    ) -> Result<Option<AgentCheckpoint>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, session_id, message_id, repo, commit_sha, created_at, rolled_back
                 FROM agent_checkpoints
                 WHERE session_id = ?1 ORDER BY created_at DESC LIMIT 1",
                [session_id],
                map_agent_checkpoint,
            )
            .optional()?)
    }

    pub fn checkpoint_for_message(
        &self,
        message_id: &str,
        repo: &str,
    ) -> Result<Option<AgentCheckpoint>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, session_id, message_id, repo, commit_sha, created_at, rolled_back
                 FROM agent_checkpoints
                 WHERE message_id = ?1 AND repo = ?2 ORDER BY created_at DESC LIMIT 1",
                params![message_id, repo],
                map_agent_checkpoint,
            )
            .optional()?)
    }

    pub fn mark_checkpoint_rolled_back(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_checkpoints SET rolled_back = 1 WHERE id = ?1",
            [id],
        )?;
        Ok(())
    }

    // ---- Providers ------------------------------------------------------

    pub fn list_providers(&self) -> Result<Vec<Provider>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, protocol, base_url, enabled, is_builtin, created_at, updated_at
             FROM providers ORDER BY is_builtin DESC, created_at ASC, name ASC",
        )?;
        let rows = statement.query_map([], map_provider)?;
        let mut providers = Vec::new();
        for row in rows {
            providers.push(row?);
        }
        Ok(providers)
    }

    pub fn get_provider(&self, id: &str) -> Result<Option<Provider>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, protocol, base_url, enabled, is_builtin, created_at, updated_at
                 FROM providers WHERE id = ?1",
                [id],
                map_provider,
            )
            .optional()?)
    }

    pub fn require_provider(&self, id: &str) -> Result<Provider, MemoryError> {
        self.get_provider(id)?
            .ok_or_else(|| MemoryError::ProviderNotFound(id.to_string()))
    }

    pub fn save_provider(
        &self,
        id: Option<&str>,
        name: &str,
        protocol: &str,
        base_url: &str,
        enabled: bool,
    ) -> Result<Provider, MemoryError> {
        let name = name.trim();
        let base_url = base_url.trim();
        if name.is_empty() || base_url.is_empty() {
            return Err(MemoryError::Invalid("nom ou URL vide".into()));
        }
        let id = id
            .map(str::to_string)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO providers (id, name, protocol, base_url, enabled, is_builtin, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?6)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                protocol = excluded.protocol,
                base_url = excluded.base_url,
                enabled = excluded.enabled,
                updated_at = excluded.updated_at",
            params![id, name, protocol, base_url, if enabled { 1 } else { 0 }, now],
        )?;
        drop(connection);
        self.require_provider(&id)
    }

    pub fn delete_provider(&self, id: &str) -> Result<(), MemoryError> {
        let provider = self.require_provider(id)?;
        if provider.is_builtin {
            return Err(MemoryError::Invalid(
                "le provider local intégré ne peut pas être supprimé".into(),
            ));
        }
        let connection = self.lock()?;
        connection.execute("DELETE FROM providers WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Réglages -------------------------------------------------------

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, now_ms()],
        )?;
        Ok(())
    }

    pub fn all_settings(&self) -> Result<std::collections::BTreeMap<String, String>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare("SELECT key, value FROM settings")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut settings = std::collections::BTreeMap::new();
        for row in rows {
            let (key, value) = row?;
            settings.insert(key, value);
        }
        Ok(settings)
    }

    pub fn toggle_model_pin(&self, provider_id: &str, model: &str) -> Result<bool, MemoryError> {
        let connection = self.lock()?;
        let deleted = connection.execute(
            "DELETE FROM model_pins WHERE provider_id = ?1 AND model = ?2",
            params![provider_id, model],
        )?;
        if deleted > 0 {
            return Ok(false);
        }
        connection.execute(
            "INSERT INTO model_pins (provider_id, model, created_at) VALUES (?1, ?2, ?3)",
            params![provider_id, model, now_ms()],
        )?;
        Ok(true)
    }

    pub fn list_model_pins(&self) -> Result<Vec<(String, String)>, MemoryError> {
        let connection = self.lock()?;
        let mut statement =
            connection.prepare("SELECT provider_id, model FROM model_pins ORDER BY created_at")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut pins = Vec::new();
        for row in rows {
            pins.push(row?);
        }
        Ok(pins)
    }

    /// Met à jour le provider, le coût et les tokens d'un message terminé.
    pub fn set_message_usage(
        &self,
        id: &str,
        provider_id: Option<&str>,
        cost_usd: Option<f64>,
        tokens_in: Option<u32>,
        tokens_out: Option<u32>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE messages SET provider_id = ?2, cost_usd = ?3, tokens_in = ?4, tokens_out = ?5
             WHERE id = ?1",
            params![id, provider_id, cost_usd, tokens_in, tokens_out],
        )?;
        if updated == 0 {
            return Err(MemoryError::MessageNotFound(id.to_string()));
        }
        Ok(())
    }

    pub fn cost_since(&self, timestamp: i64) -> Result<f64, MemoryError> {
        let connection = self.lock()?;
        Ok(connection.query_row(
            "SELECT COALESCE(SUM(cost_usd), 0) FROM messages WHERE created_at >= ?1",
            [timestamp],
            |row| row.get(0),
        )?)
    }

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
            created_at: now_ms(),
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO tool_calls
                (id, message_id, name, arguments, result, status, duration_ms,
                 auto_approved, security, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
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
                record.created_at
            ],
        )?;
        Ok(record)
    }

    pub fn list_tool_calls(&self, session_id: &str) -> Result<Vec<ToolCallRecord>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT t.id, t.message_id, t.name, t.arguments, t.result, t.status,
                    t.duration_ms, t.auto_approved, t.security, t.created_at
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

fn map_session(row: &rusqlite::Row<'_>) -> rusqlite::Result<Session> {
    Ok(Session {
        id: row.get(0)?,
        title: row.get(1)?,
        model: row.get(2)?,
        bot_id: row.get(3)?,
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
        provider_id: row.get(10)?,
        cost_usd: row.get(11)?,
        skills: row
            .get::<_, Option<String>>(12)?
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default(),
    })
}

fn map_bot(row: &rusqlite::Row<'_>) -> rusqlite::Result<Bot> {
    let tools: String = row.get(6)?;
    let skills: String = row.get(7)?;
    Ok(Bot {
        id: row.get(0)?,
        name: row.get(1)?,
        persona: row.get(2)?,
        avatar_seed: row.get(3)?,
        avatar_palette: row.get(4)?,
        model: row.get(5)?,
        tools: serde_json::from_str(&tools).unwrap_or_default(),
        skills: serde_json::from_str(&skills).unwrap_or_default(),
        memory_scope: row.get(8)?,
        is_preset: row.get::<_, i64>(9)? != 0,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
    })
}

fn map_user_memory(row: &rusqlite::Row<'_>) -> rusqlite::Result<UserMemory> {
    Ok(UserMemory {
        id: row.get(0)?,
        content: row.get(1)?,
        category: row.get(2)?,
        importance: row.get(3)?,
        pinned: row.get::<_, i64>(4)? != 0,
        source: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
        last_used_at: row.get(8)?,
    })
}

/// Normalise un souvenir pour le dédoublonnage : minuscules, sans accents,
/// ponctuation remplacée par des espaces simples.
pub fn normalize_user_memory(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut previous_space = true;
    for character in input.to_lowercase().chars() {
        let mapped = match character {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ÿ' | 'ý' => 'y',
            'ñ' => 'n',
            'œ' => 'o',
            'æ' => 'a',
            other => other,
        };
        if mapped.is_alphanumeric() {
            output.push(mapped);
            previous_space = false;
        } else if !previous_space {
            output.push(' ');
            previous_space = true;
        }
    }
    output.trim().to_string()
}

fn normalize_category(category: &str) -> String {
    match category.trim().to_lowercase().as_str() {
        "preference" => "preference",
        "project" => "project",
        "correction" => "correction",
        _ => "fact",
    }
    .to_string()
}

/// Similarité de Jaccard sur les mots normalisés.
fn memory_similarity(left: &str, right: &str) -> f64 {
    use std::collections::BTreeSet;
    let left: BTreeSet<&str> = left.split_whitespace().collect();
    let right: BTreeSet<&str> = right.split_whitespace().collect();
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    let intersection = left.intersection(&right).count() as f64;
    let union = left.union(&right).count() as f64;
    intersection / union
}

fn map_memory(row: &rusqlite::Row<'_>) -> rusqlite::Result<MemoryItem> {
    Ok(MemoryItem {
        id: row.get(0)?,
        content: row.get(1)?,
        scope: row.get(2)?,
        bot_id: row.get(3)?,
        session_id: row.get(4)?,
        created_at: row.get(5)?,
    })
}

/// Transforme une saisie libre en requête FTS5 sûre (mots en OR).
fn fts_query(input: &str) -> Option<String> {
    let tokens: Vec<String> = input
        .split(|character: char| !character.is_alphanumeric())
        .filter(|token| token.chars().count() >= 2)
        .map(|token| format!("\"{}\"", token.replace('"', "")))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" OR "))
    }
}

fn map_mcp_server(row: &rusqlite::Row<'_>) -> rusqlite::Result<McpServer> {
    let args: String = row.get(3)?;
    let env: String = row.get(4)?;
    Ok(McpServer {
        id: row.get(0)?,
        name: row.get(1)?,
        command: row.get(2)?,
        args: serde_json::from_str(&args).unwrap_or_default(),
        env: serde_json::from_str(&env).unwrap_or_default(),
        transport: row.get(5)?,
        enabled: row.get::<_, i64>(6)? != 0,
        created_at: row.get(7)?,
    })
}

fn map_attachment(row: &rusqlite::Row<'_>) -> rusqlite::Result<Attachment> {
    Ok(Attachment {
        id: row.get(0)?,
        session_id: row.get(1)?,
        name: row.get(2)?,
        path: row.get(3)?,
        kind: row.get(4)?,
        size: row.get::<_, i64>(5)? as u64,
        chars: row.get::<_, i64>(6)? as u64,
        created_at: row.get(7)?,
    })
}

fn map_document(row: &rusqlite::Row<'_>) -> rusqlite::Result<Document> {
    Ok(Document {
        id: row.get(0)?,
        name: row.get(1)?,
        path: row.get(2)?,
        kind: row.get(3)?,
        size: row.get::<_, i64>(4)? as u64,
        chars: row.get::<_, i64>(5)? as u64,
        pages: row.get::<_, Option<i64>>(6)?.map(|value| value as u32),
        title: row.get(7)?,
        status: row.get(8)?,
        error: row.get(9)?,
        chunk_count: row.get::<_, i64>(10)? as u64,
        embed_model: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
        indexed_at: row.get(14)?,
    })
}

const IMAGE_COLUMNS: &str =
    "id, path, prompt, provider, model, width, height, bytes, favorite, created_at";

fn map_image(row: &rusqlite::Row<'_>) -> rusqlite::Result<GalleryImage> {
    Ok(GalleryImage {
        id: row.get(0)?,
        path: row.get(1)?,
        prompt: row.get(2)?,
        provider: row.get(3)?,
        model: row.get(4)?,
        width: row.get::<_, i64>(5)? as u32,
        height: row.get::<_, i64>(6)? as u32,
        bytes: row.get::<_, i64>(7)? as u64,
        favorite: row.get::<_, i64>(8)? != 0,
        created_at: row.get(9)?,
    })
}

/// Découpe un texte en extraits d'environ 1 200 caractères, aux frontières de
/// lignes quand c'est possible.
fn chunk_text(text: &str) -> Vec<String> {
    const MAX: usize = 1200;
    let mut chunks = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        if current.chars().count() + line.chars().count() + 1 > MAX && !current.is_empty() {
            chunks.push(std::mem::take(&mut current));
        }
        if line.chars().count() > MAX {
            // Ligne très longue : découpe brute.
            let mut buffer = String::new();
            for character in line.chars() {
                buffer.push(character);
                if buffer.chars().count() >= MAX {
                    chunks.push(std::mem::take(&mut buffer));
                }
            }
            current.push_str(&buffer);
        } else {
            current.push_str(line);
        }
        current.push('\n');
    }
    if !current.trim().is_empty() {
        chunks.push(current);
    }
    if chunks.is_empty() {
        chunks.push(String::new());
    }
    chunks
}

fn map_agent_run(row: &rusqlite::Row<'_>) -> rusqlite::Result<AgentRun> {
    Ok(AgentRun {
        id: row.get(0)?,
        repo: row.get(1)?,
        agent: row.get(2)?,
        task: row.get(3)?,
        worktree: row.get(4)?,
        branch: row.get(5)?,
        mode: row.get(6)?,
        status: row.get(7)?,
        exit_code: row.get(8)?,
        output: row.get(9)?,
        diff: row.get(10)?,
        files_changed: row.get::<_, i64>(11)? as u32,
        insertions: row.get::<_, i64>(12)? as u32,
        deletions: row.get::<_, i64>(13)? as u32,
        created_at: row.get(14)?,
        updated_at: row.get(15)?,
    })
}

fn map_agent_checkpoint(row: &rusqlite::Row<'_>) -> rusqlite::Result<AgentCheckpoint> {
    Ok(AgentCheckpoint {
        id: row.get(0)?,
        session_id: row.get(1)?,
        message_id: row.get(2)?,
        repo: row.get(3)?,
        commit_sha: row.get(4)?,
        created_at: row.get(5)?,
        rolled_back: row.get::<_, i64>(6)? != 0,
    })
}

fn map_custom_agent(row: &rusqlite::Row<'_>) -> rusqlite::Result<CustomAgent> {
    Ok(CustomAgent {
        id: row.get(0)?,
        name: row.get(1)?,
        avatar_seed: row.get(2)?,
        detection_command: row.get(3)?,
        command_template: row.get(4)?,
        output_format: row.get(5)?,
        env: row.get(6)?,
        doc_url: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

fn map_connection(row: &rusqlite::Row<'_>) -> rusqlite::Result<ConnectionRecord> {
    Ok(ConnectionRecord {
        id: row.get(0)?,
        enabled: row.get::<_, i64>(1)? != 0,
        send_allowed: row.get::<_, i64>(2)? != 0,
        config: row.get(3)?,
        state: row.get(4)?,
        message: row.get(5)?,
        last_sync: row.get(6)?,
        last_test: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

fn map_connection_log(row: &rusqlite::Row<'_>) -> rusqlite::Result<ConnectionLog> {
    Ok(ConnectionLog {
        id: row.get(0)?,
        connection_id: row.get(1)?,
        level: row.get(2)?,
        message: row.get(3)?,
        created_at: row.get(4)?,
    })
}

fn map_connection_event(row: &rusqlite::Row<'_>) -> rusqlite::Result<ConnectionEvent> {
    Ok(ConnectionEvent {
        id: row.get(0)?,
        connection_id: row.get(1)?,
        kind: row.get(2)?,
        title: row.get(3)?,
        body: row.get(4)?,
        created_at: row.get(5)?,
    })
}

fn map_provider(row: &rusqlite::Row<'_>) -> rusqlite::Result<Provider> {
    Ok(Provider {
        id: row.get(0)?,
        name: row.get(1)?,
        protocol: row.get(2)?,
        base_url: row.get(3)?,
        enabled: row.get::<_, i64>(4)? != 0,
        is_builtin: row.get::<_, i64>(5)? != 0,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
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
    fn galerie_images_versionnee_et_filtrable() {
        let db = db();
        assert_eq!(db.schema_version().expect("version"), 16);
        let image = db
            .insert_image(
                "/tmp/galerie-image.png",
                "un renard",
                "comfyui",
                "sd.safetensors",
                512,
                768,
                1234,
            )
            .expect("insertion");
        assert_eq!(image.width, 512);
        assert_eq!(image.height, 768);
        assert_eq!(db.list_images(None).expect("liste").len(), 1);
        assert!(db.list_images(Some("a1111")).expect("filtre").is_empty());
        assert_eq!(db.list_images(Some("comfyui")).expect("filtre").len(), 1);
        db.set_image_favorite(&image.id, true).expect("favori");
        assert!(db.get_image(&image.id).expect("fiche").unwrap().favorite);
        // Idempotent : réenregistrer le même chemin met à jour la fiche.
        let same = db
            .insert_image(
                "/tmp/galerie-image.png",
                "un renard roux",
                "comfyui",
                "sd.safetensors",
                512,
                768,
                1234,
            )
            .expect("mise à jour");
        assert_eq!(same.id, image.id);
        assert_eq!(db.list_images(None).expect("liste").len(), 1);
        db.delete_image(&image.id).expect("suppression");
        assert!(db.list_images(None).expect("liste").is_empty());
    }

    /// Test manuel sur une copie de base réelle :
    /// `cp ~/.local/share/glm-desktop/glm.db /tmp/glm-copie.db`
    /// `GLM_TEST_DB=/tmp/glm-copie.db cargo test -p glm-memory manual_migrates_copy -- --ignored --nocapture`
    #[test]
    #[ignore = "test manuel : fournir GLM_TEST_DB (copie de la base réelle)"]
    fn manual_migrates_copy() {
        let Ok(path) = std::env::var("GLM_TEST_DB") else {
            eprintln!("GLM_TEST_DB absent : test ignoré.");
            return;
        };
        let db = Db::open(&path).expect("migration");
        eprintln!(
            "version après migration : {}",
            db.schema_version().expect("version")
        );
        eprintln!(
            "documents : {}, chunks : {}",
            db.document_stats(0).expect("stats").documents,
            db.document_stats(0).expect("stats").chunks
        );
        assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
        let documents = db.list_documents().expect("documents");
        eprintln!("{} document(s) lisible(s)", documents.len());
        drop(db);
        let reopened = Db::open(&path).expect("réouverture");
        assert_eq!(reopened.schema_version().expect("version"), SCHEMA_VERSION);
    }

    #[test]
    fn migration_v15_is_idempotent_and_creates_document_tables() {
        let directory = tempfile::tempdir().expect("répertoire");
        let path = directory.path().join(DATABASE_FILE);
        {
            let db = Db::open(&path).expect("base");
            assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
            db.set_setting("documents.inject", "true").expect("réglage");
        }
        // Rejouer la migration sur la même base ne casse rien.
        {
            let db = Db::open(&path).expect("réouverture");
            assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
            assert_eq!(
                db.get_setting("documents.inject")
                    .expect("lecture")
                    .as_deref(),
                Some("true")
            );
            let connection = db.lock().expect("verrou");
            connection
                .execute_batch(MIGRATION_V15)
                .expect("migration idempotente");
            for table in ["documents", "document_chunks", "embedding_cache"] {
                let count: i64 = connection
                    .query_row(
                        "SELECT COUNT(*) FROM sqlite_master WHERE name = ?1",
                        [table],
                        |row| row.get(0),
                    )
                    .expect("sqlite_master");
                assert_eq!(count, 1, "table manquante : {table}");
            }
        }
    }

    #[test]
    fn stores_documents_chunks_vectors_and_stats() {
        let db = db();
        let document = db
            .upsert_document(
                "/tmp/guide.md",
                "guide.md",
                "text",
                120,
                42,
                None,
                Some("Guide"),
            )
            .expect("document");
        assert_eq!(document.status, "indexing");
        let vector = vec![0.1f32, 0.2, 0.3];
        let drafts = vec![DocumentChunkDraft {
            content: "Le channel RAG de test.".into(),
            section: Some("Introduction".into()),
            page: Some(2),
            chars: 23,
            content_hash: "hash-1".into(),
            embedding: Some(vector.clone()),
            embed_model: Some("test-model".into()),
        }];
        db.replace_document_chunks(&document.id, &drafts, Some("test-model"))
            .expect("chunks");
        let stored = db
            .get_document(&document.id)
            .expect("lecture")
            .expect("doc");
        assert_eq!(stored.status, "ready");
        assert_eq!(stored.chunk_count, 1);
        assert_eq!(stored.title.as_deref(), Some("Guide"));

        let vectors = db
            .document_chunk_vectors(Some("test-model"))
            .expect("vecteurs");
        assert_eq!(vectors.len(), 1);
        assert_eq!(vectors[0].embedding, vector);
        assert_eq!(vectors[0].page, Some(2));

        let hits = db
            .search_document_chunks_fts("RAG", 5)
            .expect("recherche FTS");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "guide.md");

        let stats = db.document_stats(1_000).expect("stats");
        assert_eq!(stats.documents, 1);
        assert_eq!(stats.chunks, 1);
        assert_eq!(stats.embedded_chunks, 1);

        db.delete_document(&document.id).expect("suppression");
        assert!(db.list_documents().expect("liste").is_empty());
        assert!(db
            .search_document_chunks_fts("RAG", 5)
            .expect("recherche")
            .is_empty());
    }

    #[test]
    fn embedding_cache_roundtrip_is_scoped_by_model() {
        let db = db();
        assert_eq!(
            db.embedding_cache_get("hash", "model-a").expect("lecture"),
            None
        );
        db.embedding_cache_put("hash", "model-a", &[1.0, 0.0])
            .expect("écriture");
        assert_eq!(
            db.embedding_cache_get("hash", "model-a").expect("lecture"),
            Some(vec![1.0, 0.0])
        );
        assert_eq!(
            db.embedding_cache_get("hash", "model-b").expect("lecture"),
            None
        );
    }

    #[test]
    fn hybrid_message_search_prefers_semantically_close_candidate() {
        let db = db();
        let session = db.create_session("chat", None, "glm").expect("session");
        for content in [
            "Le marsupial bondit dans la forêt.",
            "Le kangourou est un marsupial d'Australie.",
            "La politique budgétaire reste prudente.",
        ] {
            db.append_message(NewMessage {
                session_id: &session.id,
                role: "user",
                content,
                reasoning: None,
                model: None,
            })
            .expect("message");
        }
        let found = db
            .search_messages_hybrid("marsupial", 2)
            .expect("recherche hybride");
        assert!(!found.is_empty());
        assert!(found[0].content.contains("marsupial"));
        let plain = db.search_messages("marsupial", 5).expect("recherche");
        assert!(plain
            .iter()
            .any(|message| message.content.contains("marsupial")));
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

#[cfg(test)]
mod m2_tests {
    use super::*;

    fn db() -> Db {
        Db::open_in_memory().expect("base mémoire")
    }

    #[test]
    fn seeds_the_three_preset_bots() {
        let db = db();
        let bots = db.list_bots().expect("bots");
        assert_eq!(bots.len(), 3);
        let ids: Vec<&str> = bots.iter().map(|bot| bot.id.as_str()).collect();
        assert!(ids.contains(&"glm"));
        assert!(ids.contains(&"coder"));
        assert!(ids.contains(&"researcher"));
        assert!(bots.iter().all(|bot| bot.is_preset));
        assert!(bots.iter().all(|bot| !bot.persona.is_empty()));
    }

    #[test]
    fn creates_updates_and_deletes_custom_bots() {
        let db = db();
        let bot = db
            .create_bot(
                "Mathieu",
                "Tu es un bot de test.",
                "mathieu-1",
                Some("qwen"),
            )
            .expect("création");
        assert!(!bot.is_preset);
        assert_eq!(db.list_bots().expect("bots").len(), 4);

        let updated = db
            .update_bot(&bot.id, "Mathieu 2", "Nouvelle persona.", "mathieu-2", None)
            .expect("mise à jour");
        assert_eq!(updated.name, "Mathieu 2");
        assert_eq!(updated.avatar_seed, "mathieu-2");

        db.delete_bot(&bot.id).expect("suppression");
        assert_eq!(db.list_bots().expect("bots").len(), 3);
    }

    #[test]
    fn refuses_to_delete_a_preset_bot() {
        let db = db();
        let error = db.delete_bot("glm").expect_err("suppression interdite");
        assert!(error.to_string().contains("prédéfini"));
    }

    #[test]
    fn assigns_a_bot_to_a_session() {
        let db = db();
        let session = db.create_session("chat", None, "glm").expect("session");
        let updated = db
            .set_session_bot(&session.id, "coder")
            .expect("changement de bot");
        assert_eq!(updated.bot_id, "coder");
        assert!(db.set_session_bot(&session.id, "inconnu").is_err());
    }

    #[test]
    fn deleting_a_bot_reassigns_its_sessions() {
        let db = db();
        let bot = db
            .create_bot("Temporaire", "persona", "temp", None)
            .expect("bot");
        let session = db.create_session("chat", None, &bot.id).expect("session");
        db.delete_bot(&bot.id).expect("suppression");
        let reloaded = db.require_session(&session.id).expect("session");
        assert_eq!(reloaded.bot_id, "glm");
    }

    #[test]
    fn stores_searches_and_deletes_memories() {
        let db = db();
        db.add_memory(
            "L'utilisateur travaille sur Omarchy avec Hyprland.",
            "global",
            None,
            None,
        )
        .expect("mémoire");
        db.add_memory("Préférence : réponses courtes.", "global", None, None)
            .expect("mémoire");

        let found = db.search_memories("Hyprland", None, 5).expect("recherche");
        assert_eq!(found.len(), 1);
        assert!(found[0].content.contains("Omarchy"));

        let all = db.list_memories(10).expect("liste");
        assert_eq!(all.len(), 2);
        db.delete_memory(&all[0].id).expect("suppression");
        assert_eq!(db.list_memories(10).expect("liste").len(), 1);
    }

    #[test]
    fn memory_search_is_accent_insensitive() {
        let db = db();
        db.add_memory("L'utilisateur habite à Besançon.", "global", None, None)
            .expect("mémoire");
        let found = db.search_memories("besancon", None, 5).expect("recherche");
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn scopes_memories_by_bot() {
        let db = db();
        db.add_memory("souvenir du bot coder", "bot", Some("coder"), None)
            .expect("mémoire");
        assert_eq!(
            db.search_memories("souvenir", Some("glm"), 5)
                .expect("recherche")
                .len(),
            0
        );
        assert_eq!(
            db.search_memories("souvenir", Some("coder"), 5)
                .expect("recherche")
                .len(),
            1
        );
    }

    #[test]
    fn indexes_messages_for_full_text_search() {
        let db = db();
        let session = db.create_session("chat", None, "glm").expect("session");
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "Comment configurer Waybar sur Hyprland ?",
            reasoning: None,
            model: None,
        })
        .expect("message");

        let found = db.search_messages("Waybar", 5).expect("recherche");
        assert_eq!(found.len(), 1);
        assert!(found[0].content.contains("Waybar"));
    }

    #[test]
    fn fts_query_rejects_punctuation_only() {
        assert!(fts_query("!!! ???").is_none());
        assert_eq!(
            fts_query("chat local").as_deref(),
            Some("\"chat\" OR \"local\"")
        );
    }

    #[test]
    fn migrates_a_v1_database_and_backfills_fts() {
        let directory = tempfile::tempdir().expect("répertoire");
        let path = directory.path().join(DATABASE_FILE);
        {
            let connection = rusqlite::Connection::open(&path).expect("v1");
            connection.execute_batch(MIGRATION_V1).expect("schéma v1");
            connection
                .pragma_update(None, "user_version", 1)
                .expect("version");
            connection
                .execute(
                    "INSERT INTO sessions (id, title, model, dot_id, created_at, updated_at)
                     VALUES ('s1', 'ancienne', NULL, 'glm', 1, 1)",
                    [],
                )
                .expect("session v1");
            connection
                .execute(
                    "INSERT INTO messages
                        (id, session_id, role, content, reasoning, model, tokens_in, tokens_out, created_at, seq)
                     VALUES ('m1', 's1', 'user', 'souvenir de migration', NULL, NULL, NULL, NULL, 1, 1)",
                    [],
                )
                .expect("message v1");
        }

        let db = Db::open(&path).expect("migration");
        assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
        assert_eq!(db.list_bots().expect("bots").len(), 3);
        let found = db.search_messages("migration", 5).expect("recherche");
        assert_eq!(found.len(), 1);
        assert_eq!(db.require_session("s1").expect("session").bot_id, "glm");
    }
}

#[cfg(test)]
mod m4_tests {
    use super::*;

    #[test]
    fn creates_lists_and_finishes_agent_runs() {
        let db = Db::open_in_memory().expect("db");
        let run = db
            .create_agent_run(
                "/tmp/repo",
                "opencode",
                "fais X",
                "/tmp/wt",
                "glm/abc",
                "worktree",
            )
            .expect("run");
        assert_eq!(run.status, "queued");
        assert_eq!(db.list_agent_runs().expect("liste").len(), 1);

        db.set_agent_run_status(&run.id, "running").expect("statut");
        db.update_agent_run_output(&run.id, "ligne 1")
            .expect("sortie");
        db.finish_agent_run(
            &run.id,
            "done",
            Some(0),
            "ligne 1\nligne 2",
            "diff --git a/x b/x",
            1,
            2,
            0,
        )
        .expect("fin");

        let finished = db.get_agent_run(&run.id).expect("run").expect("présent");
        assert_eq!(finished.status, "done");
        assert_eq!(finished.exit_code, Some(0));
        assert_eq!(finished.files_changed, 1);
        assert!(finished.diff.contains("diff --git"));

        db.delete_agent_run(&run.id).expect("suppression");
        assert!(db.list_agent_runs().expect("liste").is_empty());
    }
}

#[cfg(test)]
mod user_memory_tests {
    use super::*;

    fn db() -> Db {
        Db::open_in_memory().expect("base mémoire")
    }

    #[test]
    fn deduplicates_normalized_content_and_merges_similar_entries() {
        let db = db();
        let first = db
            .user_memory_upsert(
                "Je préfère les réponses en français.",
                "preference",
                4,
                "manual",
            )
            .expect("première");
        let same = db
            .user_memory_upsert("je prefere les reponses en francais", "fact", 3, "auto")
            .expect("doublon");
        assert_eq!(first.id, same.id);
        assert_eq!(same.importance, 4);

        let project = db
            .user_memory_upsert("Mon projet s'appelle Aurora.", "project", 5, "manual")
            .expect("projet");
        let merged = db
            .user_memory_upsert("Mon projet s'appelle Aurora Desktop.", "project", 3, "auto")
            .expect("fusion");
        assert_eq!(project.id, merged.id);
        assert!(merged.content.contains("Aurora Desktop"));
        assert_eq!(db.user_memory_list(None).expect("liste").len(), 2);
    }

    #[test]
    fn rejects_entries_longer_than_the_limit() {
        let db = db();
        let error = db
            .user_memory_upsert(&"a".repeat(USER_MEMORY_MAX_CHARS + 1), "fact", 3, "auto")
            .expect_err("trop long");
        assert!(matches!(error, MemoryError::Invalid(_)));
    }

    #[test]
    fn orders_pinned_first_and_respects_the_prompt_budget() {
        let db = db();
        db.user_memory_upsert("Fait secondaire.", "fact", 2, "manual")
            .expect("fait");
        let pinned = db
            .user_memory_upsert("Épingle importante.", "preference", 1, "manual")
            .expect("pinned");
        db.user_memory_toggle_pin(&pinned.id).expect("épingle");
        db.user_memory_upsert("Projet prioritaire.", "project", 5, "manual")
            .expect("projet");

        let all = db.user_memory_list(None).expect("liste");
        assert!(all[0].pinned);
        assert_eq!(all[1].content, "Projet prioritaire.");

        let budget = db.user_memories_for_prompt(30).expect("budget");
        assert!(!budget.is_empty());
        let chars: usize = budget
            .iter()
            .map(|item| item.content.chars().count() + 3)
            .sum();
        assert!(chars <= 30);
        assert!(budget[0].pinned);

        let ids: Vec<String> = budget.iter().map(|item| item.id.clone()).collect();
        db.touch_user_memories(&ids).expect("touché");
        let refreshed = db.user_memory_list(None).expect("liste");
        assert!(
            refreshed
                .iter()
                .filter(|item| item.last_used_at.is_some())
                .count()
                >= 1
        );
    }

    #[test]
    fn clears_every_user_memory() {
        let db = db();
        db.user_memory_upsert("un", "fact", 1, "manual")
            .expect("un");
        db.user_memory_upsert("deux", "fact", 1, "manual")
            .expect("deux");
        assert_eq!(db.user_memory_clear().expect("vidage"), 2);
        assert!(db.user_memory_list(None).expect("liste").is_empty());
    }

    #[test]
    fn stores_lists_and_revokes_tool_approvals() {
        let db = db();
        assert!(db.list_tool_approvals().expect("liste").is_empty());

        let saved = db
            .upsert_tool_approval("web_search", "persistent")
            .expect("approbation");
        assert_eq!(saved.tool_name, "web_search");
        assert_eq!(saved.scope, "persistent");
        assert_eq!(saved.times_used, 0);

        db.touch_tool_approval("web_search").expect("usage");
        db.touch_tool_approval("web_search").expect("usage");
        let reloaded = db
            .get_tool_approval("web_search")
            .expect("lecture")
            .expect("présente");
        assert_eq!(reloaded.times_used, 2);
        assert!(reloaded.last_used_at.is_some());

        db.upsert_tool_approval("read_file", "persistent")
            .expect("approbation");
        assert_eq!(db.list_tool_approvals().expect("liste").len(), 2);
        db.delete_tool_approval("web_search").expect("révocation");
        assert!(db
            .get_tool_approval("web_search")
            .expect("lecture")
            .is_none());
        db.clear_tool_approvals().expect("vidage");
        assert!(db.list_tool_approvals().expect("liste").is_empty());
    }

    #[test]
    fn persists_blacklist_overrides_and_auto_approval_flags() {
        let db = db();
        assert!(db.list_tool_blacklist().expect("liste").is_empty());
        db.set_tool_blacklist("run_shell", true)
            .expect("liste noire");
        db.set_tool_blacklist("web_search", false).expect("retrait");
        let entries = db.list_tool_blacklist().expect("liste");
        assert_eq!(entries.len(), 2);
        assert!(entries
            .iter()
            .any(|(name, value)| name == "run_shell" && *value));
        assert!(entries
            .iter()
            .any(|(name, value)| name == "web_search" && !*value));

        let session = db.create_session("outils", None, "glm").expect("session");
        let message = db
            .append_message(NewMessage {
                session_id: &session.id,
                role: "assistant",
                content: "test",
                reasoning: None,
                model: None,
            })
            .expect("message");
        let call = db
            .add_tool_call(
                &message.id,
                "web_search",
                "{}",
                "ok",
                "done",
                Some(3),
                true,
                Some("safe"),
            )
            .expect("appel");
        assert!(call.auto_approved);
        let listed = db.list_tool_calls(&session.id).expect("liste");
        assert_eq!(listed.len(), 1);
        assert!(listed[0].auto_approved);
    }

    #[test]
    fn creates_updates_and_deletes_custom_agents() {
        let db = db();
        assert!(db.list_custom_agents().expect("liste").is_empty());
        let created = db
            .save_custom_agent(
                None,
                "Mon agent",
                "seed-1",
                "monagent --version",
                r#"monagent run --prompt "{{mission}}""#,
                "ndjson",
                r#"{"TOKEN":"x"}"#,
                "https://example.com/docs",
            )
            .expect("création");
        assert!(created.id.starts_with("custom-"));
        assert_eq!(created.output_format, "ndjson");

        let updated = db
            .save_custom_agent(
                Some(&created.id),
                "Mon agent v2",
                "seed-2",
                "monagent --version",
                r#"monagent go "{{mission}}""#,
                "plain",
                "{}",
                "",
            )
            .expect("mise à jour");
        assert_eq!(updated.created_at, created.created_at);
        assert_eq!(updated.name, "Mon agent v2");
        assert!(updated.updated_at >= created.updated_at);

        let found = db
            .get_custom_agent(&created.id)
            .expect("lecture")
            .expect("présent");
        assert_eq!(found.command_template, r#"monagent go "{{mission}}""#);
        db.delete_custom_agent(&created.id).expect("suppression");
        assert!(db.list_custom_agents().expect("liste").is_empty());
    }
}
