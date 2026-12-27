//! Maintenance de la base SQLite (compaction VACUUM/ANALYZE).

use serde::{Deserialize, Serialize};

use super::*;

/// Rapport d'optimisation de la base (tailles logiques avant/après).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseCompactReport {
    pub before_bytes: i64,
    pub after_bytes: i64,
    pub saved_bytes: i64,
    pub integrity_before_ok: bool,
    pub integrity_after_ok: bool,
}

fn integrity_ok(connection: &Connection) -> Result<bool, MemoryError> {
    let mut statement = connection.prepare("PRAGMA integrity_check")?;
    let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
    let mut ok = true;
    for row in rows {
        if row? != "ok" {
            ok = false;
        }
    }
    Ok(ok)
}

fn database_bytes(connection: &Connection) -> Result<i64, MemoryError> {
    let page_count: i64 = connection.query_row("PRAGMA page_count", [], |row| row.get(0))?;
    let page_size: i64 = connection.query_row("PRAGMA page_size", [], |row| row.get(0))?;
    Ok(page_count.saturating_mul(page_size))
}

impl Db {
    /// Exécute `VACUUM` et `ANALYZE` avec contrôles d'intégrité avant/après.
    pub fn compact_database(&self) -> Result<DatabaseCompactReport, MemoryError> {
        let connection = self.lock()?;
        let before_bytes = database_bytes(&connection)?;
        let integrity_before_ok = integrity_ok(&connection)?;
        connection.execute_batch("VACUUM; ANALYZE;")?;
        let after_bytes = database_bytes(&connection)?;
        let integrity_after_ok = integrity_ok(&connection)?;
        Ok(DatabaseCompactReport {
            before_bytes,
            after_bytes,
            saved_bytes: (before_bytes - after_bytes).max(0),
            integrity_before_ok,
            integrity_after_ok,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_database_keeps_integrity_and_reports_sizes() {
        let db = Db::open_in_memory().expect("db");
        for index in 0..50 {
            let mut input = PromptInput {
                id: None,
                title: format!("Prompt {index}"),
                content: "Contenu de test suffisamment long pour occuper des pages SQLite."
                    .repeat(8),
                tags: vec!["test".into()],
                category: "tests".into(),
                favorite: false,
            };
            input.title = format!("Prompt {index}");
            db.save_prompt(&input).expect("prompt");
        }
        let report = db.compact_database().expect("compact");
        assert!(report.integrity_before_ok);
        assert!(report.integrity_after_ok);
        assert!(report.before_bytes > 0);
        assert!(report.after_bytes > 0);
        assert!(report.saved_bytes >= 0);
        assert!(db.compact_database().expect("compact 2").integrity_after_ok);
    }
}
