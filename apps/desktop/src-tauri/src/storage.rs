//! Centre de stockage : répartition de l'espace disque et purge sélective des
//! caches (embeddings, index de code, pièces jointes orphelines).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use glm_memory::Db;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageEntry {
    pub id: String,
    pub label: String,
    pub bytes: u64,
    pub items: u64,
    pub purgeable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageReport {
    pub generated_at: i64,
    pub data_dir: String,
    pub total_bytes: u64,
    pub free_bytes: Option<u64>,
    pub entries: Vec<StorageEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoragePurgeResult {
    pub kind: String,
    pub removed_files: u64,
    pub removed_rows: u64,
    pub freed_bytes: u64,
}

fn directory_size(path: &Path, recursive: bool) -> (u64, u64) {
    let mut bytes = 0u64;
    let mut files = 0u64;
    let Ok(entries) = std::fs::read_dir(path) else {
        return (0, 0);
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_file() {
            if let Ok(metadata) = entry.metadata() {
                bytes = bytes.saturating_add(metadata.len());
                files += 1;
            }
        } else if recursive && file_type.is_dir() {
            let (child_bytes, child_files) = directory_size(&entry.path(), true);
            bytes = bytes.saturating_add(child_bytes);
            files += child_files;
        }
    }
    (bytes, files)
}

fn backup_sizes(data_dir: &Path) -> ((u64, u64), (u64, u64)) {
    let directory = data_dir.join("backups");
    let mut backups = (0u64, 0u64);
    let mut snapshots = (0u64, 0u64);
    let Ok(entries) = std::fs::read_dir(&directory) else {
        return (backups, snapshots);
    };
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let target =
            if name.starts_with("glm-precompact-") || name.starts_with("glm-pre-migration-") {
                &mut snapshots
            } else {
                &mut backups
            };
        target.0 = target.0.saturating_add(metadata.len());
        target.1 += 1;
    }
    (backups, snapshots)
}

#[cfg(unix)]
fn disk_free(path: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stats: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut stats) } != 0 {
        return None;
    }
    Some(stats.f_bavail as u64 * stats.f_frsize as u64)
}

#[cfg(not(unix))]
fn disk_free(_path: &Path) -> Option<u64> {
    None
}

/// Construit le rapport de stockage pour un dossier de données donné.
pub fn build_report_at(db: &Db, data_dir: &Path) -> Result<StorageReport, String> {
    let mut entries = Vec::new();
    let database_bytes = ["glm.db", "glm.db-wal"]
        .iter()
        .filter_map(|name| std::fs::metadata(data_dir.join(name)).ok())
        .map(|meta| meta.len())
        .sum::<u64>();
    entries.push(StorageEntry {
        id: "database".into(),
        label: "Base SQLite (WAL inclus)".into(),
        bytes: database_bytes,
        items: 1,
        purgeable: false,
    });

    let ((backup_bytes, backup_files), (snapshot_bytes, snapshot_files)) = backup_sizes(data_dir);
    entries.push(StorageEntry {
        id: "backups".into(),
        label: "Sauvegardes .glmbackup".into(),
        bytes: backup_bytes,
        items: backup_files,
        purgeable: false,
    });
    entries.push(StorageEntry {
        id: "snapshots".into(),
        label: "Snapshots de maintenance".into(),
        bytes: snapshot_bytes,
        items: snapshot_files,
        purgeable: false,
    });

    for (id, label, directory) in [
        (
            "attachments",
            "Pièces jointes",
            data_dir.join("attachments"),
        ),
        ("images", "Images générées", data_dir.join("images")),
        (
            "webDocuments",
            "Pages web capturées",
            data_dir.join("web-documents"),
        ),
    ] {
        let (bytes, files) = directory_size(&directory, true);
        entries.push(StorageEntry {
            id: id.into(),
            label: label.into(),
            bytes,
            items: files,
            purgeable: false,
        });
    }

    let (embedding_count, embedding_bytes) = db
        .embedding_cache_stats()
        .map_err(|error| error.to_string())?;
    entries.push(StorageEntry {
        id: "embeddingCache".into(),
        label: "Cache d'embeddings".into(),
        bytes: embedding_bytes,
        items: embedding_count,
        purgeable: true,
    });

    let (symbols, code_bytes) = db
        .code_index_storage_estimate()
        .map_err(|error| error.to_string())?;
    entries.push(StorageEntry {
        id: "codeIndex".into(),
        label: "Index de code".into(),
        bytes: code_bytes.max(0) as u64,
        items: symbols as u64,
        purgeable: true,
    });

    let total_bytes = entries.iter().map(|entry| entry.bytes).sum();
    Ok(StorageReport {
        generated_at: glm_memory::now_ms(),
        data_dir: data_dir.to_string_lossy().into_owned(),
        total_bytes,
        free_bytes: disk_free(data_dir),
        entries,
    })
}

