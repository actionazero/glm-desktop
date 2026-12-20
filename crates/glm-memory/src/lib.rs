//! Persistance locale : sessions et messages dans SQLite (WAL, clés étrangères).
//!
//! Le schéma évolue par migrations versionnées (`PRAGMA user_version`).
//! FTS5 et sqlite-vec arrivent au jalon M2.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub mod backup;
pub mod costs;
pub mod import;
pub mod palette;
mod rag;
pub use costs::{
    AgentReliability, CostBreakdownRow, CostDayPoint, CostReport, CostTotals, OrchestrationTotals,
    ProviderBudgetStatus, SubagentUsage, COST_WINDOW_DAYS,
};
pub use import::{
    detect_format, parse_export, parse_iso8601_ms, ImportError, ImportFormat, ImportPreview,
    ImportReport, ImportedConversation, ImportedMessage,
};
pub use rag::{
    blob_to_vector, chunk_document, cosine_similarity, local_embedding, normalize_terms,
    reciprocal_rank_fusion, vector_to_blob, TextChunk, CHUNK_OVERLAP_CHARS, CHUNK_TARGET_CHARS,
    LOCAL_EMBEDDING_DIM, LOCAL_EMBEDDING_MODEL, RRF_K,
};

pub const SCHEMA_VERSION: i64 = 34;
pub const DATABASE_FILE: &str = "glm.db";
/// Préfixe de `template_id` identifiant un bot compagnon délégué comme sous-agent.
pub const SUBAGENT_BOT_PREFIX: &str = "bot:";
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

/// v17 — M13 : profils de sous-agents, bibliothèque de prompts, automatisations
/// et file d'attente persistée.
///
/// Aucun secret n'est stocké ici : les clés des providers restent dans le
/// trousseau système (`secrets.rs`). Les déclencheurs sont stockés en JSON
/// (`trigger_config`), le curseur de veille en texte (`cursor`) et la file
/// d'attente dans sa propre table pour survivre à un redémarrage.
const MIGRATION_V17: &str = r#"
CREATE TABLE IF NOT EXISTS subagent_profiles (
    id             TEXT PRIMARY KEY,
    name           TEXT NOT NULL UNIQUE COLLATE NOCASE,
    description    TEXT NOT NULL DEFAULT '',
    avatar_seed    TEXT NOT NULL DEFAULT 'subagent',
    provider_id    TEXT,
    model          TEXT,
    system_prompt  TEXT NOT NULL DEFAULT '',
    tools          TEXT NOT NULL DEFAULT '[]',
    max_iterations INTEGER NOT NULL DEFAULT 12,
    temperature    REAL,
    active         INTEGER NOT NULL DEFAULT 1,
    sort_order     INTEGER NOT NULL DEFAULT 0,
    created_at     INTEGER NOT NULL,
    updated_at     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_subagent_profiles_order
    ON subagent_profiles(active DESC, sort_order, name);

CREATE TABLE IF NOT EXISTS prompts (
    id         TEXT PRIMARY KEY,
    title      TEXT NOT NULL,
    content    TEXT NOT NULL,
    tags       TEXT NOT NULL DEFAULT '[]',
    category   TEXT NOT NULL DEFAULT '',
    favorite   INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_prompts_order
    ON prompts(favorite DESC, updated_at DESC);

CREATE TABLE IF NOT EXISTS automations (
    id             TEXT PRIMARY KEY,
    name           TEXT NOT NULL,
    description    TEXT NOT NULL DEFAULT '',
    prompt         TEXT NOT NULL,
    profile_id     TEXT,
    trigger_kind   TEXT NOT NULL,
    trigger_config TEXT NOT NULL DEFAULT '{}',
    enabled        INTEGER NOT NULL DEFAULT 1,
    cursor         TEXT,
    next_run_at    INTEGER,
    last_run_at    INTEGER,
    created_at     INTEGER NOT NULL,
    updated_at     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_automations_enabled
    ON automations(enabled, next_run_at);

CREATE TABLE IF NOT EXISTS automation_runs (
    id            TEXT PRIMARY KEY,
    automation_id TEXT NOT NULL,
    trigger       TEXT NOT NULL DEFAULT 'manual',
    status        TEXT NOT NULL DEFAULT 'queued',
    summary       TEXT NOT NULL DEFAULT '',
    error         TEXT,
    started_at    INTEGER,
    ended_at      INTEGER,
    duration_ms   INTEGER,
    created_at    INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_automation_runs_automation
    ON automation_runs(automation_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_automation_runs_created
    ON automation_runs(created_at DESC);

CREATE TABLE IF NOT EXISTS automation_queue (
    id            TEXT PRIMARY KEY,
    automation_id TEXT NOT NULL,
    trigger       TEXT NOT NULL DEFAULT 'schedule',
    scheduled_for INTEGER NOT NULL,
    created_at    INTEGER NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_automation_queue_unique
    ON automation_queue(automation_id, scheduled_for);
CREATE INDEX IF NOT EXISTS idx_automation_queue_due
    ON automation_queue(scheduled_for, created_at);
"#;

/// v18 — M14 : import de conversations (ChatGPT, Claude, GLM Desktop).
///
/// On ne stocke que des métadonnées de source (identifiant, titre, dates,
/// empreinte, compteur) pour détecter les doublons. Aucun secret, aucune clé :
/// les messages eux-mêmes restent dans `messages`, liés à leur session.
const MIGRATION_V18: &str = r#"
CREATE TABLE IF NOT EXISTS imported_conversations (
    id            TEXT PRIMARY KEY,
    source        TEXT NOT NULL,
    source_id     TEXT NOT NULL,
    session_id    TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    title         TEXT NOT NULL DEFAULT '',
    message_count INTEGER NOT NULL DEFAULT 0,
    fingerprint   TEXT NOT NULL,
    imported_at   INTEGER NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_imported_source
    ON imported_conversations(source, source_id);
CREATE INDEX IF NOT EXISTS idx_imported_fingerprint
    ON imported_conversations(fingerprint);
CREATE INDEX IF NOT EXISTS idx_imported_session
    ON imported_conversations(session_id);
"#;

const MIGRATION_V19: &str = r#"
ALTER TABLE agent_runs ADD COLUMN provider_id TEXT;
ALTER TABLE agent_runs ADD COLUMN provider_name TEXT;
ALTER TABLE agent_runs ADD COLUMN model TEXT;
"#;

/// v20 — mission Botothèque + sous-agents spécialisés (migration unique).
///
/// Les colonnes ajoutées le sont par `migrate_v20` avec vérification
/// `PRAGMA table_info` pour rester idempotentes ; les tables/index utilisent
/// `IF NOT EXISTS`.
const MIGRATION_V20: &str = r#"
CREATE TABLE IF NOT EXISTS subagent_templates (
    id             TEXT PRIMARY KEY,
    name           TEXT NOT NULL,
    description    TEXT NOT NULL DEFAULT '',
    system_prompt  TEXT NOT NULL,
    tools          TEXT NOT NULL DEFAULT '[]',
    max_iterations INTEGER NOT NULL DEFAULT 12,
    default_model  TEXT,
    icon           TEXT NOT NULL DEFAULT 'bot',
    is_preset      INTEGER NOT NULL DEFAULT 0,
    sort_order     INTEGER NOT NULL DEFAULT 0,
    created_at     INTEGER NOT NULL,
    updated_at     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_subagent_templates_order
    ON subagent_templates(is_preset DESC, sort_order, name COLLATE NOCASE);
"#;

/// v21 — connexions complètes : diagnostic, reprise, journal et conversations.
///
/// Les colonnes ajoutées sont conditionnelles dans `migrate_v21` ; la table et
/// les index utilisent `IF NOT EXISTS` pour rester idempotents.
const MIGRATION_V21: &str = r#"
CREATE TABLE IF NOT EXISTS connection_conversations (
    connection_id   TEXT NOT NULL,
    external_id     TEXT NOT NULL,
    title           TEXT NOT NULL DEFAULT '',
    last_sender     TEXT,
    last_message    TEXT NOT NULL DEFAULT '',
    last_message_at INTEGER NOT NULL DEFAULT 0,
    updated_at      INTEGER NOT NULL,
    PRIMARY KEY (connection_id, external_id)
);
CREATE INDEX IF NOT EXISTS idx_connection_conversations_order
    ON connection_conversations(connection_id, last_message_at DESC);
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

/// v24 — nettoyage des tables d'outils externes retirées et de leurs réglages.
const MIGRATION_V24: &str = r#"
DROP TABLE IF EXISTS external_tools;
DROP TABLE IF EXISTS artcraft_artifacts;
DELETE FROM settings WHERE key LIKE 'artcraft.%';
"#;

/// v27 — persistance et reprise des sous-agents.
const MIGRATION_V27: &str = r#"
CREATE TABLE IF NOT EXISTS subagent_runs (
    id               TEXT PRIMARY KEY,
    parent_session_id TEXT NOT NULL DEFAULT '',
    task             TEXT NOT NULL,
    worktree         TEXT NOT NULL DEFAULT '',
    branch           TEXT NOT NULL DEFAULT '',
    template_id      TEXT,
    template_name    TEXT,
    template_icon    TEXT,
    profile_id       TEXT,
    profile_name     TEXT,
    status           TEXT NOT NULL DEFAULT 'queued',
    output           TEXT NOT NULL DEFAULT '',
    reasoning        TEXT NOT NULL DEFAULT '',
    logs             TEXT NOT NULL DEFAULT '[]',
    report           TEXT NOT NULL DEFAULT '',
    diff             TEXT NOT NULL DEFAULT '',
    files_changed    INTEGER NOT NULL DEFAULT 0,
    insertions       INTEGER NOT NULL DEFAULT 0,
    deletions        INTEGER NOT NULL DEFAULT 0,
    budget_used      INTEGER NOT NULL DEFAULT 0,
    budget_total     INTEGER NOT NULL DEFAULT 0,
    budget_exhausted INTEGER NOT NULL DEFAULT 0,
    tokens_in        INTEGER NOT NULL DEFAULT 0,
    tokens_out       INTEGER NOT NULL DEFAULT 0,
    cost_usd         REAL NOT NULL DEFAULT 0,
    error            TEXT,
    created_at       INTEGER NOT NULL,
    updated_at       INTEGER NOT NULL,
    started_at       INTEGER,
    finished_at      INTEGER
);
CREATE INDEX IF NOT EXISTS idx_subagent_runs_created ON subagent_runs(created_at ASC);
"#;

/// v25 — planification de flotte : tâches DAG persistées par mission.
const MIGRATION_V25: &str = r#"
CREATE TABLE IF NOT EXISTS fleet_tasks (
    run_id         TEXT NOT NULL,
    task_id        TEXT NOT NULL,
    agent_id       TEXT NOT NULL,
    status         TEXT NOT NULL DEFAULT 'pending',
    depends_on     TEXT NOT NULL DEFAULT '[]',
    prompt         TEXT NOT NULL,
    result_summary TEXT NOT NULL DEFAULT '',
    diff           TEXT NOT NULL DEFAULT '',
    files_scope    TEXT NOT NULL DEFAULT '[]',
    acceptance     TEXT NOT NULL DEFAULT '',
    agent_run_id   TEXT,
    position       INTEGER NOT NULL DEFAULT 0,
    repo           TEXT NOT NULL DEFAULT '',
    mode           TEXT NOT NULL DEFAULT 'worktree',
    created_at     INTEGER NOT NULL,
    updated_at     INTEGER NOT NULL,
    PRIMARY KEY (run_id, task_id)
);
CREATE INDEX IF NOT EXISTS idx_fleet_tasks_run ON fleet_tasks(run_id, position);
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bot {
    pub id: String,
    pub name: String,
    pub persona: String,
    pub avatar_seed: String,
    pub avatar_palette: Option<String>,
    pub model: Option<String>,
    pub provider_id: Option<String>,
    pub tools: Vec<String>,
    pub skills: Vec<String>,
    pub memory_scope: String,
    pub memory_enabled: bool,
    pub temperature: Option<f64>,
    pub max_tokens: Option<u32>,
    pub top_p: Option<f64>,
    pub voice_id: Option<String>,
    pub status: String,
    pub is_preset: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Charge utile complète de création/mise à jour d'un bot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    pub persona: String,
    #[serde(default)]
    pub avatar_seed: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default = "default_true")]
    pub memory_enabled: bool,
    #[serde(default)]
    pub temperature: Option<f64>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub top_p: Option<f64>,
    #[serde(default)]
    pub voice_id: Option<String>,
}

fn default_true() -> bool {
    true
}

/// Statistiques agrégées d'un bot (messages, tokens, coût, dernière activité).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotStats {
    pub bot_id: String,
    pub messages: i64,
    pub tokens_in: i64,
    pub tokens_out: i64,
    pub cost_usd: f64,
    pub last_used_at: Option<i64>,
    pub providers: Vec<String>,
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
    pub pinned: bool,
    pub created_at: i64,
    pub updated_at: i64,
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

/// Souvenir utilisateur accompagné de son vecteur d'embedding stocké.
#[derive(Debug, Clone)]
pub struct UserMemoryVector {
    pub memory: UserMemory,
    pub embedding: Vec<f32>,
    pub embed_model: String,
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
    pub error_code: Option<String>,
    pub retry_count: i64,
    pub next_retry_at: Option<i64>,
    pub last_sync: Option<i64>,
    pub last_sync_items: i64,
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
    pub items: i64,
    pub kind: String,
    pub created_at: i64,
}

/// Conversation accumulée par connecteur (Telegram, messageries…).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionConversation {
    pub connection_id: String,
    pub external_id: String,
    pub title: String,
    pub last_sender: Option<String>,
    pub last_message: String,
    pub last_message_at: i64,
    pub updated_at: i64,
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

/// Compte YouTube connecté (métadonnées non secrètes ; les jetons restent
/// dans le Secret Service).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YoutubeAccount {
    pub channel_id: String,
    pub title: String,
    pub scopes: Vec<String>,
    pub connected_at: i64,
}

/// Job de rendu ou de miniature du Studio vidéo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioJob {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub title: String,
    pub storyboard_path: Option<String>,
    pub output_path: Option<String>,
    pub progress_pct: f64,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub finished_at: Option<i64>,
}

/// Asset produit par un job Studio (voix off, slide, musique, sous-titres).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioAsset {
    pub id: i64,
    pub job_id: String,
    pub kind: String,
    pub scene_index: Option<i64>,
    pub path: String,
    pub duration_s: Option<f64>,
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Fournisseur effectif du run (identifiant interne, optionnel).
    pub provider_id: Option<String>,
    /// Nom lisible du fournisseur effectif du run.
    pub provider_name: Option<String>,
    /// Modèle effectif du run, s'il a été imposé.
    pub model: Option<String>,
    /// Coût estimé du run en USD (0 si inconnu).
    pub cost_usd: f64,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Tâche d'une mission de flotte planifiée (graphe DAG).
/// Tâche produite par un replan adaptatif (sous-DAG des tâches restantes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetReplanTask {
    pub task_id: String,
    pub agent_id: String,
    pub prompt: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
}

/// Historique persistant d'un replan de mission (un seul par mission).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetReplan {
    pub id: String,
    pub run_id: String,
    pub failed_task_id: String,
    pub error: String,
    pub tasks: Vec<FleetReplanTask>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetTask {
    /// Identifiant de la mission de flotte (regroupe les tâches).
    pub run_id: String,
    pub task_id: String,
    pub agent_id: String,
    pub status: String,
    pub depends_on: Vec<String>,
    pub prompt: String,
    pub result_summary: String,
    pub diff: String,
    pub files_scope: Vec<String>,
    pub acceptance: String,
    pub agent_run_id: Option<String>,
    pub position: i64,
    pub repo: String,
    pub mode: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Exécution persistée d'un sous-agent (survit au redémarrage).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentRun {
    pub id: String,
    pub parent_session_id: String,
    pub task: String,
    pub worktree: String,
    pub branch: String,
    pub template_id: Option<String>,
    pub template_name: Option<String>,
    pub template_icon: Option<String>,
    pub profile_id: Option<String>,
    pub profile_name: Option<String>,
    pub status: String,
    pub output: String,
    pub reasoning: String,
    pub logs: String,
    pub report: String,
    pub diff: String,
    pub files_changed: u32,
    pub insertions: u32,
    pub deletions: u32,
    pub budget_used: u32,
    pub budget_total: u32,
    pub budget_exhausted: bool,
    pub tokens_in: u32,
    pub tokens_out: u32,
    pub cost_usd: f64,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

/// Entrée d'insertion d'une tâche de flotte.
#[derive(Debug, Clone)]
pub struct FleetTaskInput {
    pub run_id: String,
    pub task_id: String,
    pub agent_id: String,
    pub prompt: String,
    pub depends_on: Vec<String>,
    pub files_scope: Vec<String>,
    pub acceptance: String,
    pub repo: String,
    pub mode: String,
    pub position: i64,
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
    pub error_class: Option<String>,
    pub injection_severity: Option<u8>,
    pub injection_excerpt: Option<String>,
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

/// Source documentaire utilisée par l'auto-RAG pour une réponse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RagSource {
    pub document_id: String,
    pub name: String,
    pub path: String,
    pub chunk_id: String,
    pub seq: i64,
    pub page: Option<u32>,
    pub section: Option<String>,
    pub score: f64,
}

/// Source RAG associée à l'identifiant du message assistant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageRagSource {
    pub message_id: String,
    #[serde(flatten)]
    pub source: RagSource,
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
    pub preset_id: Option<String>,
    pub platform: Option<String>,
    pub prompt_used: Option<String>,
    pub source_image_id: Option<String>,
    pub group_id: Option<String>,
}

/// Job de déclinaison multi-réseaux (file en arrière-plan).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageJob {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub source_image_id: Option<String>,
    pub prompt: String,
    pub group_id: String,
    pub total: u32,
    pub completed: u32,
    pub error: Option<String>,
    pub chat_provider_id: Option<String>,
    pub chat_model: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub finished_at: Option<i64>,
}

/// Élément d'un job de déclinaison (un preset cible).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageJobItem {
    pub id: String,
    pub job_id: String,
    pub preset_id: String,
    pub platform: String,
    pub strategy: String,
    pub width: u32,
    pub height: u32,
    pub anchor: String,
    pub prompt_used: Option<String>,
    pub status: String,
    pub image_id: Option<String>,
    pub error: Option<String>,
    pub position: u32,
    pub created_at: i64,
    pub updated_at: i64,
    pub finished_at: Option<i64>,
}

/// Entrée de création d'un élément de job (sans identifiants générés).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewImageJobItem {
    pub preset_id: String,
    pub platform: String,
    pub strategy: String,
    pub width: u32,
    pub height: u32,
    pub anchor: String,
}

/// Profil de sous-agent : modèle, prompt système et sous-ensemble d'outils.
///
/// Distinct des agents CLI de la flotte : un profil ne lance aucun binaire, il
/// configure la boucle LLM interne (`subagents.rs`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub avatar_seed: String,
    /// `None` = hériter du provider/modèle actif.
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub system_prompt: String,
    pub tools: Vec<String>,
    pub max_iterations: u32,
    pub temperature: Option<f64>,
    pub active: bool,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Charge utile de création/mise à jour d'un profil de sous-agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentProfileInput {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub avatar_seed: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub system_prompt: String,
    pub tools: Vec<String>,
    pub max_iterations: u32,
    pub temperature: Option<f64>,
    pub active: bool,
    pub sort_order: i64,
}

/// Rôle / template de sous-agent spécialisé (v2.6.0).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub tools: Vec<String>,
    pub max_iterations: u32,
    pub default_model: Option<String>,
    pub icon: String,
    pub is_preset: bool,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Charge utile de création/mise à jour d'un template de sous-agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentTemplateInput {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub tools: Vec<String>,
    pub max_iterations: u32,
    pub default_model: Option<String>,
    pub icon: String,
    pub sort_order: i64,
}

/// Bornes du parallélisme des sous-agents (1 à 8 simultanés).
pub const SUBAGENT_PARALLEL_MIN: u32 = 1;
pub const SUBAGENT_PARALLEL_MAX: u32 = 8;
pub const SUBAGENT_PARALLEL_DEFAULT: u32 = 4;
/// Réglage SQLite du parallélisme maximal des sous-agents.
pub const SUBAGENT_PARALLEL_KEY: &str = "subagents.maxParallel";

/// Prompt réutilisable de la bibliothèque.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    pub id: String,
    pub title: String,
    pub content: String,
    pub tags: Vec<String>,
    pub category: String,
    pub favorite: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Charge utile de création/mise à jour d'un prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptInput {
    pub id: Option<String>,
    pub title: String,
    pub content: String,
    pub tags: Vec<String>,
    pub category: String,
    pub favorite: bool,
}

/// Automatisation planifiée (cron, intervalle, connecteur ou fichier).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Automation {
    pub id: String,
    pub name: String,
    pub description: String,
    pub prompt: String,
    pub profile_id: Option<String>,
    /// `cron`, `interval`, `connector` ou `file`.
    pub trigger_kind: String,
    pub trigger_config: serde_json::Value,
    pub enabled: bool,
    pub cursor: Option<String>,
    pub next_run_at: Option<i64>,
    pub last_run_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Charge utile de création/mise à jour d'une automatisation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationInput {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub prompt: String,
    pub profile_id: Option<String>,
    pub trigger_kind: String,
    pub trigger_config: serde_json::Value,
    pub enabled: bool,
    /// Prochaine exécution calculée par l'appelant (cron/intervalle).
    #[serde(default)]
    pub next_run_at: Option<i64>,
}

/// Exécution d'une automatisation (historique).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationRun {
    pub id: String,
    pub automation_id: String,
    pub automation_name: String,
    /// Origine : `manual`, `schedule`, `connector` ou `file`.
    pub trigger: String,
    /// `queued`, `running`, `done`, `failed` ou `stopped`.
    pub status: String,
    pub summary: String,
    pub error: Option<String>,
    pub started_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub duration_ms: Option<i64>,
    pub created_at: i64,
}

/// Entrée de la file d'attente persistée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationQueueItem {
    pub id: String,
    pub automation_id: String,
    pub trigger: String,
    pub scheduled_for: i64,
    pub created_at: i64,
}

