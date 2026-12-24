//! Sauvegarde et restauration de la base SQLite.
//!
//! La copie cohérente utilise l'API de sauvegarde en ligne de SQLite
//! (`rusqlite::backup::Backup`) : elle capture l'état WAL sans interrompre
//! l'application. La restauration propose trois stratégies (écraser, fusionner,
//! dupliquer) et s'appuie toujours sur une sauvegarde préalable.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::types::Value;
use rusqlite::{params_from_iter, Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::{now_ms, Db, MemoryError, SCHEMA_VERSION};

/// Nombre de sauvegardes pré-migration conservées.
pub const PRE_MIGRATION_KEEP: usize = 3;

/// Compteurs détaillés d'une base (manifeste et contrôle après restauration).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataCounts {
    pub sessions: i64,
    pub messages: i64,
    pub bots: i64,
    pub subagent_templates: i64,
    pub custom_agents: i64,
    pub documents: i64,
    pub document_chunks: i64,
    pub automations: i64,
    pub prompts: i64,
    pub settings: i64,
    pub connections: i64,
    pub providers: i64,
    pub images: i64,
    pub memories: i64,
    pub user_memories: i64,
    pub agent_runs: i64,
}

/// Conflits potentiels entre une sauvegarde et la base courante.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictCounts {
    pub sessions: i64,
    pub bots: i64,
    pub subagent_templates: i64,
    pub custom_agents: i64,
    pub documents: i64,
    pub automations: i64,
    pub prompts: i64,
    pub settings: i64,
}

impl ConflictCounts {
    pub fn total(&self) -> i64 {
        self.sessions
            + self.bots
            + self.subagent_templates
            + self.custom_agents
            + self.documents
            + self.automations
            + self.prompts
            + self.settings
    }
}

/// Résultat d'une inspection (dry-run) de sauvegarde.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotInspection {
    pub schema_version: i64,
    pub current_schema_version: i64,
    pub integrity_ok: bool,
    pub older_schema: bool,
    pub newer_schema: bool,
    pub counts: DataCounts,
    pub conflicts: ConflictCounts,
}

/// Stratégie de restauration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RestoreMode {
    /// Remplace entièrement la base par l'instantané (API backup SQLite).
    Overwrite,
    /// Insère les lignes absentes sans écraser l'existant.
    Merge,
    /// Insère les éléments utilisateur avec de nouveaux identifiants.
    Duplicate,
}

impl RestoreMode {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "overwrite" | "replace" | "ecraser" => Some(Self::Overwrite),
            "merge" | "fusionner" => Some(Self::Merge),
            "duplicate" | "dupliquer" => Some(Self::Duplicate),
            _ => None,
        }
    }
}

/// Résultat d'une restauration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreSummary {
    pub mode: RestoreMode,
    pub schema_version: i64,
    pub counts: DataCounts,
}

fn table_exists(connection: &Connection, table: &str) -> Result<bool, MemoryError> {
    let exists: Option<i64> = connection
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [table],
            |row| row.get(0),
        )
        .optional()?;
    Ok(exists.is_some())
}

fn count_table(connection: &Connection, table: &str) -> Result<i64, MemoryError> {
    if !table_exists(connection, table)? {
        return Ok(0);
    }
    Ok(
        connection.query_row(&format!("SELECT COUNT(*) FROM \"{table}\""), [], |row| {
            row.get(0)
        })?,
    )
}

