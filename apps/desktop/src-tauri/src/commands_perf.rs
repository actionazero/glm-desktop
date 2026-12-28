//! Télémétrie de performance : dernier tour, historique, compteurs de caches
//! locaux et export JSON/CSV pour comparer deux exécutions (A/B).

use std::sync::atomic::Ordering;

use glm_memory::Db;
use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::state::AppState;

pub const LAST_TURN_KEY: &str = "perf.lastTurn";
pub const HISTORY_KEY: &str = "perf.history";
pub const HISTORY_LIMIT: usize = 20;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CacheStatsView {
    pub provider_hits: u64,
    pub provider_misses: u64,
    pub prompt_hits: u64,
    pub prompt_misses: u64,
    pub tool_registry_hits: u64,
    pub tool_registry_misses: u64,
    pub tool_result_hits: u64,
    pub tool_result_misses: u64,
    pub summary_hits: u64,
    pub summary_misses: u64,
    pub query_cache_hits: u64,
    pub query_cache_misses: u64,
    pub total_hits: u64,
    pub total_misses: u64,
    pub hit_rate: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfReport {
    pub generated_at: i64,
    pub version: String,
    pub last_turn: Option<Value>,
    pub history: Vec<Value>,
    pub cache_stats: CacheStatsView,
    /// Comparaison A/B des deux derniers tours (deltas et régression).
    pub comparison: Option<Value>,
}

pub fn cache_stats(state: &AppState) -> CacheStatsView {
    let counters = &state.cache_counters;
    let load = |value: &std::sync::atomic::AtomicU64| value.load(Ordering::Relaxed);
    let provider_hits = load(&counters.provider_hits);
    let provider_misses = load(&counters.provider_misses);
    let prompt_hits = load(&counters.prompt_hits);
    let prompt_misses = load(&counters.prompt_misses);
    let tool_registry_hits = load(&counters.tool_registry_hits);
    let tool_registry_misses = load(&counters.tool_registry_misses);
    let tool_result_hits = load(&counters.tool_result_hits);
    let tool_result_misses = load(&counters.tool_result_misses);
    let summary_hits = load(&counters.summary_hits);
    let summary_misses = load(&counters.summary_misses);
    let query_cache_hits = load(&counters.query_cache_hits);
    let query_cache_misses = load(&counters.query_cache_misses);
    let total_hits = provider_hits
        + prompt_hits
        + tool_registry_hits
        + tool_result_hits
        + summary_hits
        + query_cache_hits;
    let total_misses = provider_misses
        + prompt_misses
        + tool_registry_misses
        + tool_result_misses
        + summary_misses
        + query_cache_misses;
    let attempts = total_hits + total_misses;
    let hit_rate = if attempts == 0 {
        0.0
    } else {
        total_hits as f64 / attempts as f64
    };
    CacheStatsView {
        provider_hits,
        provider_misses,
        prompt_hits,
        prompt_misses,
        tool_registry_hits,
        tool_registry_misses,
        tool_result_hits,
        tool_result_misses,
        summary_hits,
        summary_misses,
        query_cache_hits,
        query_cache_misses,
        total_hits,
        total_misses,
        hit_rate,
    }
}

pub fn read_history(db: &Db) -> Vec<Value> {
    db.get_setting(HISTORY_KEY)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<Vec<Value>>(&raw).ok())
        .unwrap_or_default()
}

/// Enregistre le dernier tour et l'ajoute à l'historique borné. `perf.lastTurn`
/// n'est réécrit que si le contenu diffère réellement.
pub fn record_turn(db: &Db, perf: Value) {
    let text = perf.to_string();
    let previous = db.get_setting(LAST_TURN_KEY).ok().flatten();
    if previous.as_deref() != Some(text.as_str()) {
        let _ = db.set_setting(LAST_TURN_KEY, &text);
    }
    let mut history = read_history(db);
    history.push(perf);
    if history.len() > HISTORY_LIMIT {
        let excess = history.len() - HISTORY_LIMIT;
        history.drain(..excess);
    }
    if let Ok(serialized) = serde_json::to_string(&history) {
        let _ = db.set_setting(HISTORY_KEY, &serialized);
    }
}