fn orphan_attachments(db: &Db, data_dir: &Path) -> Result<(Vec<PathBuf>, u64), String> {
    let directory = data_dir.join("attachments");
    if !directory.is_dir() {
        return Ok((Vec::new(), 0));
    }
    let known: HashSet<String> = db
        .all_attachment_paths()
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|path| {
            std::fs::canonicalize(&path)
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or(path)
        })
        .collect();
    let mut orphans: Vec<PathBuf> = Vec::new();
    let mut freed = 0u64;
    let Ok(entries) = std::fs::read_dir(&directory) else {
        return Ok((Vec::new(), 0));
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let canonical = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if !known.contains(&canonical.to_string_lossy().into_owned()) {
            freed = freed.saturating_add(metadata.len());
            orphans.push(path);
        }
    }
    Ok((orphans, freed))
}

/// Purge un type de cache. `embeddings` et `code_index` sont en base ;
/// `orphan_attachments` supprime les fichiers de pièces jointes non référencés.
pub fn purge_at(db: &Db, data_dir: &Path, kind: &str) -> Result<StoragePurgeResult, String> {
    match kind {
        "embeddings" => {
            let (_, before) = db
                .embedding_cache_stats()
                .map_err(|error| error.to_string())?;
            let removed = db
                .clear_embedding_cache()
                .map_err(|error| error.to_string())?;
            let (_, after) = db
                .embedding_cache_stats()
                .map_err(|error| error.to_string())?;
            Ok(StoragePurgeResult {
                kind: kind.into(),
                removed_files: 0,
                removed_rows: removed,
                freed_bytes: before.saturating_sub(after),
            })
        }
        "code_index" => {
            let (_, before) = db
                .code_index_storage_estimate()
                .map_err(|error| error.to_string())?;
            let files = db.clear_code_index().map_err(|error| error.to_string())?;
            Ok(StoragePurgeResult {
                kind: kind.into(),
                removed_files: files,
                removed_rows: files,
                freed_bytes: before.max(0) as u64,
            })
        }
        "orphan_attachments" => {
            let (orphans, freed) = orphan_attachments(db, data_dir)?;
            let mut removed = 0u64;
            for path in orphans {
                if std::fs::remove_file(&path).is_ok() {
                    removed += 1;
                }
            }
            Ok(StoragePurgeResult {
                kind: kind.into(),
                removed_files: removed,
                removed_rows: 0,
                freed_bytes: freed,
            })
        }
        other => Err(format!("Type de cache inconnu : {other}")),
    }
}

#[tauri::command(async)]
pub fn storage_report(
    state: tauri::State<'_, crate::state::AppState>,
) -> Result<StorageReport, String> {
    build_report_at(&state.db, &glm_core::data_dir())
}

#[tauri::command(async)]
pub fn storage_purge(
    state: tauri::State<'_, crate::state::AppState>,
    kind: String,
) -> Result<StoragePurgeResult, String> {
    purge_at(&state.db, &glm_core::data_dir(), &kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_data_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("glm-storage-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("attachments")).expect("dossier");
        std::fs::create_dir_all(dir.join("web-documents")).expect("web");
        std::fs::write(dir.join("web-documents/page.md"), "page web").expect("fichier");
        std::fs::write(dir.join("attachments/orphan.bin"), b"orphan-data").expect("orphelin");
        dir
    }

    #[test]
    fn report_lists_entries_and_purges_embeddings() {
        let db = Db::open_in_memory().expect("base");
        let dir = temp_data_dir();
        db.embedding_cache_put_scoped("hash", "local", "model", &[0.1, 0.2, 0.3])
            .expect("cache");
        let report = build_report_at(&db, &dir).expect("rapport");
        let ids: Vec<&str> = report
            .entries
            .iter()
            .map(|entry| entry.id.as_str())
            .collect();
        for expected in [
            "database",
            "backups",
            "snapshots",
            "attachments",
            "images",
            "webDocuments",
            "embeddingCache",
            "codeIndex",
        ] {
            assert!(ids.contains(&expected), "entrée manquante : {expected}");
        }
        let web = report
            .entries
            .iter()
            .find(|entry| entry.id == "webDocuments")
            .expect("web");
        assert_eq!(web.bytes, 8);
        assert!(report.total_bytes > 0);
        let purged = purge_at(&db, &dir, "embeddings").expect("purge");
        assert_eq!(purged.removed_rows, 1);
        assert!(purged.freed_bytes > 0);
        assert_eq!(db.embedding_cache_stats().expect("stats").0, 0);
        std::fs::remove_dir_all(&dir).expect("nettoyage");
    }

    #[test]
    fn purges_code_index_and_orphan_attachments() {
        let db = Db::open_in_memory().expect("base");
        let dir = temp_data_dir();
        db.replace_code_file("root", "src/a.rs", "rust", 0, 120, &[], &[], &[], &[])
            .expect("index");
        let purged = purge_at(&db, &dir, "code_index").expect("purge code");
        assert_eq!(purged.removed_files, 1);
        assert_eq!(db.code_index_stats().expect("stats").0, 0);
        let orphans = purge_at(&db, &dir, "orphan_attachments").expect("orphelins");
        assert_eq!(orphans.removed_files, 1);
        assert!(!dir.join("attachments/orphan.bin").exists());
        assert!(purge_at(&db, &dir, "inconnu").is_err());
        std::fs::remove_dir_all(&dir).expect("nettoyage");
    }
}