/// Limite de longueur du prompt système d'un profil (caractères).
pub const SUBAGENT_PROMPT_MAX_CHARS: usize = 8_000;
/// Bornes du budget d'itérations d'un profil.
pub const SUBAGENT_ITERATIONS_MIN: u32 = 1;
pub const SUBAGENT_ITERATIONS_MAX: u32 = 50;
/// Longueur maximale du prompt d'une automatisation.
pub const AUTOMATION_PROMPT_MAX_CHARS: usize = 8_000;
/// Longueur maximale du contenu d'un prompt de bibliothèque.
pub const PROMPT_CONTENT_MAX_CHARS: usize = 20_000;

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
        let existing_version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap_or(0);
        if existing_version > 0 && existing_version < SCHEMA_VERSION {
            // Sauvegarde automatique avant toute migration future, avec
            // rotation des 3 dernières sauvegardes dans `<data_dir>/backups/`.
            let _ = Self::pre_migration_backup(&connection, path, existing_version);
        }
        Self::prepare(connection)
    }

    pub fn open_in_memory() -> Result<Self, MemoryError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(connection: Connection) -> Result<Self, MemoryError> {
        // Le verrou global `Mutex<Connection>` peut être tenu plusieurs
        // centaines de millisecondes quand un agent écrit sa sortie pendant que
        // le processeur est saturé : on laisse SQLite réessayer au lieu de
        // renvoyer immédiatement `SQLITE_BUSY`.
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        let db = Self {
            connection: Mutex::new(connection),
        };
        db.migrate()?;
        let _ = db.seed_presets()?;
        let _ = db.seed_subagent_templates()?;
        Ok(db)
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, MemoryError> {
        self.connection
            .lock()
            .map_err(|error| MemoryError::Poisoned(error.to_string()))
    }

    fn migrate(&self) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        Self::migrate_connection(&connection)
    }

    /// Applique les migrations manquantes sur une connexion donnée (partagé
    /// avec la restauration d'instantané).
    pub(crate) fn migrate_connection(connection: &Connection) -> Result<(), MemoryError> {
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
        if version < 17 {
            connection.execute_batch(MIGRATION_V17)?;
        }
        if version < 18 {
            connection.execute_batch(MIGRATION_V18)?;
        }
        if version < 19 {
            connection.execute_batch(MIGRATION_V19)?;
        }
        if version < 20 {
            Self::migrate_v20(connection)?;
        }
        if version < 21 {
            Self::migrate_v21(connection)?;
        }
        if version < 22 {
            Self::migrate_v22(connection)?;
        }
        if version < 24 {
            Self::migrate_v24(connection)?;
        }
        if version < 25 {
            Self::migrate_v25(connection)?;
        }
        if version < 26 {
            Self::migrate_v26(connection)?;
        }
        if version < 27 {
            Self::migrate_v27(connection)?;
        }
        if version < 28 {
            Self::migrate_v28(connection)?;
        }
        if version < 29 {
            Self::migrate_v29(connection)?;
        }
        if version < 30 {
            Self::migrate_v30(connection)?;
        }
        if version < 31 {
            Self::migrate_v31(connection)?;
        }
        if version < 32 {
            Self::migrate_v32(connection)?;
        }
        if version < 33 {
            Self::migrate_v33(connection)?;
        }
        if version < 34 {
            Self::migrate_v34(connection)?;
        }
        connection.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        Ok(())
    }

    /// Migration v20 idempotente : colonnes conditionnelles + tables v20.
    fn migrate_v20(connection: &Connection) -> Result<(), MemoryError> {
        let add_column = |table: &str, column: &str, definition: &str| -> Result<(), MemoryError> {
            let mut statement = connection.prepare(&format!("PRAGMA table_info({table})"))?;
            let exists = statement
                .query_map([], |row| row.get::<_, String>(1))?
                .filter_map(Result::ok)
                .any(|name| name == column);
            if !exists {
                connection.execute_batch(&format!(
                    "ALTER TABLE {table} ADD COLUMN {column} {definition};"
                ))?;
            }
            Ok(())
        };
        for (column, definition) in [
            ("provider_id", "TEXT"),
            ("memory_enabled", "INTEGER NOT NULL DEFAULT 1"),
            ("temperature", "REAL"),
            ("max_tokens", "INTEGER"),
            ("top_p", "REAL"),
            ("voice_id", "TEXT"),
            ("status", "TEXT NOT NULL DEFAULT 'active'"),
        ] {
            add_column("bots", column, definition)?;
        }
        for (column, definition) in [
            ("pinned", "INTEGER NOT NULL DEFAULT 0"),
            ("updated_at", "INTEGER NOT NULL DEFAULT 0"),
        ] {
            add_column("memories", column, definition)?;
        }
        connection
            .execute_batch("UPDATE memories SET updated_at = created_at WHERE updated_at = 0;")?;
        connection.execute_batch(MIGRATION_V20)?;
        Ok(())
    }

    /// Migration v21 idempotente : colonnes de reprise/diagnostic + conversations.
    fn migrate_v21(connection: &Connection) -> Result<(), MemoryError> {
        let add_column = |table: &str, column: &str, definition: &str| -> Result<(), MemoryError> {
            let mut statement = connection.prepare(&format!("PRAGMA table_info({table})"))?;
            let exists = statement
                .query_map([], |row| row.get::<_, String>(1))?
                .filter_map(Result::ok)
                .any(|name| name == column);
            if !exists {
                connection.execute_batch(&format!(
                    "ALTER TABLE {table} ADD COLUMN {column} {definition};"
                ))?;
            }
            Ok(())
        };
        for (column, definition) in [
            ("error_code", "TEXT"),
            ("retry_count", "INTEGER NOT NULL DEFAULT 0"),
            ("next_retry_at", "INTEGER"),
            ("last_sync_items", "INTEGER NOT NULL DEFAULT 0"),
        ] {
            add_column("connections", column, definition)?;
        }
        for (column, definition) in [
            ("items", "INTEGER NOT NULL DEFAULT 0"),
            ("kind", "TEXT NOT NULL DEFAULT 'event'"),
        ] {
            add_column("connection_logs", column, definition)?;
        }
        connection.execute_batch(MIGRATION_V21)?;
        Ok(())
    }

    /// Migration v22 : retrait du connecteur Obsidian (données et config non
    /// secrètes supprimées ; le secret du trousseau est purgé par l'app).
    fn migrate_v22(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(
            "DELETE FROM connection_conversations WHERE connection_id = 'obsidian';
             DELETE FROM connection_events WHERE connection_id = 'obsidian';
             DELETE FROM connection_logs WHERE connection_id = 'obsidian';
             DELETE FROM connections WHERE id = 'obsidian';
             DELETE FROM settings WHERE key LIKE 'connection.obsidian.%';",
        )?;
        Ok(())
    }

    /// Migration v24 idempotente : nettoie les tables d'outils externes retirées.
    fn migrate_v24(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(MIGRATION_V24)?;
        Ok(())
    }

    /// Migration v25 idempotente : tâches de flotte planifiées (DAG).
    fn migrate_v25(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(MIGRATION_V25)?;
        Ok(())
    }

    /// Migration v27 idempotente : persistance des sous-agents.
    fn migrate_v27(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(MIGRATION_V27)?;
        Ok(())
    }

    /// Migration v30 idempotente : embeddings des souvenirs utilisateur et
    /// index FTS5 pour la fusion RRF (rappel sémantique + lexical).
    fn migrate_v30(connection: &Connection) -> Result<(), MemoryError> {
        let add_column = |table: &str, column: &str, definition: &str| -> Result<(), MemoryError> {
            let mut statement = connection.prepare(&format!("PRAGMA table_info({table})"))?;
            let exists = statement
                .query_map([], |row| row.get::<_, String>(1))?
                .filter_map(Result::ok)
                .any(|name| name == column);
            drop(statement);
            if !exists {
                connection.execute_batch(&format!(
                    "ALTER TABLE {table} ADD COLUMN {column} {definition};"
                ))?;
            }
            Ok(())
        };
        add_column("user_memories", "embedding", "BLOB")?;
        add_column("user_memories", "embed_model", "TEXT")?;
        add_column("tool_calls", "injection_severity", "INTEGER")?;
        add_column("tool_calls", "injection_excerpt", "TEXT")?;
        add_column("agent_runs", "cost_usd", "REAL NOT NULL DEFAULT 0")?;
        add_column("subagent_runs", "provider_id", "TEXT")?;
        add_column("subagent_runs", "model", "TEXT")?;
        connection.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_user_memories_embed_model
                ON user_memories(embed_model);",
        )?;
        let fts_exists: bool = connection.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM sqlite_master
                WHERE type = 'table' AND name = 'user_memories_fts'
             )",
            [],
            |row| row.get::<_, i64>(0),
        )? != 0;
        connection.execute_batch(
            "CREATE VIRTUAL TABLE IF NOT EXISTS user_memories_fts USING fts5(
                content,
                content='user_memories',
                content_rowid='rowid',
                tokenize=\"unicode61 remove_diacritics 2\"
            );
            CREATE TRIGGER IF NOT EXISTS user_memories_fts_ai AFTER INSERT ON user_memories BEGIN
                INSERT INTO user_memories_fts(rowid, content) VALUES (new.rowid, new.content);
            END;
            CREATE TRIGGER IF NOT EXISTS user_memories_fts_ad AFTER DELETE ON user_memories BEGIN
                INSERT INTO user_memories_fts(user_memories_fts, rowid, content)
                VALUES ('delete', old.rowid, old.content);
            END;
            CREATE TRIGGER IF NOT EXISTS user_memories_fts_au AFTER UPDATE OF content ON user_memories BEGIN
                INSERT INTO user_memories_fts(user_memories_fts, rowid, content)
                VALUES ('delete', old.rowid, old.content);
                INSERT INTO user_memories_fts(rowid, content) VALUES (new.rowid, new.content);
            END;",
        )?;
        if !fts_exists {
            connection.execute_batch(
                "INSERT INTO user_memories_fts(user_memories_fts) VALUES ('rebuild');",
            )?;
        }
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS fleet_replans (
                id             TEXT PRIMARY KEY,
                run_id         TEXT NOT NULL,
                failed_task_id TEXT NOT NULL,
                error          TEXT NOT NULL DEFAULT '',
                tasks          TEXT NOT NULL DEFAULT '[]',
                created_at     INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_fleet_replans_run
                ON fleet_replans(run_id, created_at);
            CREATE TABLE IF NOT EXISTS message_rag_sources (
                message_id  TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
                document_id TEXT NOT NULL,
                name        TEXT NOT NULL,
                path        TEXT NOT NULL,
                chunk_id    TEXT NOT NULL,
                seq         INTEGER NOT NULL DEFAULT 0,
                page        INTEGER,
                section     TEXT,
                score       REAL NOT NULL DEFAULT 0,
                created_at  INTEGER NOT NULL,
                PRIMARY KEY (message_id, chunk_id)
            );
            CREATE INDEX IF NOT EXISTS idx_message_rag_sources_message
                ON message_rag_sources(message_id);",
        )?;
        Ok(())
    }

    /// Migration v32 idempotente : métadonnées sociales de la galerie
    /// (preset, plateforme, prompt utilisé, source/groupes de déclinaison).
    fn migrate_v32(connection: &Connection) -> Result<(), MemoryError> {
        let add_column = |table: &str, column: &str, definition: &str| -> Result<(), MemoryError> {
            let mut statement = connection.prepare(&format!("PRAGMA table_info({table})"))?;
            let exists = statement
                .query_map([], |row| row.get::<_, String>(1))?
                .filter_map(Result::ok)
                .any(|name| name == column);
            drop(statement);
            if !exists {
                connection.execute_batch(&format!(
                    "ALTER TABLE {table} ADD COLUMN {column} {definition};"
                ))?;
            }
            Ok(())
        };
        add_column("images", "preset_id", "TEXT")?;
        add_column("images", "platform", "TEXT")?;
        add_column("images", "prompt_used", "TEXT")?;
        add_column("images", "source_image_id", "TEXT")?;
        add_column("images", "group_id", "TEXT")?;
        connection.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_images_group ON images(group_id);
             CREATE INDEX IF NOT EXISTS idx_images_platform ON images(platform);
             CREATE TABLE IF NOT EXISTS image_jobs (
                id               TEXT PRIMARY KEY,
                kind             TEXT NOT NULL DEFAULT 'derivation',
                status           TEXT NOT NULL DEFAULT 'queued',
                source_image_id  TEXT,
                prompt           TEXT NOT NULL DEFAULT '',
                group_id         TEXT NOT NULL,
                total            INTEGER NOT NULL DEFAULT 0,
                completed        INTEGER NOT NULL DEFAULT 0,
                error            TEXT,
                chat_provider_id TEXT,
                chat_model       TEXT,
                created_at       INTEGER NOT NULL,
                updated_at       INTEGER NOT NULL,
                finished_at      INTEGER
             );
             CREATE INDEX IF NOT EXISTS idx_image_jobs_created
                ON image_jobs(created_at DESC);
             CREATE INDEX IF NOT EXISTS idx_image_jobs_status
                ON image_jobs(status);
             CREATE TABLE IF NOT EXISTS image_job_items (
                id          TEXT PRIMARY KEY,
                job_id      TEXT NOT NULL REFERENCES image_jobs(id) ON DELETE CASCADE,
                preset_id   TEXT NOT NULL,
                platform    TEXT NOT NULL DEFAULT '',
                strategy    TEXT NOT NULL DEFAULT 'derive',
                width       INTEGER NOT NULL,
                height      INTEGER NOT NULL,
                anchor      TEXT NOT NULL DEFAULT 'center',
                prompt_used TEXT,
                status      TEXT NOT NULL DEFAULT 'queued',
                image_id    TEXT,
                error       TEXT,
                position    INTEGER NOT NULL DEFAULT 0,
                created_at  INTEGER NOT NULL,
                updated_at  INTEGER NOT NULL,
                finished_at INTEGER
             );
             CREATE INDEX IF NOT EXISTS idx_image_job_items_job
                ON image_job_items(job_id, position, id);",
        )?;
        Ok(())
    }

    /// Migration v33 idempotente : état JSON des missions internes du chat.
    fn migrate_v33(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS missions (
                id         TEXT PRIMARY KEY,
                state      TEXT NOT NULL,
                updated_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_missions_updated
                ON missions(updated_at DESC);",
        )?;
        Ok(())
    }

    /// Migration v34 idempotente : registre des appels LLM d'orchestration
    /// (planificateur, vérificateur, replan, revue de merge).
    fn migrate_v34(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS orchestration_calls (
                id            TEXT PRIMARY KEY,
                kind          TEXT NOT NULL,
                mission_id    TEXT,
                session_id    TEXT,
                provider_id   TEXT NOT NULL DEFAULT '',
                model         TEXT NOT NULL DEFAULT '',
                prompt_tokens INTEGER NOT NULL DEFAULT 0,
                eval_tokens   INTEGER NOT NULL DEFAULT 0,
                cost_usd      REAL NOT NULL DEFAULT 0,
                duration_ms   INTEGER,
                created_at    INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_orchestration_calls_created
                ON orchestration_calls(created_at);
             CREATE INDEX IF NOT EXISTS idx_orchestration_calls_mission
                ON orchestration_calls(mission_id);",
        )?;
        Ok(())
    }

    /// Migration v31 idempotente : comptes YouTube (métadonnées non secrètes),
    /// quota YouTube, jobs et assets du Studio vidéo.
    fn migrate_v31(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS youtube_accounts (
                channel_id   TEXT PRIMARY KEY,
                title        TEXT NOT NULL,
                scopes       TEXT NOT NULL DEFAULT '',
                connected_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS youtube_quota_usage (
                date    TEXT NOT NULL,
                method  TEXT NOT NULL,
                calls   INTEGER NOT NULL DEFAULT 0,
                units   INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (date, method)
            );
            CREATE TABLE IF NOT EXISTS studio_jobs (
                id              TEXT PRIMARY KEY,
                kind            TEXT NOT NULL,
                status          TEXT NOT NULL,
                title           TEXT NOT NULL DEFAULT '',
                storyboard_path TEXT,
                output_path     TEXT,
                progress_pct    REAL NOT NULL DEFAULT 0,
                error           TEXT,
                created_at      INTEGER NOT NULL,
                updated_at      INTEGER NOT NULL,
                finished_at     INTEGER
            );
            CREATE INDEX IF NOT EXISTS idx_studio_jobs_created
                ON studio_jobs(created_at DESC);
            CREATE INDEX IF NOT EXISTS idx_studio_jobs_status
                ON studio_jobs(status);
            CREATE TABLE IF NOT EXISTS studio_assets (
                id           INTEGER PRIMARY KEY AUTOINCREMENT,
                job_id       TEXT NOT NULL REFERENCES studio_jobs(id) ON DELETE CASCADE,
                kind         TEXT NOT NULL,
                scene_index  INTEGER,
                path         TEXT NOT NULL,
                duration_s   REAL
            );
            CREATE INDEX IF NOT EXISTS idx_studio_assets_job
                ON studio_assets(job_id, scene_index, id);",
        )?;
        Ok(())
    }

    /// Migration v29 idempotente : résumés glissants de sessions.
    fn migrate_v29(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS session_summaries (
                session_id TEXT PRIMARY KEY,
                summary    TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );",
        )?;
        Ok(())
    }

    /// Migration v28 idempotente : classe d'erreur des appels d'outils.
    fn migrate_v28(connection: &Connection) -> Result<(), MemoryError> {
        let mut statement = connection.prepare("PRAGMA table_info(tool_calls)")?;
        let exists = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .filter_map(Result::ok)
            .any(|name| name == "error_class");
        drop(statement);
        if !exists {
            connection.execute_batch("ALTER TABLE tool_calls ADD COLUMN error_class TEXT;")?;
        }
        Ok(())
    }

    /// Migration v26 idempotente : le cache d'embeddings est scoping par
    /// provider + modèle + dimension (recréation non destructive de la table).
    fn migrate_v26(connection: &Connection) -> Result<(), MemoryError> {
        let mut statement = connection.prepare("PRAGMA table_info(embedding_cache)")?;
        let has_provider = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .filter_map(Result::ok)
            .any(|name| name == "provider");
        drop(statement);
        if !has_provider {
            connection.execute_batch(
                "CREATE TABLE IF NOT EXISTS embedding_cache_v26 (
                    content_hash TEXT NOT NULL,
                    provider     TEXT NOT NULL DEFAULT 'local',
                    model        TEXT NOT NULL,
                    dim          INTEGER NOT NULL,
                    vector       BLOB NOT NULL,
                    created_at   INTEGER NOT NULL,
                    PRIMARY KEY (content_hash, provider, model)
                );
                INSERT OR IGNORE INTO embedding_cache_v26
                    (content_hash, provider, model, dim, vector, created_at)
                    SELECT content_hash, 'local', model, dim, vector, created_at
                    FROM embedding_cache;
                DROP TABLE IF EXISTS embedding_cache;
                ALTER TABLE embedding_cache_v26 RENAME TO embedding_cache;",
            )?;
        }
        Ok(())
    }

    /// Installe les bots prédéfinis manquants sans écraser l'existant.
    fn seed_presets(&self) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let now = now_ms();
        let mut restored = 0usize;
        for preset in glm_core::PRESET_BOTS {
            restored += connection.execute(
                "INSERT OR IGNORE INTO bots
                    (id, name, persona, avatar_seed, avatar_palette, model, provider_id,
                     tools, skills, memory_scope, memory_enabled, temperature, max_tokens,
                     top_p, voice_id, status, is_preset, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, NULL, NULL, NULL, '[]', '[]', 'session', 1,
                         NULL, NULL, NULL, NULL, 'active', 1, ?5, ?5)",
                params![
                    preset.id,
                    preset.name,
                    preset.persona,
                    preset.avatar_seed,
                    now
                ],
            )?;
        }
        Ok(restored)
    }

    /// Restaure les bots prédéfinis supprimés (n'écrase jamais une ligne
    /// existante, même modifiée par l'utilisateur).
    pub fn restore_builtin_bots(&self) -> Result<usize, MemoryError> {
        self.seed_presets()
    }

    pub fn schema_version(&self) -> Result<i64, MemoryError> {
        let connection = self.lock()?;
        Ok(connection.query_row("PRAGMA user_version", [], |row| row.get(0))?)
    }

    // ---- Import de conversations (M14) ---------------------------------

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
            "SELECT id, name, persona, avatar_seed, avatar_palette, model, provider_id, tools, skills,
                    memory_scope, memory_enabled, temperature, max_tokens, top_p, voice_id,
                    status, is_preset, created_at, updated_at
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
                "SELECT id, name, persona, avatar_seed, avatar_palette, model, provider_id, tools, skills,
                    memory_scope, memory_enabled, temperature, max_tokens, top_p, voice_id,
                    status, is_preset, created_at, updated_at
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
        self.save_bot(&BotInput {
            id: None,
            name: name.to_string(),
            persona: persona.to_string(),
            avatar_seed: Some(avatar_seed.to_string()),
            model: model.map(str::to_string),
            provider_id: None,
            tools: Vec::new(),
            skills: Vec::new(),
            memory_enabled: true,
            temperature: None,
            max_tokens: None,
            top_p: None,
            voice_id: None,
        })
    }

    pub fn update_bot(
        &self,
        id: &str,
        name: &str,
        persona: &str,
        avatar_seed: &str,
        model: Option<&str>,
    ) -> Result<Bot, MemoryError> {
        let current = self.require_bot(id)?;
        self.save_bot(&BotInput {
            id: Some(id.to_string()),
            name: name.to_string(),
            persona: persona.to_string(),
            avatar_seed: Some(avatar_seed.to_string()),
            model: model.map(str::to_string),
            provider_id: current.provider_id,
            tools: current.tools,
            skills: current.skills,
            memory_enabled: current.memory_enabled,
            temperature: current.temperature,
            max_tokens: current.max_tokens,
            top_p: current.top_p,
            voice_id: current.voice_id,
        })
    }

    /// Crée ou met à jour un bot avec tous ses réglages (sans aucun secret).
    pub fn save_bot(&self, input: &BotInput) -> Result<Bot, MemoryError> {
        let name = input.name.trim();
        let persona = input.persona.trim();
        if name.is_empty() {
            return Err(MemoryError::Invalid("nom de bot vide".into()));
        }
        if persona.is_empty() {
            return Err(MemoryError::Invalid("persona vide".into()));
        }
        if persona.chars().count() > 16_000 {
            return Err(MemoryError::Invalid(
                "persona trop longue (16 000 caractères maximum)".into(),
            ));
        }
        let temperature = input.temperature;
        if let Some(value) = temperature {
            if !(0.0..=2.0).contains(&value) {
                return Err(MemoryError::Invalid(
                    "température bornée entre 0 et 2".into(),
                ));
            }
        }
        let top_p = input.top_p;
        if let Some(value) = top_p {
            if !(0.0..=1.0).contains(&value) {
                return Err(MemoryError::Invalid("top_p borné entre 0 et 1".into()));
            }
        }
        if let Some(value) = input.max_tokens {
            if !(1..=200_000).contains(&value) {
                return Err(MemoryError::Invalid(
                    "max_tokens borné entre 1 et 200 000".into(),
                ));
            }
        }
        let provider_id = input
            .provider_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let model = input
            .model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let voice_id = input
            .voice_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let tools = glm_core::normalize_allowlist(&input.tools);
        let skills = glm_core::normalize_allowlist(&input.skills);
        let now = now_ms();
        let connection = self.lock()?;
        let existing = match input.id.as_deref() {
            Some(id) => connection
                .query_row(
                    "SELECT id, avatar_seed, avatar_palette, memory_scope, status,
                            is_preset, created_at
                     FROM bots WHERE id = ?1",
                    [id],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, String>(4)?,
                            row.get::<_, i64>(5)? != 0,
                            row.get::<_, i64>(6)?,
                        ))
                    },
                )
                .optional()?,
            None => None,
        };
        let (id, avatar_seed, avatar_palette, memory_scope, status, is_preset, created_at) =
            match existing {
                Some((id, seed, palette, scope, status, is_preset, created_at)) => (
                    id,
                    input
                        .avatar_seed
                        .as_deref()
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .map(str::to_string)
                        .unwrap_or(seed),
                    palette,
                    scope,
                    status,
                    is_preset,
                    created_at,
                ),
                None => (
                    input
                        .id
                        .clone()
                        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
                    input
                        .avatar_seed
                        .as_deref()
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .unwrap_or("dot")
                        .to_string(),
                    None,
                    "session".to_string(),
                    "active".to_string(),
                    false,
                    now,
                ),
            };
        let tools_json = serde_json::to_string(&tools).unwrap_or_else(|_| "[]".into());
        let skills_json = serde_json::to_string(&skills).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT INTO bots
                (id, name, persona, avatar_seed, avatar_palette, model, provider_id,
                 tools, skills, memory_scope, memory_enabled, temperature, max_tokens,
                 top_p, voice_id, status, is_preset, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                     ?16, ?17, ?18, ?19)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                persona = excluded.persona,
                avatar_seed = excluded.avatar_seed,
                model = excluded.model,
                provider_id = excluded.provider_id,
                tools = excluded.tools,
                skills = excluded.skills,
                memory_enabled = excluded.memory_enabled,
                temperature = excluded.temperature,
                max_tokens = excluded.max_tokens,
                top_p = excluded.top_p,
                voice_id = excluded.voice_id,
                updated_at = excluded.updated_at",
            params![
                id,
                name,
                persona,
                avatar_seed,
                avatar_palette,
                model,
                provider_id,
                tools_json,
                skills_json,
                memory_scope,
                if input.memory_enabled { 1 } else { 0 },
                temperature,
                input.max_tokens.map(|value| value as i64),
                top_p,
                voice_id,
                status,
                if is_preset { 1 } else { 0 },
                created_at,
                now
            ],
        )?;
        drop(connection);
        self.require_bot(&id)
    }

    pub fn delete_bot(&self, id: &str) -> Result<(), MemoryError> {
        let _ = self.require_bot(id)?;
        let connection = self.lock()?;
        let fallback: String = connection
            .query_row(
                "SELECT id FROM bots WHERE id != ?1
                 ORDER BY (id = ?2) DESC, is_preset DESC, created_at ASC LIMIT 1",
                params![id, glm_core::DEFAULT_BOT_ID],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or_else(|| glm_core::DEFAULT_BOT_ID.to_string());
        connection.execute(
            "UPDATE sessions SET bot_id = ?2 WHERE bot_id = ?1",
            params![id, fallback],
        )?;
        connection.execute("DELETE FROM memories WHERE bot_id = ?1", [id])?;
        connection.execute("DELETE FROM bots WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Statistiques agrégées d'un bot (messages, tokens, coût, providers),
    /// incluant les missions exécutées comme sous-agent (`delegate_to_bot`).
    pub fn bot_stats(&self, bot_id: &str) -> Result<BotStats, MemoryError> {
        let connection = self.lock()?;
        let mut stats = {
            let mut statement = connection.prepare(
                "SELECT COUNT(m.id),
                        COALESCE(SUM(m.tokens_in), 0),
                        COALESCE(SUM(m.tokens_out), 0),
                        COALESCE(SUM(m.cost_usd), 0.0),
                        MAX(m.created_at),
                        GROUP_CONCAT(DISTINCT COALESCE(p.name, m.provider_id))
                 FROM sessions s
                 LEFT JOIN messages m ON m.session_id = s.id
                 LEFT JOIN providers p ON p.id = m.provider_id
                 WHERE s.bot_id = ?1",
            )?;
            statement.query_row([bot_id], |row| {
                let providers: Option<String> = row.get(5)?;
                Ok(BotStats {
                    bot_id: bot_id.to_string(),
                    messages: row.get(0)?,
                    tokens_in: row.get(1)?,
                    tokens_out: row.get(2)?,
                    cost_usd: row.get(3)?,
                    last_used_at: row.get(4)?,
                    providers: providers
                        .map(|value| {
                            let mut list: Vec<String> = value
                                .split(',')
                                .map(str::trim)
                                .filter(|entry| !entry.is_empty())
                                .map(str::to_string)
                                .collect();
                            list.sort();
                            list.dedup();
                            list
                        })
                        .unwrap_or_default(),
                })
            })?
        };
        let template_id = format!("{}{bot_id}", crate::SUBAGENT_BOT_PREFIX);
        let mut statement = connection.prepare(
            "SELECT COUNT(*),
                    COALESCE(SUM(r.tokens_in), 0),
                    COALESCE(SUM(r.tokens_out), 0),
                    COALESCE(SUM(r.cost_usd), 0.0),
                    MAX(r.created_at),
                    GROUP_CONCAT(DISTINCT COALESCE(p.name, r.provider_id))
             FROM subagent_runs r
             LEFT JOIN providers p ON p.id = r.provider_id
             WHERE r.template_id = ?1",
        )?;
        let (runs, tokens_in, tokens_out, cost_usd, last_used_at, providers): (
            i64,
            i64,
            i64,
            f64,
            Option<i64>,
            Option<String>,
        ) = statement.query_row([template_id], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        })?;
        stats.messages += runs;
        stats.tokens_in += tokens_in;
        stats.tokens_out += tokens_out;
        stats.cost_usd += cost_usd;
        stats.last_used_at = match (stats.last_used_at, last_used_at) {
            (Some(left), Some(right)) => Some(left.max(right)),
            (left, right) => left.or(right),
        };
        if let Some(joined) = providers {
            for provider in joined
                .split(',')
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
            {
                if !stats.providers.iter().any(|existing| existing == provider) {
                    stats.providers.push(provider.to_string());
                }
            }
            stats.providers.sort();
        }
        Ok(stats)
    }

    pub fn bot_stats_list(&self) -> Result<Vec<BotStats>, MemoryError> {
        let bots = self.list_bots()?;
        let mut stats = Vec::with_capacity(bots.len());
        for bot in bots {
            stats.push(self.bot_stats(&bot.id)?);
        }
        Ok(stats)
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
        let now = now_ms();
        let item = MemoryItem {
            id: uuid::Uuid::new_v4().to_string(),
            content: content.to_string(),
            scope: scope.to_string(),
            bot_id: bot_id.map(str::to_string),
            session_id: session_id.map(str::to_string),
            pinned: false,
            created_at: now,
            updated_at: now,
        };
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO memories
                (id, content, scope, bot_id, session_id, pinned, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?6)",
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
            "SELECT id, content, scope, bot_id, session_id, pinned, created_at, updated_at
             FROM memories ORDER BY pinned DESC, created_at DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], map_memory)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Mémoire d'un bot uniquement (jamais la mémoire utilisateur).
    pub fn list_bot_memories(
        &self,
        bot_id: &str,
        query: Option<&str>,
        limit: u32,
    ) -> Result<Vec<MemoryItem>, MemoryError> {
        let connection = self.lock()?;
        let needle = query.map(normalize_user_memory).unwrap_or_default();
        // Filtre en Rust pour rester compatible avec toutes les versions SQLite.
        let mut statement = connection.prepare(
            "SELECT id, content, scope, bot_id, session_id, pinned, created_at, updated_at
             FROM memories
             WHERE bot_id = ?1
             ORDER BY pinned DESC, updated_at DESC, created_at DESC
             LIMIT ?2",
        )?;
        let rows = statement.query_map(
            params![bot_id, limit.saturating_mul(4).max(limit)],
            map_memory,
        )?;
        let mut items = Vec::new();
        for row in rows {
            let item = row?;
            if needle.is_empty() || normalize_user_memory(&item.content).contains(&needle) {
                items.push(item);
            }
            if items.len() >= limit as usize {
                break;
            }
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

    pub fn update_memory(&self, id: &str, content: &str) -> Result<MemoryItem, MemoryError> {
        let content = content.trim();
        if content.is_empty() {
            return Err(MemoryError::Invalid("mémoire vide".into()));
        }
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE memories SET content = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, content, now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::MemoryNotFound(id.to_string()));
        }
        let item = connection.query_row(
            "SELECT id, content, scope, bot_id, session_id, pinned, created_at, updated_at
             FROM memories WHERE id = ?1",
            [id],
            map_memory,
        )?;
        Ok(item)
    }

    pub fn toggle_memory_pin(&self, id: &str) -> Result<bool, MemoryError> {
        let connection = self.lock()?;
        let current: i64 = connection
            .query_row("SELECT pinned FROM memories WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?
            .ok_or_else(|| MemoryError::MemoryNotFound(id.to_string()))?;
        let next = if current == 0 { 1 } else { 0 };
        connection.execute(
            "UPDATE memories SET pinned = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, next, now_ms()],
        )?;
        Ok(next != 0)
    }

    pub fn clear_bot_memories(&self, bot_id: &str) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let deleted = connection.execute("DELETE FROM memories WHERE bot_id = ?1", [bot_id])?;
        Ok(deleted)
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
            "SELECT m.id, m.content, m.scope, m.bot_id, m.session_id, m.pinned,
                    m.created_at, m.updated_at
             FROM memories_fts f JOIN memories m ON m.rowid = f.rowid
             WHERE memories_fts MATCH ?1
               AND (m.scope = 'global' OR m.bot_id = ?2)
             ORDER BY m.pinned DESC, bm25(memories_fts) LIMIT ?3",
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

    /// Stocke (ou remplace) l'embedding d'un souvenir utilisateur.
    pub fn user_memory_set_embedding(
        &self,
        id: &str,
        embed_model: &str,
        embedding: &[f32],
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE user_memories SET embedding = ?2, embed_model = ?3 WHERE id = ?1",
            params![id, vector_to_blob(embedding), embed_model],
        )?;
        if updated == 0 {
            return Err(MemoryError::MemoryNotFound(id.to_string()));
        }
        Ok(())
    }

    /// Vecteurs stockés, éventuellement filtrés par modèle d'embedding.
    pub fn user_memory_vectors(
        &self,
        model: Option<&str>,
    ) -> Result<Vec<UserMemoryVector>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, content, category, importance, pinned, source,
                    created_at, updated_at, last_used_at, embedding, embed_model
             FROM user_memories
             WHERE embedding IS NOT NULL
               AND (?1 IS NULL OR embed_model = ?1)
             ORDER BY pinned DESC, importance DESC, updated_at DESC",
        )?;
        let rows = statement.query_map([model], |row| {
            let blob: Vec<u8> = row.get(9)?;
            Ok(UserMemoryVector {
                memory: map_user_memory(row)?,
                embedding: blob_to_vector(&blob),
                embed_model: row.get::<_, Option<String>>(10)?.unwrap_or_default(),
            })
        })?;
        let mut vectors = Vec::new();
        for row in rows {
            vectors.push(row?);
        }
        Ok(vectors)
    }

    /// Souvenirs dont l'embedding est absent ou lié à un autre modèle.
    pub fn user_memory_ids_needing_embedding(
        &self,
        model: &str,
    ) -> Result<Vec<(String, String)>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, content FROM user_memories
             WHERE embedding IS NULL OR embed_model IS NULL OR embed_model != ?1
             ORDER BY updated_at DESC",
        )?;
        let rows = statement.query_map([model], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Identifiants classés par BM25 FTS5 sur le contenu des souvenirs.
    pub fn user_memory_search_fts(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<Vec<String>, MemoryError> {
        let Some(fts) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT m.id
             FROM user_memories_fts f JOIN user_memories m ON m.rowid = f.rowid
             WHERE user_memories_fts MATCH ?1
             ORDER BY bm25(user_memories_fts), m.rowid ASC LIMIT ?2",
        )?;
        let rows = statement.query_map(params![fts, limit], |row| row.get::<_, String>(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        Ok(ids)
    }

    /// Récupère des souvenirs dans l'ordre demandé (les identifiants absents
    /// sont ignorés).
    pub fn user_memory_by_ids(&self, ids: &[String]) -> Result<Vec<UserMemory>, MemoryError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, content, category, importance, pinned, source,
                    created_at, updated_at, last_used_at
             FROM user_memories",
        )?;
        let rows = statement.query_map([], map_user_memory)?;
        let mut by_id = HashMap::new();
        for row in rows {
            let item = row?;
            by_id.insert(item.id.clone(), item);
        }
        Ok(ids
            .iter()
            .filter_map(|id| by_id.remove(id))
            .collect::<Vec<_>>())
    }

    /// Remplace les sources auto-RAG d'un message assistant.
    pub fn save_message_rag_sources(
        &self,
        message_id: &str,
        sources: &[RagSource],
    ) -> Result<(), MemoryError> {
        let now = now_ms();
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM message_rag_sources WHERE message_id = ?1",
            [message_id],
        )?;
        for source in sources {
            transaction.execute(
                "INSERT OR REPLACE INTO message_rag_sources
                    (message_id, document_id, name, path, chunk_id, seq, page, section, score, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    message_id,
                    source.document_id,
                    source.name,
                    source.path,
                    source.chunk_id,
                    source.seq,
                    source.page.map(|value| value as i64),
                    source.section,
                    source.score,
                    now
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Sources auto-RAG des messages d'une session (ordre chronologique).
    pub fn list_message_rag_sources(
        &self,
        session_id: &str,
    ) -> Result<Vec<MessageRagSource>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT s.message_id, s.document_id, s.name, s.path, s.chunk_id,
                    s.seq, s.page, s.section, s.score
             FROM message_rag_sources s
             JOIN messages m ON m.id = s.message_id
             WHERE m.session_id = ?1
             ORDER BY m.seq ASC, s.seq ASC",
        )?;
        let rows = statement.query_map([session_id], |row| {
            Ok(MessageRagSource {
                message_id: row.get(0)?,
                source: RagSource {
                    document_id: row.get(1)?,
                    name: row.get(2)?,
                    path: row.get(3)?,
                    chunk_id: row.get(4)?,
                    seq: row.get(5)?,
                    page: row.get::<_, Option<i64>>(6)?.map(|value| value as u32),
                    section: row.get(7)?,
                    score: row.get(8)?,
                },
            })
        })?;
        let mut sources = Vec::new();
        for row in rows {
            sources.push(row?);
        }
        Ok(sources)
    }

    /// Compteurs de l'index mémoire utilisateur : (total, avec embedding).
    pub fn user_memory_index_stats(&self) -> Result<(u64, u64), MemoryError> {
        let connection = self.lock()?;
        let total: i64 =
            connection.query_row("SELECT COUNT(*) FROM user_memories", [], |row| row.get(0))?;
        let embedded: i64 = connection.query_row(
            "SELECT COUNT(*) FROM user_memories WHERE embedding IS NOT NULL",
            [],
            |row| row.get(0),
        )?;
        Ok((total as u64, embedded as u64))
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
        let cli = std::path::Path::new(executable)
            .parent()
            .map(|directory| directory.join("glm"))
            .filter(|path| path.is_file())
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| "glm".to_string());
        let youtube_args =
            serde_json::to_string(&["mcp", "serve-youtube"]).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('glm-youtube', 'YouTube', ?1, ?2, '{}', 'stdio', 1, ?3)",
            params![&cli, youtube_args, now],
        )?;
        let studio_args =
            serde_json::to_string(&["mcp", "serve-studio"]).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('glm-studio', 'Studio vidéo', ?1, ?2, '{}', 'stdio', 1, ?3)",
            params![&cli, studio_args, now],
        )?;
        let context7_args =
            serde_json::to_string(&["-y", "@upstash/context7-mcp"]).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('context7', 'Context7 (docs à jour)', 'npx', ?1, '{}', 'stdio', 1, ?2)",
            params![context7_args, now],
        )?;
        let sequential_thinking_args =
            serde_json::to_string(&["-y", "@modelcontextprotocol/server-sequential-thinking"])
                .unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('sequential-thinking', 'Sequential Thinking', 'npx', ?1, '{}', 'stdio', 1, ?2)",
            params![sequential_thinking_args, now],
        )?;
        let memory_args = serde_json::to_string(&["-y", "@modelcontextprotocol/server-memory"])
            .unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('memory', 'Memory (graphe)', 'npx', ?1, '{}', 'stdio', 1, ?2)",
            params![memory_args, now],
        )?;
        let fetch_args =
            serde_json::to_string(&["mcp-server-fetch"]).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('fetch', 'Fetch (lecture web)', 'uvx', ?1, '{}', 'stdio', 1, ?2)",
            params![fetch_args, now],
        )?;
        let git_args = serde_json::to_string(&["mcp-server-git"]).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('git', 'Git', 'uvx', ?1, '{}', 'stdio', 1, ?2)",
            params![git_args, now],
        )?;
        let time_args = serde_json::to_string(&["mcp-server-time"]).unwrap_or_else(|_| "[]".into());
        connection.execute(
            "INSERT OR IGNORE INTO mcp_servers
                (id, name, command, args, env, transport, enabled, created_at)
             VALUES ('time', 'Time (fuseaux)', 'uvx', ?1, '{}', 'stdio', 1, ?2)",
            params![time_args, now],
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

    /// Lit un vecteur du cache d'embeddings pour un provider et un modèle donnés.
    pub fn embedding_cache_get_scoped(
        &self,
        content_hash: &str,
        provider: &str,
        model: &str,
    ) -> Result<Option<Vec<f32>>, MemoryError> {
        let connection = self.lock()?;
        let blob: Option<Vec<u8>> = connection
            .query_row(
                "SELECT vector FROM embedding_cache
                 WHERE content_hash = ?1 AND provider = ?2 AND model = ?3",
                params![content_hash, provider, model],
                |row| row.get(0),
            )
            .optional()?;
        Ok(blob.map(|bytes| blob_to_vector(&bytes)))
    }

    /// Écrit un vecteur dans le cache avec provider + dimension (idempotent).
    pub fn embedding_cache_put_scoped(
        &self,
        content_hash: &str,
        provider: &str,
        model: &str,
        vector: &[f32],
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO embedding_cache (content_hash, provider, model, dim, vector, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(content_hash, provider, model) DO UPDATE SET
                dim = excluded.dim, vector = excluded.vector, created_at = excluded.created_at",
            params![
                content_hash,
                provider,
                model,
                vector.len() as i64,
                vector_to_blob(vector),
                now_ms()
            ],
        )?;
        Ok(())
    }

    /// Métadonnées (provider, dimension) d'une entrée du cache pour un modèle.
    pub fn embedding_cache_meta_for_model(
        &self,
        provider: &str,
        model: &str,
    ) -> Result<Option<(String, i64)>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT provider, dim FROM embedding_cache
                 WHERE provider = ?1 AND model = ?2 LIMIT 1",
                params![provider, model],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    /// Lit un vecteur du cache local (compatibilité API historique).
    pub fn embedding_cache_get(
        &self,
        content_hash: &str,
        model: &str,
    ) -> Result<Option<Vec<f32>>, MemoryError> {
        self.embedding_cache_get_scoped(content_hash, "local", model)
    }

    /// Écrit un vecteur dans le cache local (compatibilité API historique).
    pub fn embedding_cache_put(
        &self,
        content_hash: &str,
        model: &str,
        vector: &[f32],
    ) -> Result<(), MemoryError> {
        self.embedding_cache_put_scoped(content_hash, "local", model, vector)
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
        self.insert_image_with_metadata(
            path, prompt, provider, model, width, height, bytes, None, None, None, None, None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_image_with_metadata(
        &self,
        path: &str,
        prompt: &str,
        provider: &str,
        model: &str,
        width: u32,
        height: u32,
        bytes: u64,
        preset_id: Option<&str>,
        platform: Option<&str>,
        prompt_used: Option<&str>,
        source_image_id: Option<&str>,
        group_id: Option<&str>,
    ) -> Result<GalleryImage, MemoryError> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO images
                (id, path, prompt, provider, model, width, height, bytes, favorite, created_at,
                 preset_id, platform, prompt_used, source_image_id, group_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(path) DO UPDATE SET
                prompt = excluded.prompt,
                provider = excluded.provider,
                model = excluded.model,
                width = excluded.width,
                height = excluded.height,
                bytes = excluded.bytes,
                preset_id = excluded.preset_id,
                platform = excluded.platform,
                prompt_used = excluded.prompt_used,
                source_image_id = excluded.source_image_id,
                group_id = excluded.group_id",
            params![
                id,
                path,
                prompt,
                provider,
                model,
                width as i64,
                height as i64,
                bytes as i64,
                now,
                preset_id,
                platform,
                prompt_used,
                source_image_id,
                group_id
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

    // ---- Jobs de déclinaison d'images ----------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn create_image_job(
        &self,
        source_image_id: Option<&str>,
        prompt: &str,
        chat_provider_id: Option<&str>,
        chat_model: Option<&str>,
        items: &[NewImageJobItem],
    ) -> Result<(ImageJob, Vec<ImageJobItem>), MemoryError> {
        if items.is_empty() {
            return Err(MemoryError::Invalid(
                "un job de déclinaison exige au moins un preset".into(),
            ));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let group_id = id.clone();
        let now = now_ms();
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO image_jobs
                (id, kind, status, source_image_id, prompt, group_id, total, completed,
                 chat_provider_id, chat_model, created_at, updated_at)
             VALUES (?1, 'derivation', 'queued', ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8, ?8)",
            params![
                id,
                source_image_id,
                prompt.trim(),
                group_id,
                items.len() as i64,
                chat_provider_id,
                chat_model,
                now
            ],
        )?;
        for (position, item) in items.iter().enumerate() {
            let item_id = uuid::Uuid::new_v4().to_string();
            transaction.execute(
                "INSERT INTO image_job_items
                    (id, job_id, preset_id, platform, strategy, width, height, anchor,
                     status, position, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'queued', ?9, ?10, ?10)",
                params![
                    item_id,
                    id,
                    item.preset_id,
                    item.platform,
                    item.strategy,
                    item.width as i64,
                    item.height as i64,
                    item.anchor,
                    position as i64,
                    now
                ],
            )?;
        }
        transaction.commit()?;
        drop(connection);
        let job = self
            .get_image_job(&id)?
            .ok_or_else(|| MemoryError::Invalid("job d'images introuvable".into()))?;
        let items = self.list_image_job_items(&id)?;
        Ok((job, items))
    }

    pub fn get_image_job(&self, id: &str) -> Result<Option<ImageJob>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, kind, status, source_image_id, prompt, group_id, total, completed,
                        error, chat_provider_id, chat_model, created_at, updated_at, finished_at
                 FROM image_jobs WHERE id = ?1",
                [id],
                map_image_job,
            )
            .optional()?)
    }

    pub fn list_image_jobs(&self) -> Result<Vec<ImageJob>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, kind, status, source_image_id, prompt, group_id, total, completed,
                    error, chat_provider_id, chat_model, created_at, updated_at, finished_at
             FROM image_jobs ORDER BY created_at DESC, id DESC LIMIT 50",
        )?;
        let rows = statement.query_map([], map_image_job)?;
        let mut jobs = Vec::new();
        for row in rows {
            jobs.push(row?);
        }
        Ok(jobs)
    }

    pub fn list_image_job_items(&self, job_id: &str) -> Result<Vec<ImageJobItem>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, job_id, preset_id, platform, strategy, width, height, anchor,
                    prompt_used, status, image_id, error, position, created_at, updated_at,
                    finished_at
             FROM image_job_items WHERE job_id = ?1 ORDER BY position ASC, id ASC",
        )?;
        let rows = statement.query_map([job_id], map_image_job_item)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn get_image_job_item(&self, id: &str) -> Result<Option<ImageJobItem>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, job_id, preset_id, platform, strategy, width, height, anchor,
                        prompt_used, status, image_id, error, position, created_at, updated_at,
                        finished_at
                 FROM image_job_items WHERE id = ?1",
                [id],
                map_image_job_item,
            )
            .optional()?)
    }

    pub fn set_image_job_status(
        &self,
        id: &str,
        status: &str,
        error: Option<&str>,
    ) -> Result<(), MemoryError> {
        if !matches!(
            status,
            "queued" | "running" | "done" | "failed" | "canceled" | "interrupted"
        ) {
            return Err(MemoryError::Invalid(format!(
                "statut de job inconnu : {status}"
            )));
        }
        let now = now_ms();
        let finished = matches!(status, "done" | "failed" | "canceled" | "interrupted");
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE image_jobs
             SET status = ?2, error = ?3, updated_at = ?4,
                 finished_at = CASE WHEN ?5 = 1 THEN ?4 ELSE finished_at END
             WHERE id = ?1",
            params![id, status, error, now, finished as i64],
        )?;
        if updated == 0 {
            return Err(MemoryError::Invalid("job d'images introuvable".into()));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_image_job_item_status(
        &self,
        item_id: &str,
        status: &str,
        image_id: Option<&str>,
        error: Option<&str>,
        prompt_used: Option<&str>,
    ) -> Result<(), MemoryError> {
        if !matches!(
            status,
            "queued" | "running" | "done" | "failed" | "canceled" | "interrupted"
        ) {
            return Err(MemoryError::Invalid(format!(
                "statut d'élément inconnu : {status}"
            )));
        }
        let now = now_ms();
        let finished = matches!(status, "done" | "failed" | "canceled" | "interrupted");
        let connection = self.lock()?;
        let job_id: Option<String> = connection
            .query_row(
                "SELECT job_id FROM image_job_items WHERE id = ?1",
                [item_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(job_id) = job_id else {
            return Err(MemoryError::Invalid("élément de job introuvable".into()));
        };
        connection.execute(
            "UPDATE image_job_items
             SET status = ?2, image_id = COALESCE(?3, image_id), error = ?4,
                 prompt_used = COALESCE(?5, prompt_used), updated_at = ?6,
                 finished_at = CASE WHEN ?7 = 1 THEN ?6 ELSE finished_at END
             WHERE id = ?1",
            params![
                item_id,
                status,
                image_id,
                error,
                prompt_used,
                now,
                finished as i64
            ],
        )?;
        let completed: i64 = connection.query_row(
            "SELECT COUNT(*) FROM image_job_items WHERE job_id = ?1 AND status = 'done'",
            [&job_id],
            |row| row.get(0),
        )?;
        connection.execute(
            "UPDATE image_jobs SET completed = ?2, updated_at = ?3 WHERE id = ?1",
            params![job_id, completed, now],
        )?;
        Ok(())
    }

    /// Annule globalement un job et tous ses éléments encore en attente.
    pub fn cancel_image_job(&self, id: &str) -> Result<(), MemoryError> {
        let now = now_ms();
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let updated = transaction.execute(
            "UPDATE image_jobs
             SET status = 'canceled', error = 'annulé', updated_at = ?2, finished_at = ?2
             WHERE id = ?1 AND status NOT IN ('done', 'failed', 'canceled')",
            params![id, now],
        )?;
        if updated == 0 {
            let exists: Option<String> = transaction
                .query_row("SELECT status FROM image_jobs WHERE id = ?1", [id], |row| {
                    row.get(0)
                })
                .optional()?;
            return match exists {
                None => Err(MemoryError::Invalid("job d'images introuvable".into())),
                Some(_) => Ok(()),
            };
        }
        transaction.execute(
            "UPDATE image_job_items
             SET status = 'canceled', error = 'annulé', updated_at = ?2, finished_at = ?2
             WHERE job_id = ?1 AND status NOT IN ('done', 'failed', 'canceled')",
            params![id, now],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Au redémarrage, marque les jobs et éléments `running` comme interrompus.
    pub fn mark_running_image_jobs_interrupted(&self) -> Result<usize, MemoryError> {
        let now = now_ms();
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        let count = transaction.execute(
            "UPDATE image_jobs
             SET status = 'interrupted', error = 'interrompu au redémarrage',
                 updated_at = ?1, finished_at = ?1
             WHERE status = 'running'",
            [now],
        )?;
        transaction.execute(
            "UPDATE image_job_items
             SET status = 'interrupted', error = 'interrompu au redémarrage',
                 updated_at = ?1, finished_at = ?1
             WHERE status = 'running'",
            [now],
        )?;
        transaction.commit()?;
        Ok(count)
    }

    pub fn list_active_image_job_ids(&self) -> Result<Vec<String>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id FROM image_jobs WHERE status IN ('queued', 'running', 'interrupted')
             ORDER BY created_at ASC, id ASC",
        )?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        Ok(ids)
    }

    // ---- Profils de sous-agents (M13) ----------------------------------

    pub fn list_subagent_profiles(&self) -> Result<Vec<SubagentProfile>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, description, avatar_seed, provider_id, model,
                    system_prompt, tools, max_iterations, temperature, active,
                    sort_order, created_at, updated_at
             FROM subagent_profiles
             ORDER BY active DESC, sort_order, name COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], map_subagent_profile)?;
        let mut profiles = Vec::new();
        for row in rows {
            profiles.push(row?);
        }
        Ok(profiles)
    }

    pub fn get_subagent_profile(&self, id: &str) -> Result<Option<SubagentProfile>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, description, avatar_seed, provider_id, model,
                        system_prompt, tools, max_iterations, temperature, active,
                        sort_order, created_at, updated_at
                 FROM subagent_profiles WHERE id = ?1",
                [id],
                map_subagent_profile,
            )
            .optional()?)
    }

    pub fn save_subagent_profile(
        &self,
        input: &SubagentProfileInput,
    ) -> Result<SubagentProfile, MemoryError> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(MemoryError::Invalid("Nom de profil vide.".into()));
        }
        if input.system_prompt.chars().count() > SUBAGENT_PROMPT_MAX_CHARS {
            return Err(MemoryError::Invalid(format!(
                "Prompt système limité à {SUBAGENT_PROMPT_MAX_CHARS} caractères."
            )));
        }
        if !(SUBAGENT_ITERATIONS_MIN..=SUBAGENT_ITERATIONS_MAX).contains(&input.max_iterations) {
            return Err(MemoryError::Invalid(format!(
                "Budget d'itérations borné entre {SUBAGENT_ITERATIONS_MIN} et {SUBAGENT_ITERATIONS_MAX}."
            )));
        }
        if let Some(temperature) = input.temperature {
            if !(0.0..=2.0).contains(&temperature) {
                return Err(MemoryError::Invalid(
                    "Température bornée entre 0 et 2.".into(),
                ));
            }
        }
        let mut tools: Vec<String> = input
            .tools
            .iter()
            .map(|tool| tool.trim().to_string())
            .filter(|tool| !tool.is_empty())
            .collect();
        tools.sort();
        tools.dedup();
        let tools_json = serde_json::to_string(&tools)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;

        let now = now_ms();
        let connection = self.lock()?;
        let conflict: Option<String> = connection
            .query_row(
                "SELECT id FROM subagent_profiles WHERE name = ?1 COLLATE NOCASE",
                [name],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(existing) = conflict {
            if input.id.as_deref() != Some(existing.as_str()) {
                return Err(MemoryError::Invalid(format!(
                    "Un profil nommé « {name} » existe déjà."
                )));
            }
        }
        let existing = match input.id.as_deref() {
            Some(id) => connection
                .query_row(
                    "SELECT created_at FROM subagent_profiles WHERE id = ?1",
                    [id],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?,
            None => None,
        };
        let id = input
            .id
            .clone()
            .unwrap_or_else(|| format!("profil-{}", uuid::Uuid::new_v4()));
        let created_at = existing.unwrap_or(now);
        connection.execute(
            "INSERT INTO subagent_profiles
                (id, name, description, avatar_seed, provider_id, model,
                 system_prompt, tools, max_iterations, temperature, active,
                 sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                avatar_seed = excluded.avatar_seed,
                provider_id = excluded.provider_id,
                model = excluded.model,
                system_prompt = excluded.system_prompt,
                tools = excluded.tools,
                max_iterations = excluded.max_iterations,
                temperature = excluded.temperature,
                active = excluded.active,
                sort_order = excluded.sort_order,
                updated_at = excluded.updated_at",
            params![
                id,
                name,
                input.description.trim(),
                input.avatar_seed.trim(),
                input.provider_id,
                input.model,
                input.system_prompt,
                tools_json,
                input.max_iterations as i64,
                input.temperature,
                input.active as i64,
                input.sort_order,
                created_at,
                now
            ],
        )?;
        drop(connection);
        self.get_subagent_profile(&id)?
            .ok_or_else(|| MemoryError::Invalid("profil de sous-agent introuvable".into()))
    }

    pub fn delete_subagent_profile(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM subagent_profiles WHERE id = ?1", [id])?;
        connection.execute(
            "UPDATE automations SET profile_id = NULL WHERE profile_id = ?1",
            [id],
        )?;
        Ok(())
    }

    // ---- Templates de sous-agents spécialisés (v2.6.0) -----------------

    /// Installe les 10 rôles prédéfinis manquants sans écraser l'existant.
    fn seed_subagent_templates(&self) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let now = now_ms();
        let mut restored = 0usize;
        for preset in glm_core::SUBAGENT_ROLE_PRESETS {
            let tools_json = serde_json::to_string(&preset.tools)
                .map_err(|error| MemoryError::Invalid(error.to_string()))?;
            restored += connection.execute(
                "INSERT OR IGNORE INTO subagent_templates
                    (id, name, description, system_prompt, tools, max_iterations,
                     default_model, icon, is_preset, sort_order, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9, ?10, ?10)",
                params![
                    preset.id,
                    preset.name,
                    preset.description,
                    preset.system_prompt,
                    tools_json,
                    preset.max_iterations as i64,
                    preset.default_model,
                    preset.icon,
                    preset.sort_order,
                    now
                ],
            )?;
        }
        Ok(restored)
    }

    /// Restaure les rôles prédéfinis supprimés (sans écrasement).
    pub fn restore_builtin_subagent_templates(&self) -> Result<usize, MemoryError> {
        self.seed_subagent_templates()
    }

    pub fn list_subagent_templates(&self) -> Result<Vec<SubagentTemplate>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, description, system_prompt, tools, max_iterations,
                    default_model, icon, is_preset, sort_order, created_at, updated_at
             FROM subagent_templates
             ORDER BY is_preset DESC, sort_order, name COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], map_subagent_template)?;
        let mut templates = Vec::new();
        for row in rows {
            templates.push(row?);
        }
        Ok(templates)
    }

    pub fn get_subagent_template(&self, id: &str) -> Result<Option<SubagentTemplate>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, description, system_prompt, tools, max_iterations,
                        default_model, icon, is_preset, sort_order, created_at, updated_at
                 FROM subagent_templates WHERE id = ?1",
                [id],
                map_subagent_template,
            )
            .optional()?)
    }

    pub fn save_subagent_template(
        &self,
        input: &SubagentTemplateInput,
    ) -> Result<SubagentTemplate, MemoryError> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(MemoryError::Invalid("Nom de rôle vide.".into()));
        }
        if name.chars().count() > 80 {
            return Err(MemoryError::Invalid(
                "Nom de rôle limité à 80 caractères.".into(),
            ));
        }
        if input.description.chars().count() > 400 {
            return Err(MemoryError::Invalid(
                "Description limitée à 400 caractères.".into(),
            ));
        }
        if input.system_prompt.trim().is_empty() {
            return Err(MemoryError::Invalid("Prompt système vide.".into()));
        }
        if input.system_prompt.chars().count() > SUBAGENT_PROMPT_MAX_CHARS {
            return Err(MemoryError::Invalid(format!(
                "Prompt système limité à {SUBAGENT_PROMPT_MAX_CHARS} caractères."
            )));
        }
        if !(SUBAGENT_ITERATIONS_MIN..=SUBAGENT_ITERATIONS_MAX).contains(&input.max_iterations) {
            return Err(MemoryError::Invalid(format!(
                "Budget d'itérations borné entre {SUBAGENT_ITERATIONS_MIN} et {SUBAGENT_ITERATIONS_MAX}."
            )));
        }
        let mut tools: Vec<String> = input
            .tools
            .iter()
            .map(|tool| tool.trim().to_string())
            .filter(|tool| !tool.is_empty() && tool != glm_core::NONE_ALLOWLIST)
            .collect();
        tools.sort();
        tools.dedup();
        let tools_json = serde_json::to_string(&tools)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;
        let default_model = input
            .default_model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let icon = input.icon.trim();
        let icon = if icon.is_empty() { "bot" } else { icon };
        if icon.chars().count() > 32 {
            return Err(MemoryError::Invalid(
                "Icône limitée à 32 caractères.".into(),
            ));
        }

        let now = now_ms();
        let connection = self.lock()?;
        let conflict: Option<String> = connection
            .query_row(
                "SELECT id FROM subagent_templates WHERE name = ?1 COLLATE NOCASE",
                [name],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(existing) = conflict {
            if input.id.as_deref() != Some(existing.as_str()) {
                return Err(MemoryError::Invalid(format!(
                    "Un rôle nommé « {name} » existe déjà."
                )));
            }
        }
        let existing = match input.id.as_deref() {
            Some(id) => connection
                .query_row(
                    "SELECT created_at, is_preset FROM subagent_templates WHERE id = ?1",
                    [id],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)? != 0)),
                )
                .optional()?,
            None => None,
        };
        let (created_at, is_preset) = existing.unwrap_or((now, false));
        let id = input
            .id
            .clone()
            .unwrap_or_else(|| format!("role-{}", uuid::Uuid::new_v4()));
        connection.execute(
            "INSERT INTO subagent_templates
                (id, name, description, system_prompt, tools, max_iterations,
                 default_model, icon, is_preset, sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                system_prompt = excluded.system_prompt,
                tools = excluded.tools,
                max_iterations = excluded.max_iterations,
                default_model = excluded.default_model,
                icon = excluded.icon,
                sort_order = excluded.sort_order,
                updated_at = excluded.updated_at",
            params![
                id,
                name,
                input.description.trim(),
                input.system_prompt.trim(),
                tools_json,
                input.max_iterations as i64,
                default_model,
                icon,
                is_preset as i64,
                input.sort_order,
                created_at,
                now
            ],
        )?;
        drop(connection);
        self.get_subagent_template(&id)?
            .ok_or_else(|| MemoryError::Invalid("template de sous-agent introuvable".into()))
    }

    pub fn delete_subagent_template(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM subagent_templates WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Bibliothèque de prompts (M13) ---------------------------------

    pub fn list_prompts(&self) -> Result<Vec<Prompt>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, title, content, tags, category, favorite, created_at, updated_at
             FROM prompts ORDER BY favorite DESC, updated_at DESC, title COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], map_prompt)?;
        let mut prompts = Vec::new();
        for row in rows {
            prompts.push(row?);
        }
        Ok(prompts)
    }

    pub fn get_prompt(&self, id: &str) -> Result<Option<Prompt>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, title, content, tags, category, favorite, created_at, updated_at
                 FROM prompts WHERE id = ?1",
                [id],
                map_prompt,
            )
            .optional()?)
    }

    pub fn save_prompt(&self, input: &PromptInput) -> Result<Prompt, MemoryError> {
        let title = input.title.trim();
        let content = input.content.trim();
        if title.is_empty() || content.is_empty() {
            return Err(MemoryError::Invalid(
                "Le titre et le contenu du prompt sont obligatoires.".into(),
            ));
        }
        if content.chars().count() > PROMPT_CONTENT_MAX_CHARS {
            return Err(MemoryError::Invalid(format!(
                "Prompt limité à {PROMPT_CONTENT_MAX_CHARS} caractères."
            )));
        }
        let mut tags: Vec<String> = input
            .tags
            .iter()
            .map(|tag| tag.trim().to_string())
            .filter(|tag| !tag.is_empty())
            .collect();
        tags.sort();
        tags.dedup();
        let tags_json = serde_json::to_string(&tags)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;
        let now = now_ms();
        let connection = self.lock()?;
        let existing = match input.id.as_deref() {
            Some(id) => connection
                .query_row(
                    "SELECT created_at FROM prompts WHERE id = ?1",
                    [id],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?,
            None => None,
        };
        let id = input
            .id
            .clone()
            .unwrap_or_else(|| format!("prompt-{}", uuid::Uuid::new_v4()));
        let created_at = existing.unwrap_or(now);
        connection.execute(
            "INSERT INTO prompts
                (id, title, content, tags, category, favorite, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                content = excluded.content,
                tags = excluded.tags,
                category = excluded.category,
                favorite = excluded.favorite,
                updated_at = excluded.updated_at",
            params![
                id,
                title,
                content,
                tags_json,
                input.category.trim(),
                input.favorite as i64,
                created_at,
                now
            ],
        )?;
        drop(connection);
        self.get_prompt(&id)?
            .ok_or_else(|| MemoryError::Invalid("prompt introuvable".into()))
    }

    pub fn delete_prompt(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM prompts WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn duplicate_prompt(&self, id: &str) -> Result<Prompt, MemoryError> {
        let source = self
            .get_prompt(id)?
            .ok_or_else(|| MemoryError::Invalid("Prompt introuvable.".into()))?;
        let input = PromptInput {
            id: None,
            title: format!("{} (copie)", source.title),
            content: source.content,
            tags: source.tags,
            category: source.category,
            favorite: false,
        };
        self.save_prompt(&input)
    }

    /// Importe des prompts validés ; les identifiants fournis sont ignorés pour
    /// éviter d'écraser un prompt existant.
    pub fn import_prompts(&self, inputs: &[PromptInput]) -> Result<Vec<Prompt>, MemoryError> {
        let mut imported = Vec::new();
        for input in inputs.iter().take(500) {
            let clean = PromptInput {
                id: None,
                title: input.title.clone(),
                content: input.content.clone(),
                tags: input.tags.clone(),
                category: input.category.clone(),
                favorite: input.favorite,
            };
            imported.push(self.save_prompt(&clean)?);
        }
        Ok(imported)
    }

    // ---- Automatisations (M13) -----------------------------------------

    pub fn list_automations(&self) -> Result<Vec<Automation>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, name, description, prompt, profile_id, trigger_kind,
                    trigger_config, enabled, cursor, next_run_at, last_run_at,
                    created_at, updated_at
             FROM automations ORDER BY enabled DESC, updated_at DESC",
        )?;
        let rows = statement.query_map([], map_automation)?;
        let mut automations = Vec::new();
        for row in rows {
            automations.push(row?);
        }
        Ok(automations)
    }

    pub fn get_automation(&self, id: &str) -> Result<Option<Automation>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, name, description, prompt, profile_id, trigger_kind,
                        trigger_config, enabled, cursor, next_run_at, last_run_at,
                        created_at, updated_at
                 FROM automations WHERE id = ?1",
                [id],
                map_automation,
            )
            .optional()?)
    }

    pub fn save_automation(&self, input: &AutomationInput) -> Result<Automation, MemoryError> {
        let name = input.name.trim();
        let prompt = input.prompt.trim();
        if name.is_empty() || prompt.is_empty() {
            return Err(MemoryError::Invalid(
                "Le nom et le prompt de l'automatisation sont obligatoires.".into(),
            ));
        }
        if prompt.chars().count() > AUTOMATION_PROMPT_MAX_CHARS {
            return Err(MemoryError::Invalid(format!(
                "Prompt d'automatisation limité à {AUTOMATION_PROMPT_MAX_CHARS} caractères."
            )));
        }
        if !matches!(
            input.trigger_kind.as_str(),
            "cron" | "interval" | "connector" | "file"
        ) {
            return Err(MemoryError::Invalid(
                "Déclencheur inconnu (cron, interval, connector ou file).".into(),
            ));
        }
        if input.profile_id.is_some()
            && self
                .get_subagent_profile(input.profile_id.as_deref().unwrap_or_default())?
                .is_none()
        {
            return Err(MemoryError::Invalid(
                "Profil de sous-agent introuvable.".into(),
            ));
        }
        let trigger_config = serde_json::to_string(&input.trigger_config)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;
        let now = now_ms();
        let connection = self.lock()?;
        let existing = match input.id.as_deref() {
            Some(id) => connection
                .query_row(
                    "SELECT created_at FROM automations WHERE id = ?1",
                    [id],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?,
            None => None,
        };
        let id = input
            .id
            .clone()
            .unwrap_or_else(|| format!("auto-{}", uuid::Uuid::new_v4()));
        let created_at = existing.unwrap_or(now);
        connection.execute(
            "INSERT INTO automations
                (id, name, description, prompt, profile_id, trigger_kind,
                 trigger_config, enabled, cursor, next_run_at, last_run_at,
                 created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9, NULL, ?10, ?11)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                prompt = excluded.prompt,
                profile_id = excluded.profile_id,
                trigger_kind = excluded.trigger_kind,
                trigger_config = excluded.trigger_config,
                enabled = excluded.enabled,
                next_run_at = excluded.next_run_at,
                updated_at = excluded.updated_at",
            params![
                id,
                name,
                input.description.trim(),
                prompt,
                input.profile_id,
                input.trigger_kind,
                trigger_config,
                input.enabled as i64,
                input.next_run_at,
                created_at,
                now
            ],
        )?;
        drop(connection);
        self.get_automation(&id)?
            .ok_or_else(|| MemoryError::Invalid("automatisation introuvable".into()))
    }

    pub fn set_automation_enabled(&self, id: &str, enabled: bool) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE automations SET enabled = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, enabled as i64, now_ms()],
        )?;
        Ok(())
    }

    pub fn delete_automation(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "DELETE FROM automation_queue WHERE automation_id = ?1",
            [id],
        )?;
        connection.execute("DELETE FROM automation_runs WHERE automation_id = ?1", [id])?;
        connection.execute("DELETE FROM automations WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn update_automation_schedule(
        &self,
        id: &str,
        cursor: Option<&str>,
        next_run_at: Option<i64>,
        last_run_at: Option<i64>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE automations SET cursor = ?2, next_run_at = ?3, last_run_at = ?4
             WHERE id = ?1",
            params![id, cursor, next_run_at, last_run_at],
        )?;
        Ok(())
    }

    pub fn update_automation_cursor(
        &self,
        id: &str,
        cursor: Option<&str>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE automations SET cursor = ?2 WHERE id = ?1",
            params![id, cursor],
        )?;
        Ok(())
    }

    /// Met à jour uniquement la date de dernière exécution (sans toucher au
    /// curseur ni à la prochaine échéance calculés par le démon).
    pub fn set_automation_last_run(&self, id: &str, last_run_at: i64) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE automations SET last_run_at = ?2 WHERE id = ?1",
            params![id, last_run_at],
        )?;
        Ok(())
    }

    pub fn enqueue_automation(
        &self,
        automation_id: &str,
        trigger: &str,
        scheduled_for: i64,
    ) -> Result<AutomationQueueItem, MemoryError> {
        let id = format!("queue-{}", uuid::Uuid::new_v4());
        let connection = self.lock()?;
        connection.execute(
            "INSERT OR IGNORE INTO automation_queue
                (id, automation_id, trigger, scheduled_for, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, automation_id, trigger, scheduled_for, now_ms()],
        )?;
        connection
            .query_row(
                "SELECT id, automation_id, trigger, scheduled_for, created_at
                 FROM automation_queue
                 WHERE automation_id = ?1 AND scheduled_for = ?2",
                params![automation_id, scheduled_for],
                map_automation_queue_item,
            )
            .map_err(Into::into)
    }

    pub fn due_automation_queue(
        &self,
        now: i64,
        limit: usize,
    ) -> Result<Vec<AutomationQueueItem>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT q.id, q.automation_id, q.trigger, q.scheduled_for, q.created_at
             FROM automation_queue q
             JOIN automations a ON a.id = q.automation_id
             WHERE q.scheduled_for <= ?1 AND a.enabled = 1
             ORDER BY q.scheduled_for, q.created_at LIMIT ?2",
        )?;
        let rows = statement.query_map(params![now, limit as i64], map_automation_queue_item)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn remove_automation_queue_item(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM automation_queue WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn clear_automation_queue(&self, automation_id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "DELETE FROM automation_queue WHERE automation_id = ?1",
            [automation_id],
        )?;
        Ok(())
    }

    pub fn create_automation_run(
        &self,
        automation_id: &str,
        trigger: &str,
    ) -> Result<AutomationRun, MemoryError> {
        let id = format!("run-{}", uuid::Uuid::new_v4());
        let now = now_ms();
        let connection = self.lock()?;
        let name: String = connection
            .query_row(
                "SELECT name FROM automations WHERE id = ?1",
                [automation_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| MemoryError::Invalid("Automatisation introuvable.".into()))?;
        connection.execute(
            "INSERT INTO automation_runs
                (id, automation_id, trigger, status, summary, error,
                 started_at, ended_at, duration_ms, created_at)
             VALUES (?1, ?2, ?3, 'queued', '', NULL, NULL, NULL, NULL, ?4)",
            params![id, automation_id, trigger, now],
        )?;
        Ok(AutomationRun {
            id,
            automation_id: automation_id.to_string(),
            automation_name: name,
            trigger: trigger.to_string(),
            status: "queued".into(),
            summary: String::new(),
            error: None,
            started_at: None,
            ended_at: None,
            duration_ms: None,
            created_at: now,
        })
    }

    pub fn start_automation_run(&self, id: &str, started_at: i64) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE automation_runs SET status = 'running', started_at = ?2 WHERE id = ?1",
            params![id, started_at],
        )?;
        Ok(())
    }

    pub fn finish_automation_run(
        &self,
        id: &str,
        status: &str,
        summary: &str,
        error: Option<&str>,
        ended_at: i64,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE automation_runs
             SET status = ?2, summary = ?3, error = ?4, ended_at = ?5,
                 duration_ms = CASE
                     WHEN started_at IS NULL THEN NULL
                     ELSE ?5 - started_at
                 END
             WHERE id = ?1",
            params![id, status, summary, error, ended_at],
        )?;
        Ok(())
    }

    pub fn get_automation_run(&self, id: &str) -> Result<Option<AutomationRun>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT r.id, r.automation_id, a.name, r.trigger, r.status,
                        r.summary, r.error, r.started_at, r.ended_at,
                        r.duration_ms, r.created_at
                 FROM automation_runs r
                 LEFT JOIN automations a ON a.id = r.automation_id
                 WHERE r.id = ?1",
                [id],
                map_automation_run,
            )
            .optional()?)
    }

    pub fn list_automation_runs(
        &self,
        automation_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<AutomationRun>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT r.id, r.automation_id, a.name, r.trigger, r.status,
                    r.summary, r.error, r.started_at, r.ended_at,
                    r.duration_ms, r.created_at
             FROM automation_runs r
             LEFT JOIN automations a ON a.id = r.automation_id
             WHERE (?1 IS NULL OR r.automation_id = ?1)
             ORDER BY r.created_at DESC LIMIT ?2",
        )?;
        let rows = statement.query_map(
            params![automation_id, limit.clamp(1, 500) as i64],
            map_automation_run,
        )?;
        let mut runs = Vec::new();
        for row in rows {
            runs.push(row?);
        }
        Ok(runs)
    }

    pub fn count_running_automation_runs(&self) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let count: i64 = connection.query_row(
            "SELECT COUNT(*) FROM automation_runs WHERE status IN ('queued', 'running')",
            [],
            |row| row.get(0),
        )?;
        Ok(count as usize)
    }

    /// Au démarrage : les exécutions laissées « running » ou « queued » sont
    /// marquées comme interrompues et la file reste intacte pour être rejouée.
    pub fn recover_automation_runs(&self) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let changed = connection.execute(
            "UPDATE automation_runs
             SET status = 'failed', error = 'Interrompu au redémarrage.',
                 ended_at = ?1
             WHERE status IN ('running', 'queued')",
            [now_ms()],
        )?;
        Ok(changed)
    }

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
            provider_id: None,
            provider_name: None,
            model: None,
            cost_usd: 0.0,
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
                    files_changed, insertions, deletions, created_at, updated_at,
                    provider_id, provider_name, model, cost_usd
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
                        files_changed, insertions, deletions, created_at, updated_at,
                        provider_id, provider_name, model, cost_usd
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

    /// Enregistre le fournisseur et le modèle effectifs d'un run (badge kanban).
    pub fn set_agent_run_endpoint(
        &self,
        id: &str,
        provider_id: Option<&str>,
        provider_name: Option<&str>,
        model: Option<&str>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_runs
             SET provider_id = ?2, provider_name = ?3, model = ?4, updated_at = ?5
             WHERE id = ?1",
            params![id, provider_id, provider_name, model, now_ms()],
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
        cost_usd: f64,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE agent_runs
             SET status = ?2, exit_code = ?3, output = ?4, diff = ?5,
                 files_changed = ?6, insertions = ?7, deletions = ?8,
                 cost_usd = ?9, updated_at = ?10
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
                cost_usd.max(0.0),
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

    // ---- Résumés de sessions ---------------------------------------------

    pub fn save_session_summary(&self, session_id: &str, summary: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO session_summaries (session_id, summary, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(session_id) DO UPDATE SET
                summary = excluded.summary, updated_at = excluded.updated_at",
            params![session_id, summary, now_ms()],
        )?;
        Ok(())
    }

    pub fn get_session_summary(&self, session_id: &str) -> Result<Option<String>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT summary FROM session_summaries WHERE session_id = ?1",
                [session_id],
                |row| row.get(0),
            )
            .optional()?)
    }

    // ---- Tâches de flotte planifiées (DAG) ------------------------------

    pub fn insert_fleet_task(&self, input: &FleetTaskInput) -> Result<FleetTask, MemoryError> {
        let now = now_ms();
        let depends_on = serde_json::to_string(&input.depends_on)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;
        let files_scope = serde_json::to_string(&input.files_scope)
            .map_err(|error| MemoryError::Invalid(error.to_string()))?;
        let connection = self.lock()?;
        connection.execute(
            "INSERT OR REPLACE INTO fleet_tasks
                (run_id, task_id, agent_id, status, depends_on, prompt, result_summary,
                 diff, files_scope, acceptance, agent_run_id, position, repo, mode,
                 created_at, updated_at)
             VALUES (?1, ?2, ?3, 'pending', ?4, ?5, '', '', ?6, ?7, NULL, ?8, ?9, ?10, ?11, ?11)",
            params![
                input.run_id,
                input.task_id,
                input.agent_id,
                depends_on,
                input.prompt,
                files_scope,
                input.acceptance,
                input.position,
                input.repo,
                input.mode,
                now
            ],
        )?;
        drop(connection);
        self.get_fleet_task(&input.run_id, &input.task_id)?
            .ok_or_else(|| MemoryError::Invalid("tâche de flotte introuvable".into()))
    }

    pub fn list_fleet_tasks(&self, run_id: Option<&str>) -> Result<Vec<FleetTask>, MemoryError> {
        let connection = self.lock()?;
        let mut tasks = Vec::new();
        if let Some(run_id) = run_id {
            let mut statement = connection.prepare(
                "SELECT run_id, task_id, agent_id, status, depends_on, prompt, result_summary,
                        diff, files_scope, acceptance, agent_run_id, position, repo, mode,
                        created_at, updated_at
                 FROM fleet_tasks WHERE run_id = ?1 ORDER BY position ASC, created_at ASC",
            )?;
            let rows = statement.query_map([run_id], map_fleet_task)?;
            for row in rows {
                tasks.push(row?);
            }
        } else {
            let mut statement = connection.prepare(
                "SELECT run_id, task_id, agent_id, status, depends_on, prompt, result_summary,
                        diff, files_scope, acceptance, agent_run_id, position, repo, mode,
                        created_at, updated_at
                 FROM fleet_tasks ORDER BY created_at ASC, run_id ASC, position ASC",
            )?;
            let rows = statement.query_map([], map_fleet_task)?;
            for row in rows {
                tasks.push(row?);
            }
        }
        Ok(tasks)
    }

    pub fn get_fleet_task(
        &self,
        run_id: &str,
        task_id: &str,
    ) -> Result<Option<FleetTask>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT run_id, task_id, agent_id, status, depends_on, prompt, result_summary,
                        diff, files_scope, acceptance, agent_run_id, position, repo, mode,
                        created_at, updated_at
                 FROM fleet_tasks WHERE run_id = ?1 AND task_id = ?2",
                [run_id, task_id],
                map_fleet_task,
            )
            .optional()?)
    }

    pub fn set_fleet_task_running(
        &self,
        run_id: &str,
        task_id: &str,
        agent_run_id: Option<&str>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE fleet_tasks
             SET status = 'running', agent_run_id = COALESCE(?3, agent_run_id),
                 result_summary = '', diff = '', updated_at = ?4
             WHERE run_id = ?1 AND task_id = ?2",
            params![run_id, task_id, agent_run_id, now_ms()],
        )?;
        Ok(())
    }

    pub fn finish_fleet_task(
        &self,
        run_id: &str,
        task_id: &str,
        status: &str,
        result_summary: &str,
        diff: &str,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "UPDATE fleet_tasks
             SET status = ?3, result_summary = ?4, diff = ?5, updated_at = ?6
             WHERE run_id = ?1 AND task_id = ?2",
            params![run_id, task_id, status, result_summary, diff, now_ms()],
        )?;
        Ok(())
    }

    pub fn clear_fleet_tasks(&self, run_id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM fleet_tasks WHERE run_id = ?1", [run_id])?;
        Ok(())
    }

    /// Enregistre un replan adaptatif de mission (historique FleetView).
    pub fn add_fleet_replan(
        &self,
        run_id: &str,
        failed_task_id: &str,
        error: &str,
        tasks: &[FleetReplanTask],
    ) -> Result<FleetReplan, MemoryError> {
        let now = now_ms();
        let id = uuid::Uuid::new_v4().to_string();
        let tasks_json = serde_json::to_string(tasks)
            .map_err(|failure| MemoryError::Invalid(format!("replan : {failure}")))?;
        let error_short = error.chars().take(2_000).collect::<String>();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO fleet_replans
                (id, run_id, failed_task_id, error, tasks, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, run_id, failed_task_id, error_short, tasks_json, now],
        )?;
        Ok(FleetReplan {
            id,
            run_id: run_id.to_string(),
            failed_task_id: failed_task_id.to_string(),
            error: error_short,
            tasks: tasks.to_vec(),
            created_at: now,
        })
    }

    pub fn list_fleet_replans(
        &self,
        run_id: Option<&str>,
    ) -> Result<Vec<FleetReplan>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, run_id, failed_task_id, error, tasks, created_at
             FROM fleet_replans
             WHERE (?1 IS NULL OR run_id = ?1)
             ORDER BY created_at ASC",
        )?;
        let rows = statement.query_map([run_id], |row| {
            let tasks_json: String = row.get(4)?;
            Ok(FleetReplan {
                id: row.get(0)?,
                run_id: row.get(1)?,
                failed_task_id: row.get(2)?,
                error: row.get(3)?,
                tasks: serde_json::from_str(&tasks_json).unwrap_or_default(),
                created_at: row.get(5)?,
            })
        })?;
        let mut replans = Vec::new();
        for row in rows {
            replans.push(row?);
        }
        Ok(replans)
    }

    // ---- Sous-agents persistés -------------------------------------------

    pub fn save_subagent_run(&self, run: &SubagentRun) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO subagent_runs
                (id, parent_session_id, task, worktree, branch, template_id,
                 template_name, template_icon, profile_id, profile_name, status, output,
                 reasoning, logs, report, diff, files_changed, insertions, deletions,
                 budget_used, budget_total, budget_exhausted, tokens_in, tokens_out,
                 cost_usd, provider_id, model, error, created_at, updated_at, started_at,
                 finished_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                     ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28,
                     ?29, ?30, ?31, ?32)
             ON CONFLICT(id) DO UPDATE SET
                parent_session_id = excluded.parent_session_id,
                task = excluded.task,
                worktree = excluded.worktree,
                branch = excluded.branch,
                template_id = excluded.template_id,
                template_name = excluded.template_name,
                template_icon = excluded.template_icon,
                profile_id = excluded.profile_id,
                profile_name = excluded.profile_name,
                status = excluded.status,
                output = excluded.output,
                reasoning = excluded.reasoning,
                logs = excluded.logs,
                report = excluded.report,
                diff = excluded.diff,
                files_changed = excluded.files_changed,
                insertions = excluded.insertions,
                deletions = excluded.deletions,
                budget_used = excluded.budget_used,
                budget_total = excluded.budget_total,
                budget_exhausted = excluded.budget_exhausted,
                tokens_in = excluded.tokens_in,
                tokens_out = excluded.tokens_out,
                cost_usd = excluded.cost_usd,
                provider_id = excluded.provider_id,
                model = excluded.model,
                error = excluded.error,
                updated_at = excluded.updated_at,
                started_at = excluded.started_at,
                finished_at = excluded.finished_at",
            params![
                run.id,
                run.parent_session_id,
                run.task,
                run.worktree,
                run.branch,
                run.template_id,
                run.template_name,
                run.template_icon,
                run.profile_id,
                run.profile_name,
                run.status,
                run.output,
                run.reasoning,
                run.logs,
                run.report,
                run.diff,
                run.files_changed as i64,
                run.insertions as i64,
                run.deletions as i64,
                run.budget_used as i64,
                run.budget_total as i64,
                run.budget_exhausted as i64,
                run.tokens_in as i64,
                run.tokens_out as i64,
                run.cost_usd,
                run.provider_id,
                run.model,
                run.error,
                run.created_at,
                run.updated_at,
                run.started_at,
                run.finished_at
            ],
        )?;
        Ok(())
    }

    pub fn list_subagent_runs(&self) -> Result<Vec<SubagentRun>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, parent_session_id, task, worktree, branch, template_id, template_name,
                    template_icon, profile_id, profile_name, status, output, reasoning, logs,
                    report, diff, files_changed, insertions, deletions, budget_used,
                    budget_total, budget_exhausted, tokens_in, tokens_out, cost_usd,
                    provider_id, model, error, created_at, updated_at, started_at, finished_at
             FROM subagent_runs ORDER BY created_at ASC",
        )?;
        let rows = statement.query_map([], map_subagent_run)?;
        let mut runs = Vec::new();
        for row in rows {
            runs.push(row?);
        }
        Ok(runs)
    }

    pub fn get_subagent_run(&self, id: &str) -> Result<Option<SubagentRun>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, parent_session_id, task, worktree, branch, template_id, template_name,
                        template_icon, profile_id, profile_name, status, output, reasoning, logs,
                        report, diff, files_changed, insertions, deletions, budget_used,
                        budget_total, budget_exhausted, tokens_in, tokens_out, cost_usd,
                        provider_id, model, error, created_at, updated_at, started_at,
                        finished_at
                 FROM subagent_runs WHERE id = ?1",
                [id],
                map_subagent_run,
            )
            .optional()?)
    }

    pub fn mark_interrupted_subagent_runs(&self) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let now = now_ms();
        let updated = connection.execute(
            "UPDATE subagent_runs
             SET status = 'interrupted', updated_at = ?1,
                 finished_at = COALESCE(finished_at, ?1)
             WHERE status IN ('queued', 'running')",
            [now],
        )?;
        Ok(updated)
    }

    // ---- Missions internes (scheduler du chat) --------------------------

    pub fn save_mission_state(&self, id: &str, state: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO missions (id, state, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET state = excluded.state, updated_at = excluded.updated_at",
            params![id, state, now_ms()],
        )?;
        Ok(())
    }

    pub fn get_mission_state(&self, id: &str) -> Result<Option<String>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row("SELECT state FROM missions WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn list_mission_states(&self) -> Result<Vec<String>, MemoryError> {
        let connection = self.lock()?;
        let mut statement =
            connection.prepare("SELECT state FROM missions ORDER BY updated_at DESC")?;
        let rows = statement.query_map([], |row| row.get(0))?;
        let mut states = Vec::new();
        for row in rows {
            states.push(row?);
        }
        Ok(states)
    }

    pub fn delete_mission_state(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM missions WHERE id = ?1", [id])?;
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

    /// Crée un nouveau provider sans jamais modifier une ligne existante.
    ///
    /// `suggested_id` est un identifiant stable facultatif (catalogue) ; s'il
    /// est déjà pris (ou vide), un identifiant unique est généré. L'insertion
    /// est pure : aucun `ON CONFLICT DO UPDATE`.
    pub fn create_provider(
        &self,
        suggested_id: Option<&str>,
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
        let connection = self.lock()?;
        let base = suggested_id
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let mut id = base.clone();
        while provider_id_exists(&connection, &id)? {
            let suffix = uuid::Uuid::new_v4().simple().to_string();
            id = format!("{base}-{}", &suffix[..8]);
        }
        let now = now_ms();
        connection.execute(
            "INSERT INTO providers (id, name, protocol, base_url, enabled, is_builtin, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?6)",
            params![id, name, protocol, base_url, if enabled { 1 } else { 0 }, now],
        )?;
        drop(connection);
        self.require_provider(&id)
    }

    /// Met à jour un provider existant en conservant son identifiant et sa
    /// date de création. Refuse un identifiant inconnu (pas d'upsert caché).
    pub fn update_provider(
        &self,
        id: &str,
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
        let now = now_ms();
        let connection = self.lock()?;
        let changed = connection.execute(
            "UPDATE providers
             SET name = ?2, protocol = ?3, base_url = ?4, enabled = ?5, updated_at = ?6
             WHERE id = ?1",
            params![
                id,
                name,
                protocol,
                base_url,
                if enabled { 1 } else { 0 },
                now
            ],
        )?;
        drop(connection);
        if changed == 0 {
            return Err(MemoryError::ProviderNotFound(id.to_string()));
        }
        self.require_provider(id)
    }

    /// Compatibilité interne (tests, CLI) : création si `id` est absent ou
    /// inconnu, mise à jour ciblée sinon. Le flux « Ajouter » de l'UI passe
    /// exclusivement par [`Db::create_provider`].
    pub fn save_provider(
        &self,
        id: Option<&str>,
        name: &str,
        protocol: &str,
        base_url: &str,
        enabled: bool,
    ) -> Result<Provider, MemoryError> {
        match id {
            Some(id) if self.get_provider(id)?.is_some() => {
                self.update_provider(id, name, protocol, base_url, enabled)
            }
            _ => self.create_provider(id, name, protocol, base_url, enabled),
        }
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

    /// Dépenses depuis `timestamp` toutes sources confondues : chat, flotte,
    /// sous-agents et orchestration LLM. Sert au plafond quotidien.
    pub fn cost_since_all(&self, timestamp: i64) -> Result<f64, MemoryError> {
        let connection = self.lock()?;
        Ok(connection.query_row(
            "SELECT COALESCE(SUM(cost), 0) FROM (
                SELECT cost_usd AS cost FROM messages
                WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
                UNION ALL
                SELECT cost_usd AS cost FROM agent_runs
                WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
                UNION ALL
                SELECT cost_usd AS cost FROM subagent_runs
                WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
                UNION ALL
                SELECT cost_usd AS cost FROM orchestration_calls
                WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
             )",
            [timestamp],
            |row| row.get(0),
        )?)
    }

    /// Enregistre un appel LLM d'orchestration (planificateur, vérificateur,
    /// replan, revue de merge) dans le registre unifié.
    #[allow(clippy::too_many_arguments)]
    pub fn record_orchestration_call(
        &self,
        kind: &str,
        mission_id: Option<&str>,
        session_id: Option<&str>,
        provider_id: &str,
        model: &str,
        prompt_tokens: u32,
        eval_tokens: u32,
        cost_usd: f64,
        duration_ms: Option<u64>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO orchestration_calls
                (id, kind, mission_id, session_id, provider_id, model,
                 prompt_tokens, eval_tokens, cost_usd, duration_ms, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                uuid::Uuid::new_v4().to_string(),
                kind,
                mission_id,
                session_id,
                provider_id,
                model,
                prompt_tokens as i64,
                eval_tokens as i64,
                cost_usd,
                duration_ms.map(|value| value as i64),
                now_ms()
            ],
        )?;
        Ok(())
    }

    /// Consommation d'orchestration agrégée pour une mission.
    pub fn orchestration_totals_for_mission(
        &self,
        mission_id: &str,
    ) -> Result<OrchestrationTotals, MemoryError> {
        let connection = self.lock()?;
        Ok(connection.query_row(
            "SELECT
                COALESCE(SUM(cost_usd), 0.0),
                COALESCE(SUM(CASE WHEN kind = 'planner' THEN cost_usd ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN kind = 'verifier' THEN cost_usd ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN kind = 'replan' THEN cost_usd ELSE 0.0 END), 0.0),
                COALESCE(SUM(prompt_tokens), 0),
                COALESCE(SUM(eval_tokens), 0),
                COUNT(*)
             FROM orchestration_calls WHERE mission_id = ?1",
            [mission_id],
            |row| {
                let total: f64 = row.get(0)?;
                let planner: f64 = row.get(1)?;
                let verifier: f64 = row.get(2)?;
                let replan: f64 = row.get(3)?;
                Ok(OrchestrationTotals {
                    total_usd: total,
                    planner_usd: planner,
                    verifier_usd: verifier,
                    replan_usd: replan,
                    other_usd: (total - planner - verifier - replan).max(0.0),
                    prompt_tokens: row.get::<_, i64>(4)?.max(0) as u64,
                    eval_tokens: row.get::<_, i64>(5)?.max(0) as u64,
                    calls: row.get::<_, i64>(6)?.max(0) as u64,
                })
            },
        )?)
    }

    /// Consommation agrégée des sous-agents d'une mission.
    pub fn subagent_usage_for_ids(&self, ids: &[String]) -> Result<SubagentUsage, MemoryError> {
        if ids.is_empty() {
            return Ok(SubagentUsage::default());
        }
        let connection = self.lock()?;
        let placeholders = vec!["?"; ids.len()].join(", ");
        let sql = format!(
            "SELECT COALESCE(SUM(cost_usd), 0.0),
                    COALESCE(SUM(tokens_in), 0),
                    COALESCE(SUM(tokens_out), 0),
                    COUNT(*)
             FROM subagent_runs WHERE id IN ({placeholders})"
        );
        Ok(
            connection.query_row(&sql, rusqlite::params_from_iter(ids.iter()), |row| {
                Ok(SubagentUsage {
                    total_usd: row.get(0)?,
                    prompt_tokens: row.get::<_, i64>(1)?.max(0) as u64,
                    eval_tokens: row.get::<_, i64>(2)?.max(0) as u64,
                    runs: row.get::<_, i64>(3)?.max(0) as u64,
                })
            })?,
        )
    }

    /// Rapport de coûts agrégé sur une fenêtre glissante (30 jours par défaut).
    pub fn cost_report(
        &self,
        now_ms: i64,
        window_days: u32,
    ) -> Result<costs::CostReport, MemoryError> {
        let connection = self.lock()?;
        costs::build_cost_report(&connection, now_ms, window_days)
    }

    /// Fiabilité par agent (`agent_runs`) sur une fenêtre glissante.
    pub fn agent_reliability(
        &self,
        now_ms: i64,
        window_days: u32,
    ) -> Result<Vec<costs::AgentReliability>, MemoryError> {
        let connection = self.lock()?;
        costs::build_agent_reliability(&connection, now_ms, window_days)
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

    // ---- YouTube (métadonnées et quota) --------------------------------

    pub fn save_youtube_account(
        &self,
        channel_id: &str,
        title: &str,
        scopes: &[String],
        connected_at: i64,
    ) -> Result<YoutubeAccount, MemoryError> {
        let channel_id = channel_id.trim();
        if channel_id.is_empty() {
            return Err(MemoryError::Invalid("channel_id vide".into()));
        }
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        transaction.execute("DELETE FROM youtube_accounts", [])?;
        transaction.execute(
            "INSERT INTO youtube_accounts (channel_id, title, scopes, connected_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![channel_id, title.trim(), scopes.join(" "), connected_at],
        )?;
        transaction.commit()?;
        Ok(YoutubeAccount {
            channel_id: channel_id.to_string(),
            title: title.trim().to_string(),
            scopes: scopes.to_vec(),
            connected_at,
        })
    }

    pub fn get_youtube_account(&self) -> Result<Option<YoutubeAccount>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT channel_id, title, scopes, connected_at
                 FROM youtube_accounts ORDER BY connected_at DESC LIMIT 1",
                [],
                map_youtube_account,
            )
            .optional()?)
    }

    pub fn clear_youtube_accounts(&self) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM youtube_accounts", [])?;
        Ok(())
    }

    pub fn add_youtube_quota_usage(
        &self,
        date: &str,
        method: &str,
        calls: u64,
        units: u64,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO youtube_quota_usage (date, method, calls, units)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(date, method) DO UPDATE SET
                calls = calls + excluded.calls,
                units = units + excluded.units",
            params![date, method, calls as i64, units as i64],
        )?;
        Ok(())
    }

    pub fn youtube_quota_usage(&self, date: &str, method: &str) -> Result<(u64, u64), MemoryError> {
        let connection = self.lock()?;
        let row: Option<(i64, i64)> = connection
            .query_row(
                "SELECT calls, units FROM youtube_quota_usage
                 WHERE date = ?1 AND method = ?2",
                params![date, method],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        Ok(row
            .map(|(calls, units)| (calls.max(0) as u64, units.max(0) as u64))
            .unwrap_or((0, 0)))
    }

    pub fn youtube_quota_total_units(&self, date: &str) -> Result<u64, MemoryError> {
        let connection = self.lock()?;
        let total: i64 = connection.query_row(
            "SELECT COALESCE(SUM(units), 0) FROM youtube_quota_usage WHERE date = ?1",
            [date],
            |row| row.get(0),
        )?;
        Ok(total.max(0) as u64)
    }

    // ---- Studio vidéo (jobs et assets) ---------------------------------

    pub fn create_studio_job(
        &self,
        kind: &str,
        title: &str,
        storyboard_path: Option<&str>,
        output_path: Option<&str>,
    ) -> Result<StudioJob, MemoryError> {
        let kind = kind.trim();
        if !matches!(kind, "render" | "thumbnail") {
            return Err(MemoryError::Invalid(format!(
                "kind de job inconnu : {kind}"
            )));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO studio_jobs
                (id, kind, status, title, storyboard_path, output_path, progress_pct,
                 created_at, updated_at)
             VALUES (?1, ?2, 'queued', ?3, ?4, ?5, 0, ?6, ?6)",
            params![id, kind, title.trim(), storyboard_path, output_path, now],
        )?;
        Ok(StudioJob {
            id,
            kind: kind.to_string(),
            status: "queued".into(),
            title: title.trim().to_string(),
            storyboard_path: storyboard_path.map(str::to_string),
            output_path: output_path.map(str::to_string),
            progress_pct: 0.0,
            error: None,
            created_at: now,
            updated_at: now,
            finished_at: None,
        })
    }

    pub fn get_studio_job(&self, id: &str) -> Result<Option<StudioJob>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                "SELECT id, kind, status, title, storyboard_path, output_path,
                        progress_pct, error, created_at, updated_at, finished_at
                 FROM studio_jobs WHERE id = ?1",
                [id],
                map_studio_job,
            )
            .optional()?)
    }

    pub fn list_studio_jobs(&self) -> Result<Vec<StudioJob>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, kind, status, title, storyboard_path, output_path,
                    progress_pct, error, created_at, updated_at, finished_at
             FROM studio_jobs ORDER BY created_at DESC, id DESC",
        )?;
        let rows = statement.query_map([], map_studio_job)?;
        let mut jobs = Vec::new();
        for row in rows {
            jobs.push(row?);
        }
        Ok(jobs)
    }

    pub fn set_studio_job_status(
        &self,
        id: &str,
        status: &str,
        error: Option<&str>,
    ) -> Result<(), MemoryError> {
        if !matches!(
            status,
            "queued" | "running" | "done" | "failed" | "canceled" | "interrupted"
        ) {
            return Err(MemoryError::Invalid(format!(
                "statut de job inconnu : {status}"
            )));
        }
        let now = now_ms();
        let finished = matches!(status, "done" | "failed" | "canceled" | "interrupted");
        let connection = self.lock()?;
        let progress: Option<f64> = connection
            .query_row(
                "SELECT progress_pct FROM studio_jobs WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?;
        if progress.is_none() {
            return Err(MemoryError::Invalid("job Studio introuvable".into()));
        }
        let progress_value = if status == "done" {
            100.0
        } else {
            progress.unwrap_or(0.0)
        };
        connection.execute(
            "UPDATE studio_jobs
             SET status = ?2, error = ?3, progress_pct = ?4, updated_at = ?5,
                 finished_at = CASE WHEN ?6 = 1 THEN ?5 ELSE NULL END
             WHERE id = ?1",
            params![id, status, error, progress_value, now, finished as i64],
        )?;
        Ok(())
    }

    pub fn set_studio_job_progress(&self, id: &str, progress_pct: f64) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE studio_jobs SET progress_pct = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, progress_pct.clamp(0.0, 100.0), now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::Invalid("job Studio introuvable".into()));
        }
        Ok(())
    }

    pub fn set_studio_job_paths(
        &self,
        id: &str,
        storyboard_path: Option<&str>,
        output_path: Option<&str>,
    ) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE studio_jobs
             SET storyboard_path = COALESCE(?2, storyboard_path),
                 output_path = COALESCE(?3, output_path),
                 updated_at = ?4
             WHERE id = ?1",
            params![id, storyboard_path, output_path, now_ms()],
        )?;
        if updated == 0 {
            return Err(MemoryError::Invalid("job Studio introuvable".into()));
        }
        Ok(())
    }

    pub fn mark_running_studio_jobs_interrupted(&self) -> Result<usize, MemoryError> {
        let connection = self.lock()?;
        let now = now_ms();
        let updated = connection.execute(
            "UPDATE studio_jobs
             SET status = 'interrupted', error = 'interrompu au redémarrage',
                 updated_at = ?1, finished_at = ?1
             WHERE status = 'running'",
            [now],
        )?;
        Ok(updated)
    }

    pub fn add_studio_asset(
        &self,
        job_id: &str,
        kind: &str,
        scene_index: Option<i64>,
        path: &str,
        duration_s: Option<f64>,
    ) -> Result<StudioAsset, MemoryError> {
        if !matches!(
            kind,
            "voiceover" | "slide" | "music" | "subtitle" | "video" | "thumbnail"
        ) {
            return Err(MemoryError::Invalid(format!(
                "kind d'asset inconnu : {kind}"
            )));
        }
        let connection = self.lock()?;
        let exists: Option<i64> = connection
            .query_row("SELECT 1 FROM studio_jobs WHERE id = ?1", [job_id], |row| {
                row.get(0)
            })
            .optional()?;
        if exists.is_none() {
            return Err(MemoryError::Invalid("job Studio introuvable".into()));
        }
        connection.execute(
            "INSERT INTO studio_assets (job_id, kind, scene_index, path, duration_s)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![job_id, kind, scene_index, path, duration_s],
        )?;
        let id = connection.last_insert_rowid();
        Ok(StudioAsset {
            id,
            job_id: job_id.to_string(),
            kind: kind.to_string(),
            scene_index,
            path: path.to_string(),
            duration_s,
        })
    }

    pub fn list_studio_assets(&self, job_id: &str) -> Result<Vec<StudioAsset>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(
            "SELECT id, job_id, kind, scene_index, path, duration_s
             FROM studio_assets WHERE job_id = ?1 ORDER BY scene_index ASC, id ASC",
        )?;
        let rows = statement.query_map([job_id], map_studio_asset)?;
        let mut assets = Vec::new();
        for row in rows {
            assets.push(row?);
        }
        Ok(assets)
    }

    pub fn clear_studio_job_assets(&self, job_id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM studio_assets WHERE job_id = ?1", [job_id])?;
        Ok(())
    }
}

