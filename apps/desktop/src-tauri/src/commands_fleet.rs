//! Commandes Tauri : flotte d'agents et worktrees.

use glm_agents::{detect_all, AgentInfo};
use glm_memory::AgentRun;
use tauri::{AppHandle, State};

use crate::fleet;
use crate::state::AppState;

#[tauri::command]
pub fn detect_agents() -> Vec<AgentInfo> {
    detect_all()
}

#[tauri::command]
pub fn start_fleet(
    app: AppHandle,
    state: State<'_, AppState>,
    repo: String,
    task: String,
    agents: Vec<String>,
) -> Result<Vec<AgentRun>, String> {
    fleet::start_fleet(app, &state, &repo, &task, &agents)
}

#[tauri::command]
pub fn list_agent_runs(state: State<'_, AppState>) -> Result<Vec<AgentRun>, String> {
    state
        .db
        .list_agent_runs()
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_agent_run(
    state: State<'_, AppState>,
    run_id: String,
) -> Result<Option<AgentRun>, String> {
    state
        .db
        .get_agent_run(&run_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn stop_agent_run(state: State<'_, AppState>, run_id: String) -> Result<(), String> {
    if !state.fleet.cancel(&run_id) {
        return Err("Cette exécution n'est pas en cours.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn delete_agent_run(state: State<'_, AppState>, run_id: String) -> Result<(), String> {
    if state.fleet.cancel(&run_id) {
        return Err("Arrêtez l'agent avant de supprimer son exécution.".into());
    }
    let run = state
        .db
        .get_agent_run(&run_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Exécution introuvable.".to_string())?;
    if !run.worktree.is_empty() {
        glm_agents::remove_worktree(
            std::path::Path::new(&run.repo),
            std::path::Path::new(&run.worktree),
            &run.branch,
        );
    }
    state
        .db
        .delete_agent_run(&run_id)
        .map_err(|error| error.to_string())
}