/// Compteurs d'une connexion SQLite (tolérant aux schémas plus anciens).
pub fn counts_on(connection: &Connection) -> Result<DataCounts, MemoryError> {
    Ok(DataCounts {
        sessions: count_table(connection, "sessions")?,
        messages: count_table(connection, "messages")?,
        bots: count_table(connection, "bots")?,
        subagent_templates: count_table(connection, "subagent_templates")?,
        custom_agents: count_table(connection, "custom_agents")?,
        documents: count_table(connection, "documents")?,
        document_chunks: count_table(connection, "document_chunks")?,
        automations: count_table(connection, "automations")?,
        prompts: count_table(connection, "prompts")?,
        settings: if table_exists(connection, "settings")? {
            connection.query_row(
                "SELECT COUNT(*) FROM settings WHERE key NOT LIKE 'backup.%'",
                [],
                |row| row.get(0),
            )?
        } else {
            0
        },
        connections: count_table(connection, "connections")?,
        providers: count_table(connection, "providers")?,
        images: count_table(connection, "images")?,
        memories: count_table(connection, "memories")?,
        user_memories: count_table(connection, "user_memories")?,
        agent_runs: count_table(connection, "agent_runs")?,
    })
}

fn table_columns(connection: &Connection, table: &str) -> Result<Vec<String>, MemoryError> {
    if !table_exists(connection, table)? {
        return Ok(Vec::new());
    }
    let mut statement = connection.prepare(&format!("PRAGMA table_info(\"{table}\")"))?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(columns)
}

fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn id_set(connection: &Connection, table: &str) -> Result<HashSet<String>, MemoryError> {
    if !table_exists(connection, table)? {
        return Ok(HashSet::new());
    }
    let columns = table_columns(connection, table)?;
    let key = if columns.iter().any(|column| column == "id") {
        "id"
    } else if columns.iter().any(|column| column == "key") {
        "key"
    } else {
        return Ok(HashSet::new());
    };
    let mut statement = connection.prepare(&format!("SELECT \"{key}\" FROM \"{table}\""))?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<HashSet<_>, _>>()?;
    Ok(rows)
}

/// Copie cohérente d'une connexion vers un fichier via l'API backup SQLite.
pub fn backup_connection(source: &Connection, target: &Path) -> Result<(), MemoryError> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| MemoryError::Invalid(format!("répertoire de sauvegarde : {error}")))?;
    }
    for suffix in ["", "-wal", "-shm"] {
        let path = PathBuf::from(format!("{}{suffix}", target.display()));
        let _ = std::fs::remove_file(path);
    }
    let mut destination = Connection::open(target)?;
    {
        let backup = Backup::new(source, &mut destination)?;
        backup.run_to_completion(5, Duration::from_millis(20), None)?;
    }
    // Le fichier de sauvegarde doit être autonome (sans WAL annexe).
    let _ = destination.pragma_update(None, "journal_mode", "DELETE");
    Ok(())
}

/// Copie cohérente d'un fichier SQLite sans ouvrir la base source en écriture.
/// Utilisée par le benchmark : le fichier source peut rester ouvert par
/// l'application (WAL compris), seule la copie est migrée/ouverte ensuite.
pub fn snapshot_database_file(source: &Path, target: &Path) -> Result<(), MemoryError> {
    let connection = Connection::open_with_flags(
        source,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(Duration::from_secs(5))?;
    backup_connection(&connection, target)
}

/// Vérifie l'intégrité SQLite d'un fichier sans le modifier (lecture seule).
pub fn sqlite_integrity_ok(path: &Path) -> Result<bool, MemoryError> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let integrity: String = connection.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    Ok(integrity.eq_ignore_ascii_case("ok"))
}

/// Supprime les sauvegardes pré-migration les plus anciennes au-delà de `keep`.
pub fn rotate_backups(directory: &Path, prefix: &str, keep: usize) -> std::io::Result<usize> {
    if !directory.is_dir() {
        return Ok(0);
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .file_name()
                    .map(|name| name.to_string_lossy().starts_with(prefix))
                    .unwrap_or(false)
                && path.extension().and_then(|ext| ext.to_str()) == Some("db")
        })
        .collect();
    files.sort();
    let mut removed = 0;
    if files.len() > keep {
        for path in files.drain(..files.len() - keep) {
            if std::fs::remove_file(path).is_ok() {
                removed += 1;
            }
        }
    }
    Ok(removed)
}

