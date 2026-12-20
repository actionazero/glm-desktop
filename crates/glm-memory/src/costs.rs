//! Agrégats de coûts : jour × provider × modèle sur 30 jours glissants,
//! répartition chat / flotte / sous-agents et budgets mensuels par provider.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::MemoryError;

pub const COST_WINDOW_DAYS: u32 = 30;
const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostDayPoint {
    pub date: String,
    pub chat_usd: f64,
    pub fleet_usd: f64,
    pub subagents_usd: f64,
    pub orchestration_usd: f64,
    pub total_usd: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostBreakdownRow {
    pub provider_id: String,
    pub provider_name: String,
    pub model: String,
    pub chat_usd: f64,
    pub fleet_usd: f64,
    pub subagents_usd: f64,
    pub orchestration_usd: f64,
    pub total_usd: f64,
    pub tokens_in: u64,
    pub tokens_out: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostTotals {
    pub chat_usd: f64,
    pub fleet_usd: f64,
    pub subagents_usd: f64,
    pub orchestration_usd: f64,
    pub total_usd: f64,
}

/// Consommation agrégée d'un appel d'orchestration LLM (planificateur,
/// vérificateur, replan, revue de merge).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationTotals {
    pub total_usd: f64,
    pub planner_usd: f64,
    pub verifier_usd: f64,
    pub replan_usd: f64,
    pub other_usd: f64,
    pub prompt_tokens: u64,
    pub eval_tokens: u64,
    pub calls: u64,
}

/// Consommation agrégée des exécutions de sous-agents d'une mission.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SubagentUsage {
    pub total_usd: f64,
    pub prompt_tokens: u64,
    pub eval_tokens: u64,
    pub runs: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderBudgetStatus {
    pub provider_id: String,
    pub provider_name: String,
    pub spent_usd: f64,
    pub budget_usd: Option<f64>,
    pub ratio: f64,
    /// `ok`, `warning` (> 80 %) ou `exceeded` (>= 100 %).
    pub level: String,
}

/// Fiabilité observée d'un agent sur une fenêtre glissante (30 jours).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentReliability {
    pub agent_id: String,
    pub runs: u64,
    pub success_rate: f64,
    pub avg_duration_ms: u64,
    pub cost_usd: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostReport {
    pub generated_at: i64,
    pub window_days: u32,
    pub window_start_ms: i64,
    pub total_30d_usd: f64,
    pub totals: CostTotals,
    pub by_day: Vec<CostDayPoint>,
    pub by_provider: Vec<CostBreakdownRow>,
    pub month_total_usd: f64,
    pub month_by_provider: Vec<ProviderBudgetStatus>,
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month as u32, day as u32)
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = year - if month <= 2 { 1 } else { 0 };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let mp = if month > 2 {
        month as i64 - 3
    } else {
        month as i64 + 9
    };
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Date UTC `YYYY-MM-DD` à partir d'un horodatage en millisecondes.
pub fn utc_date_string(timestamp_ms: i64) -> String {
    let days = timestamp_ms.div_euclid(DAY_MS);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

fn utc_month_start_ms(now_ms: i64) -> i64 {
    let (year, month, _) = civil_from_days(now_ms.div_euclid(DAY_MS));
    days_from_civil(year, month, 1) * DAY_MS
}

struct RawCostRow {
    day: String,
    provider_id: String,
    provider_name: Option<String>,
    model: String,
    cost_usd: f64,
    tokens_in: u64,
    tokens_out: u64,
}

fn provider_names(connection: &Connection) -> Result<HashMap<String, String>, MemoryError> {
    let mut statement = connection.prepare("SELECT id, name FROM providers")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut names = HashMap::new();
    for row in rows {
        let (id, name) = row?;
        names.insert(id, name);
    }
    Ok(names)
}

fn chat_rows(connection: &Connection, since_ms: i64) -> Result<Vec<RawCostRow>, MemoryError> {
    let mut statement = connection.prepare(
        "SELECT strftime('%Y-%m-%d', created_at / 1000, 'unixepoch') AS day,
                COALESCE(NULLIF(provider_id, ''), 'local') AS provider_id,
                COALESCE(NULLIF(model, ''), '—') AS model,
                COALESCE(SUM(cost_usd), 0.0) AS usd,
                COALESCE(SUM(tokens_in), 0) AS tokens_in,
                COALESCE(SUM(tokens_out), 0) AS tokens_out
         FROM messages
         WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
         GROUP BY day, provider_id, model",
    )?;
    let rows = statement.query_map([since_ms], |row| {
        Ok(RawCostRow {
            day: row.get(0)?,
            provider_id: row.get(1)?,
            provider_name: None,
            model: row.get(2)?,
            cost_usd: row.get(3)?,
            tokens_in: row.get::<_, i64>(4)?.max(0) as u64,
            tokens_out: row.get::<_, i64>(5)?.max(0) as u64,
        })
    })?;
    let mut output = Vec::new();
    for row in rows {
        output.push(row?);
    }
    Ok(output)
}

fn fleet_rows(connection: &Connection, since_ms: i64) -> Result<Vec<RawCostRow>, MemoryError> {
    let mut statement = connection.prepare(
        "SELECT strftime('%Y-%m-%d', created_at / 1000, 'unixepoch') AS day,
                COALESCE(NULLIF(provider_id, ''), NULLIF(provider_name, ''), 'fleet') AS provider_id,
                COALESCE(NULLIF(provider_name, ''), '') AS provider_name,
                COALESCE(NULLIF(model, ''), '—') AS model,
                COALESCE(SUM(cost_usd), 0.0) AS usd
         FROM agent_runs
         WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
         GROUP BY day, provider_id, model",
    )?;
    let rows = statement.query_map([since_ms], |row| {
        let provider_name: String = row.get(2)?;
        Ok(RawCostRow {
            day: row.get(0)?,
            provider_id: row.get(1)?,
            provider_name: (!provider_name.trim().is_empty()).then_some(provider_name),
            model: row.get(3)?,
            cost_usd: row.get(4)?,
            tokens_in: 0,
            tokens_out: 0,
        })
    })?;
    let mut output = Vec::new();
    for row in rows {
        output.push(row?);
    }
    Ok(output)
}

fn subagent_rows(connection: &Connection, since_ms: i64) -> Result<Vec<RawCostRow>, MemoryError> {
    let mut statement = connection.prepare(
        "SELECT strftime('%Y-%m-%d', created_at / 1000, 'unixepoch') AS day,
                COALESCE(NULLIF(provider_id, ''), 'local') AS provider_id,
                COALESCE(NULLIF(model, ''), '—') AS model,
                COALESCE(SUM(cost_usd), 0.0) AS usd,
                COALESCE(SUM(tokens_in), 0) AS tokens_in,
                COALESCE(SUM(tokens_out), 0) AS tokens_out
         FROM subagent_runs
         WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
         GROUP BY day, provider_id, model",
    )?;
    let rows = statement.query_map([since_ms], |row| {
        Ok(RawCostRow {
            day: row.get(0)?,
            provider_id: row.get(1)?,
            provider_name: None,
            model: row.get(2)?,
            cost_usd: row.get(3)?,
            tokens_in: row.get::<_, i64>(4)?.max(0) as u64,
            tokens_out: row.get::<_, i64>(5)?.max(0) as u64,
        })
    })?;
    let mut output = Vec::new();
    for row in rows {
        output.push(row?);
    }
    Ok(output)
}

fn orchestration_rows(
    connection: &Connection,
    since_ms: i64,
) -> Result<Vec<RawCostRow>, MemoryError> {
    let mut statement = connection.prepare(
        "SELECT strftime('%Y-%m-%d', created_at / 1000, 'unixepoch') AS day,
                COALESCE(NULLIF(provider_id, ''), 'local') AS provider_id,
                COALESCE(NULLIF(model, ''), '—') AS model,
                COALESCE(SUM(cost_usd), 0.0) AS usd,
                COALESCE(SUM(prompt_tokens), 0) AS tokens_in,
                COALESCE(SUM(eval_tokens), 0) AS tokens_out
         FROM orchestration_calls
         WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
         GROUP BY day, provider_id, model",
    )?;
    let rows = statement.query_map([since_ms], |row| {
        Ok(RawCostRow {
            day: row.get(0)?,
            provider_id: row.get(1)?,
            provider_name: None,
            model: row.get(2)?,
            cost_usd: row.get(3)?,
            tokens_in: row.get::<_, i64>(4)?.max(0) as u64,
            tokens_out: row.get::<_, i64>(5)?.max(0) as u64,
        })
    })?;
    let mut output = Vec::new();
    for row in rows {
        output.push(row?);
    }
    Ok(output)
}

fn month_spend_by_provider(
    connection: &Connection,
    since_ms: i64,
) -> Result<HashMap<String, f64>, MemoryError> {
    let mut statement = connection.prepare(
        "SELECT provider_id, COALESCE(SUM(cost), 0.0) FROM (
            SELECT COALESCE(NULLIF(provider_id, ''), 'local') AS provider_id, cost_usd AS cost
            FROM messages WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
            UNION ALL
            SELECT COALESCE(NULLIF(provider_id, ''), NULLIF(provider_name, ''), 'fleet') AS provider_id,
                   cost_usd AS cost
            FROM agent_runs WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
            UNION ALL
            SELECT COALESCE(NULLIF(provider_id, ''), 'local') AS provider_id, cost_usd AS cost
            FROM subagent_runs WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
            UNION ALL
            SELECT COALESCE(NULLIF(provider_id, ''), 'local') AS provider_id, cost_usd AS cost
            FROM orchestration_calls WHERE created_at >= ?1 AND cost_usd IS NOT NULL AND cost_usd > 0
         ) GROUP BY provider_id",
    )?;
    let rows = statement.query_map([since_ms], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
    })?;
    let mut spend = HashMap::new();
    for row in rows {
        let (provider_id, amount) = row?;
        *spend.entry(provider_id).or_insert(0.0) += amount;
    }
    Ok(spend)
}

