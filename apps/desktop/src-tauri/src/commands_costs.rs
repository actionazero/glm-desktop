//! Commandes Tauri : rapport de coûts et budgets mensuels.

use std::time::{SystemTime, UNIX_EPOCH};

use glm_memory::{AgentReliability, CostReport, COST_WINDOW_DAYS};
use tauri::State;

use crate::state::AppState;

/// Événement émis après chaque enregistrement de coût (chat, flotte, sous-agent).
pub const EVENT_COST_UPDATE: &str = "cost://update";

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

#[tauri::command(async)]
pub fn cost_report(state: State<'_, AppState>) -> Result<CostReport, String> {
    state
        .db
        .cost_report(now_ms(), COST_WINDOW_DAYS)
        .map_err(|error| error.to_string())
}

/// État du plafond quotidien pour l'interface (réglages, topbar, coûts).
#[tauri::command(async)]
pub fn daily_budget_status(
    state: State<'_, AppState>,
) -> Result<crate::commands::DailyBudgetStatus, String> {
    crate::commands::daily_budget_status(&state.db)
}

#[tauri::command(async)]
pub fn agent_reliability(state: State<'_, AppState>) -> Result<Vec<AgentReliability>, String> {
    state
        .db
        .agent_reliability(now_ms(), COST_WINDOW_DAYS)
        .map_err(|error| error.to_string())
}