impl Db {
    /// Écrit un instantané cohérent de la base via l'API backup SQLite.
    pub fn backup_to(&self, target: &Path) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        backup_connection(&connection, target)
    }

    /// Compteurs détaillés de la base courante.
    pub fn data_counts(&self) -> Result<DataCounts, MemoryError> {
        let connection = self.lock()?;
        counts_on(&connection)
    }

    /// Contrôle d'intégrité SQLite (`PRAGMA integrity_check`).
    pub fn integrity_ok(&self) -> Result<bool, MemoryError> {
        let connection = self.lock()?;
        let result: String =
            connection.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        Ok(result.eq_ignore_ascii_case("ok"))
    }

    /// Inspecte un fichier SQLite (instantané) : intégrité, schéma, compteurs
    /// et conflits d'identifiants avec la base courante.
    pub fn inspect_snapshot(&self, path: &Path) -> Result<SnapshotInspection, MemoryError> {
        let source = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let integrity: String = source.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        let schema_version: i64 = source.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let counts = counts_on(&source)?;
        let current = self.lock()?;
        let mut conflicts = ConflictCounts::default();
        for (table, slot) in [
            ("sessions", 0usize),
            ("bots", 1),
            ("subagent_templates", 2),
            ("custom_agents", 3),
            ("documents", 4),
            ("automations", 5),
            ("prompts", 6),
            ("settings", 7),
        ] {
            let source_ids = id_set(&source, table)?;
            let current_ids = id_set(&current, table)?;
            let count = source_ids.intersection(&current_ids).count() as i64;
            match slot {
                0 => conflicts.sessions = count,
                1 => conflicts.bots = count,
                2 => conflicts.subagent_templates = count,
                3 => conflicts.custom_agents = count,
                4 => conflicts.documents = count,
                5 => conflicts.automations = count,
                6 => conflicts.prompts = count,
                _ => conflicts.settings = count,
            }
        }
        Ok(SnapshotInspection {
            schema_version,
            current_schema_version: SCHEMA_VERSION,
            integrity_ok: integrity.eq_ignore_ascii_case("ok"),
            older_schema: schema_version < SCHEMA_VERSION,
            newer_schema: schema_version > SCHEMA_VERSION,
            counts,
            conflicts,
        })
    }

    /// Restaure un instantané SQLite dans la base vivante.
    pub fn restore_snapshot(
        &self,
        path: &Path,
        mode: RestoreMode,
    ) -> Result<RestoreSummary, MemoryError> {
        let source = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let source_version: i64 = source.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if source_version > SCHEMA_VERSION {
            return Err(MemoryError::Invalid(format!(
                "sauvegarde créée par une version plus récente (schéma v{source_version}, cette version gère v{SCHEMA_VERSION})"
            )));
        }
        let integrity: String = source.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        if !integrity.eq_ignore_ascii_case("ok") {
            return Err(MemoryError::Invalid(format!(
                "instantané corrompu : {integrity}"
            )));
        }
        let mut destination = self.lock()?;
        match mode {
            RestoreMode::Overwrite => {
                {
                    let backup = Backup::new(&source, &mut destination)?;
                    backup.run_to_completion(5, Duration::from_millis(20), None)?;
                }
                if source_version < SCHEMA_VERSION {
                    Self::migrate_connection(&destination)?;
                }
            }
            RestoreMode::Merge => {
                destination.execute_batch("BEGIN IMMEDIATE")?;
                let result = (|| -> Result<(), MemoryError> {
                    for table in MERGE_TABLES {
                        copy_table_ignore(&source, &destination, table)?;
                    }
                    Ok(())
                })();
                match result {
                    Ok(()) => destination.execute_batch("COMMIT")?,
                    Err(error) => {
                        let _ = destination.execute_batch("ROLLBACK");
                        return Err(error);
                    }
                }
            }
            RestoreMode::Duplicate => {
                destination.execute_batch("BEGIN IMMEDIATE")?;
                let result = (|| -> Result<(), MemoryError> {
                    for table in MERGE_TABLES {
                        if !DUPLICATE_ENTITY_TABLES.contains(table) {
                            copy_table_ignore(&source, &destination, table)?;
                        }
                    }
                    duplicate_entities(&source, &destination)?;
                    Ok(())
                })();
                match result {
                    Ok(()) => destination.execute_batch("COMMIT")?,
                    Err(error) => {
                        let _ = destination.execute_batch("ROLLBACK");
                        return Err(error);
                    }
                }
            }
        }
        let counts = counts_on(&destination)?;
        let schema_version: i64 =
            destination.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        Ok(RestoreSummary {
            mode,
            schema_version,
            counts,
        })
    }

    /// Sauvegarde automatique avant une migration, avec rotation des 3
    /// dernières sauvegardes dans `<data_dir>/backups/`.
    pub(crate) fn pre_migration_backup(
        connection: &Connection,
        database_path: &Path,
        from_version: i64,
    ) -> Result<Option<PathBuf>, MemoryError> {
        let Some(parent) = database_path.parent() else {
            return Ok(None);
        };
        let directory = parent.join("backups");
        std::fs::create_dir_all(&directory)
            .map_err(|error| MemoryError::Invalid(format!("dossier backups : {error}")))?;
        let target = directory.join(format!("glm-pre-migration-v{from_version}-{}.db", now_ms()));
        backup_connection(connection, &target)?;
        let _ = rotate_backups(&directory, "glm-pre-migration-", PRE_MIGRATION_KEEP);
        Ok(Some(target))
    }
}

