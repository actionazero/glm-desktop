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

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolPerformanceMetric {
    pub name: String,
    pub calls: u64,
    pub failures: u64,
    pub avg_ms: f64,
    pub max_ms: u64,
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
    pub tool_calls: u64,
    pub tool_failures: u64,
    pub tool_latency_avg_ms: Option<f64>,
    pub tool_latency_p95_ms: Option<u64>,
    pub tool_latency_max_ms: Option<u64>,
    pub tool_performance: Vec<ToolPerformanceMetric>,
    pub cost_30d_usd: f64,
    pub tokens_30d: u64,
}

/// Agrège les appels d'outils récents : volume, échecs/refus, latences
/// (moyenne, p95, max) et top 5 des outils les plus lents en moyenne.
pub fn summarize_tool_performance(
    calls: &[glm_memory::AuditToolCall],
) -> (
    u64,
    u64,
    Option<f64>,
    Option<u64>,
    Option<u64>,
    Vec<ToolPerformanceMetric>,
) {
    use std::collections::HashMap;
    let total = calls.len() as u64;
    let mut failures = 0u64;
    let mut durations: Vec<u64> = Vec::new();
    // (appels, échecs, total ms, max ms)
    let mut per_tool: HashMap<String, (u64, u64, u64, u64)> = HashMap::new();
    for call in calls {
        let failed = matches!(call.status.as_str(), "error" | "failed" | "denied");
        if failed {
            failures += 1;
        }
        let duration = call.duration_ms.unwrap_or(0);
        if let Some(ms) = call.duration_ms {
            durations.push(ms);
        }
        let entry = per_tool.entry(call.name.clone()).or_insert((0, 0, 0, 0));
        entry.0 += 1;
        if failed {
            entry.1 += 1;
        }
        entry.2 = entry.2.saturating_add(duration);
        entry.3 = entry.3.max(duration);
    }
    durations.sort_unstable();
    let avg = if durations.is_empty() {
        None
    } else {
        Some(durations.iter().map(|value| *value as f64).sum::<f64>() / durations.len() as f64)
    };
    let p95 = if durations.is_empty() {
        None
    } else {
        let rank = ((durations.len() as f64 * 0.95).ceil() as usize)
            .saturating_sub(1)
            .min(durations.len() - 1);
        Some(durations[rank])
    };
    let max = durations.last().copied();
    let mut performance: Vec<ToolPerformanceMetric> = per_tool
        .into_iter()
        .map(
            |(name, (calls, failures, total_ms, max_ms))| ToolPerformanceMetric {
                name,
                calls,
                failures,
                avg_ms: if calls > 0 {
                    total_ms as f64 / calls as f64
                } else {
                    0.0
                },
                max_ms,
            },
        )
        .collect();
    performance.sort_by(|left, right| {
        right
            .avg_ms
            .partial_cmp(&left.avg_ms)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.name.cmp(&right.name))
    });
    performance.truncate(5);
    (total, failures, avg, p95, max, performance)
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
    let calls = state
        .db
        .list_recent_tool_calls(500)
        .map_err(|error| error.to_string())?;
    let (
        tool_calls,
        tool_failures,
        tool_latency_avg_ms,
        tool_latency_p95_ms,
        tool_latency_max_ms,
        tool_performance,
    ) = summarize_tool_performance(&calls);
    let costs = state
        .db
        .cost_report(glm_memory::now_ms(), glm_memory::COST_WINDOW_DAYS)
        .map_err(|error| error.to_string())?;
    let tokens_30d = costs
        .by_provider
        .iter()
        .map(|row| row.tokens_in.saturating_add(row.tokens_out))
        .sum();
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
        tool_calls,
        tool_failures,
        tool_latency_avg_ms,
        tool_latency_p95_ms,
        tool_latency_max_ms,
        tool_performance,
        cost_30d_usd: costs.total_30d_usd,
        tokens_30d,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(name: &str, status: &str, duration_ms: Option<u64>) -> glm_memory::AuditToolCall {
        glm_memory::AuditToolCall {
            id: format!("{name}-{status}-{duration_ms:?}"),
            session_id: "s1".into(),
            session_title: "Session".into(),
            name: name.into(),
            arguments: "{}".into(),
            result: String::new(),
            status: status.into(),
            duration_ms,
            auto_approved: false,
            security: None,
            error_class: None,
            injection_severity: None,
            created_at: 1,
        }
    }

    #[test]
    fn observability_aggregates_tool_latency_and_failures() {
        let calls = vec![
            call("read_file", "done", Some(10)),
            call("read_file", "done", Some(30)),
            call("read_file", "error", Some(20)),
            call("run_shell", "denied", Some(5)),
            call("run_shell", "done", Some(100)),
            call("write_file", "done", None),
        ];
        let (total, failures, avg, p95, max, top) = summarize_tool_performance(&calls);
        assert_eq!(total, 6);
        assert_eq!(failures, 2);
        assert!((avg.expect("avg") - 33.0).abs() < 1e-6);
        assert_eq!(p95, Some(100));
        assert_eq!(max, Some(100));
        assert_eq!(top[0].name, "run_shell");
        assert_eq!(top[0].calls, 2);
        assert_eq!(top[0].failures, 1);
        assert!((top[0].avg_ms - 52.5).abs() < 1e-6);
        assert_eq!(top[0].max_ms, 100);
        let empty = summarize_tool_performance(&[]);
        assert_eq!(empty.0, 0);
        assert!(empty.2.is_none());
        assert!(empty.5.is_empty());
    }
}