fn metric_ms(turn: &Value, key: &str) -> Option<f64> {
    turn.get(key).and_then(Value::as_f64)
}

fn metric_u64(turn: &Value, key: &str) -> Option<u64> {
    turn.get(key).and_then(Value::as_u64)
}

fn delta_ms(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    Some(b? - a?)
}

fn delta_percent(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    let before = a?;
    let after = b?;
    if before.abs() < f64::EPSILON {
        None
    } else {
        Some((after - before) / before * 100.0)
    }
}

/// Deltas A/B entre les deux derniers tours ; `regression` est vraie si le
/// premier token ou le temps LLM augmente.
pub fn compute_comparison(history: &[Value]) -> Option<Value> {
    if history.len() < 2 {
        return None;
    }
    let a = &history[history.len() - 2];
    let b = &history[history.len() - 1];
    let total_delta = delta_ms(metric_ms(a, "totalMs"), metric_ms(b, "totalMs"));
    let first_delta = delta_ms(metric_ms(a, "firstTokenMs"), metric_ms(b, "firstTokenMs"));
    let llm_delta = delta_ms(metric_ms(a, "llmMs"), metric_ms(b, "llmMs"));
    let tools_delta = delta_ms(metric_ms(a, "toolsMs"), metric_ms(b, "toolsMs"));
    let cached_delta = metric_u64(a, "cachedTokens")
        .zip(metric_u64(b, "cachedTokens"))
        .map(|(before, after)| after as i64 - before as i64);
    let regression =
        first_delta.is_some_and(|delta| delta > 0.0) || llm_delta.is_some_and(|delta| delta > 0.0);
    Some(serde_json::json!({
        "aAt": a.get("at"),
        "bAt": b.get("at"),
        "aModel": a.get("model"),
        "bModel": b.get("model"),
        "aCacheRate": a.get("cacheRate"),
        "bCacheRate": b.get("cacheRate"),
        "totalDeltaMs": total_delta,
        "totalDeltaPercent": delta_percent(metric_ms(a, "totalMs"), metric_ms(b, "totalMs")),
        "firstTokenDeltaMs": first_delta,
        "llmDeltaMs": llm_delta,
        "toolsDeltaMs": tools_delta,
        "cachedDeltaTokens": cached_delta,
        "regression": regression,
    }))
}

pub fn build_report(state: &AppState) -> PerfReport {
    let history = read_history(&state.db);
    let last_turn = state
        .db
        .get_setting(LAST_TURN_KEY)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .or_else(|| history.last().cloned());
    PerfReport {
        generated_at: glm_memory::now_ms(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        last_turn,
        comparison: compute_comparison(&history),
        history,
        cache_stats: cache_stats(state),
    }
}

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn value_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => csv_escape(text),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Null) | None => String::new(),
        Some(other) => csv_escape(&other.to_string()),
    }
}

/// Exporte le rapport complet en JSON ou l'historique des tours en CSV.
pub fn export(report: &PerfReport, format: &str) -> Result<String, String> {
    if format.eq_ignore_ascii_case("csv") {
        let mut lines = vec![
            "at,sessionId,providerId,model,protocol,totalMs,prepMs,keyringMs,approvalMs,firstTokenMs,llmMs,toolsMs,llmCalls,contextTokens,promptTokens,evalTokens,cachedTokens,cacheCreationTokens,iterations,cacheRate"
                .to_string(),
        ];
        for turn in &report.history {
            let row = [
                "at",
                "sessionId",
                "providerId",
                "model",
                "protocol",
                "totalMs",
                "prepMs",
                "keyringMs",
                "approvalMs",
                "firstTokenMs",
                "llmMs",
                "toolsMs",
                "llmCalls",
                "contextTokens",
                "promptTokens",
                "evalTokens",
                "cachedTokens",
                "cacheCreationTokens",
                "iterations",
                "cacheRate",
            ]
            .iter()
            .map(|key| value_text(turn.get(*key)))
            .collect::<Vec<_>>()
            .join(",");
            lines.push(row);
        }
        Ok(lines.join("\n"))
    } else if format.eq_ignore_ascii_case("json") {
        serde_json::to_string_pretty(report).map_err(|error| error.to_string())
    } else {
        Err(format!("Format d'export inconnu : {format} (json ou csv)."))
    }
}

