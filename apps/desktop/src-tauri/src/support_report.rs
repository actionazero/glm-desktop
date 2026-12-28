//! Rapport de support expurgé : contrôles de santé et export Markdown/JSON
//! prêt à joindre à un ticket, sans aucune clé ni secret.

use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use tauri::State;

use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportCheck {
    pub id: String,
    pub label: String,
    /// `ok`, `warning` ou `error`.
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportReport {
    pub generated_at: i64,
    pub version: String,
    pub checks: Vec<SupportCheck>,
    pub markdown: String,
    pub json: String,
}

fn check(id: &str, label: &str, status: &str, detail: impl Into<String>) -> SupportCheck {
    SupportCheck {
        id: id.to_string(),
        label: label.to_string(),
        status: status.to_string(),
        detail: detail.into(),
    }
}

fn human_bytes(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} Go", bytes as f64 / 1_000_000_000.0)
    } else if bytes >= 1_000_000 {
        format!("{:.1} Mo", bytes as f64 / 1_000_000.0)
    } else if bytes >= 1_000 {
        format!("{} Ko", bytes / 1_000)
    } else {
        format!("{bytes} o")
    }
}

#[cfg(unix)]
fn data_dir_permissions(data_dir: &Path) -> (String, bool) {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(data_dir) {
        Ok(metadata) => {
            let mode = metadata.permissions().mode() & 0o777;
            let restricted = mode & 0o077 == 0;
            (format!("{mode:04o}"), restricted)
        }
        Err(error) => (format!("inaccessible ({error})"), false),
    }
}

#[cfg(not(unix))]
fn data_dir_permissions(_data_dir: &Path) -> (String, bool) {
    ("non vérifiable sur cette plateforme".to_string(), true)
}

#[cfg(unix)]
fn disk_space(path: &Path) -> Option<(u64, u64)> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stats: libc::statvfs = unsafe { std::mem::zeroed() };
    let result = unsafe { libc::statvfs(c_path.as_ptr(), &mut stats) };
    if result != 0 {
        return None;
    }
    let block = stats.f_frsize as u64;
    let free = stats.f_bavail as u64 * block;
    let total = stats.f_blocks as u64 * block;
    Some((free, total))
}

#[cfg(not(unix))]
fn disk_space(_path: &Path) -> Option<(u64, u64)> {
    None
}

#[cfg(unix)]
fn current_mode(path: &Path) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .ok()
        .map(|metadata| metadata.permissions().mode() & 0o777)
}

#[cfg(not(unix))]
fn current_mode(_path: &Path) -> Option<u32> {
    None
}

