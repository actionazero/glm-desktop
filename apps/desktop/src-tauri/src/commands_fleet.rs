//! Commandes Tauri : flotte d'agents et worktrees.

use std::path::Path;

use glm_agents::{detect_all, AgentInfo, MergeInput, MergeProposal, MergeResult};
use glm_memory::AgentRun;
use tauri::{AppHandle, State};

use crate::fleet;
use crate::state::AppState;

#[tauri::command]
pub fn detect_agents() -> Vec<AgentInfo> {
    detect_all()
}

/// Vrai si `path` est (ou est à l'intérieur d')un dépôt git.
#[tauri::command]
pub fn is_git_repo(path: String) -> bool {
    let candidate = Path::new(&path);
    if !candidate.is_dir() {
        return false;
    }
    std::process::Command::new("git")
        .arg("-C")
        .arg(candidate)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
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

fn merge_inputs(state: &AppState, run_ids: &[String]) -> Result<(String, Vec<MergeInput>), String> {
    if run_ids.is_empty() {
        return Err("Sélectionnez au moins une exécution terminée.".into());
    }
    let mut repo: Option<String> = None;
    let mut inputs = Vec::new();
    for run_id in run_ids {
        let run = state
            .db
            .get_agent_run(run_id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("Exécution introuvable : {run_id}"))?;
        if run.status != "done" {
            return Err(format!(
                "L'exécution {} n'est pas terminée avec succès.",
                run.agent
            ));
        }
        if run.mode == "direct" {
            return Err("Le merge n'est pas disponible en mode direct (dossier non-git).".into());
        }
        if run.worktree.is_empty() || !Path::new(&run.worktree).is_dir() {
            return Err(format!("Le worktree de {} est introuvable.", run.agent));
        }
        match &repo {
            Some(existing) if existing != &run.repo => {
                return Err("Toutes les exécutions doivent viser le même dépôt.".into())
            }
            Some(_) => {}
            None => repo = Some(run.repo.clone()),
        }
        inputs.push(MergeInput {
            run_id: run.id.clone(),
            task: run.task.clone(),
            worktree: Path::new(&run.worktree).to_path_buf(),
        });
    }
    Ok((repo.unwrap_or_default(), inputs))
}

fn test_command(state: &AppState) -> Option<String> {
    state
        .db
        .get_setting("fleet.testCommand")
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
}

#[tauri::command]
pub async fn propose_fleet_merge(
    state: State<'_, AppState>,
    run_ids: Vec<String>,
) -> Result<MergeProposal, String> {
    let (repo, inputs) = merge_inputs(&state, &run_ids)?;
    let command = test_command(&state);
    let repo_path = repo.clone();
    let proposal = tauri::async_runtime::spawn_blocking(move || {
        glm_agents::propose_merge(Path::new(&repo_path), &inputs, command.as_deref())
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())?;
    if let Ok(mut merges) = state.merges.lock() {
        merges.insert(proposal.branch.clone(), proposal.clone());
    }
    Ok(proposal)
}

#[tauri::command]
pub async fn apply_fleet_merge(
    state: State<'_, AppState>,
    branch: String,
    run_ids: Vec<String>,
) -> Result<MergeResult, String> {
    let proposal = state
        .merges
        .lock()
        .ok()
        .and_then(|merges| merges.get(&branch).cloned())
        .ok_or_else(|| "Proposition de merge introuvable : relancez l'analyse.".to_string())?;
    let (repo, inputs) = merge_inputs(&state, &run_ids)?;
    let command = test_command(&state);
    let repo_path = repo.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        glm_agents::apply_merge(
            Path::new(&repo_path),
            &proposal,
            &inputs,
            command.as_deref(),
        )
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())?;
    if let Ok(mut merges) = state.merges.lock() {
        merges.remove(&branch);
    }
    Ok(result)
}

#[tauri::command]
pub fn cleanup_fleet_merge(repo: String, worktree: String) -> Result<(), String> {
    glm_agents::cleanup_merge_worktree(Path::new(&repo), Path::new(&worktree));
    Ok(())
}
