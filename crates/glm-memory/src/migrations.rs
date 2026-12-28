//! Migrations de schéma et amorçage des données.

use super::*;

pub(crate) const MIGRATION_V1: &str = r#"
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

pub(crate) const MIGRATION_V2: &str = r#"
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

pub(crate) const MIGRATION_V3: &str = r#"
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

pub(crate) const MIGRATION_V4: &str = r#"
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

pub(crate) const MIGRATION_V5: &str = r#"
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

pub(crate) const MIGRATION_V6: &str = r#"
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

pub(crate) const MIGRATION_V7: &str = r#"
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

pub(crate) const MIGRATION_V8: &str = r#"
ALTER TABLE agent_runs ADD COLUMN mode TEXT NOT NULL DEFAULT 'worktree';
"#;

pub(crate) const MIGRATION_V9: &str = r#"
ALTER TABLE messages ADD COLUMN skills TEXT;
"#;

pub(crate) const MIGRATION_V10: &str = r#"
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

pub(crate) const MIGRATION_V11: &str = r#"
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

pub(crate) const MIGRATION_V13: &str = r#"
ALTER TABLE tool_calls ADD COLUMN security TEXT;
"#;

pub(crate) const MIGRATION_V14: &str = r#"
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
pub(crate) const MIGRATION_V15: &str = r#"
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
pub(crate) const MIGRATION_V16: &str = r#"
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
pub(crate) const MIGRATION_V17: &str = r#"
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
pub(crate) const MIGRATION_V18: &str = r#"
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

pub(crate) const MIGRATION_V19: &str = r#"
ALTER TABLE agent_runs ADD COLUMN provider_id TEXT;
ALTER TABLE agent_runs ADD COLUMN provider_name TEXT;
ALTER TABLE agent_runs ADD COLUMN model TEXT;
"#;

/// v20 — mission Botothèque + sous-agents spécialisés (migration unique).
///
/// Les colonnes ajoutées le sont par `migrate_v20` avec vérification
/// `PRAGMA table_info` pour rester idempotentes ; les tables/index utilisent
/// `IF NOT EXISTS`.
pub(crate) const MIGRATION_V20: &str = r#"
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
pub(crate) const MIGRATION_V21: &str = r#"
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

pub(crate) const MIGRATION_V12: &str = r#"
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
pub(crate) const MIGRATION_V24: &str = r#"
DROP TABLE IF EXISTS external_tools;
DROP TABLE IF EXISTS artcraft_artifacts;
DELETE FROM settings WHERE key LIKE 'artcraft.%';
"#;

/// v27 — persistance et reprise des sous-agents.
pub(crate) const MIGRATION_V27: &str = r#"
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
pub(crate) const MIGRATION_V25: &str = r#"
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

impl Db {
    pub(crate) fn migrate(&self) -> Result<(), MemoryError> {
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
        if version < 35 {
            Self::migrate_v35(connection)?;
        }
        if version < 36 {
            Self::migrate_v36(connection)?;
        }
        if version < 37 {
            Self::migrate_v37(connection)?;
        }
        if version < 38 {
            Self::migrate_v38(connection)?;
        }
        if version < 39 {
            Self::migrate_v39(connection)?;
        }
        if version < 40 {
            Self::migrate_v40(connection)?;
        }
        if version < 41 {
            Self::migrate_v41(connection)?;
        }
        if version < 42 {
            Self::migrate_v42(connection)?;
        }
        if version < 43 {
            Self::migrate_v43(connection)?;
        }
        if version < 44 {
            Self::migrate_v44(connection)?;
        }
        if version < 45 {
            Self::migrate_v45(connection)?;
        }
        if version < 46 {
            Self::migrate_v46(connection)?;
        }
        if version < 47 {
            Self::migrate_v47(connection)?;
        }
        if version < 48 {
            Self::migrate_v48(connection)?;
        }
        if version < 49 {
            Self::migrate_v49(connection)?;
        }
        if version < 50 {
            Self::migrate_v50(connection)?;
        }
        connection.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        Ok(())
    }

