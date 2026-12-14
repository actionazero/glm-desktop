//! Commandes Tauri : automatisations et déclencheurs (M13).

use tauri::{AppHandle, State};

use crate::automations::{self, next_scheduled_run, parse_trigger, TriggerSpec};
use crate::state::AppState;

#[tauri::command(async)]
pub fn automations_list(state: State<'_, AppState>) -> Result<Vec<glm_memory::Automation>, String> {
    state
        .db
        .list_automations()
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn automation_get(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<glm_memory::Automation>, String> {
    state
        .db
        .get_automation(&id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn automation_save(
    state: State<'_, AppState>,
    mut automation: glm_memory::AutomationInput,
) -> Result<glm_memory::Automation, String> {
    let spec = parse_trigger(&automation.trigger_kind, &automation.trigger_config)?;
    if automation
        .profile_id
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        automation.profile_id = None;
    }
    if let TriggerSpec::Connector { connection_id, .. } = &spec {
        let known = state
            .db
            .list_connections()
            .map_err(|error| error.to_string())?
            .iter()
            .any(|connection| &connection.id == connection_id);
        if !known {
            return Err(format!("Connecteur inconnu : « {connection_id} »."));
        }
    }
    let now = glm_memory::now_ms();
    automation.next_run_at = next_scheduled_run(&spec, now)?;
    let existing = match automation.id.as_deref() {
        Some(id) => state
            .db
            .get_automation(id)
            .map_err(|error| error.to_string())?,
        None => None,
    };
    let saved = state
        .db
        .save_automation(&automation)
        .map_err(|error| error.to_string())?;
    let trigger_unchanged = existing
        .as_ref()
        .map(|existing| {
            existing.trigger_kind == saved.trigger_kind
                && existing.trigger_config == saved.trigger_config
        })
        .unwrap_or(false);
    if !trigger_unchanged {
        state
            .db
            .update_automation_cursor(
                &saved.id,
                automations::initial_cursor(&saved.trigger_kind, now).as_deref(),
            )
            .map_err(|error| error.to_string())?;
        state
            .db
            .clear_automation_queue(&saved.id)
            .map_err(|error| error.to_string())?;
    }
    state
        .db
        .get_automation(&saved.id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Automatisation introuvable après enregistrement.".to_string())
}

#[tauri::command(async)]
pub fn automation_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state
        .db
        .delete_automation(&id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn automation_set_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    let automation = state
        .db
        .get_automation(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Automatisation introuvable.".to_string())?;
    state
        .db
        .set_automation_enabled(&id, enabled)
        .map_err(|error| error.to_string())?;
    if !enabled {
        state
            .db
            .clear_automation_queue(&id)
            .map_err(|error| error.to_string())?;
        return Ok(());
    }
    let Ok(spec) = parse_trigger(&automation.trigger_kind, &automation.trigger_config) else {
        return Ok(());
    };
    if matches!(
        spec,
        TriggerSpec::Cron { .. } | TriggerSpec::Interval { .. }
    ) {
        let next = next_scheduled_run(&spec, glm_memory::now_ms())?;
        state
            .db
            .update_automation_schedule(
                &id,
                automation.cursor.as_deref(),
                next,
                automation.last_run_at,
            )
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command(async)]
pub fn automation_runs_list(
    state: State<'_, AppState>,
    automation_id: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<glm_memory::AutomationRun>, String> {
    state
        .db
        .list_automation_runs(automation_id.as_deref(), limit.unwrap_or(100))
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn automation_run_now(
    state: State<'_, AppState>,
    app: AppHandle,
    id: String,
) -> Result<Option<glm_memory::AutomationRun>, String> {
    state
        .automation
        .run_now(&state, &app, &id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn automation_cancel_run(state: State<'_, AppState>, run_id: String) -> Result<bool, String> {
    Ok(state.automation.cancel(&run_id))
}

/// Vérifie une expression cron et renvoie sa prochaine exécution.
#[tauri::command(async)]
pub fn automation_preview_cron(
    expression: String,
    after: Option<i64>,
) -> Result<Option<i64>, String> {
    crate::cron::next_run_ms(&expression, after.unwrap_or_else(glm_memory::now_ms))
}