#[tauri::command(async)]
pub fn perf_report(state: State<'_, AppState>) -> Result<PerfReport, String> {
    Ok(build_report(&state))
}

#[tauri::command(async)]
pub fn perf_export(state: State<'_, AppState>, format: Option<String>) -> Result<String, String> {
    let report = build_report(&state);
    export(&report, format.as_deref().unwrap_or("json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn history_is_bounded_and_identical_last_turn_is_not_rewritten() {
        let db = Db::open_in_memory().expect("db");
        for index in 0..(HISTORY_LIMIT + 5) {
            record_turn(&db, json!({ "at": index, "totalMs": index * 10 }));
        }
        let history = read_history(&db);
        assert_eq!(history.len(), HISTORY_LIMIT);
        assert_eq!(history[0]["at"], 5);
        assert_eq!(history.last().expect("dernier")["at"], HISTORY_LIMIT + 4);
        let last = db.get_setting(LAST_TURN_KEY).expect("setting");
        assert!(last.is_some());
    }

    #[test]
    fn export_json_and_csv_cover_history_and_cache_stats() {
        let state = AppState::new(Db::open_in_memory().expect("db"));
        crate::state::CacheCounters::inc(&state.cache_counters.provider_hits);
        crate::state::CacheCounters::inc(&state.cache_counters.provider_hits);
        crate::state::CacheCounters::inc(&state.cache_counters.provider_misses);
        record_turn(
            &state.db,
            json!({
                "at": 1_700_000_000_000_i64,
                "sessionId": "s1",
                "providerId": "deepseek",
                "model": "deepseek-chat",
                "totalMs": 1200,
                "prepMs": 15,
                "keyringMs": 0,
                "approvalMs": 0,
                "firstTokenMs": 350,
                "llmMs": 800,
                "toolsMs": 120,
                "llmCalls": 2,
                "contextTokens": 5000,
                "promptTokens": 6200,
                "evalTokens": 900,
                "cachedTokens": 4100,
                "cacheCreationTokens": 0,
                "iterations": 1
            }),
        );
        record_turn(
            &state.db,
            json!({
                "at": 1_700_000_001_000_i64,
                "sessionId": "s1",
                "providerId": "deepseek",
                "model": "deepseek-chat",
                "protocol": "openaicompat",
                "cacheRate": 0.7,
                "totalMs": 1000,
                "prepMs": 10,
                "keyringMs": 0,
                "approvalMs": 0,
                "firstTokenMs": 300,
                "llmMs": 700,
                "toolsMs": 100,
                "llmCalls": 2,
                "contextTokens": 5000,
                "promptTokens": 6000,
                "evalTokens": 800,
                "cachedTokens": 4200,
                "cacheCreationTokens": 0,
                "iterations": 1
            }),
        );
        let report = build_report(&state);
        assert_eq!(report.history.len(), 2);
        assert_eq!(report.cache_stats.provider_hits, 2);
        assert_eq!(report.cache_stats.provider_misses, 1);
        assert!(report.last_turn.is_some());
        let comparison = report.comparison.clone().expect("comparaison A/B");
        assert_eq!(comparison["totalDeltaMs"], -200.0);
        assert_eq!(comparison["cachedDeltaTokens"], 100);
        assert_eq!(comparison["regression"], false);
        let json = export(&report, "json").expect("json");
        assert!(json.contains("\"cacheStats\""));
        assert!(json.contains("\"comparison\""));
        assert!(json.contains("\"cachedTokens\": 4100"));
        let csv = export(&report, "csv").expect("csv");
        assert!(csv.starts_with("at,sessionId,providerId,model,protocol,totalMs"));
        assert!(csv.contains("1700000000000,s1,deepseek,deepseek-chat,,1200"));
        assert!(csv.contains("1700000001000,s1,deepseek,deepseek-chat,openaicompat,1000"));
        assert!(export(&report, "xml").is_err());
    }
}