    /// Migration v20 idempotente : colonnes conditionnelles + tables v20.
    pub(crate) fn migrate_v20(connection: &Connection) -> Result<(), MemoryError> {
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
    pub(crate) fn migrate_v21(connection: &Connection) -> Result<(), MemoryError> {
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
    pub(crate) fn migrate_v22(connection: &Connection) -> Result<(), MemoryError> {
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
    pub(crate) fn migrate_v24(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(MIGRATION_V24)?;
        Ok(())
    }

    /// Migration v25 idempotente : tâches de flotte planifiées (DAG).
    pub(crate) fn migrate_v25(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(MIGRATION_V25)?;
        Ok(())
    }

    /// Migration v27 idempotente : persistance des sous-agents.
    pub(crate) fn migrate_v27(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(MIGRATION_V27)?;
        Ok(())
    }

    /// Migration v30 idempotente : embeddings des souvenirs utilisateur et
    /// index FTS5 pour la fusion RRF (rappel sémantique + lexical).
    pub(crate) fn migrate_v30(connection: &Connection) -> Result<(), MemoryError> {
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
    pub(crate) fn migrate_v32(connection: &Connection) -> Result<(), MemoryError> {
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
    pub(crate) fn migrate_v33(connection: &Connection) -> Result<(), MemoryError> {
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
    pub(crate) fn migrate_v34(connection: &Connection) -> Result<(), MemoryError> {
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

    /// Migration v37 : index syntaxique du code (Tree-sitter : symboles,
    /// imports, appels) et leçons courtes des missions par dépôt.
    pub(crate) fn migrate_v37(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS code_files (
                id           INTEGER PRIMARY KEY AUTOINCREMENT,
                root         TEXT NOT NULL,
                path         TEXT NOT NULL,
                language     TEXT NOT NULL,
                mtime        INTEGER NOT NULL DEFAULT 0,
                size         INTEGER NOT NULL DEFAULT 0,
                symbol_count INTEGER NOT NULL DEFAULT 0,
                indexed_at   INTEGER NOT NULL,
                UNIQUE(root, path)
             );
             CREATE INDEX IF NOT EXISTS idx_code_files_root ON code_files(root);
             CREATE TABLE IF NOT EXISTS code_symbols (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                file_id        INTEGER NOT NULL REFERENCES code_files(id) ON DELETE CASCADE,
                root           TEXT NOT NULL,
                file_path      TEXT NOT NULL,
                language       TEXT NOT NULL,
                kind           TEXT NOT NULL,
                name           TEXT NOT NULL,
                qualified_name TEXT NOT NULL,
                line           INTEGER NOT NULL,
                end_line       INTEGER NOT NULL,
                signature      TEXT NOT NULL DEFAULT ''
             );
             CREATE INDEX IF NOT EXISTS idx_code_symbols_root_name
                ON code_symbols(root, name);
             CREATE INDEX IF NOT EXISTS idx_code_symbols_qualified
                ON code_symbols(root, qualified_name);
             CREATE TABLE IF NOT EXISTS code_imports (
                id        INTEGER PRIMARY KEY AUTOINCREMENT,
                file_id   INTEGER NOT NULL REFERENCES code_files(id) ON DELETE CASCADE,
                root      TEXT NOT NULL,
                file_path TEXT NOT NULL,
                language  TEXT NOT NULL,
                module    TEXT NOT NULL,
                alias     TEXT NOT NULL DEFAULT '',
                line      INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_code_imports_root_module
                ON code_imports(root, module);
             CREATE TABLE IF NOT EXISTS code_calls (
                id        INTEGER PRIMARY KEY AUTOINCREMENT,
                file_id   INTEGER NOT NULL REFERENCES code_files(id) ON DELETE CASCADE,
                root      TEXT NOT NULL,
                file_path TEXT NOT NULL,
                language  TEXT NOT NULL,
                caller    TEXT NOT NULL,
                callee    TEXT NOT NULL,
                line      INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_code_calls_root_callee
                ON code_calls(root, callee);
             CREATE INDEX IF NOT EXISTS idx_code_calls_root_caller
                ON code_calls(root, caller);
             CREATE TABLE IF NOT EXISTS mission_lessons (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                repo           TEXT NOT NULL,
                signature      TEXT NOT NULL,
                lesson         TEXT NOT NULL,
                source_mission TEXT,
                created_at     INTEGER NOT NULL,
                UNIQUE(repo, signature)
             );
             CREATE INDEX IF NOT EXISTS idx_mission_lessons_repo
                ON mission_lessons(repo, created_at DESC);",
        )?;
        Ok(())
    }

    /// Migration v50 : URL source des documents capturés depuis le web.
    pub(crate) fn migrate_v50(connection: &Connection) -> Result<(), MemoryError> {
        let mut statement = connection.prepare("PRAGMA table_info(documents)")?;
        let columns: Vec<String> = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<Result<_, _>>()?;
        if !columns.iter().any(|column| column == "source_url") {
            connection.execute_batch("ALTER TABLE documents ADD COLUMN source_url TEXT")?;
        }
        Ok(())
    }

    /// Migration v49 : missions planifiées et collections de documents.
    pub(crate) fn migrate_v49(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS scheduled_missions (
                id             TEXT PRIMARY KEY,
                goal           TEXT NOT NULL,
                repo           TEXT NOT NULL,
                acceptance     TEXT NOT NULL DEFAULT '',
                verify_command TEXT,
                budget_usd     REAL,
                plan_json      TEXT NOT NULL,
                critique_json  TEXT,
                run_at         INTEGER NOT NULL,
                status         TEXT NOT NULL DEFAULT 'pending',
                mission_id     TEXT,
                error          TEXT,
                created_at     INTEGER NOT NULL,
                updated_at     INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_scheduled_missions_due
                ON scheduled_missions(status, run_at);
             CREATE TABLE IF NOT EXISTS document_tags (
                document_id TEXT NOT NULL,
                tag         TEXT NOT NULL,
                created_at  INTEGER NOT NULL,
                PRIMARY KEY (document_id, tag)
             );
             CREATE INDEX IF NOT EXISTS idx_document_tags_tag
                ON document_tags(tag);",
        )?;
        Ok(())
    }

    /// Migration v48 : épinglage/archivage des sessions et dossiers surveillés
    /// pour l'indexation automatique des documents.
    pub(crate) fn migrate_v48(connection: &Connection) -> Result<(), MemoryError> {
        let has_column = |table: &str, column: &str| -> Result<bool, MemoryError> {
            let mut statement = connection.prepare(&format!("PRAGMA table_info({table})"))?;
            let rows = statement.query_map([], |row| row.get::<_, String>(1))?;
            for row in rows {
                if row? == column {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        if !has_column("sessions", "pinned_at")? {
            connection.execute_batch("ALTER TABLE sessions ADD COLUMN pinned_at INTEGER")?;
        }
        if !has_column("sessions", "archived_at")? {
            connection.execute_batch("ALTER TABLE sessions ADD COLUMN archived_at INTEGER")?;
        }
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS watched_folders (
                id            TEXT PRIMARY KEY,
                path          TEXT NOT NULL UNIQUE,
                enabled       INTEGER NOT NULL DEFAULT 1,
                created_at    INTEGER NOT NULL,
                last_scan_at  INTEGER,
                last_added    INTEGER NOT NULL DEFAULT 0,
                last_updated  INTEGER NOT NULL DEFAULT 0,
                last_removed  INTEGER NOT NULL DEFAULT 0,
                last_failed   INTEGER NOT NULL DEFAULT 0,
                last_error    TEXT
             );
             CREATE INDEX IF NOT EXISTS idx_watched_folders_created
                ON watched_folders(created_at ASC);",
        )?;
        Ok(())
    }

    /// Migration v47 : tags des modèles de plans et motif d'ignorance des
    /// livraisons webhook (conditions de déclenchement).
    pub(crate) fn migrate_v47(connection: &Connection) -> Result<(), MemoryError> {
        let has_column = |table: &str, column: &str| -> Result<bool, MemoryError> {
            let mut statement = connection.prepare(&format!("PRAGMA table_info({table})"))?;
            let rows = statement.query_map([], |row| row.get::<_, String>(1))?;
            for row in rows {
                if row? == column {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        if !has_column("mission_templates", "tags")? {
            connection.execute_batch(
                "ALTER TABLE mission_templates ADD COLUMN tags TEXT NOT NULL DEFAULT '[]'",
            )?;
        }
        if !has_column("webhook_deliveries", "skipped_reason")? {
            connection
                .execute_batch("ALTER TABLE webhook_deliveries ADD COLUMN skipped_reason TEXT")?;
        }
        Ok(())
    }

    /// Migration v46 : métadonnées d'usage des modèles de plans
    /// (`updated_at`, `usage_count`, `last_used_at`).
    pub(crate) fn migrate_v46(connection: &Connection) -> Result<(), MemoryError> {
        let columns = {
            let mut statement = connection.prepare("PRAGMA table_info(mission_templates)")?;
            let rows = statement.query_map([], |row| row.get::<_, String>(1))?;
            let mut columns = Vec::new();
            for row in rows {
                columns.push(row?);
            }
            columns
        };
        for (column, ddl) in [
            ("updated_at", "updated_at INTEGER NOT NULL DEFAULT 0"),
            ("usage_count", "usage_count INTEGER NOT NULL DEFAULT 0"),
            ("last_used_at", "last_used_at INTEGER"),
        ] {
            if !columns.iter().any(|existing| existing == column) {
                connection
                    .execute_batch(&format!("ALTER TABLE mission_templates ADD COLUMN {ddl}"))?;
            }
        }
        connection.execute(
            "UPDATE mission_templates SET updated_at = created_at WHERE updated_at = 0",
            [],
        )?;
        Ok(())
    }

    /// Migration v45 : modèles de plans de mission réutilisables.
    pub(crate) fn migrate_v45(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS mission_templates (
                id                    TEXT PRIMARY KEY,
                name                  TEXT NOT NULL,
                goal                  TEXT NOT NULL,
                acceptance            TEXT NOT NULL DEFAULT '',
                requires_verification INTEGER NOT NULL DEFAULT 1,
                plan_json             TEXT NOT NULL,
                critique_json         TEXT,
                created_at            INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_mission_templates_created
                ON mission_templates(created_at DESC);",
        )?;
        Ok(())
    }

    /// Migration v44 : file des demandes de mission créées via l'API headless
    /// (`POST /v1/missions` sur `glm serve`), consommée par l'application desktop.
    pub(crate) fn migrate_v44(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS mission_requests (
                id             TEXT PRIMARY KEY,
                repo           TEXT NOT NULL,
                goal           TEXT NOT NULL,
                acceptance     TEXT NOT NULL DEFAULT '',
                verify_command TEXT,
                budget_usd     REAL,
                status         TEXT NOT NULL DEFAULT 'queued',
                mission_id     TEXT,
                error          TEXT,
                created_at     INTEGER NOT NULL,
                processed_at   INTEGER
             );
             CREATE INDEX IF NOT EXISTS idx_mission_requests_status
                ON mission_requests(status, created_at);",
        )?;
        Ok(())
    }

    /// Migration v43 : payload borné et expurgé des livraisons webhook.    /// Migration v43 : payload borné et expurgé des livraisons webhook.
    pub(crate) fn migrate_v43(connection: &Connection) -> Result<(), MemoryError> {
        let mut statement = connection.prepare("PRAGMA table_info(webhook_deliveries)")?;
        let has_payload = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .filter_map(Result::ok)
            .any(|name| name == "payload");
        drop(statement);
        if !has_payload {
            connection.execute_batch("ALTER TABLE webhook_deliveries ADD COLUMN payload TEXT;")?;
        }
        Ok(())
    }

    /// Migration v42 : docstrings persistées dans `code_symbols.doc` et    /// Migration v42 : docstrings persistées dans `code_symbols.doc` et
    /// journal des livraisons webhook (`webhook_deliveries`).
    pub(crate) fn migrate_v42(connection: &Connection) -> Result<(), MemoryError> {
        let mut statement = connection.prepare("PRAGMA table_info(code_symbols)")?;
        let has_doc = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .filter_map(Result::ok)
            .any(|name| name == "doc");
        drop(statement);
        if !has_doc {
            connection.execute_batch(
                "ALTER TABLE code_symbols ADD COLUMN doc TEXT NOT NULL DEFAULT '';",
            )?;
        }
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS webhook_deliveries (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                automation_id TEXT NOT NULL,
                status_code   INTEGER NOT NULL,
                ok            INTEGER NOT NULL,
                run_id        TEXT,
                error         TEXT,
                duration_ms   INTEGER NOT NULL,
                payload_bytes INTEGER NOT NULL DEFAULT 0,
                created_at    INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_webhook_deliveries_automation
                ON webhook_deliveries(automation_id, created_at DESC);",
        )?;
        Ok(())
    }

    /// Migration v41 : version d'index par racine (`code_index_meta`) pour ne
    /// réindexer les dépôts qu'une seule fois lors des évolutions de format.
    pub(crate) fn migrate_v41(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS code_index_meta (
                root               TEXT PRIMARY KEY,
                index_version      INTEGER NOT NULL DEFAULT 0,
                updated_at         INTEGER NOT NULL
             );",
        )?;
        Ok(())
    }

    /// Migration v40 : actions d'automatisation (`action_kind`/`action_config`)
    /// et table `code_references` (usages de symboles extraits par Tree-sitter).
    pub(crate) fn migrate_v40(connection: &Connection) -> Result<(), MemoryError> {
        let add_column = |column: &str, definition: &str| -> Result<(), MemoryError> {
            let mut statement = connection.prepare("PRAGMA table_info(automations)")?;
            let exists = statement
                .query_map([], |row| row.get::<_, String>(1))?
                .filter_map(Result::ok)
                .any(|name| name == column);
            drop(statement);
            if !exists {
                connection.execute_batch(&format!(
                    "ALTER TABLE automations ADD COLUMN {column} {definition};"
                ))?;
            }
            Ok(())
        };
        add_column("action_kind", "TEXT NOT NULL DEFAULT 'prompt'")?;
        add_column("action_config", "TEXT NOT NULL DEFAULT '{}'")?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS code_references (
                id        INTEGER PRIMARY KEY AUTOINCREMENT,
                file_id   INTEGER NOT NULL REFERENCES code_files(id) ON DELETE CASCADE,
                root      TEXT NOT NULL,
                file_path TEXT NOT NULL,
                language  TEXT NOT NULL,
                name      TEXT NOT NULL,
                container TEXT NOT NULL DEFAULT '',
                line      INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_code_references_root_name
                ON code_references(root, name);
             CREATE INDEX IF NOT EXISTS idx_code_references_root_file
                ON code_references(root, file_path);",
        )?;
        Ok(())
    }

    /// Migration v39 : embeddings locaux persistés par symbole de code
    /// (`code_symbols.embedding`), pour une recherche sémantique incrémentale
    /// sans recalcul à chaque requête. Les symboles existants sont rétro-remplis.
    pub(crate) fn migrate_v39(connection: &Connection) -> Result<(), MemoryError> {
        let mut statement = connection.prepare("PRAGMA table_info(code_symbols)")?;
        let has_column = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .filter_map(Result::ok)
            .any(|name| name == "embedding");
        drop(statement);
        if !has_column {
            connection.execute_batch("ALTER TABLE code_symbols ADD COLUMN embedding BLOB;")?;
        }
        let rows: Vec<(i64, String, String, String, String)> = {
            let mut statement = connection.prepare(
                "SELECT id, qualified_name, name, kind, signature
                 FROM code_symbols WHERE embedding IS NULL OR length(embedding) = 0",
            )?;
            let mapped = statement.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })?;
            mapped.collect::<Result<Vec<_>, _>>()?
        };
        for (id, qualified_name, name, kind, signature) in rows {
            let haystack = format!("{qualified_name} {name} {kind} {signature}");
            let blob = super::vector_to_blob(&super::local_embedding(&haystack));
            connection.execute(
                "UPDATE code_symbols SET embedding = ?1 WHERE id = ?2",
                params![blob, id],
            )?;
        }
        Ok(())
    }

    /// Migration v38 : chaînage cryptographique du journal d'audit
    /// (`prev_hash`/`hash`), avec re-calcul de la chaîne existante.
    pub(crate) fn migrate_v38(connection: &Connection) -> Result<(), MemoryError> {
        let add_column = |column: &str, definition: &str| -> Result<(), MemoryError> {
            let mut statement = connection.prepare("PRAGMA table_info(audit_events)")?;
            let exists = statement
                .query_map([], |row| row.get::<_, String>(1))?
                .filter_map(Result::ok)
                .any(|name| name == column);
            if !exists {
                connection.execute_batch(&format!(
                    "ALTER TABLE audit_events ADD COLUMN {column} {definition};"
                ))?;
            }
            Ok(())
        };
        add_column("prev_hash", "TEXT NOT NULL DEFAULT ''")?;
        add_column("hash", "TEXT NOT NULL DEFAULT ''")?;
        let rows: Vec<(String, String, String, String, i64)> = {
            let mut statement = connection.prepare(
                "SELECT id, category, action, detail, created_at
                 FROM audit_events ORDER BY rowid ASC",
            )?;
            let mapped = statement.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })?;
            mapped.collect::<Result<Vec<_>, _>>()?
        };
        let mut previous = "GENESIS".to_string();
        for (id, category, action, detail, created_at) in rows {
            let hash = super::db_audit::compute_audit_hash(
                &previous, &id, &category, &action, &detail, created_at,
            );
            connection.execute(
                "UPDATE audit_events SET prev_hash = ?1, hash = ?2 WHERE id = ?3",
                params![previous, hash, id],
            )?;
            previous = hash;
        }
        Ok(())
    }

    /// Migration v36 : journal d'audit des actions sensibles.
    pub(crate) fn migrate_v36(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS audit_events (
                id         TEXT PRIMARY KEY,
                category   TEXT NOT NULL,
                action     TEXT NOT NULL,
                detail     TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_audit_events_created
                ON audit_events(created_at DESC);",
        )?;
        Ok(())
    }

    /// Migration v35 : retrait de YouTube/Studio vidéo et de l'intégration
    /// ArtCraft. Supprime les tables, les serveurs MCP et les réglages associés.
    pub(crate) fn migrate_v35(connection: &Connection) -> Result<(), MemoryError> {
        connection.execute_batch(
            "DROP TABLE IF EXISTS studio_assets;
             DROP TABLE IF EXISTS studio_jobs;
             DROP TABLE IF EXISTS youtube_quota_usage;
             DROP TABLE IF EXISTS youtube_accounts;
             DELETE FROM mcp_servers
                WHERE id IN ('glm-youtube', 'glm-studio', 'artcraft');
             DELETE FROM settings
                WHERE key LIKE 'youtube.%' OR key LIKE 'artcraft.%';",
        )?;
        Ok(())
    }

    /// Migration v31 idempotente : comptes YouTube (métadonnées non secrètes),
    /// quota YouTube, jobs et assets du Studio vidéo.
    pub(crate) fn migrate_v31(connection: &Connection) -> Result<(), MemoryError> {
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
    pub(crate) fn migrate_v29(connection: &Connection) -> Result<(), MemoryError> {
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
    pub(crate) fn migrate_v28(connection: &Connection) -> Result<(), MemoryError> {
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
    pub(crate) fn migrate_v26(connection: &Connection) -> Result<(), MemoryError> {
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
}