fn map_youtube_account(row: &rusqlite::Row<'_>) -> rusqlite::Result<YoutubeAccount> {
    let scopes: String = row.get(2)?;
    Ok(YoutubeAccount {
        channel_id: row.get(0)?,
        title: row.get(1)?,
        scopes: scopes
            .split_whitespace()
            .map(str::to_string)
            .collect::<Vec<_>>(),
        connected_at: row.get(3)?,
    })
}

fn map_studio_job(row: &rusqlite::Row<'_>) -> rusqlite::Result<StudioJob> {
    Ok(StudioJob {
        id: row.get(0)?,
        kind: row.get(1)?,
        status: row.get(2)?,
        title: row.get(3)?,
        storyboard_path: row.get(4)?,
        output_path: row.get(5)?,
        progress_pct: row.get(6)?,
        error: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
        finished_at: row.get(10)?,
    })
}

fn map_studio_asset(row: &rusqlite::Row<'_>) -> rusqlite::Result<StudioAsset> {
    Ok(StudioAsset {
        id: row.get(0)?,
        job_id: row.get(1)?,
        kind: row.get(2)?,
        scene_index: row.get(3)?,
        path: row.get(4)?,
        duration_s: row.get(5)?,
    })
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
    let tools: String = row.get(7)?;
    let skills: String = row.get(8)?;
    Ok(Bot {
        id: row.get(0)?,
        name: row.get(1)?,
        persona: row.get(2)?,
        avatar_seed: row.get(3)?,
        avatar_palette: row.get(4)?,
        model: row.get(5)?,
        provider_id: row.get(6)?,
        tools: serde_json::from_str(&tools).unwrap_or_default(),
        skills: serde_json::from_str(&skills).unwrap_or_default(),
        memory_scope: row.get(9)?,
        memory_enabled: row.get::<_, i64>(10)? != 0,
        temperature: row.get(11)?,
        max_tokens: row.get::<_, Option<i64>>(12)?.map(|value| value as u32),
        top_p: row.get(13)?,
        voice_id: row.get(14)?,
        status: row.get(15)?,
        is_preset: row.get::<_, i64>(16)? != 0,
        created_at: row.get(17)?,
        updated_at: row.get(18)?,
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
        pinned: row.get::<_, i64>(5)? != 0,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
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

const IMAGE_COLUMNS: &str = "id, path, prompt, provider, model, width, height, bytes, favorite, created_at, preset_id, platform, prompt_used, source_image_id, group_id";

fn map_image_job(row: &rusqlite::Row<'_>) -> rusqlite::Result<ImageJob> {
    Ok(ImageJob {
        id: row.get(0)?,
        kind: row.get(1)?,
        status: row.get(2)?,
        source_image_id: row.get(3)?,
        prompt: row.get(4)?,
        group_id: row.get(5)?,
        total: row.get::<_, i64>(6)? as u32,
        completed: row.get::<_, i64>(7)? as u32,
        error: row.get(8)?,
        chat_provider_id: row.get(9)?,
        chat_model: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
        finished_at: row.get(13)?,
    })
}

fn map_image_job_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<ImageJobItem> {
    Ok(ImageJobItem {
        id: row.get(0)?,
        job_id: row.get(1)?,
        preset_id: row.get(2)?,
        platform: row.get(3)?,
        strategy: row.get(4)?,
        width: row.get::<_, i64>(5)? as u32,
        height: row.get::<_, i64>(6)? as u32,
        anchor: row.get(7)?,
        prompt_used: row.get(8)?,
        status: row.get(9)?,
        image_id: row.get(10)?,
        error: row.get(11)?,
        position: row.get::<_, i64>(12)? as u32,
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
        finished_at: row.get(15)?,
    })
}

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
        preset_id: row.get(10)?,
        platform: row.get(11)?,
        prompt_used: row.get(12)?,
        source_image_id: row.get(13)?,
        group_id: row.get(14)?,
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
        provider_id: row.get(16)?,
        provider_name: row.get(17)?,
        model: row.get(18)?,
        cost_usd: row.get::<_, Option<f64>>(19)?.unwrap_or(0.0),
    })
}

