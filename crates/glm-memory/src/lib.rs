//! Persistance locale : sessions et messages dans SQLite (WAL, clés étrangères).
//!
//! Le schéma évolue par migrations versionnées (`PRAGMA user_version`).
//! FTS5 et sqlite-vec arrivent au jalon M2.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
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
    detect_format, fingerprint, parse_export, parse_iso8601_ms, ArchiveConversationInput,
    ArchiveMessageInput, ArchiveToolCallInput, ImportError, ImportFormat, ImportPreview,
    ImportReport, ImportedConversation, ImportedMessage,
};
pub use rag::{
    blob_to_vector, chunk_document, cosine_similarity, local_embedding, normalize_terms,
    reciprocal_rank_fusion, vector_to_blob, TextChunk, CHUNK_OVERLAP_CHARS, CHUNK_TARGET_CHARS,
    LOCAL_EMBEDDING_DIM, LOCAL_EMBEDDING_MODEL, RRF_K,
};

mod db_audit;
pub use db_audit::AUDIT_EVENTS_KEEP;
mod db_automations;
mod db_bots;
mod db_code;
pub use db_code::{
    CodeCallRecord, CodeFileRecord, CodeImportRecord, CodeReferenceRecord, CodeSymbolRecord,
    MissionLesson,
};
mod code_query;
mod db_connections;
mod db_costs;
mod db_documents;
mod db_fleet;
mod db_images;
mod db_import;
mod db_maintenance;
mod db_memories;
mod db_mission_requests;
mod db_mission_templates;
mod db_prompts;
mod db_providers;
mod db_retention;
mod db_scheduled_missions;
mod db_sessions;
mod db_settings;
mod db_subagents;
mod db_tools;
mod db_watched_folders;
mod db_webhooks;
mod migrations;
#[cfg(test)]
use migrations::*;
mod models;
pub use code_query::*;
pub use db_maintenance::*;
pub use db_mission_requests::*;
pub use db_mission_templates::*;
pub use db_retention::*;
pub use db_webhooks::*;
pub use models::*;

pub const SCHEMA_VERSION: i64 = 50;
pub const DATABASE_FILE: &str = "glm.db";
/// Préfixe de `template_id` identifiant un bot compagnon délégué comme sous-agent.
pub const SUBAGENT_BOT_PREFIX: &str = "bot:";
/// Longueur maximale d'un souvenir utilisateur (extrait ou manuel).
pub const USER_MEMORY_MAX_CHARS: usize = 300;
pub const DEFAULT_SESSION_TITLE: &str = "Nouveau chat";

/// Accès à la base SQLite locale.
pub struct Db {
    connection: Mutex<Connection>,
    path: Option<PathBuf>,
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
        Self::prepare(connection, Some(path.to_path_buf()))
    }

    pub fn open_in_memory() -> Result<Self, MemoryError> {
        Self::prepare(Connection::open_in_memory()?, None)
    }

    fn prepare(connection: Connection, path: Option<PathBuf>) -> Result<Self, MemoryError> {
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
            path,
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
}

fn map_session(row: &rusqlite::Row<'_>) -> rusqlite::Result<Session> {
    Ok(Session {
        id: row.get(0)?,
        title: row.get(1)?,
        model: row.get(2)?,
        bot_id: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
        pinned_at: row.get(6)?,
        archived_at: row.get(7)?,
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
        source_url: row.get(15)?,
        tags: Vec::new(),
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
    let action_raw: Option<String> = row.get(14)?;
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
        action_kind: row
            .get::<_, Option<String>>(13)?
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "prompt".to_string()),
        action_config: action_raw
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_else(|| serde_json::json!({})),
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
mod m2_tests;
#[cfg(test)]
mod m4_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod user_memory_tests;
