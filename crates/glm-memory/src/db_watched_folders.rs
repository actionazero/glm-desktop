//! Dossiers locaux surveillés pour l'indexation automatique des documents.

use super::*;

fn map_watched_folder(row: &rusqlite::Row<'_>) -> rusqlite::Result<WatchedFolder> {
    Ok(WatchedFolder {
        id: row.get(0)?,
        path: row.get(1)?,
        enabled: row.get::<_, i64>(2)? != 0,
        created_at: row.get(3)?,
        last_scan_at: row.get(4)?,
        last_added: row.get::<_, i64>(5)?.max(0) as u32,
        last_updated: row.get::<_, i64>(6)?.max(0) as u32,
        last_removed: row.get::<_, i64>(7)?.max(0) as u32,
        last_failed: row.get::<_, i64>(8)?.max(0) as u32,
        last_error: row.get(9)?,
    })
}

const SELECT_FOLDER: &str = "SELECT id, path, enabled, created_at, last_scan_at,
    last_added, last_updated, last_removed, last_failed, last_error FROM watched_folders";

impl Db {
    pub fn list_watched_folders(&self) -> Result<Vec<WatchedFolder>, MemoryError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(&format!(
            "{SELECT_FOLDER} ORDER BY created_at ASC, path ASC"
        ))?;
        let rows = statement.query_map([], map_watched_folder)?;
        let mut folders = Vec::new();
        for row in rows {
            folders.push(row?);
        }
        Ok(folders)
    }

    pub fn get_watched_folder(&self, id: &str) -> Result<Option<WatchedFolder>, MemoryError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row(
                &format!("{SELECT_FOLDER} WHERE id = ?1"),
                [id],
                map_watched_folder,
            )
            .optional()?)
    }

    pub fn add_watched_folder(&self, path: &str) -> Result<WatchedFolder, MemoryError> {
        let path = path.trim();
        if path.is_empty() {
            return Err(MemoryError::Invalid("chemin vide".into()));
        }
        let connection = self.lock()?;
        if let Some(existing) = connection
            .query_row(
                &format!("{SELECT_FOLDER} WHERE path = ?1"),
                [path],
                map_watched_folder,
            )
            .optional()?
        {
            if !existing.enabled {
                connection.execute(
                    "UPDATE watched_folders SET enabled = 1 WHERE id = ?1",
                    [&existing.id],
                )?;
                drop(connection);
                return self
                    .get_watched_folder(&existing.id)?
                    .ok_or_else(|| MemoryError::Invalid("dossier introuvable".into()));
            }
            return Ok(existing);
        }
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        connection.execute(
            "INSERT INTO watched_folders (id, path, enabled, created_at)
             VALUES (?1, ?2, 1, ?3)",
            params![id, path, now],
        )?;
        drop(connection);
        self.get_watched_folder(&id)?
            .ok_or_else(|| MemoryError::Invalid("dossier introuvable".into()))
    }

    pub fn set_watched_folder_enabled(
        &self,
        id: &str,
        enabled: bool,
    ) -> Result<WatchedFolder, MemoryError> {
        let connection = self.lock()?;
        let updated = connection.execute(
            "UPDATE watched_folders SET enabled = ?2 WHERE id = ?1",
            params![id, if enabled { 1 } else { 0 }],
        )?;
        if updated == 0 {
            return Err(MemoryError::Invalid(format!(
                "dossier surveillé inconnu : {id}"
            )));
        }
        drop(connection);
        self.get_watched_folder(id)?
            .ok_or_else(|| MemoryError::Invalid("dossier introuvable".into()))
    }

    pub fn remove_watched_folder(&self, id: &str) -> Result<(), MemoryError> {
        let connection = self.lock()?;
        connection.execute("DELETE FROM watched_folders WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Enregistre le résumé d'une passe de scan (compteurs et éventuelle erreur).
    #[allow(clippy::too_many_arguments)]
    pub fn record_watched_folder_scan(
        &self,
        id: &str,
        added: u32,
        updated: u32,
        removed: u32,
        failed: u32,
        error: Option<&str>,
    ) -> Result<WatchedFolder, MemoryError> {
        let connection = self.lock()?;
        let changed = connection.execute(
            "UPDATE watched_folders SET last_scan_at = ?2, last_added = ?3, last_updated = ?4,
                    last_removed = ?5, last_failed = ?6, last_error = ?7 WHERE id = ?1",
            params![
                id,
                now_ms(),
                added as i64,
                updated as i64,
                removed as i64,
                failed as i64,
                error
            ],
        )?;
        if changed == 0 {
            return Err(MemoryError::Invalid(format!(
                "dossier surveillé inconnu : {id}"
            )));
        }
        drop(connection);
        self.get_watched_folder(id)?
            .ok_or_else(|| MemoryError::Invalid("dossier introuvable".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watched_folders_crud_and_scan_summary() {
        let db = Db::open_in_memory().expect("base");
        let folder = db.add_watched_folder("/tmp/docs").expect("ajout");
        assert!(folder.enabled);
        // Réajout idempotent.
        assert_eq!(
            db.add_watched_folder("/tmp/docs").expect("idempotent").id,
            folder.id
        );
        let scanned = db
            .record_watched_folder_scan(&folder.id, 2, 1, 0, 1, Some("un fichier illisible"))
            .expect("scan");
        assert_eq!(scanned.last_added, 2);
        assert_eq!(scanned.last_updated, 1);
        assert_eq!(scanned.last_failed, 1);
        assert_eq!(scanned.last_error.as_deref(), Some("un fichier illisible"));
        assert!(scanned.last_scan_at.is_some());
        let disabled = db
            .set_watched_folder_enabled(&folder.id, false)
            .expect("désactivation");
        assert!(!disabled.enabled);
        // Réajouter un dossier désactivé le réactive sans créer de doublon.
        let reactivated = db.add_watched_folder("/tmp/docs").expect("réactivation");
        assert_eq!(reactivated.id, folder.id);
        assert!(reactivated.enabled);
        db.remove_watched_folder(&folder.id).expect("suppression");
        assert!(db.list_watched_folders().expect("liste").is_empty());
        assert!(db
            .record_watched_folder_scan("inconnu", 0, 0, 0, 0, None)
            .is_err());
    }

    #[test]
    fn sessions_pin_and_archive_ordering() {
        let db = Db::open_in_memory().expect("base");
        let first = db.create_session("Première", None, "glm").expect("s1");
        let second = db.create_session("Deuxième", None, "glm").expect("s2");
        assert!(first.pinned_at.is_none());
        assert!(first.archived_at.is_none());
        let pinned = db.set_session_pinned(&first.id, true).expect("épingle");
        assert!(pinned.pinned_at.is_some());
        let listed = db.list_sessions().expect("liste");
        assert_eq!(listed[0].id, first.id);
        let archived = db.set_session_archived(&second.id, true).expect("archive");
        assert!(archived.archived_at.is_some());
        let restored = db
            .set_session_archived(&second.id, false)
            .expect("restaure");
        assert!(restored.archived_at.is_none());
        let unpinned = db.set_session_pinned(&first.id, false).expect("désépingle");
        assert!(unpinned.pinned_at.is_none());
        assert!(db.set_session_pinned("absente", true).is_err());
        assert!(db.set_session_archived("absente", true).is_err());
    }
}