const MERGE_TABLES: &[&str] = &[
    "settings",
    "providers",
    "model_pins",
    "bots",
    "sessions",
    "messages",
    "subagent_profiles",
    "subagent_templates",
    "prompts",
    "automations",
    "automation_runs",
    "automation_queue",
    "user_memories",
    "memories",
    "documents",
    "document_chunks",
    "images",
    "mcp_servers",
    "connections",
    "connection_logs",
    "connection_events",
    "audit_events",
    "connection_conversations",
    "custom_agents",
    "agent_runs",
    "tool_approvals",
    "tool_approval_blacklist",
    "agent_checkpoints",
    "imported_conversations",
    "missions",
    "orchestration_calls",
];

const DUPLICATE_ENTITY_TABLES: &[&str] = &[
    "bots",
    "sessions",
    "messages",
    "subagent_templates",
    "custom_agents",
    "prompts",
    "automations",
];

fn copy_table_ignore(
    source: &Connection,
    destination: &Connection,
    table: &str,
) -> Result<usize, MemoryError> {
    let source_columns = table_columns(source, table)?;
    if source_columns.is_empty() {
        return Ok(0);
    }
    let destination_columns = table_columns(destination, table)?;
    let columns: Vec<String> = source_columns
        .into_iter()
        .filter(|column| destination_columns.contains(column))
        .collect();
    if columns.is_empty() {
        return Ok(0);
    }
    let select = format!(
        "SELECT {} FROM \"{table}\"",
        columns
            .iter()
            .map(|column| quote_ident(column))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let insert = format!(
        "INSERT OR IGNORE INTO \"{table}\" ({}) VALUES ({})",
        columns
            .iter()
            .map(|column| quote_ident(column))
            .collect::<Vec<_>>()
            .join(", "),
        vec!["?"; columns.len()].join(", ")
    );
    let mut statement = source.prepare(&select)?;
    let mut rows = statement.query([])?;
    let mut copied = 0;
    while let Some(row) = rows.next()? {
        let values = (0..columns.len())
            .map(|index| row.get::<_, Value>(index))
            .collect::<Result<Vec<_>, _>>()?;
        copied += destination.execute(&insert, params_from_iter(values))?;
    }
    Ok(copied)
}

fn read_rows(
    source: &Connection,
    table: &str,
    columns: &[String],
    filter_column: Option<(&str, &str)>,
) -> Result<Vec<Vec<Value>>, MemoryError> {
    let mut select = format!(
        "SELECT {} FROM \"{table}\"",
        columns
            .iter()
            .map(|column| quote_ident(column))
            .collect::<Vec<_>>()
            .join(", ")
    );
    if let Some((column, _)) = filter_column {
        select.push_str(&format!(" WHERE {} = ?1", quote_ident(column)));
    }
    let mut statement = source.prepare(&select)?;
    let mut rows = if let Some((_, value)) = filter_column {
        statement.query([value])?
    } else {
        statement.query([])?
    };
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        result.push(
            (0..columns.len())
                .map(|index| row.get::<_, Value>(index))
                .collect::<Result<Vec<_>, _>>()?,
        );
    }
    Ok(result)
}