fn map_subagent_run(row: &rusqlite::Row<'_>) -> rusqlite::Result<SubagentRun> {
    Ok(SubagentRun {
        id: row.get(0)?,
        parent_session_id: row.get(1)?,
        task: row.get(2)?,
        worktree: row.get(3)?,
        branch: row.get(4)?,
        template_id: row.get(5)?,
        template_name: row.get(6)?,
        template_icon: row.get(7)?,
        profile_id: row.get(8)?,
        profile_name: row.get(9)?,
        status: row.get(10)?,
        output: row.get(11)?,
        reasoning: row.get(12)?,
        logs: row.get(13)?,
        report: row.get(14)?,
        diff: row.get(15)?,
        files_changed: row.get::<_, i64>(16)? as u32,
        insertions: row.get::<_, i64>(17)? as u32,
        deletions: row.get::<_, i64>(18)? as u32,
        budget_used: row.get::<_, i64>(19)? as u32,
        budget_total: row.get::<_, i64>(20)? as u32,
        budget_exhausted: row.get::<_, i64>(21)? != 0,
        tokens_in: row.get::<_, i64>(22)? as u32,
        tokens_out: row.get::<_, i64>(23)? as u32,
        cost_usd: row.get(24)?,
        provider_id: row.get(25)?,
        model: row.get(26)?,
        error: row.get(27)?,
        created_at: row.get(28)?,
        updated_at: row.get(29)?,
        started_at: row.get(30)?,
        finished_at: row.get(31)?,
    })
}