fn budget_setting(connection: &Connection, provider_id: &str) -> Result<Option<f64>, MemoryError> {
    let key = format!("providers.{provider_id}.budgetMonthly");
    let value: Option<String> = connection
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .ok();
    Ok(value
        .and_then(|raw| raw.trim().replace(',', ".").parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value > 0.0))
}

fn budget_level(spent: f64, budget: Option<f64>) -> (f64, String) {
    match budget {
        Some(budget) if budget > 0.0 => {
            let ratio = spent / budget;
            let level = if ratio >= 1.0 {
                "exceeded"
            } else if ratio >= 0.8 {
                "warning"
            } else {
                "ok"
            };
            (ratio, level.to_string())
        }
        _ => (0.0, "ok".to_string()),
    }
}

/// Début (UTC, minuit) de la fenêtre glissante de `window_days` jours.
pub fn window_start_ms(now_ms: i64, window_days: u32) -> i64 {
    let window_days = window_days.clamp(1, 365) as i64;
    let today = now_ms.div_euclid(DAY_MS);
    (today - (window_days - 1)) * DAY_MS
}

/// Agrégats de fiabilité par agent sur `agent_runs` (succès, durée moyenne
/// des runs réussis, coût cumulé).
pub(crate) fn build_agent_reliability(
    connection: &Connection,
    now_ms: i64,
    window_days: u32,
) -> Result<Vec<AgentReliability>, MemoryError> {
    let since_ms = window_start_ms(now_ms, window_days);
    let mut statement = connection.prepare(
        "SELECT agent,
                COUNT(*) AS runs,
                SUM(CASE WHEN status = 'done' THEN 1 ELSE 0 END) AS successes,
                COALESCE(AVG(CASE WHEN status = 'done'
                    THEN CASE WHEN updated_at > created_at THEN updated_at - created_at ELSE 0 END
                    ELSE NULL END), 0.0) AS avg_duration,
                COALESCE(SUM(cost_usd), 0.0) AS cost
         FROM agent_runs
         WHERE created_at >= ?1
         GROUP BY agent
         ORDER BY agent",
    )?;
    let rows = statement.query_map([since_ms], |row| {
        let runs = row.get::<_, i64>(1)?.max(0) as u64;
        let successes = row.get::<_, i64>(2)?.max(0) as u64;
        let avg_duration = row.get::<_, f64>(3)?;
        let cost = row.get::<_, f64>(4)?;
        Ok(AgentReliability {
            agent_id: row.get(0)?,
            runs,
            success_rate: if runs == 0 {
                0.0
            } else {
                successes as f64 / runs as f64
            },
            avg_duration_ms: avg_duration.max(0.0).round() as u64,
            cost_usd: cost,
        })
    })?;
    let mut entries = Vec::new();
    for row in rows {
        entries.push(row?);
    }
    Ok(entries)
}