/// Construit le rapport de support à partir de l'état courant. Aucune clé,
/// aucun jeton et aucune valeur de réglage sensible n'est inclus.
pub async fn build_report(state: &AppState) -> Result<SupportReport, String> {
    let data_dir = glm_core::data_dir();
    let doctor = crate::backups::collect_data_doctor(&state.db, &data_dir)?;
    let mut checks = Vec::new();

    checks.push(check(
        "app",
        "Application",
        "ok",
        format!(
            "GLM Desktop {} · {} {}",
            glm_core::APP_VERSION,
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
    ));

    let db_mode = current_mode(&data_dir.join(glm_memory::DATABASE_FILE));
    let db_mode_note = db_mode
        .map(|mode| format!(", fichier {:04o}", mode))
        .unwrap_or_default();
    checks.push(check(
        "database",
        "Base SQLite",
        if doctor.integrity_ok { "ok" } else { "error" },
        format!(
            "schéma v{} · intégrité {} · {} · {} session(s), {} message(s){}",
            doctor.schema_version,
            if doctor.integrity_ok { "OK" } else { "ÉCHEC" },
            human_bytes(doctor.database_bytes),
            doctor.counts.sessions,
            doctor.counts.messages,
            db_mode_note
        ),
    ));

    let (permissions, restricted) = data_dir_permissions(&data_dir);
    checks.push(check(
        "permissions",
        "Permissions du dossier de données",
        if restricted { "ok" } else { "warning" },
        if restricted {
            format!("dossier en {permissions} (accès utilisateur uniquement)")
        } else {
            format!("dossier en {permissions} : 0700 recommandé")
        },
    ));

    if let Some((free, total)) = disk_space(&data_dir) {
        let status = if free < 1_000_000_000 {
            "warning"
        } else {
            "ok"
        };
        checks.push(check(
            "disk",
            "Espace disque",
            status,
            format!("{} libres sur {}", human_bytes(free), human_bytes(total)),
        ));
    } else {
        checks.push(check(
            "disk",
            "Espace disque",
            "warning",
            "espace libre indisponible",
        ));
    }

    match tokio::time::timeout(Duration::from_secs(6), state.ollama.list_models()).await {
        Ok(Ok(models)) => {
            let bytes: u64 = models.iter().map(|model| model.size).sum();
            let status = if models.is_empty() { "warning" } else { "ok" };
            let detail = if models.is_empty() {
                "Ollama accessible mais aucun modèle installé".to_string()
            } else {
                format!(
                    "{} accessible · {} modèle(s) · {}",
                    state.ollama.base_url(),
                    models.len(),
                    human_bytes(bytes)
                )
            };
            checks.push(check("ollama", "Ollama", status, detail));
        }
        Ok(Err(error)) => checks.push(check(
            "ollama",
            "Ollama",
            "warning",
            format!("{} inaccessible ({})", state.ollama.base_url(), error),
        )),
        Err(_) => checks.push(check(
            "ollama",
            "Ollama",
            "warning",
            format!("{} : délai dépassé", state.ollama.base_url()),
        )),
    }

    let providers = state.db.list_providers().unwrap_or_default();
    let mut configured: Vec<String> = Vec::new();
    for provider in &providers {
        let key_note = if provider.protocol == "ollama" {
            "sans clé".to_string()
        } else if crate::secrets::load(&provider.id).ok().flatten().is_some() {
            "clé configurée".to_string()
        } else {
            "sans clé".to_string()
        };
        configured.push(format!(
            "{} [{}, {}{}]",
            provider.name,
            provider.protocol,
            key_note,
            if provider.enabled {
                ""
            } else {
                ", désactivé"
            }
        ));
    }
    let enabled_providers = providers.iter().filter(|provider| provider.enabled).count();
    checks.push(check(
        "providers",
        "Providers",
        if enabled_providers > 0 {
            "ok"
        } else {
            "warning"
        },
        if configured.is_empty() {
            "aucun provider configuré".to_string()
        } else {
            format!(
                "{} configuré(s) : {}",
                configured.len(),
                configured.join(" · ")
            )
        },
    ));

    if let Some(backup) = &doctor.last_backup {
        checks.push(check(
            "backup",
            "Sauvegardes",
            "ok",
            format!(
                "dernière : {} ({}) · {} fichier(s) de sauvegarde",
                backup.name,
                human_bytes(backup.bytes),
                doctor.backups.len()
            ),
        ));
    } else {
        checks.push(check(
            "backup",
            "Sauvegardes",
            "warning",
            "aucune sauvegarde détectée",
        ));
    }

    let watched = state.db.list_watched_folders().unwrap_or_default();
    let watched_enabled = watched.iter().filter(|folder| folder.enabled).count();
    let documents = doctor.counts.documents;
    checks.push(check(
        "documents",
        "Documents & RAG",
        if documents > 0 { "ok" } else { "warning" },
        format!(
            "{} document(s), {} extrait(s), {} dossier(s) surveillé(s) actif(s)",
            documents, doctor.counts.document_chunks, watched_enabled
        ),
    ));

    if let Ok(storage) = crate::storage::build_report_at(&state.db, &data_dir) {
        let cache_bytes: u64 = storage
            .entries
            .iter()
            .filter(|entry| entry.purgeable)
            .map(|entry| entry.bytes)
            .sum();
        let status = if storage.free_bytes.is_some_and(|free| free < 1_000_000_000) {
            "warning"
        } else {
            "ok"
        };
        checks.push(check(
            "storage",
            "Stockage",
            status,
            format!(
                "{} utilisés · caches purgeables {} · {} libre(s)",
                human_bytes(storage.total_bytes),
                human_bytes(cache_bytes),
                storage
                    .free_bytes
                    .map(human_bytes)
                    .unwrap_or_else(|| "inconnu".into())
            ),
        ));
    }

    let mcp = state.db.list_mcp_servers().unwrap_or_default();
    let mcp_enabled = mcp.iter().filter(|server| server.enabled).count();
    checks.push(check(
        "mcp",
        "MCP",
        if mcp_enabled > 0 { "ok" } else { "warning" },
        format!(
            "{} serveur(s) configuré(s), {} activé(s)",
            mcp.len(),
            mcp_enabled
        ),
    ));

    let generated_at = glm_memory::now_ms();
    let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let mut markdown = format!(
        "# Rapport de support GLM Desktop\n\n- Date : {timestamp}\n- Version : {}\n- Système : {} {}\n- Dossier de données : {}\n\n## Contrôles\n",
        glm_core::APP_VERSION,
        std::env::consts::OS,
        std::env::consts::ARCH,
        data_dir.display()
    );
    for entry in &checks {
        let badge = match entry.status.as_str() {
            "ok" => "OK",
            "warning" => "AVERTISSEMENT",
            _ => "ERREUR",
        };
        markdown.push_str(&format!(
            "\n### [{}] {}\n{}\n",
            badge, entry.label, entry.detail
        ));
    }
    markdown.push_str(
        "\n---\nRapport expurgé : aucune clé API, aucun jeton et aucun secret n'est inclus.\n",
    );
    let json = serde_json::to_string_pretty(&serde_json::json!({
        "generatedAt": generated_at,
        "version": glm_core::APP_VERSION,
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "dataDir": data_dir.to_string_lossy(),
        "checks": checks,
    }))
    .map_err(|error| error.to_string())?;

    Ok(SupportReport {
        generated_at,
        version: glm_core::APP_VERSION.to_string(),
        checks,
        markdown,
        json,
    })
}

#[tauri::command]
pub async fn support_report(state: State<'_, AppState>) -> Result<SupportReport, String> {
    build_report(&state).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn report_is_redacted_and_contains_expected_checks() {
        let state = AppState::new(glm_memory::Db::open_in_memory().expect("base"));
        let report = build_report(&state).await.expect("rapport");
        let ids: Vec<&str> = report
            .checks
            .iter()
            .map(|entry| entry.id.as_str())
            .collect();
        for expected in [
            "app",
            "database",
            "permissions",
            "disk",
            "ollama",
            "providers",
            "backup",
            "documents",
            "mcp",
            "storage",
        ] {
            assert!(ids.contains(&expected), "contrôle manquant : {expected}");
        }
        assert!(report.markdown.contains("Rapport de support GLM Desktop"));
        assert!(report.markdown.contains("Rapport expurgé"));
        assert!(report
            .markdown
            .contains(&format!("schéma v{}", glm_memory::SCHEMA_VERSION)));
        assert!(!report.markdown.contains("sk-"));
        assert!(report.json.contains("\"checks\""));
        assert!(!report.json.contains("api_key"));
    }

    #[test]
    fn formats_human_bytes() {
        assert_eq!(human_bytes(512), "512 o");
        assert_eq!(human_bytes(1_500), "1 Ko");
        assert_eq!(human_bytes(2_500_000), "2.5 Mo");
        assert_eq!(human_bytes(1_500_000_000), "1.5 Go");
    }
}