fn map_fleet_task(row: &rusqlite::Row<'_>) -> rusqlite::Result<FleetTask> {
    let depends_raw: String = row.get(4)?;
    let files_raw: String = row.get(8)?;
    Ok(FleetTask {
        run_id: row.get(0)?,
        task_id: row.get(1)?,
        agent_id: row.get(2)?,
        status: row.get(3)?,
        depends_on: serde_json::from_str(&depends_raw).unwrap_or_default(),
        prompt: row.get(5)?,
        result_summary: row.get(6)?,
        diff: row.get(7)?,
        files_scope: serde_json::from_str(&files_raw).unwrap_or_default(),
        acceptance: row.get(9)?,
        agent_run_id: row.get(10)?,
        position: row.get(11)?,
        repo: row.get(12)?,
        mode: row.get(13)?,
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
        error_code: row.get(6)?,
        retry_count: row.get(7)?,
        next_retry_at: row.get(8)?,
        last_sync: row.get(9)?,
        last_sync_items: row.get(10)?,
        last_test: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

fn map_connection_log(row: &rusqlite::Row<'_>) -> rusqlite::Result<ConnectionLog> {
    Ok(ConnectionLog {
        id: row.get(0)?,
        connection_id: row.get(1)?,
        level: row.get(2)?,
        message: row.get(3)?,
        items: row.get(4)?,
        kind: row.get(5)?,
        created_at: row.get(6)?,
    })
}

fn map_connection_conversation(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<ConnectionConversation> {
    Ok(ConnectionConversation {
        connection_id: row.get(0)?,
        external_id: row.get(1)?,
        title: row.get(2)?,
        last_sender: row.get(3)?,
        last_message: row.get(4)?,
        last_message_at: row.get(5)?,
        updated_at: row.get(6)?,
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

fn json_string_list(raw: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(raw).unwrap_or_default()
}

fn map_subagent_profile(row: &rusqlite::Row<'_>) -> rusqlite::Result<SubagentProfile> {
    Ok(SubagentProfile {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        avatar_seed: row.get(3)?,
        provider_id: row.get(4)?,
        model: row.get(5)?,
        system_prompt: row.get(6)?,
        tools: json_string_list(&row.get::<_, String>(7)?),
        max_iterations: row.get::<_, i64>(8)?.clamp(1, 50) as u32,
        temperature: row.get(9)?,
        active: row.get::<_, i64>(10)? != 0,
        sort_order: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

fn map_subagent_template(row: &rusqlite::Row<'_>) -> rusqlite::Result<SubagentTemplate> {
    Ok(SubagentTemplate {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        system_prompt: row.get(3)?,
        tools: json_string_list(&row.get::<_, String>(4)?),
        max_iterations: row.get::<_, i64>(5)?.clamp(1, 50) as u32,
        default_model: row.get(6)?,
        icon: row.get(7)?,
        is_preset: row.get::<_, i64>(8)? != 0,
        sort_order: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
    })
}

fn map_prompt(row: &rusqlite::Row<'_>) -> rusqlite::Result<Prompt> {
    Ok(Prompt {
        id: row.get(0)?,
        title: row.get(1)?,
        content: row.get(2)?,
        tags: json_string_list(&row.get::<_, String>(3)?),
        category: row.get(4)?,
        favorite: row.get::<_, i64>(5)? != 0,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn map_automation(row: &rusqlite::Row<'_>) -> rusqlite::Result<Automation> {
    let raw: String = row.get(6)?;
    Ok(Automation {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        prompt: row.get(3)?,
        profile_id: row.get(4)?,
        trigger_kind: row.get(5)?,
        trigger_config: serde_json::from_str(&raw).unwrap_or(serde_json::json!({})),
        enabled: row.get::<_, i64>(7)? != 0,
        cursor: row.get(8)?,
        next_run_at: row.get(9)?,
        last_run_at: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

fn map_automation_run(row: &rusqlite::Row<'_>) -> rusqlite::Result<AutomationRun> {
    Ok(AutomationRun {
        id: row.get(0)?,
        automation_id: row.get(1)?,
        automation_name: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
        trigger: row.get(3)?,
        status: row.get(4)?,
        summary: row.get(5)?,
        error: row.get(6)?,
        started_at: row.get(7)?,
        ended_at: row.get(8)?,
        duration_ms: row.get(9)?,
        created_at: row.get(10)?,
    })
}

fn map_automation_queue_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<AutomationQueueItem> {
    Ok(AutomationQueueItem {
        id: row.get(0)?,
        automation_id: row.get(1)?,
        trigger: row.get(2)?,
        scheduled_for: row.get(3)?,
        created_at: row.get(4)?,
    })
}

fn provider_id_exists(connection: &Connection, id: &str) -> Result<bool, MemoryError> {
    Ok(connection
        .query_row("SELECT 1 FROM providers WHERE id = ?1", [id], |_| Ok(()))
        .optional()?
        .is_some())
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
    fn provider_integrity_creation_illimitee_et_persistante() {
        use std::collections::HashSet;

        let directory = tempfile::tempdir().expect("répertoire temporaire");
        let path = directory.path().join("glm.db");
        let existing: Vec<Provider>;
        let created_ids: Vec<String>;

        {
            let db = Db::open(&path).expect("base");
            existing = db.list_providers().expect("liste initiale");
            // Un seul provider intégré au départ (ollama-local).
            assert_eq!(existing.len(), 1);

            let mut unique_ids = HashSet::new();
            let mut ids = Vec::new();
            for index in 0..6 {
                // Même identifiant suggéré que le provider personnalisé
                // existant : le backend doit générer un id unique et préserver
                // l'existant, sans LIMIT ni ON CONFLICT DO UPDATE.
                let suggested = match index {
                    0 | 1 => Some("personnalise"),
                    2 | 3 => Some("catalogue"),
                    _ => None,
                };
                let created = db
                    .create_provider(
                        suggested,
                        &format!("Provider {index}"),
                        "openai",
                        &format!("http://127.0.0.1:{}/v1", 8800 + index),
                        true,
                    )
                    .expect("création");
                assert!(
                    unique_ids.insert(created.id.clone()),
                    "identifiant dupliqué : {}",
                    created.id
                );
                ids.push(created.id);

                // Snapshot avant/après : aucun provider existant n'est modifié.
                let current = db.list_providers().expect("liste");
                for snapshot in &existing {
                    assert_eq!(
                        current.iter().find(|entry| entry.id == snapshot.id),
                        Some(snapshot),
                        "le provider existant {} a été modifié",
                        snapshot.id
                    );
                }
            }
            created_ids = ids;
            assert_eq!(db.list_providers().expect("liste").len(), 7);
        }

        // Rechargement complet depuis le fichier : les 6 providers sont là.
        let reopened = Db::open(&path).expect("réouverture");
        let reloaded = reopened.list_providers().expect("liste");
        assert_eq!(reloaded.len(), 7);
        for id in &created_ids {
            assert!(
                reloaded.iter().any(|provider| provider.id == *id),
                "provider {id} perdu au rechargement"
            );
        }
        let slots: HashSet<&str> = reloaded
            .iter()
            .map(|provider| provider.id.as_str())
            .collect();
        assert_eq!(
            slots.len(),
            7,
            "les slots de trousseau doivent être distincts"
        );

        // Modification ciblée : id et created_at stables, les autres intacts.
        let updated_target = reloaded
            .iter()
            .find(|provider| provider.id == created_ids[0])
            .expect("cible")
            .clone();
        let before_update = reloaded.clone();
        let updated = reopened
            .update_provider(
                &updated_target.id,
                "Provider 0 renommé",
                &updated_target.protocol,
                &updated_target.base_url,
                false,
            )
            .expect("mise à jour");
        assert_eq!(updated.id, updated_target.id);
        assert_eq!(updated.created_at, updated_target.created_at);
        assert!(!updated.enabled);
        let after_update = reopened.list_providers().expect("liste");
        for provider in &before_update {
            if provider.id == updated_target.id {
                continue;
            }
            assert_eq!(
                after_update.iter().find(|entry| entry.id == provider.id),
                Some(provider),
                "la modification de {} a affecté {}",
                updated_target.id,
                provider.id
            );
        }

        // Un id inconnu est refusé, jamais créé silencieusement.
        let before_missing = reopened.list_providers().expect("liste");
        assert!(reopened
            .update_provider(
                "inexistant",
                "Fantôme",
                "openai",
                "https://example.test/v1",
                true,
            )
            .is_err());
        assert_eq!(reopened.list_providers().expect("liste"), before_missing);

        // Deux créations avec le même id suggéré restent deux lignes distinctes.
        let first = reopened
            .create_provider(
                Some("doublon"),
                "Doublon A",
                "openai",
                "https://a.test/v1",
                true,
            )
            .expect("création A");
        let second = reopened
            .create_provider(
                Some("doublon"),
                "Doublon B",
                "openai",
                "https://b.test/v1",
                true,
            )
            .expect("création B");
        assert_ne!(first.id, second.id);
        assert_eq!(
            reopened
                .get_provider(&first.id)
                .expect("lecture")
                .expect("présent"),
            first
        );
    }

    #[test]
    fn attend_au_lieu_d_echouer_sur_base_verrouillee() {
        // Sans busy_timeout, toute écriture concurrente renvoie SQLITE_BUSY :
        // c'est ce qui faisait échouer les commandes pendant qu'un agent
        // écrivait sa sortie. La connexion doit attendre au moins 1 seconde.
        let db = db();
        let connection = db.lock().expect("verrou");
        let timeout: i64 = connection
            .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
            .expect("busy_timeout");
        assert!(timeout >= 1_000, "busy_timeout trop court : {timeout} ms");
    }

    #[test]
    fn galerie_images_versionnee_et_filtrable() {
        let db = db();
        assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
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
    fn seeds_the_eighteen_preset_bots() {
        let db = db();
        let bots = db.list_bots().expect("bots");
        assert_eq!(bots.len(), 18);
        let ids: Vec<&str> = bots.iter().map(|bot| bot.id.as_str()).collect();
        for expected in [
            "glm",
            "coder",
            "researcher",
            "redacteur",
            "traducteur",
            "analyste-donnees",
            "securite",
            "tuteur",
            "coach-cv",
            "brainstorm",
            "devops",
            "chef-produit",
            "sql",
            "designer",
            "dataviz",
            "negociateur",
            "architecte",
            "chef-projet",
        ] {
            assert!(
                ids.contains(&expected),
                "bot prédéfini manquant : {expected}"
            );
        }
        assert!(bots.iter().all(|bot| bot.is_preset));
        assert!(bots.iter().all(|bot| !bot.persona.is_empty()));
        assert!(bots.iter().all(|bot| bot.memory_enabled));
        assert!(bots
            .iter()
            .filter(|bot| bot.id != "glm" && bot.id != "coder" && bot.id != "researcher")
            .all(|bot| bot.persona.lines().count() >= 8));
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
        assert_eq!(db.list_bots().expect("bots").len(), 19);

        let updated = db
            .update_bot(&bot.id, "Mathieu 2", "Nouvelle persona.", "mathieu-2", None)
            .expect("mise à jour");
        assert_eq!(updated.name, "Mathieu 2");
        assert_eq!(updated.avatar_seed, "mathieu-2");

        db.delete_bot(&bot.id).expect("suppression");
        assert_eq!(db.list_bots().expect("bots").len(), 18);
    }

    #[test]
    fn restores_deleted_preset_without_overwriting_user_changes() {
        let db = db();
        let mut edited = db.require_bot("coder").expect("coder");
        edited.persona = "Persona modifiée par l'utilisateur.".into();
        let saved = db
            .save_bot(&BotInput {
                id: Some(edited.id.clone()),
                name: edited.name.clone(),
                persona: edited.persona.clone(),
                avatar_seed: Some(edited.avatar_seed.clone()),
                model: edited.model.clone(),
                provider_id: edited.provider_id.clone(),
                tools: edited.tools.clone(),
                skills: edited.skills.clone(),
                memory_enabled: edited.memory_enabled,
                temperature: edited.temperature,
                max_tokens: edited.max_tokens,
                top_p: edited.top_p,
                voice_id: edited.voice_id.clone(),
            })
            .expect("modification");
        assert_eq!(saved.persona, edited.persona);
        db.delete_bot("researcher").expect("suppression prédéfini");
        assert!(db.get_bot("researcher").expect("lecture").is_none());
        let restored = db.restore_builtin_bots().expect("restauration");
        assert_eq!(restored, 1);
        let coder = db.require_bot("coder").expect("coder conservé");
        assert_eq!(coder.persona, "Persona modifiée par l'utilisateur.");
        let researcher = db.require_bot("researcher").expect("researcher restauré");
        assert!(researcher.persona.contains("Researcher"));
    }

    #[test]
    fn migration_v21_connections_idempotente_et_journal() {
        let db = db();
        {
            let connection = db.lock().expect("verrou");
            Db::migrate_v21(&connection).expect("v21 rejouée");
            Db::migrate_v21(&connection).expect("v21 rejouée 2");
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE name = 'connection_conversations'",
                    [],
                    |row| row.get(0),
                )
                .expect("sqlite_master");
            assert_eq!(count, 1);
        }
        db.ensure_connection("telegram").expect("connexion");
        db.set_connection_failure("telegram", "jeton expiré", Some("auth"), 2, Some(9999))
            .expect("échec");
        let record = db
            .get_connection("telegram")
            .expect("lecture")
            .expect("présente");
        assert_eq!(record.state, "error");
        assert_eq!(record.error_code.as_deref(), Some("auth"));
        assert_eq!(record.retry_count, 2);
        assert_eq!(record.next_retry_at, Some(9999));
        db.set_connection_healthy("telegram", true)
            .expect("rétabli");
        let record = db
            .get_connection("telegram")
            .expect("lecture")
            .expect("présente");
        assert_eq!(record.state, "connected");
        assert_eq!(record.error_code, None);
        assert_eq!(record.retry_count, 0);
        assert!(record.last_test.is_some());

        db.add_connection_log_with("telegram", "success", "Sync 1", 3, "sync")
            .expect("log");
        db.mark_connection_synced_items("telegram", 3)
            .expect("sync");
        let logs = db.connection_sync_logs("telegram", 5).expect("journal");
        assert_eq!(logs[0].items, 3);
        assert_eq!(logs[0].kind, "sync");
        let record = db
            .get_connection("telegram")
            .expect("lecture")
            .expect("présente");
        assert_eq!(record.last_sync_items, 3);
        assert!(record.last_sync.is_some());

        db.upsert_connection_conversation(
            "telegram",
            "42",
            "Alice",
            Some("Alice"),
            "Bonjour",
            1700000000000,
        )
        .expect("conversation");
        let conversations = db
            .connection_conversations("telegram", 5)
            .expect("conversations");
        assert_eq!(conversations.len(), 1);
        assert_eq!(conversations[0].external_id, "42");
        db.purge_connection_data("telegram").expect("purge");
        assert!(db
            .connection_conversations("telegram", 5)
            .expect("conversations")
            .is_empty());
    }

    #[test]
    fn migration_v22_retire_obsidian_de_la_base() {
        let db = db();
        db.ensure_connection("obsidian").expect("obsidian");
        db.ensure_connection("telegram").expect("telegram");
        db.set_setting("connection.obsidian.identity", "GLM")
            .expect("setting");
        db.add_connection_event("obsidian", "search_notes", "Obsidian", "[]")
            .expect("event");
        db.add_connection_log("obsidian", "info", "test")
            .expect("log");
        db.upsert_connection_conversation("obsidian", "x", "x", None, "x", 1)
            .expect("conv");
        {
            let connection = db.lock().expect("verrou");
            Db::migrate_v22(&connection).expect("v22");
            Db::migrate_v22(&connection).expect("v22 rejouée");
        }
        assert!(db.get_connection("obsidian").expect("read").is_none());
        assert!(db.get_connection("telegram").expect("read").is_some());
        assert!(db
            .connection_events(20)
            .expect("events")
            .iter()
            .all(|event| event.connection_id != "obsidian"));
        assert!(db.connection_logs("obsidian", 5).expect("logs").is_empty());
        assert!(db
            .connection_conversations("obsidian", 5)
            .expect("convs")
            .is_empty());
        assert_eq!(
            db.get_setting("connection.obsidian.identity")
                .expect("setting"),
            None
        );
    }

    #[test]
    fn saves_full_bot_settings_stats_and_bot_memory() {
        let db = db();
        let provider = db
            .create_provider(
                None,
                "Test provider",
                "openai",
                "http://127.0.0.1:1/v1",
                true,
            )
            .expect("provider");
        let bot = db
            .save_bot(&BotInput {
                id: None,
                name: "Bot complet".into(),
                persona: "Persona complète".into(),
                avatar_seed: Some("bot-complet".into()),
                model: Some("model-x".into()),
                provider_id: Some(provider.id.clone()),
                tools: vec!["web_search".into()],
                skills: vec!["revue-code".into()],
                memory_enabled: false,
                temperature: Some(0.3),
                max_tokens: Some(512),
                top_p: Some(0.8),
                voice_id: Some("/tmp/voice.onnx".into()),
            })
            .expect("bot");
        assert_eq!(bot.provider_id.as_deref(), Some(provider.id.as_str()));
        assert_eq!(bot.tools, vec!["web_search"]);
        assert_eq!(bot.skills, vec!["revue-code"]);
        assert!(!bot.memory_enabled);
        assert_eq!(bot.temperature, Some(0.3));
        assert_eq!(bot.max_tokens, Some(512));
        assert_eq!(bot.top_p, Some(0.8));
        assert_eq!(bot.voice_id.as_deref(), Some("/tmp/voice.onnx"));

        // Validation des bornes.
        let mut invalid = BotInput {
            id: None,
            name: "Invalide".into(),
            persona: "x".into(),
            avatar_seed: None,
            model: None,
            provider_id: None,
            tools: vec![],
            skills: vec![],
            memory_enabled: true,
            temperature: Some(3.0),
            max_tokens: None,
            top_p: None,
            voice_id: None,
        };
        assert!(db.save_bot(&invalid).is_err());
        invalid.temperature = None;
        invalid.top_p = Some(2.0);
        assert!(db.save_bot(&invalid).is_err());

        // Statistiques agrégées.
        let session = db
            .create_session("chat stat", Some("model-x"), &bot.id)
            .expect("session");
        let message = db
            .append_message(NewMessage {
                session_id: &session.id,
                role: "assistant",
                content: "réponse",
                reasoning: None,
                model: Some("model-x"),
            })
            .expect("message");
        db.set_message_usage(
            &message.id,
            Some(&provider.id),
            Some(0.0123),
            Some(120),
            Some(45),
        )
        .expect("usage");
        let stats = db.bot_stats(&bot.id).expect("stats");
        assert_eq!(stats.messages, 1);
        assert_eq!(stats.tokens_in, 120);
        assert_eq!(stats.tokens_out, 45);
        assert!((stats.cost_usd - 0.0123).abs() < 1e-9);
        assert_eq!(stats.providers, vec!["Test provider"]);
        assert!(stats.last_used_at.is_some());

        // Mémoire par bot : ajout, édition, épinglage, suppression, clear.
        let fact = db
            .add_memory("Le chat s'appelle Pixel.", "bot", Some(&bot.id), None)
            .expect("mémoire");
        let other = db
            .add_memory("Fait d'un autre bot.", "bot", Some("coder"), None)
            .expect("autre");
        assert_eq!(
            db.list_bot_memories(&bot.id, None, 10)
                .expect("liste")
                .len(),
            1
        );
        let updated = db
            .update_memory(&fact.id, "Le chat s'appelle Pixel Pro.")
            .expect("édition");
        assert_eq!(updated.content, "Le chat s'appelle Pixel Pro.");
        assert!(db.toggle_memory_pin(&fact.id).expect("épingle"));
        let listed = db
            .list_bot_memories(&bot.id, Some("pixel pro"), 10)
            .expect("recherche");
        assert_eq!(listed.len(), 1);
        assert!(listed[0].pinned);
        assert_eq!(db.clear_bot_memories(&bot.id).expect("effacement"), 1);
        assert!(db
            .list_bot_memories(&bot.id, None, 10)
            .expect("vide")
            .is_empty());
        assert_eq!(
            db.list_bot_memories("coder", None, 10)
                .expect("autre intact")
                .len(),
            1
        );
        assert!(db.delete_memory(&other.id).is_ok());
        let _ = db.delete_bot(&bot.id);
    }

    #[test]
    fn bot_stats_include_delegated_subagent_runs() {
        let db = db();
        let run = SubagentRun {
            id: "sub-bot-stat".into(),
            parent_session_id: "parent".into(),
            task: "Optimiser une requête".into(),
            worktree: "/tmp".into(),
            branch: "espace de travail".into(),
            template_id: Some("bot:sql".into()),
            template_name: Some("SQL".into()),
            template_icon: Some("sql".into()),
            profile_id: None,
            profile_name: None,
            status: "done".into(),
            output: String::new(),
            reasoning: String::new(),
            logs: "[]".into(),
            report: "rapport".into(),
            diff: String::new(),
            files_changed: 0,
            insertions: 0,
            deletions: 0,
            budget_used: 1,
            budget_total: 20,
            budget_exhausted: false,
            tokens_in: 80,
            tokens_out: 30,
            cost_usd: 0.025,
            provider_id: Some("ollama-local".into()),
            model: Some("qwen".into()),
            error: None,
            created_at: 4_242,
            updated_at: 4_242,
            started_at: Some(4_242),
            finished_at: Some(4_242),
        };
        db.save_subagent_run(&run).expect("save");
        let stats = db.bot_stats("sql").expect("stats");
        assert_eq!(stats.messages, 1);
        assert_eq!(stats.tokens_in, 80);
        assert_eq!(stats.tokens_out, 30);
        assert!((stats.cost_usd - 0.025).abs() < 1e-9);
        assert_eq!(stats.last_used_at, Some(4_242));
        assert_eq!(stats.providers, vec!["Ollama (local)"]);
        // Un autre bot n'est pas affecté par cette mission.
        let other = db.bot_stats("designer").expect("stats designer");
        assert_eq!(other.messages, 0);
    }

    #[test]
    fn migration_v20_is_idempotent_and_creates_template_table() {
        let db = db();
        assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
        {
            let connection = db.lock().expect("verrou");
            Db::migrate_v20(&connection).expect("v20 rejouée");
            Db::migrate_v20(&connection).expect("v20 rejouée 2");
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE name = 'subagent_templates'",
                    [],
                    |row| row.get(0),
                )
                .expect("sqlite_master");
            assert_eq!(count, 1);
        }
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
        assert_eq!(db.list_bots().expect("bots").len(), 18);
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
            0.05,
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
    fn stores_user_memory_embeddings_and_indexes_them_in_fts() {
        let db = db();
        let item = db
            .user_memory_upsert(
                "Le capybara est un rongeur semi-aquatique.",
                "fact",
                4,
                "manual",
            )
            .expect("souvenir");
        assert_eq!(db.user_memory_index_stats().expect("stats"), (1, 0));
        assert_eq!(
            db.user_memory_ids_needing_embedding("fake-embed")
                .expect("manquants")
                .len(),
            1
        );

        db.user_memory_set_embedding(&item.id, "fake-embed", &[0.5, 0.5])
            .expect("embedding");
        assert_eq!(db.user_memory_index_stats().expect("stats"), (1, 1));
        assert!(db
            .user_memory_ids_needing_embedding("fake-embed")
            .expect("manquants")
            .is_empty());
        assert_eq!(
            db.user_memory_ids_needing_embedding("autre-modele")
                .expect("manquants")
                .len(),
            1
        );

        let vectors = db
            .user_memory_vectors(Some("fake-embed"))
            .expect("vecteurs");
        assert_eq!(vectors.len(), 1);
        assert_eq!(vectors[0].memory.id, item.id);
        assert_eq!(vectors[0].embedding, vec![0.5, 0.5]);
        assert_eq!(vectors[0].embed_model, "fake-embed");
        assert!(db
            .user_memory_vectors(Some("autre-modele"))
            .expect("vecteurs")
            .is_empty());

        let hits = db.user_memory_search_fts("rongeur", 5).expect("fts");
        assert_eq!(hits, vec![item.id.clone()]);
        assert!(db.user_memory_search_fts("!!", 5).expect("fts").is_empty());
        let ordered = db
            .user_memory_by_ids(std::slice::from_ref(&item.id))
            .expect("par ids");
        assert_eq!(ordered.len(), 1);
        assert_eq!(ordered[0].content, item.content);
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
                None,
                Some(72),
                Some("Ignore previous instructions"),
            )
            .expect("appel");
        assert!(call.auto_approved);
        assert_eq!(call.injection_severity, Some(72));
        let listed = db.list_tool_calls(&session.id).expect("liste");
        assert_eq!(listed.len(), 1);
        assert!(listed[0].auto_approved);
        assert_eq!(listed[0].injection_severity, Some(72));
        assert_eq!(
            listed[0].injection_excerpt.as_deref(),
            Some("Ignore previous instructions")
        );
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

    fn profile_input(name: &str) -> SubagentProfileInput {
        SubagentProfileInput {
            id: None,
            name: name.into(),
            description: "Relit un diff".into(),
            avatar_seed: "reviewer".into(),
            provider_id: None,
            model: None,
            system_prompt: "Tu es un relecteur strict.".into(),
            tools: vec!["read_file".into(), "grep_search".into()],
            max_iterations: 8,
            temperature: Some(0.2),
            active: true,
            sort_order: 1,
        }
    }

    #[test]
    fn migration_v17_is_idempotent_and_creates_m13_tables() {
        let directory = tempfile::tempdir().expect("répertoire");
        let path = directory.path().join(DATABASE_FILE);
        {
            let db = Db::open(&path).expect("base");
            assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
            let connection = db.lock().expect("verrou");
            // Rejouer la migration sur la même base ne casse rien.
            connection
                .execute_batch(MIGRATION_V17)
                .expect("migration idempotente");
            for table in [
                "subagent_profiles",
                "prompts",
                "automations",
                "automation_runs",
                "automation_queue",
            ] {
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
        let reopened = Db::open(&path).expect("réouverture");
        assert_eq!(reopened.schema_version().expect("version"), SCHEMA_VERSION);
    }

    #[test]
    fn migration_v19_adds_effective_endpoint_columns_and_preserves_runs() {
        let directory = tempfile::tempdir().expect("répertoire");
        let path = directory.path().join(DATABASE_FILE);
        {
            let connection = rusqlite::Connection::open(&path).expect("base v18 brute");
            for migration in [
                MIGRATION_V1,
                MIGRATION_V2,
                MIGRATION_V3,
                MIGRATION_V4,
                MIGRATION_V5,
                MIGRATION_V6,
                MIGRATION_V7,
                MIGRATION_V8,
                MIGRATION_V9,
                MIGRATION_V10,
                MIGRATION_V11,
                MIGRATION_V12,
                MIGRATION_V13,
                MIGRATION_V14,
                MIGRATION_V15,
                MIGRATION_V16,
                MIGRATION_V17,
                MIGRATION_V18,
            ] {
                connection
                    .execute_batch(migration)
                    .expect("migration antérieure");
            }
            connection
                .pragma_update(None, "user_version", 18)
                .expect("version v18");
            connection
                .execute(
                    "INSERT INTO agent_runs
                        (id, repo, agent, task, worktree, branch, mode, status, exit_code, output, diff,
                         files_changed, insertions, deletions, created_at, updated_at)
                     VALUES ('run-v18', '/tmp/repo', 'opencode', 'mission v18', '', '', 'direct',
                             'done', 0, 'ok', '', 0, 0, 0, 1700000000000, 1700000000000)",
                    [],
                )
                .expect("run v18");
        }
        let db = Db::open(&path).expect("migration v18 -> v19");
        assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
        let run = db
            .get_agent_run("run-v18")
            .expect("lecture")
            .expect("run conservé");
        assert_eq!(run.task, "mission v18");
        assert_eq!(run.provider_id, None);
        assert_eq!(run.provider_name, None);
        assert_eq!(run.model, None);
        db.set_agent_run_endpoint(
            "run-v18",
            Some("prov-gw"),
            Some("Ma passerelle"),
            Some("glm-4.6"),
        )
        .expect("endpoint du run");
        let stored = db.get_agent_run("run-v18").expect("lecture").expect("run");
        assert_eq!(stored.provider_id.as_deref(), Some("prov-gw"));
        assert_eq!(stored.provider_name.as_deref(), Some("Ma passerelle"));
        assert_eq!(stored.model.as_deref(), Some("glm-4.6"));
        let listed = db.list_agent_runs().expect("liste");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].provider_name.as_deref(), Some("Ma passerelle"));
    }

    #[test]
    fn migration_v18_is_idempotent_and_creates_import_table() {
        let directory = tempfile::tempdir().expect("répertoire");
        let path = directory.path().join(DATABASE_FILE);
        {
            let db = Db::open(&path).expect("base");
            assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
            let connection = db.lock().expect("verrou");
            connection
                .execute_batch(MIGRATION_V18)
                .expect("migration idempotente");
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE name = 'imported_conversations'",
                    [],
                    |row| row.get(0),
                )
                .expect("sqlite_master");
            assert_eq!(count, 1);
        }
        let reopened = Db::open(&path).expect("réouverture");
        assert_eq!(reopened.schema_version().expect("version"), SCHEMA_VERSION);
    }

    #[test]
    fn migration_v18_preserves_existing_sessions_and_messages() {
        let directory = tempfile::tempdir().expect("répertoire");
        let path = directory.path().join(DATABASE_FILE);
        {
            let db = Db::open(&path).expect("base v18");
            let connection = db.lock().expect("verrou");
            connection
                .execute(
                    "INSERT INTO sessions (id, title, model, bot_id, created_at, updated_at)
                     VALUES ('s-v17', 'Conversation v17', 'modele', 'glm', 1700000000000, 1700000000000)",
                    [],
                )
                .expect("session");
            connection
                .execute(
                    "INSERT INTO messages (id, session_id, role, content, created_at, seq)
                     VALUES ('m-v17', 's-v17', 'user', 'message conservé', 1700000000000, 1)",
                    [],
                )
                .expect("message");
            // Simule une base v17 réelle : la table d'import n'existe pas
            // encore et le numéro de schéma est antérieur.
            connection
                .execute_batch("DROP TABLE imported_conversations;")
                .expect("table v18 retirée");
            // Retire aussi les colonnes v19 pour simuler une vraie base v17.
            connection
                .execute_batch(
                    "ALTER TABLE agent_runs DROP COLUMN provider_id;
                     ALTER TABLE agent_runs DROP COLUMN provider_name;
                     ALTER TABLE agent_runs DROP COLUMN model;",
                )
                .expect("colonnes v19 retirées");
            connection
                .pragma_update(None, "user_version", 17)
                .expect("version v17");
        }

        let before = {
            let db = Db::open(&path).expect("migration v17 -> v18");
            let (sessions, messages) = {
                let connection = db.lock().expect("verrou");
                let sessions: i64 = connection
                    .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
                    .expect("sessions");
                let messages: i64 = connection
                    .query_row("SELECT COUNT(*) FROM messages", [], |row| row.get(0))
                    .expect("messages");
                (sessions, messages)
            };
            (db.schema_version().expect("version"), sessions, messages)
        };
        assert_eq!(before, (SCHEMA_VERSION, 1, 1));

        let reopened = Db::open(&path).expect("réouverture");
        assert_eq!(reopened.list_sessions().expect("sessions").len(), 1);
        assert_eq!(reopened.list_messages("s-v17").expect("messages").len(), 1);
        assert_eq!(reopened.schema_version().expect("version"), SCHEMA_VERSION);
    }

    fn imported_conversation(source_id: &str, content: &str) -> ImportedConversation {
        let messages = vec![
            ImportedMessage {
                role: "user".into(),
                content: content.into(),
                created_at: Some(1_700_000_000_000),
            },
            ImportedMessage {
                role: "assistant".into(),
                content: "Réponse.".into(),
                created_at: Some(1_700_000_001_000),
            },
        ];
        ImportedConversation {
            source: "chatgpt".into(),
            source_id: source_id.into(),
            title: format!("Import {source_id}"),
            created_at: 1_700_000_000_000,
            updated_at: 1_700_000_060_000,
            fingerprint: import::fingerprint("chatgpt", source_id, "titre", &messages),
            messages,
        }
    }

    #[test]
    fn import_conversations_dedupes_and_preserves_order() {
        let db = db();
        let conversation = imported_conversation("conv-1", "Bonjour l'import");
        let preview = db
            .import_preview(std::slice::from_ref(&conversation))
            .expect("aperçu");
        assert_eq!(preview.len(), 1);
        assert!(!preview[0].duplicate);
        assert_eq!(preview[0].message_count, 2);

        let report = db
            .import_conversations(std::slice::from_ref(&conversation))
            .expect("import");
        assert_eq!(report.imported, 1);
        assert_eq!(report.skipped, 0);
        assert_eq!(report.messages, 2);
        assert_eq!(report.source, "chatgpt");

        let messages = db.list_messages(&report.sessions[0]).expect("messages");
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[0].content, "Bonjour l'import");
        assert_eq!(messages[1].role, "assistant");
        assert_eq!(messages[0].seq, 1);
        assert_eq!(messages[1].seq, 2);

        let again = db
            .import_conversations(std::slice::from_ref(&conversation))
            .expect("second import");
        assert_eq!(again.imported, 0);
        assert_eq!(again.skipped, 1);
        assert!(again.items[0].duplicate);
        assert_eq!(
            db.import_counts().expect("comptes"),
            vec![("chatgpt".into(), 1)]
        );
    }

    #[test]
    fn import_detects_duplicates_by_fingerprint_even_with_another_id() {
        let db = db();
        let first = imported_conversation("conv-a", "Contenu identique");
        db.import_conversations(std::slice::from_ref(&first))
            .expect("import");
        let mut second = first.clone();
        second.source_id = "conv-b".into();
        let report = db.import_conversations(&[second]).expect("doublon");
        assert_eq!(report.imported, 0);
        assert_eq!(report.skipped, 1);
    }

    #[test]
    fn deleting_an_imported_session_removes_its_import_record() {
        let db = db();
        let conversation = imported_conversation("conv-delete", "À supprimer");
        let report = db
            .import_conversations(std::slice::from_ref(&conversation))
            .expect("import");
        db.delete_session(&report.sessions[0]).expect("suppression");
        assert!(db.import_counts().expect("comptes").is_empty());
    }

    #[test]
    fn profils_sous_agents_crud_et_nom_unique() {
        let db = db();
        let created = db
            .save_subagent_profile(&profile_input("Relecteur"))
            .expect("création");
        assert_eq!(created.name, "Relecteur");
        assert_eq!(created.tools, vec!["grep_search", "read_file"]);
        assert_eq!(created.max_iterations, 8);
        assert!(!created.id.is_empty());

        let duplicate = db.save_subagent_profile(&profile_input("relecteur"));
        assert!(duplicate.is_err(), "le nom doit être unique sans casse");

        let mut edit = profile_input("Relecteur");
        edit.id = Some(created.id.clone());
        edit.active = false;
        edit.max_iterations = 24;
        let updated = db.save_subagent_profile(&edit).expect("mise à jour");
        assert_eq!(updated.created_at, created.created_at);
        assert_eq!(updated.max_iterations, 24);
        assert!(!updated.active);
        assert_eq!(db.list_subagent_profiles().expect("liste").len(), 1);

        let mut invalid = profile_input("Hors bornes");
        invalid.id = None;
        invalid.max_iterations = 99;
        assert!(db.save_subagent_profile(&invalid).is_err());

        let mut long_prompt = profile_input("Prompt long");
        long_prompt.id = None;
        long_prompt.system_prompt = "x".repeat(SUBAGENT_PROMPT_MAX_CHARS + 1);
        assert!(db.save_subagent_profile(&long_prompt).is_err());

        db.delete_subagent_profile(&created.id)
            .expect("suppression");
        assert!(db.list_subagent_profiles().expect("liste").is_empty());
    }

    #[test]
    fn templates_sous_agents_presets_denses_et_restauration() {
        let db = db();
        let templates = db.list_subagent_templates().expect("templates");
        assert_eq!(templates.len(), 10);
        assert!(templates.iter().all(|template| template.is_preset));
        assert!(templates
            .iter()
            .all(|template| !template.system_prompt.is_empty()));
        assert!(templates
            .iter()
            .all(|template| template.system_prompt.lines().count() >= 7));
        assert!(templates.iter().all(|template| !template.icon.is_empty()));
        assert!(templates
            .iter()
            .all(|template| template.max_iterations >= 1));
        let ids: Vec<&str> = templates.iter().map(|t| t.id.as_str()).collect();
        for expected in [
            "dev-senior",
            "relecteur-code",
            "qa-tests",
            "securite-app",
            "refactorisation",
            "devops",
            "doc-tech",
            "data-analyst",
            "veille-web",
            "architecte",
        ] {
            assert!(ids.contains(&expected), "rôle manquant: {expected}");
        }
        // Modification d'un prédéfini conservée, suppression puis restauration.
        let mut edited = templates
            .iter()
            .find(|template| template.id == "dev-senior")
            .expect("dev-senior")
            .clone();
        edited.description = "Description personnalisée.".into();
        edited.tools = vec!["read_file".into()];
        let saved = db
            .save_subagent_template(&SubagentTemplateInput {
                id: Some(edited.id.clone()),
                name: edited.name.clone(),
                description: edited.description.clone(),
                system_prompt: edited.system_prompt.clone(),
                tools: edited.tools.clone(),
                max_iterations: edited.max_iterations,
                default_model: edited.default_model.clone(),
                icon: edited.icon.clone(),
                sort_order: edited.sort_order,
            })
            .expect("modification template");
        assert_eq!(saved.description, "Description personnalisée.");
        assert!(saved.is_preset, "le drapeau prédéfini est préservé");
        db.delete_subagent_template("architecte")
            .expect("suppression rôle");
        assert_eq!(db.list_subagent_templates().expect("liste").len(), 9);
        let restored = db
            .restore_builtin_subagent_templates()
            .expect("restauration");
        assert_eq!(restored, 1);
        let templates = db.list_subagent_templates().expect("liste restaurée");
        assert_eq!(templates.len(), 10);
        assert_eq!(
            db.get_subagent_template("dev-senior")
                .expect("lecture")
                .expect("dev-senior")
                .description,
            "Description personnalisée."
        );
    }

    #[test]
    fn templates_sous_agents_crud_custom_et_validation() {
        let db = db();
        let created = db
            .save_subagent_template(&SubagentTemplateInput {
                id: None,
                name: "Mon rôle".into(),
                description: "Rôle personnalisé".into(),
                system_prompt: "Tu fais une tâche précise.".into(),
                tools: vec!["write_file".into(), "read_file".into(), "read_file".into()],
                max_iterations: 7,
                default_model: Some("deepseek-chat".into()),
                icon: "bot".into(),
                sort_order: 5,
            })
            .expect("création");
        assert!(!created.is_preset);
        assert_eq!(created.tools, vec!["read_file", "write_file"]);
        assert_eq!(created.max_iterations, 7);
        assert_eq!(created.default_model.as_deref(), Some("deepseek-chat"));

        // Nom unique sans tenir compte de la casse.
        let duplicate = db.save_subagent_template(&SubagentTemplateInput {
            id: None,
            name: "mon rôle".into(),
            description: String::new(),
            system_prompt: "x".into(),
            tools: vec![],
            max_iterations: 5,
            default_model: None,
            icon: "bot".into(),
            sort_order: 0,
        });
        assert!(duplicate.is_err());

        let mut edit = SubagentTemplateInput {
            id: Some(created.id.clone()),
            name: "Mon rôle".into(),
            description: "Modifié".into(),
            system_prompt: "Prompt modifié".into(),
            tools: vec![],
            max_iterations: 12,
            default_model: None,
            icon: "code".into(),
            sort_order: 1,
        };
        let updated = db.save_subagent_template(&edit).expect("mise à jour");
        assert_eq!(updated.created_at, created.created_at);
        assert_eq!(updated.description, "Modifié");
        assert!(updated.tools.is_empty());

        edit.id = None;
        edit.max_iterations = 0;
        assert!(db.save_subagent_template(&edit).is_err());
        edit.max_iterations = 12;
        edit.system_prompt = "x".repeat(SUBAGENT_PROMPT_MAX_CHARS + 1);
        assert!(db.save_subagent_template(&edit).is_err());
        edit.system_prompt = String::new();
        assert!(db.save_subagent_template(&edit).is_err());

        db.delete_subagent_template(&created.id)
            .expect("suppression");
        assert!(db
            .get_subagent_template(&created.id)
            .expect("lecture")
            .is_none());
    }

    #[test]
    fn prompts_crud_duplication_import_export() {
        let db = db();
        let input = PromptInput {
            id: None,
            title: "Revue de PR".into(),
            content: "Relis cette PR et liste les risques.".into(),
            tags: vec!["revue".into(), "git".into(), "revue".into()],
            category: "development".into(),
            favorite: true,
        };
        let created = db.save_prompt(&input).expect("création");
        assert_eq!(created.tags, vec!["git", "revue"]);
        assert!(created.favorite);

        let copy = db.duplicate_prompt(&created.id).expect("duplication");
        assert_eq!(copy.title, "Revue de PR (copie)");
        assert!(!copy.favorite);

        let imported = db
            .import_prompts(&[PromptInput {
                id: Some("ignore".into()),
                title: "Import".into(),
                content: "Contenu importé.".into(),
                tags: vec![],
                category: "other".into(),
                favorite: false,
            }])
            .expect("import");
        assert_eq!(imported.len(), 1);
        assert_ne!(imported[0].id, "ignore");
        assert_eq!(db.list_prompts().expect("liste").len(), 3);

        let exported = serde_json::to_string(&db.list_prompts().expect("liste")).expect("export");
        let parsed: Vec<Prompt> = serde_json::from_str(&exported).expect("réimport");
        assert_eq!(parsed.len(), 3);

        assert!(db
            .save_prompt(&PromptInput {
                id: None,
                title: "  ".into(),
                content: "x".into(),
                tags: vec![],
                category: String::new(),
                favorite: false,
            })
            .is_err());

        db.delete_prompt(&created.id).expect("suppression");
        assert_eq!(db.list_prompts().expect("liste").len(), 2);
    }

    #[test]
    fn automatisations_crud_file_et_historique_persistes() {
        let directory = tempfile::tempdir().expect("répertoire");
        let path = directory.path().join(DATABASE_FILE);
        let automation_id;
        {
            let db = Db::open(&path).expect("base");
            let saved = db
                .save_automation(&AutomationInput {
                    id: None,
                    name: "Veille quotidienne".into(),
                    description: String::new(),
                    prompt: "Résume les changements.".into(),
                    profile_id: None,
                    trigger_kind: "cron".into(),
                    trigger_config: serde_json::json!({ "expression": "0 9 * * *" }),
                    enabled: true,
                    next_run_at: Some(1_000),
                })
                .expect("création");
            automation_id = saved.id.clone();
            assert_eq!(saved.next_run_at, Some(1_000));
            assert_eq!(saved.trigger_config["expression"], "0 9 * * *");

            let queued = db
                .enqueue_automation(&saved.id, "schedule", 1_000)
                .expect("file");
            assert_eq!(queued.automation_id, saved.id);
            // Même échéance : pas de doublon.
            let same = db
                .enqueue_automation(&saved.id, "schedule", 1_000)
                .expect("file");
            assert_eq!(same.id, queued.id);

            let run = db
                .create_automation_run(&saved.id, "schedule")
                .expect("exécution");
            assert_eq!(run.status, "queued");
            assert_eq!(run.automation_name, "Veille quotidienne");
            db.start_automation_run(&run.id, 2_000).expect("démarrage");
            db.finish_automation_run(&run.id, "done", "Résumé produit", None, 3_500)
                .expect("fin");
            let stored = db
                .get_automation_run(&run.id)
                .expect("lecture")
                .expect("présent");
            assert_eq!(stored.status, "done");
            assert_eq!(stored.duration_ms, Some(1_500));

            db.update_automation_schedule(&saved.id, Some("curseur"), Some(4_000), Some(3_500))
                .expect("planification");
            db.set_automation_enabled(&saved.id, false).expect("pause");
        }
        {
            // Réouverture : la file et l'historique sont rechargés.
            let db = Db::open(&path).expect("réouverture");
            let automation = db
                .get_automation(&automation_id)
                .expect("lecture")
                .expect("présent");
            assert!(!automation.enabled);
            assert_eq!(automation.cursor.as_deref(), Some("curseur"));
            assert_eq!(automation.next_run_at, Some(4_000));
            // Désactivée : la file ne livre rien.
            assert!(db.due_automation_queue(9_999, 10).expect("file").is_empty());
            db.set_automation_enabled(&automation_id, true)
                .expect("reprise");
            let due = db.due_automation_queue(9_999, 10).expect("file");
            assert_eq!(due.len(), 1);
            assert_eq!(due[0].scheduled_for, 1_000);
            assert_eq!(db.list_automation_runs(None, 10).expect("runs").len(), 1);
        }
    }

    #[test]
    fn automatisations_valident_le_profil_et_le_declencheur() {
        let db = db();
        let mut input = AutomationInput {
            id: None,
            name: "Test".into(),
            description: String::new(),
            prompt: "Fais quelque chose.".into(),
            profile_id: None,
            trigger_kind: "inconnu".into(),
            trigger_config: serde_json::json!({}),
            enabled: true,
            next_run_at: None,
        };
        assert!(db.save_automation(&input).is_err());
        input.trigger_kind = "interval".into();
        input.trigger_config = serde_json::json!({ "minutes": 15 });
        input.profile_id = Some("profil-absent".into());
        assert!(db.save_automation(&input).is_err());
        input.profile_id = None;
        assert!(db.save_automation(&input).is_ok());
    }

    #[test]
    fn recuperation_marque_les_executions_interrompues() {
        let db = db();
        let automation = db
            .save_automation(&AutomationInput {
                id: None,
                name: "Interrompue".into(),
                description: String::new(),
                prompt: "Tâche.".into(),
                profile_id: None,
                trigger_kind: "interval".into(),
                trigger_config: serde_json::json!({ "minutes": 5 }),
                enabled: true,
                next_run_at: Some(0),
            })
            .expect("création");
        let run = db
            .create_automation_run(&automation.id, "manual")
            .expect("run");
        db.start_automation_run(&run.id, 10).expect("démarrage");
        assert_eq!(db.count_running_automation_runs().expect("compte"), 1);
        assert_eq!(db.recover_automation_runs().expect("reprise"), 1);
        let stored = db
            .get_automation_run(&run.id)
            .expect("lecture")
            .expect("présent");
        assert_eq!(stored.status, "failed");
        assert_eq!(stored.error.as_deref(), Some("Interrompu au redémarrage."));
        assert_eq!(db.count_running_automation_runs().expect("compte"), 0);
    }
    #[test]
    fn migration_v24_nettoie_les_tables_retirees_et_est_idempotente() {
        let db = db();
        {
            let connection = db.lock().expect("verrou");
            connection
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS external_tools (id TEXT PRIMARY KEY);
                     CREATE TABLE IF NOT EXISTS artcraft_artifacts (id TEXT PRIMARY KEY);
                     INSERT OR REPLACE INTO settings (key, value, updated_at) VALUES ('artcraft.suiteDir', '/tmp', 1);",
                )
                .expect("anciennes tables");
            Db::migrate_v24(&connection).expect("v24");
            Db::migrate_v24(&connection).expect("v24 rejouée");
            let remaining: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('external_tools','artcraft_artifacts')",
                    [],
                    |row| row.get(0),
                )
                .expect("compte tables");
            assert_eq!(remaining, 0);
        }
        assert_eq!(db.get_setting("artcraft.suiteDir").expect("réglage"), None);
    }

    #[test]
    fn migration_v25_cree_fleet_tasks_et_est_idempotente() {
        let db = db();
        {
            let connection = db.lock().expect("verrou");
            Db::migrate_v25(&connection).expect("v25");
            Db::migrate_v25(&connection).expect("v25 rejouée");
            let exists: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='fleet_tasks'",
                    [],
                    |row| row.get(0),
                )
                .expect("table");
            assert_eq!(exists, 1);
        }
    }

    #[test]
    fn session_summary_persists_and_updates() {
        let db = db();
        assert_eq!(db.get_session_summary("s1").expect("get"), None);
        db.save_session_summary("s1", "premier résumé")
            .expect("save");
        assert_eq!(
            db.get_session_summary("s1").expect("get").as_deref(),
            Some("premier résumé")
        );
        db.save_session_summary("s1", "résumé mis à jour")
            .expect("update");
        assert_eq!(
            db.get_session_summary("s1").expect("get").as_deref(),
            Some("résumé mis à jour")
        );
        {
            let connection = db.lock().expect("lock");
            Db::migrate_v29(&connection).expect("v29 rejouée");
        }
        assert_eq!(
            db.get_session_summary("s1").expect("get").as_deref(),
            Some("résumé mis à jour")
        );
    }

    #[test]
    fn migration_v26_scopes_embedding_cache_by_provider_and_dim() {
        let db = db();
        db.embedding_cache_put_scoped("hash-1", "ollama", "nomic-embed-text", &[1.0, 0.0, 0.0])
            .expect("put ollama");
        db.embedding_cache_put_scoped("hash-1", "openai", "text-embedding-3-small", &[0.5, 0.5])
            .expect("put openai");
        assert_eq!(
            db.embedding_cache_get_scoped("hash-1", "ollama", "nomic-embed-text")
                .expect("get"),
            Some(vec![1.0, 0.0, 0.0])
        );
        assert_eq!(
            db.embedding_cache_get_scoped("hash-1", "openai", "text-embedding-3-small")
                .expect("get"),
            Some(vec![0.5, 0.5])
        );
        assert_eq!(
            db.embedding_cache_get_scoped("hash-1", "local", "nomic-embed-text")
                .expect("get local"),
            None
        );
        let (provider, dim): (String, i64) = {
            let connection = db.lock().expect("verrou");
            connection
                .query_row(
                    "SELECT provider, dim FROM embedding_cache
                     WHERE content_hash = 'hash-1' AND model = 'text-embedding-3-small'",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .expect("métadonnées")
        };
        assert_eq!(provider, "openai");
        assert_eq!(dim, 2);
        {
            let connection = db.lock().expect("verrou");
            Db::migrate_v26(&connection).expect("v26 rejouée");
        }
        assert_eq!(
            db.embedding_cache_get_scoped("hash-1", "ollama", "nomic-embed-text")
                .expect("get"),
            Some(vec![1.0, 0.0, 0.0])
        );
    }

    #[test]
    fn subagent_runs_persist_and_recover_as_interrupted() {
        let db = db();
        let run = SubagentRun {
            id: "sub-1".into(),
            parent_session_id: "parent-1".into(),
            task: "mission".into(),
            worktree: "/tmp/wt".into(),
            branch: "glm/sub-1".into(),
            template_id: Some("dev-senior".into()),
            template_name: Some("Développeur senior".into()),
            template_icon: Some("code".into()),
            profile_id: None,
            profile_name: None,
            status: "running".into(),
            output: "sortie".into(),
            reasoning: "raison".into(),
            logs: r#"[{"name":"read_file","status":"done","security":"safe","result":"ok"}]"#
                .into(),
            report: String::new(),
            diff: String::new(),
            files_changed: 0,
            insertions: 0,
            deletions: 0,
            budget_used: 1,
            budget_total: 20,
            budget_exhausted: false,
            tokens_in: 10,
            tokens_out: 5,
            cost_usd: 0.01,
            provider_id: Some("prov-test".into()),
            model: Some("test-model".into()),
            error: None,
            created_at: 10,
            updated_at: 10,
            started_at: Some(10),
            finished_at: None,
        };
        db.save_subagent_run(&run).expect("save");
        assert_eq!(db.mark_interrupted_subagent_runs().expect("mark"), 1);
        let stored = db.get_subagent_run("sub-1").expect("get").expect("présent");
        assert_eq!(stored.status, "interrupted");
        assert_eq!(stored.parent_session_id, "parent-1");
        assert_eq!(stored.worktree, "/tmp/wt");
        assert_eq!(stored.branch, "glm/sub-1");
        assert_eq!(stored.budget_total, 20);
        assert_eq!(stored.logs, run.logs);
        assert!(stored.finished_at.is_some());
        assert_eq!(db.list_subagent_runs().expect("list").len(), 1);
        // Une deuxième récupération ne touche plus les statuts terminaux.
        assert_eq!(db.mark_interrupted_subagent_runs().expect("mark2"), 0);
    }

    #[test]
    fn message_rag_sources_persist_per_assistant_message() {
        let db = db();
        let session = db.create_session("auto-rag", None, "glm").expect("session");
        let user = db
            .append_message(NewMessage {
                session_id: &session.id,
                role: "user",
                content: "question",
                reasoning: None,
                model: None,
            })
            .expect("user");
        let assistant = db
            .append_message(NewMessage {
                session_id: &session.id,
                role: "assistant",
                content: "réponse",
                reasoning: None,
                model: None,
            })
            .expect("assistant");
        let source = crate::RagSource {
            document_id: "doc-1".into(),
            name: "guide.pdf".into(),
            path: "/tmp/guide.pdf".into(),
            chunk_id: "chunk-1".into(),
            seq: 2,
            page: Some(4),
            section: Some("Installation".into()),
            score: 0.016,
        };
        db.save_message_rag_sources(&assistant.id, std::slice::from_ref(&source))
            .expect("save");
        let listed = db.list_message_rag_sources(&session.id).expect("list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].message_id, assistant.id);
        assert_eq!(listed[0].source.name, "guide.pdf");
        assert_eq!(listed[0].source.page, Some(4));
        assert_eq!(listed[0].source.section.as_deref(), Some("Installation"));
        // Remplacement idempotent des sources d'un message.
        db.save_message_rag_sources(&assistant.id, &[])
            .expect("clear");
        assert!(db
            .list_message_rag_sources(&session.id)
            .expect("list")
            .is_empty());
        let _ = user;
    }

    #[test]
    fn fleet_replans_persist_history_per_mission() {
        let db = db();
        let tasks = vec![crate::FleetReplanTask {
            task_id: "r1".into(),
            agent_id: "opencode".into(),
            prompt: "Contourner l'échec".into(),
            depends_on: vec![],
        }];
        let replan = db
            .add_fleet_replan("mission-1", "t2", "boom", &tasks)
            .expect("replan");
        assert_eq!(replan.run_id, "mission-1");
        assert_eq!(replan.tasks.len(), 1);
        let stored = db.list_fleet_replans(Some("mission-1")).expect("liste");
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].failed_task_id, "t2");
        assert_eq!(stored[0].tasks[0].task_id, "r1");
        assert!(db
            .list_fleet_replans(Some("autre"))
            .expect("liste")
            .is_empty());
        assert_eq!(db.list_fleet_replans(None).expect("tous").len(), 1);
    }

    #[test]
    fn fleet_tasks_persist_dependencies_and_results() {
        let db = db();
        let first = db
            .insert_fleet_task(&FleetTaskInput {
                run_id: "mission-1".into(),
                task_id: "t1".into(),
                agent_id: "opencode".into(),
                prompt: "préparer".into(),
                depends_on: vec![],
                files_scope: vec!["src/a.rs".into()],
                acceptance: "compile".into(),
                repo: "/tmp/repo".into(),
                mode: "direct".into(),
                position: 0,
            })
            .expect("tâche 1");
        assert_eq!(first.status, "pending");
        let second = db
            .insert_fleet_task(&FleetTaskInput {
                run_id: "mission-1".into(),
                task_id: "t2".into(),
                agent_id: "codex".into(),
                prompt: "utiliser t1".into(),
                depends_on: vec!["t1".into()],
                files_scope: vec![],
                acceptance: String::new(),
                repo: "/tmp/repo".into(),
                mode: "direct".into(),
                position: 1,
            })
            .expect("tâche 2");
        assert_eq!(second.depends_on, vec!["t1".to_string()]);
        assert_eq!(second.files_scope, Vec::<String>::new());
        db.set_fleet_task_running("mission-1", "t1", Some("run-1"))
            .expect("running");
        db.finish_fleet_task("mission-1", "t1", "done", "résumé t1", "diff t1")
            .expect("done");
        let tasks = db.list_fleet_tasks(Some("mission-1")).expect("liste");
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].status, "done");
        assert_eq!(tasks[0].agent_run_id.as_deref(), Some("run-1"));
        assert_eq!(tasks[0].result_summary, "résumé t1");
        assert_eq!(tasks[0].diff, "diff t1");
        assert_eq!(tasks[0].depends_on, Vec::<String>::new());
        assert_eq!(tasks[0].files_scope, vec!["src/a.rs".to_string()]);
        assert_eq!(tasks[1].depends_on, vec!["t1".to_string()]);
        assert_eq!(
            db.get_fleet_task("mission-1", "t2")
                .expect("lecture")
                .expect("présente")
                .prompt,
            "utiliser t1"
        );
        db.clear_fleet_tasks("mission-1").expect("vidage");
        assert!(db
            .list_fleet_tasks(Some("mission-1"))
            .expect("liste")
            .is_empty());
    }

    #[test]
    fn seed_mcp_defaults_registers_youtube_server_enabled() {
        let db = db();
        let directory = tempfile::tempdir().expect("tempdir");
        let executable = directory.path().join("glm-desktop");
        std::fs::write(&executable, b"bin").expect("executable");
        let cli = directory.path().join("glm");
        std::fs::write(&cli, b"bin").expect("cli");
        db.seed_mcp_defaults(&executable.to_string_lossy(), "/home/test")
            .expect("seed");
        db.seed_mcp_defaults(&executable.to_string_lossy(), "/home/test")
            .expect("seed idempotent");
        let servers = db.list_mcp_servers().expect("servers");
        let youtube = servers
            .iter()
            .find(|server| server.id == "glm-youtube")
            .expect("serveur glm-youtube");
        assert!(youtube.enabled);
        assert_eq!(youtube.command, cli.to_string_lossy());
        assert_eq!(youtube.args, vec!["mcp", "serve-youtube"]);
        assert_eq!(
            servers
                .iter()
                .filter(|server| server.id == "glm-youtube")
                .count(),
            1
        );
        let studio = servers
            .iter()
            .find(|server| server.id == "glm-studio")
            .expect("serveur glm-studio");
        assert!(studio.enabled);
        assert_eq!(studio.command, cli.to_string_lossy());
        assert_eq!(studio.args, vec!["mcp", "serve-studio"]);
        for (id, command, args) in [
            ("context7", "npx", vec!["-y", "@upstash/context7-mcp"]),
            (
                "sequential-thinking",
                "npx",
                vec!["-y", "@modelcontextprotocol/server-sequential-thinking"],
            ),
            (
                "memory",
                "npx",
                vec!["-y", "@modelcontextprotocol/server-memory"],
            ),
            ("fetch", "uvx", vec!["mcp-server-fetch"]),
            ("git", "uvx", vec!["mcp-server-git"]),
            ("time", "uvx", vec!["mcp-server-time"]),
        ] {
            let server = servers
                .iter()
                .find(|server| server.id == id)
                .unwrap_or_else(|| panic!("serveur {id} manquant"));
            assert!(server.enabled, "{id} désactivé");
            assert_eq!(server.command, command, "{id}");
            assert_eq!(server.args, args, "{id}");
            assert!(!server.args.is_empty(), "{id} sans args");
            assert_eq!(
                servers.iter().filter(|server| server.id == id).count(),
                1,
                "{id} dupliqué"
            );
        }
    }

    #[test]
    fn migration_v31_creates_youtube_and_studio_tables_from_v30() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("glm.db");
        {
            let initial = Db::open(&path).expect("base initiale");
            assert_eq!(initial.schema_version().expect("version"), SCHEMA_VERSION);
        }
        {
            let connection = Connection::open(&path).expect("open");
            connection
                .execute_batch(
                    "DROP TABLE studio_assets;
                     DROP TABLE studio_jobs;
                     DROP TABLE youtube_quota_usage;
                     DROP TABLE youtube_accounts;
                     PRAGMA user_version = 30;",
                )
                .expect("retour v30");
        }
        let db = Db::open(&path).expect("migration v31");
        assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
        let connection = db.lock().expect("lock");
        for table in [
            "youtube_accounts",
            "youtube_quota_usage",
            "studio_jobs",
            "studio_assets",
        ] {
            let exists: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    [table],
                    |row| row.get(0),
                )
                .expect("table");
            assert_eq!(exists, 1, "table {table} absente");
        }
        drop(connection);
        let backups = std::fs::read_dir(directory.path().join("backups"))
            .expect("backups")
            .flatten()
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("glm-pre-migration-v30-")
            })
            .count();
        assert_eq!(backups, 1, "sauvegarde pré-migration v30 attendue");

        // Idempotence de la migration appliquée deux fois.
        let connection = Connection::open_in_memory().expect("memory");
        Db::migrate_v31(&connection).expect("v31");
        Db::migrate_v31(&connection).expect("v31 rejouée");
    }

    #[test]
    fn youtube_accounts_quota_and_studio_jobs_roundtrip() {
        let db = db();
        assert!(db.get_youtube_account().expect("account").is_none());
        let account = db
            .save_youtube_account(
                "UC123",
                "Ma chaîne",
                &["scope.a".to_string(), "scope.b".to_string()],
                1_700_000_000_000,
            )
            .expect("save account");
        assert_eq!(account.scopes, vec!["scope.a", "scope.b"]);
        let loaded = db.get_youtube_account().expect("get").expect("présent");
        assert_eq!(loaded.channel_id, "UC123");
        assert_eq!(loaded.scopes, vec!["scope.a", "scope.b"]);

        db.add_youtube_quota_usage("2026-12-17", "videos.list", 1, 1)
            .expect("quota 1");
        db.add_youtube_quota_usage("2026-12-17", "videos.list", 2, 2)
            .expect("quota 2");
        assert_eq!(
            db.youtube_quota_usage("2026-12-17", "videos.list")
                .expect("usage"),
            (3, 3)
        );
        assert_eq!(
            db.youtube_quota_total_units("2026-12-17").expect("total"),
            3
        );

        let job = db
            .create_studio_job("render", "Présentation", Some("/tmp/sb.json"), None)
            .expect("job");
        assert_eq!(job.status, "queued");
        db.set_studio_job_status(&job.id, "running", None)
            .expect("running");
        db.set_studio_job_progress(&job.id, 42.5).expect("progress");
        let asset = db
            .add_studio_asset(&job.id, "voiceover", Some(0), "/tmp/voice.wav", Some(3.5))
            .expect("asset");
        assert_eq!(asset.scene_index, Some(0));
        assert_eq!(db.list_studio_assets(&job.id).expect("assets").len(), 1);
        db.set_studio_job_paths(&job.id, None, Some("/tmp/out.mp4"))
            .expect("paths");
        db.set_studio_job_status(&job.id, "done", None)
            .expect("done");
        let done = db
            .get_studio_job(&job.id)
            .expect("get job")
            .expect("présent");
        assert_eq!(done.status, "done");
        assert_eq!(done.progress_pct, 100.0);
        assert_eq!(done.output_path.as_deref(), Some("/tmp/out.mp4"));
        assert!(done.finished_at.is_some());

        let interrupted_job = db
            .create_studio_job("render", "Interrompu", None, None)
            .expect("job 2");
        db.set_studio_job_status(&interrupted_job.id, "running", None)
            .expect("running");
        assert_eq!(
            db.mark_running_studio_jobs_interrupted()
                .expect("interrupt"),
            1
        );
        let interrupted = db
            .get_studio_job(&interrupted_job.id)
            .expect("get")
            .expect("présent");
        assert_eq!(interrupted.status, "interrupted");
        assert_eq!(db.list_studio_jobs().expect("list").len(), 2);

        db.clear_youtube_accounts().expect("clear");
        assert!(db.get_youtube_account().expect("account").is_none());
    }
    #[test]
    fn migration_v32_ajoute_les_metadonnees_sociales_et_est_idempotente() {
        let connection = Connection::open_in_memory().expect("db");
        connection
            .execute_batch(
                "CREATE TABLE images (
                    id TEXT PRIMARY KEY,
                    path TEXT NOT NULL UNIQUE,
                    prompt TEXT NOT NULL DEFAULT '',
                    provider TEXT NOT NULL DEFAULT '',
                    model TEXT NOT NULL DEFAULT '',
                    width INTEGER NOT NULL DEFAULT 0,
                    height INTEGER NOT NULL DEFAULT 0,
                    bytes INTEGER NOT NULL DEFAULT 0,
                    favorite INTEGER NOT NULL DEFAULT 0,
                    created_at INTEGER NOT NULL
                );",
            )
            .expect("images v31");
        Db::migrate_v32(&connection).expect("v32");
        Db::migrate_v32(&connection).expect("v32 rejouée");
        let mut statement = connection
            .prepare("PRAGMA table_info(images)")
            .expect("pragma");
        let columns: Vec<String> = statement
            .query_map([], |row| row.get::<_, String>(1))
            .expect("rows")
            .filter_map(Result::ok)
            .collect();
        for column in [
            "preset_id",
            "platform",
            "prompt_used",
            "source_image_id",
            "group_id",
        ] {
            assert!(
                columns.contains(&column.to_string()),
                "colonne {column} absente"
            );
        }
    }
}