fn insert_row(
    destination: &Connection,
    table: &str,
    columns: &[String],
    values: &[Value],
) -> Result<usize, MemoryError> {
    let insert = format!(
        "INSERT OR IGNORE INTO \"{table}\" ({}) VALUES ({})",
        columns
            .iter()
            .map(|column| quote_ident(column))
            .collect::<Vec<_>>()
            .join(", "),
        vec!["?"; columns.len()].join(", ")
    );
    Ok(destination.execute(&insert, params_from_iter(values.iter().cloned()))?)
}

fn column_index(columns: &[String], name: &str) -> Option<usize> {
    columns.iter().position(|column| column == name)
}

fn set_column(columns: &[String], values: &mut [Value], name: &str, value: Value) {
    if let Some(index) = column_index(columns, name) {
        values[index] = value;
    }
}

fn duplicate_entities(source: &Connection, destination: &Connection) -> Result<(), MemoryError> {
    // Bots
    let columns = table_columns(source, "bots")?;
    if column_index(&columns, "id").is_some() {
        for mut row in read_rows(source, "bots", &columns, None)? {
            set_column(
                &columns,
                &mut row,
                "id",
                Value::Text(uuid::Uuid::new_v4().to_string()),
            );
            set_column(&columns, &mut row, "is_preset", Value::Integer(0));
            insert_row(destination, "bots", &columns, &row)?;
        }
    }
    // Rôles de sous-agents
    let columns = table_columns(source, "subagent_templates")?;
    if column_index(&columns, "id").is_some() {
        for mut row in read_rows(source, "subagent_templates", &columns, None)? {
            set_column(
                &columns,
                &mut row,
                "id",
                Value::Text(uuid::Uuid::new_v4().to_string()),
            );
            set_column(&columns, &mut row, "is_preset", Value::Integer(0));
            insert_row(destination, "subagent_templates", &columns, &row)?;
        }
    }
    // Agents personnalisés
    let columns = table_columns(source, "custom_agents")?;
    if column_index(&columns, "id").is_some() {
        for mut row in read_rows(source, "custom_agents", &columns, None)? {
            set_column(
                &columns,
                &mut row,
                "id",
                Value::Text(uuid::Uuid::new_v4().to_string()),
            );
            insert_row(destination, "custom_agents", &columns, &row)?;
        }
    }
    // Prompts
    let columns = table_columns(source, "prompts")?;
    if column_index(&columns, "id").is_some() {
        for mut row in read_rows(source, "prompts", &columns, None)? {
            set_column(
                &columns,
                &mut row,
                "id",
                Value::Text(uuid::Uuid::new_v4().to_string()),
            );
            insert_row(destination, "prompts", &columns, &row)?;
        }
    }
    // Automatisations
    let columns = table_columns(source, "automations")?;
    if column_index(&columns, "id").is_some() {
        for mut row in read_rows(source, "automations", &columns, None)? {
            set_column(
                &columns,
                &mut row,
                "id",
                Value::Text(uuid::Uuid::new_v4().to_string()),
            );
            insert_row(destination, "automations", &columns, &row)?;
        }
    }
    // Sessions et messages rattachés
    let session_columns = table_columns(source, "sessions")?;
    let message_columns = table_columns(source, "messages")?;
    if column_index(&session_columns, "id").is_some() {
        for mut row in read_rows(source, "sessions", &session_columns, None)? {
            let old_id = match column_index(&session_columns, "id") {
                Some(index) => match &row[index] {
                    Value::Text(value) => value.clone(),
                    _ => continue,
                },
                None => continue,
            };
            let new_id = uuid::Uuid::new_v4().to_string();
            set_column(
                &session_columns,
                &mut row,
                "id",
                Value::Text(new_id.clone()),
            );
            insert_row(destination, "sessions", &session_columns, &row)?;
            if column_index(&message_columns, "session_id").is_some()
                && column_index(&message_columns, "id").is_some()
            {
                let messages = read_rows(
                    source,
                    "messages",
                    &message_columns,
                    Some(("session_id", old_id.as_str())),
                )?;
                for mut message in messages {
                    set_column(
                        &message_columns,
                        &mut message,
                        "id",
                        Value::Text(uuid::Uuid::new_v4().to_string()),
                    );
                    set_column(
                        &message_columns,
                        &mut message,
                        "session_id",
                        Value::Text(new_id.clone()),
                    );
                    insert_row(destination, "messages", &message_columns, &message)?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_database_file_copies_a_live_database() {
        let directory = tempfile::tempdir().expect("dir");
        let source = directory.path().join("source.db");
        let target = directory.path().join("snapshot.db");
        let db = Db::open(&source).expect("source");
        db.create_session("snapshot", None, "glm").expect("session");
        snapshot_database_file(&source, &target).expect("snapshot");
        let copy = Db::open(&target).expect("copie");
        assert_eq!(copy.list_sessions().expect("sessions").len(), 1);
    }

    #[test]
    fn backs_up_and_rotates_three_before_migration() {
        let directory = tempfile::tempdir().expect("dir");
        let path = directory.path().join("glm.db");
        {
            let db = Db::open(&path).expect("db");
            assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
        }
        {
            let connection = Connection::open(&path).expect("raw");
            connection
                .pragma_update(None, "user_version", SCHEMA_VERSION - 1)
                .expect("version");
        }
        let backups = directory.path().join("backups");
        std::fs::create_dir_all(&backups).expect("backups");
        for index in 0..4 {
            std::fs::write(
                backups.join(format!("glm-pre-migration-v19-{index}.db")),
                b"ancien",
            )
            .expect("write");
        }
        let db = Db::open(&path).expect("reopen");
        assert_eq!(db.schema_version().expect("version"), SCHEMA_VERSION);
        let mut files: Vec<String> = std::fs::read_dir(&backups)
            .expect("dir")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        files.sort();
        assert_eq!(
            files.len(),
            PRE_MIGRATION_KEEP,
            "rotation à 3 sauvegardes : {files:?}"
        );
        let newest = files
            .iter()
            .find(|name| name.starts_with(&format!("glm-pre-migration-v{}-", SCHEMA_VERSION - 1)))
            .expect("sauvegarde pré-migration");
        let backup = Connection::open(backups.join(newest)).expect("backup");
        let integrity: String = backup
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .expect("integrity");
        assert_eq!(integrity, "ok");
    }

    #[test]
    fn snapshot_backup_is_consistent_and_inspectable() {
        let directory = tempfile::tempdir().expect("dir");
        let db = Db::open(directory.path().join("source.db")).expect("db");
        let session = db.create_session("Sujet", None, "glm").expect("session");
        db.append_message(super::super::NewMessage {
            session_id: &session.id,
            role: "user",
            content: "Bonjour",
            reasoning: None,
            model: None,
        })
        .expect("message");
        let snapshot = directory.path().join("snapshot.db");
        db.backup_to(&snapshot).expect("backup");
        let copy = Connection::open(&snapshot).expect("snapshot");
        let counts = counts_on(&copy).expect("counts");
        assert_eq!(counts.sessions, 1);
        assert_eq!(counts.messages, 1);
        let inspected = db.inspect_snapshot(&snapshot).expect("inspect");
        assert!(inspected.integrity_ok);
        assert!(!inspected.newer_schema);
        assert_eq!(inspected.conflicts.sessions, 1);
    }
}
