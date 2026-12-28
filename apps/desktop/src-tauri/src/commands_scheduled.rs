//! Missions planifiées : création, liste, annulation, report et exécution
//! différée avec le plan exact (sans nouvelle planification LLM).

use std::time::Duration;

use glm_memory::ScheduledMissionRecord;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::commands_missions::{validate_git_repo, MissionPlanInput};
use crate::fleet_planner::PlanCritique;
use crate::state::AppState;

pub const EVENT_SCHEDULED: &str = "mission://scheduled";
pub const TICK_SECONDS: u64 = 15;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledMissionView {
    pub id: String,
    pub goal: String,
    pub repo: String,
    pub acceptance: String,
    pub verify_command: Option<String>,
    pub budget_usd: Option<f64>,
    pub plan: MissionPlanInput,
    pub critique: Option<PlanCritique>,
    pub run_at: i64,
    pub status: String,
    pub mission_id: Option<String>,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

fn view(record: ScheduledMissionRecord) -> Result<ScheduledMissionView, String> {
    let plan: MissionPlanInput = serde_json::from_str(&record.plan_json)
        .map_err(|error| format!("Plan planifié invalide : {error}"))?;
    let critique = match record.critique_json.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(
            serde_json::from_str::<PlanCritique>(raw)
                .map_err(|error| format!("Critique planifiée invalide : {error}"))?,
        ),
        _ => None,
    };
    Ok(ScheduledMissionView {
        id: record.id,
        goal: record.goal,
        repo: record.repo,
        acceptance: record.acceptance,
        verify_command: record.verify_command,
        budget_usd: record.budget_usd,
        plan,
        critique,
        run_at: record.run_at,
        status: record.status,
        mission_id: record.mission_id,
        error: record.error,
        created_at: record.created_at,
        updated_at: record.updated_at,
    })
}

#[tauri::command(async)]
pub fn mission_schedule_list(
    state: State<'_, AppState>,
) -> Result<Vec<ScheduledMissionView>, String> {
    let records = state
        .db
        .list_scheduled_missions()
        .map_err(|error| error.to_string())?;
    let mut views = Vec::new();
    for record in records {
        match view(record) {
            Ok(item) => views.push(item),
            Err(error) => {
                // Un enregistrement corrompu ne doit pas masquer les autres.
                eprintln!("MISSION_SCHEDULE invalide : {error}");
            }
        }
    }
    Ok(views)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command(async)]
pub fn mission_schedule_create(
    state: State<'_, AppState>,
    goal: String,
    repo: String,
    acceptance: Option<String>,
    verify_command: Option<String>,
    budget_usd: Option<f64>,
    plan: MissionPlanInput,
    critique: Option<PlanCritique>,
    run_at: i64,
) -> Result<ScheduledMissionView, String> {
    let goal = goal.trim();
    let repo = repo.trim();
    if goal.is_empty() {
        return Err("Objectif requis pour planifier une mission.".into());
    }
    if repo.is_empty() {
        return Err("Dépôt requis pour planifier une mission.".into());
    }
    validate_git_repo(repo)?;
    if run_at <= glm_memory::now_ms() {
        return Err("La date planifiée doit être dans le futur.".into());
    }
    let fleet = plan.clone().into_plan();
    let roles = crate::missions::available_roles(&state);
    crate::fleet_planner::validate_plan(&fleet, &roles)?;
    let plan_json = serde_json::to_string(&plan).map_err(|error| error.to_string())?;
    let critique_json = match &critique {
        Some(value) => Some(serde_json::to_string(value).map_err(|error| error.to_string())?),
        None => None,
    };
    let acceptance = acceptance.unwrap_or_default();
    let verify_command = verify_command
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let record = state
        .db
        .create_scheduled_mission(
            goal,
            repo,
            &acceptance,
            verify_command.as_deref(),
            budget_usd,
            &plan_json,
            critique_json.as_deref(),
            run_at,
        )
        .map_err(|error| error.to_string())?;
    view(record)
}

#[tauri::command(async)]
pub fn mission_schedule_cancel(
    state: State<'_, AppState>,
    id: String,
) -> Result<ScheduledMissionView, String> {
    state
        .db
        .cancel_scheduled_mission(&id)
        .map_err(|error| error.to_string())
        .and_then(view)
}

#[tauri::command(async)]
pub fn mission_schedule_reschedule(
    state: State<'_, AppState>,
    id: String,
    run_at: i64,
) -> Result<ScheduledMissionView, String> {
    if run_at <= glm_memory::now_ms() {
        return Err("La nouvelle date doit être dans le futur.".into());
    }
    state
        .db
        .reschedule_scheduled_mission(&id, run_at)
        .map_err(|error| error.to_string())
        .and_then(view)
}

async fn launch_record(
    app: &AppHandle,
    state: &AppState,
    record: &ScheduledMissionRecord,
) -> Result<String, String> {
    let view = view(record.clone())?;
    let plan = view.plan.into_plan();
    let mission = state
        .missions
        .start_with_plan(
            app.clone(),
            state.clone(),
            view.goal,
            view.acceptance,
            view.verify_command,
            view.repo,
            view.budget_usd,
            plan,
            view.critique,
        )
        .await?;
    Ok(mission.id)
}

/// Exécute les missions planifiées arrivées à échéance puis émet la vue mise à jour.
pub async fn run_due_scheduled(app: &AppHandle, state: &AppState) {
    let due = match state.db.due_scheduled_missions(glm_memory::now_ms()) {
        Ok(due) => due,
        Err(error) => {
            eprintln!("MISSION_SCHEDULE lecture impossible : {error}");
            return;
        }
    };
    for record in due {
        let updated = match launch_record(app, state, &record).await {
            Ok(mission_id) => state
                .db
                .mark_scheduled_mission_launched(&record.id, &mission_id),
            Err(error) => state.db.mark_scheduled_mission_failed(&record.id, &error),
        };
        if let Ok(record) = updated {
            if let Ok(view) = view(record) {
                let _ = app.emit(EVENT_SCHEDULED, view);
            }
        }
    }
}

/// Boucle de planification : vérifie les échéances toutes les 15 secondes.
pub fn spawn_scheduler(app: AppHandle, state: AppState) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        loop {
            run_due_scheduled(&app, &state).await;
            tokio::time::sleep(Duration::from_secs(TICK_SECONDS)).await;
        }
    });
}
