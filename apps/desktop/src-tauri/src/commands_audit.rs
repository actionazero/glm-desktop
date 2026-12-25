//! Commandes Tauri : journal d'audit (événements système et appels d'outils).

use glm_memory::backup::DataCounts;
use glm_memory::{AuditChainReport, AuditEvent, AuditToolCall};
use tauri::State;

use crate::state::AppState;

#[tauri::command(async)]
pub fn audit_events(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<AuditEvent>, String> {
    state
        .db
        .list_audit_events(limit.unwrap_or(100))
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn audit_tool_calls(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<AuditToolCall>, String> {
    state
        .db
        .list_recent_tool_calls(limit.unwrap_or(200))
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn audit_verify(state: State<'_, AppState>) -> Result<AuditChainReport, String> {
    state
        .db
        .verify_audit_chain()
        .map_err(|error| error.to_string())
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditExport {
    pub app_version: String,
    pub exported_at: i64,
    pub chain: AuditChainReport,
    pub events: Vec<AuditEvent>,
}

#[tauri::command(async)]
pub fn audit_export(state: State<'_, AppState>, path: String) -> Result<String, String> {
    let target = std::path::Path::new(path.trim());
    if target.as_os_str().is_empty() {
        return Err("Chemin d'export vide.".into());
    }
    let chain = state
        .db
        .verify_audit_chain()
        .map_err(|error| error.to_string())?;
    let events = state
        .db
        .list_audit_events(500)
        .map_err(|error| error.to_string())?;
    let export = AuditExport {
        app_version: glm_core::APP_VERSION.to_string(),
        exported_at: glm_memory::now_ms(),
        chain,
        events,
    };
    let json = serde_json::to_string_pretty(&export).map_err(|error| error.to_string())?;
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
    }
    std::fs::write(target, json).map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().into_owned())
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservabilityMetrics {
    pub database_bytes: u64,
    pub schema_version: i64,
    pub counts: DataCounts,
    pub code_files: i64,
    pub code_symbols: i64,
    pub code_imports: i64,
    pub code_calls: i64,
    pub audit_events: usize,
    pub audit_chain_ok: bool,
}

#[tauri::command(async)]
pub fn observability_metrics(state: State<'_, AppState>) -> Result<ObservabilityMetrics, String> {
    let counts = state.db.data_counts().map_err(|error| error.to_string())?;
    let schema_version = state
        .db
        .schema_version()
        .map_err(|error| error.to_string())?;
    let (code_files, code_symbols, code_imports, code_calls) = state
        .db
        .code_index_stats()
        .map_err(|error| error.to_string())?;
    let chain = state
        .db
        .verify_audit_chain()
        .map_err(|error| error.to_string())?;
    let database_bytes = std::fs::metadata(glm_core::data_dir().join(glm_memory::DATABASE_FILE))
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    Ok(ObservabilityMetrics {
        database_bytes,
        schema_version,
        counts,
        code_files,
        code_symbols,
        code_imports,
        code_calls,
        audit_events: chain.events,
        audit_chain_ok: chain.ok,
    })
}