/// Construit le rapport de coûts depuis une connexion SQLite (agrégats SQL).
pub(crate) fn build_cost_report(
    connection: &Connection,
    now_ms: i64,
    window_days: u32,
) -> Result<CostReport, MemoryError> {
    let window_days = window_days.clamp(1, 365);
    let today = now_ms.div_euclid(DAY_MS);
    let start_day = today - (window_days as i64 - 1);
    let window_start_ms = start_day * DAY_MS;
    let month_start_ms = utc_month_start_ms(now_ms);
    let names = provider_names(connection)?;

    let mut days: Vec<CostDayPoint> = (0..window_days)
        .map(|offset| CostDayPoint {
            date: utc_date_string((start_day + offset as i64) * DAY_MS),
            chat_usd: 0.0,
            fleet_usd: 0.0,
            subagents_usd: 0.0,
            orchestration_usd: 0.0,
            total_usd: 0.0,
        })
        .collect();
    let day_index: HashMap<String, usize> = days
        .iter()
        .enumerate()
        .map(|(index, day)| (day.date.clone(), index))
        .collect();

    let mut breakdown: HashMap<(String, String), CostBreakdownRow> = HashMap::new();
    let mut totals = CostTotals {
        chat_usd: 0.0,
        fleet_usd: 0.0,
        subagents_usd: 0.0,
        orchestration_usd: 0.0,
        total_usd: 0.0,
    };

    let apply = |rows: Vec<RawCostRow>,
                 kind: &str,
                 days: &mut Vec<CostDayPoint>,
                 breakdown: &mut HashMap<(String, String), CostBreakdownRow>,
                 totals: &mut CostTotals|
     -> Result<(), MemoryError> {
        for row in rows {
            if let Some(index) = day_index.get(&row.day) {
                let point = &mut days[*index];
                match kind {
                    "chat" => point.chat_usd += row.cost_usd,
                    "fleet" => point.fleet_usd += row.cost_usd,
                    "subagents" => point.subagents_usd += row.cost_usd,
                    _ => point.orchestration_usd += row.cost_usd,
                }
                point.total_usd = point.chat_usd
                    + point.fleet_usd
                    + point.subagents_usd
                    + point.orchestration_usd;
            }
            match kind {
                "chat" => totals.chat_usd += row.cost_usd,
                "fleet" => totals.fleet_usd += row.cost_usd,
                "subagents" => totals.subagents_usd += row.cost_usd,
                _ => totals.orchestration_usd += row.cost_usd,
            }
            let provider_name = names
                .get(&row.provider_id)
                .cloned()
                .or(row.provider_name)
                .unwrap_or_else(|| row.provider_id.clone());
            let entry = breakdown
                .entry((row.provider_id.clone(), row.model.clone()))
                .or_insert_with(|| CostBreakdownRow {
                    provider_id: row.provider_id.clone(),
                    provider_name,
                    model: row.model.clone(),
                    chat_usd: 0.0,
                    fleet_usd: 0.0,
                    subagents_usd: 0.0,
                    orchestration_usd: 0.0,
                    total_usd: 0.0,
                    tokens_in: 0,
                    tokens_out: 0,
                });
            match kind {
                "chat" => entry.chat_usd += row.cost_usd,
                "fleet" => entry.fleet_usd += row.cost_usd,
                "subagents" => entry.subagents_usd += row.cost_usd,
                _ => entry.orchestration_usd += row.cost_usd,
            }
            entry.total_usd =
                entry.chat_usd + entry.fleet_usd + entry.subagents_usd + entry.orchestration_usd;
            entry.tokens_in += row.tokens_in;
            entry.tokens_out += row.tokens_out;
        }
        Ok(())
    };

    apply(
        chat_rows(connection, window_start_ms)?,
        "chat",
        &mut days,
        &mut breakdown,
        &mut totals,
    )?;
    apply(
        fleet_rows(connection, window_start_ms)?,
        "fleet",
        &mut days,
        &mut breakdown,
        &mut totals,
    )?;
    apply(
        subagent_rows(connection, window_start_ms)?,
        "subagents",
        &mut days,
        &mut breakdown,
        &mut totals,
    )?;
    apply(
        orchestration_rows(connection, window_start_ms)?,
        "orchestration",
        &mut days,
        &mut breakdown,
        &mut totals,
    )?;
    totals.total_usd =
        totals.chat_usd + totals.fleet_usd + totals.subagents_usd + totals.orchestration_usd;
    let mut by_provider: Vec<CostBreakdownRow> = breakdown.into_values().collect();
    by_provider.sort_by(|left, right| {
        right
            .total_usd
            .partial_cmp(&left.total_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.provider_id.cmp(&right.provider_id))
            .then_with(|| left.model.cmp(&right.model))
    });

    let month_spend = month_spend_by_provider(connection, month_start_ms)?;
    let month_total_usd: f64 = month_spend.values().sum();
    let mut month_ids: Vec<String> = names.keys().cloned().collect();
    for provider_id in month_spend.keys() {
        if !month_ids.contains(provider_id) {
            month_ids.push(provider_id.clone());
        }
    }
    month_ids.sort();
    let mut month_by_provider = Vec::new();
    for provider_id in month_ids {
        let spent = *month_spend.get(&provider_id).unwrap_or(&0.0);
        let budget = budget_setting(connection, &provider_id)?;
        if budget.is_none() && spent <= 0.0 {
            continue;
        }
        let (ratio, level) = budget_level(spent, budget);
        let provider_name = names
            .get(&provider_id)
            .cloned()
            .unwrap_or_else(|| provider_id.clone());
        month_by_provider.push(ProviderBudgetStatus {
            provider_id,
            provider_name,
            spent_usd: spent,
            budget_usd: budget,
            ratio,
            level,
        });
    }
    month_by_provider.sort_by(|left, right| {
        let rank = |level: &str| match level {
            "exceeded" => 0,
            "warning" => 1,
            _ => 2,
        };
        rank(&left.level)
            .cmp(&rank(&right.level))
            .then_with(|| {
                right
                    .ratio
                    .partial_cmp(&left.ratio)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| left.provider_name.cmp(&right.provider_name))
    });

    Ok(CostReport {
        generated_at: now_ms,
        window_days,
        window_start_ms,
        total_30d_usd: totals.total_usd,
        totals,
        by_day: days,
        by_provider,
        month_total_usd,
        month_by_provider,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Db, NewMessage, SubagentRun};
    use rusqlite::params;

    fn timestamp(year: i64, month: u32, day: u32, hour: i64, minute: i64) -> i64 {
        days_from_civil(year, month, day) * DAY_MS + hour * 3_600_000 + minute * 60_000
    }

    #[test]
    fn date_helpers_roundtrip_day_boundaries() {
        let ts = timestamp(2026, 6, 15, 12, 0);
        assert_eq!(utc_date_string(ts), "2026-06-15");
        assert_eq!(utc_date_string(ts - 12 * 3_600_000), "2026-06-15");
        assert_eq!(utc_date_string(ts - 12 * 3_600_000 - 1), "2026-06-14");
        let month_start = utc_month_start_ms(ts);
        assert_eq!(utc_date_string(month_start), "2026-06-01");
        assert_eq!(month_start, timestamp(2026, 6, 1, 0, 0));
    }

    #[test]
    fn aggregates_day_providers_kinds_and_budgets() {
        let db = Db::open_in_memory().expect("db");
        db.save_provider(
            Some("prov-a"),
            "Provider A",
            "openai",
            "https://a.local/v1",
            true,
        )
        .expect("provider a");
        db.save_provider(
            Some("prov-b"),
            "Provider B",
            "openai",
            "https://b.local/v1",
            true,
        )
        .expect("provider b");
        db.set_setting("providers.prov-a.budgetMonthly", "0.5")
            .expect("budget a");
        db.set_setting("providers.prov-b.budgetMonthly", "0.2")
            .expect("budget b");

        let session = db.create_session("coûts", None, "glm").expect("session");
        let user = db
            .append_message(NewMessage {
                session_id: &session.id,
                role: "user",
                content: "q",
                reasoning: None,
                model: Some("model-a"),
            })
            .expect("user");
        let now = timestamp(2026, 6, 15, 12, 0);
        let today_start = timestamp(2026, 6, 15, 0, 0);
        let window_start = today_start - 29 * DAY_MS;

        let seed_message = |provider: &str, model: &str, cost: f64, at: i64, tokens: (u32, u32)| {
            let message = db
                .append_message(NewMessage {
                    session_id: &session.id,
                    role: "assistant",
                    content: "r",
                    reasoning: None,
                    model: Some(model),
                })
                .expect("message");
            db.set_message_usage(
                &message.id,
                Some(provider),
                Some(cost),
                Some(tokens.0),
                Some(tokens.1),
            )
            .expect("usage");
            let connection = db.lock().expect("lock");
            connection
                .execute(
                    "UPDATE messages SET created_at = ?2 WHERE id = ?1",
                    params![message.id, at],
                )
                .expect("date");
        };
        let _ = user;
        // Aujourd'hui, provider A / model-a : 0.10.
        seed_message(
            "prov-a",
            "model-a",
            0.10,
            today_start + 3_600_000,
            (100, 20),
        );
        // Bord de fenêtre : exactement à window_start inclus, 0.05.
        seed_message("prov-a", "model-a", 0.05, window_start, (50, 10));
        // Juste avant window_start exclu du 30 j (mais hors mois de juin).
        seed_message("prov-a", "model-b", 0.40, window_start - 1, (1, 1));
        // Veille d'aujourd'hui : 0.20 provider B / model-b.
        seed_message("prov-b", "model-b", 0.20, today_start - 1, (200, 40));

        // Flotte : provider A model-a 0.20 aujourd'hui.
        let fleet = db
            .create_agent_run("/tmp/repo", "codex", "mission", "", "", "direct")
            .expect("run");
        db.set_agent_run_endpoint(
            &fleet.id,
            Some("prov-a"),
            Some("Provider A"),
            Some("model-a"),
        )
        .expect("endpoint");
        db.finish_agent_run(&fleet.id, "done", Some(0), "ok", "", 0, 0, 0, 0.20)
            .expect("finish");
        db.lock()
            .expect("lock")
            .execute(
                "UPDATE agent_runs SET created_at = ?2 WHERE id = ?1",
                params![fleet.id, today_start + 7_200_000],
            )
            .expect("date flotte");

        // Sous-agent : provider B model-b 0.30 le 14 juin.
        let sub = SubagentRun {
            id: "sub-cost".into(),
            parent_session_id: session.id.clone(),
            task: "mission".into(),
            worktree: "/tmp/wt".into(),
            branch: "b".into(),
            template_id: None,
            template_name: None,
            template_icon: None,
            profile_id: None,
            profile_name: None,
            status: "done".into(),
            output: String::new(),
            reasoning: String::new(),
            logs: "[]".into(),
            report: String::new(),
            diff: String::new(),
            files_changed: 0,
            insertions: 0,
            deletions: 0,
            budget_used: 1,
            budget_total: 2,
            budget_exhausted: false,
            tokens_in: 300,
            tokens_out: 60,
            cost_usd: 0.30,
            provider_id: Some("prov-b".into()),
            model: Some("model-b".into()),
            error: None,
            created_at: timestamp(2026, 6, 14, 10, 0),
            updated_at: timestamp(2026, 6, 14, 10, 0),
            started_at: None,
            finished_at: None,
        };
        db.save_subagent_run(&sub).expect("sous-agent");

        let report = db.cost_report(now, 30).expect("rapport");
        assert_eq!(report.window_days, 30);
        assert_eq!(report.by_day.len(), 30);
        assert_eq!(report.by_day[0].date, "2026-05-17");
        assert_eq!(report.by_day[29].date, "2026-06-15");
        // Total 30 j : 0.10 + 0.05 + 0.20 (chat) + 0.20 (flotte) + 0.30 (sous-agent).
        assert!((report.total_30d_usd - 0.85).abs() < 1e-9);
        assert!((report.totals.chat_usd - 0.35).abs() < 1e-9);
        assert!((report.totals.fleet_usd - 0.20).abs() < 1e-9);
        assert!((report.totals.subagents_usd - 0.30).abs() < 1e-9);

        // Frontière de jour : la veille (14 juin) porte 0.20 chat + 0.30 sous-agent.
        let yesterday = report
            .by_day
            .iter()
            .find(|day| day.date == "2026-06-14")
            .expect("14 juin");
        assert!((yesterday.chat_usd - 0.20).abs() < 1e-9);
        assert!((yesterday.subagents_usd - 0.30).abs() < 1e-9);
        assert!((yesterday.total_usd - 0.50).abs() < 1e-9);
        let today = report.by_day.last().expect("aujourd'hui");
        assert!((today.chat_usd - 0.10).abs() < 1e-9);
        assert!((today.fleet_usd - 0.20).abs() < 1e-9);
        assert!((today.total_usd - 0.30).abs() < 1e-9);

        // Tableau par provider/modèle (provider A model-a cumule chat + flotte).
        let row_a = report
            .by_provider
            .iter()
            .find(|row| row.provider_id == "prov-a" && row.model == "model-a")
            .expect("ligne A/model-a");
        assert!((row_a.chat_usd - 0.15).abs() < 1e-9);
        assert!((row_a.fleet_usd - 0.20).abs() < 1e-9);
        assert!((row_a.total_usd - 0.35).abs() < 1e-9);
        assert_eq!(row_a.tokens_in, 150);
        assert_eq!(row_a.tokens_out, 30);
        assert_eq!(row_a.provider_name, "Provider A");
        let row_b = report
            .by_provider
            .iter()
            .find(|row| row.provider_id == "prov-b" && row.model == "model-b")
            .expect("ligne B/model-b");
        assert!((row_b.chat_usd - 0.20).abs() < 1e-9);
        assert!((row_b.subagents_usd - 0.30).abs() < 1e-9);
        assert_eq!(row_b.tokens_in, 500);

        // Mois en cours (juin) : tout sauf les données de mai (bord de fenêtre
        // 0.05 et hors fenêtre 0.40) → 0.10 + 0.20 + 0.20 + 0.30 = 0.80.
        assert!((report.month_total_usd - 0.80).abs() < 1e-9);
        let budget_a = report
            .month_by_provider
            .iter()
            .find(|entry| entry.provider_id == "prov-a")
            .expect("budget A");
        assert_eq!(budget_a.budget_usd, Some(0.5));
        assert!((budget_a.spent_usd - 0.30).abs() < 1e-9);
        assert_eq!(budget_a.level, "ok");
        let budget_b = report
            .month_by_provider
            .iter()
            .find(|entry| entry.provider_id == "prov-b")
            .expect("budget B");
        assert_eq!(budget_b.budget_usd, Some(0.2));
        assert!((budget_b.spent_usd - 0.50).abs() < 1e-9);
        assert_eq!(budget_b.level, "exceeded");
        assert!(budget_b.ratio > 2.4);
    }

    #[test]
    fn aggregates_agent_reliability_with_window_and_cost() {
        let db = Db::open_in_memory().expect("db");
        let now = timestamp(2026, 6, 15, 12, 0);
        let old = timestamp(2026, 5, 1, 12, 0);
        let run_a = db
            .create_agent_run("/tmp/repo", "opencode", "m1", "", "", "direct")
            .expect("run a");
        let run_b = db
            .create_agent_run("/tmp/repo", "opencode", "m2", "", "", "direct")
            .expect("run b");
        let run_c = db
            .create_agent_run("/tmp/repo", "opencode", "m3", "", "", "direct")
            .expect("run c");
        let run_old = db
            .create_agent_run("/tmp/repo", "opencode", "m4", "", "", "direct")
            .expect("run old");
        let run_codex = db
            .create_agent_run("/tmp/repo", "codex", "m5", "", "", "direct")
            .expect("run codex");
        {
            let connection = db.lock().expect("lock");
            let seed = |id: &str,
                        status: &str,
                        created: i64,
                        duration: i64,
                        cost: f64|
             -> Result<(), rusqlite::Error> {
                connection.execute(
                    "UPDATE agent_runs
                     SET status = ?2, created_at = ?3, updated_at = ?4, cost_usd = ?5
                     WHERE id = ?1",
                    params![id, status, created, created + duration, cost],
                )?;
                Ok(())
            };
            seed(&run_a.id, "done", now, 1_000, 0.10).expect("seed");
            seed(&run_b.id, "done", now, 3_000, 0.20).expect("seed");
            seed(&run_c.id, "failed", now, 9_000, 0.05).expect("seed");
            seed(&run_old.id, "done", old, 500, 0.99).expect("seed");
            seed(&run_codex.id, "done", now, 2_000, 0.02).expect("seed");
        }
        let entries = db.agent_reliability(now, 30).expect("fiabilité");
        let opencode = entries
            .iter()
            .find(|entry| entry.agent_id == "opencode")
            .expect("opencode");
        assert_eq!(opencode.runs, 3);
        assert!((opencode.success_rate - 2.0 / 3.0).abs() < 1e-9);
        assert_eq!(opencode.avg_duration_ms, 2_000);
        assert!((opencode.cost_usd - 0.35).abs() < 1e-9);
        let codex = entries
            .iter()
            .find(|entry| entry.agent_id == "codex")
            .expect("codex");
        assert_eq!(codex.runs, 1);
        assert!((codex.success_rate - 1.0).abs() < 1e-9);
        assert_eq!(codex.avg_duration_ms, 2_000);
        assert!((codex.cost_usd - 0.02).abs() < 1e-9);
    }

    #[test]
    fn budget_level_warns_at_exactly_80_percent() {
        assert_eq!(budget_level(0.79, Some(1.0)).1, "ok");
        assert_eq!(budget_level(0.80, Some(1.0)).1, "warning");
        assert_eq!(budget_level(0.99, Some(1.0)).1, "warning");
        assert_eq!(budget_level(1.00, Some(1.0)).1, "exceeded");
        assert_eq!(budget_level(5.0, None).1, "ok");
    }
}
