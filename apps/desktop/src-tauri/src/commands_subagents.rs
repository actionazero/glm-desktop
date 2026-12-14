//! Commandes Tauri : sous-agents (liste, annulation, lancement avec profil).

use std::path::Path;

use tauri::{AppHandle, State};

use crate::state::AppState;
use crate::subagents::SubagentView;

fn is_git_repository(path: &Path) -> bool {
    std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[tauri::command]
pub async fn subagents_list(state: State<'_, AppState>) -> Result<Vec<SubagentView>, String> {
    Ok(state.subagents.list().await)
}

#[tauri::command(async)]
pub fn subagent_cancel(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    Ok(state.subagents.cancel(&id))
}

/// Lance un sous-agent sur un worktree isolé, avec un profil optionnel.
///
/// Le worktree est créé depuis le dépôt demandé (aucune écriture dans le
/// dépôt principal), puis le pipeline de sous-agent applique le prompt, le
/// modèle et les outils du profil.
#[tauri::command(async)]
pub fn subagent_start(
    state: State<'_, AppState>,
    app: AppHandle,
    repo: String,
    task: String,
    profile_id: Option<String>,
) -> Result<SubagentView, String> {
    let repo = repo.trim();
    if repo.is_empty() {
        return Err("Dépôt ou worktree requis.".into());
    }
    if task.trim().is_empty() {
        return Err("La mission du sous-agent est vide.".into());
    }
    if task.chars().count() > 8_000 {
        return Err("Mission limitée à 8000 caractères.".into());
    }
    let repo_path = Path::new(repo);
    if !repo_path.is_dir() {
        return Err(format!("Dépôt introuvable : {repo}"));
    }
    if !is_git_repository(repo_path) {
        return Err(
            "Un dépôt Git est requis : le sous-agent travaille dans un worktree isolé.".into(),
        );
    }
    let run_id = format!(
        "subagent-{}",
        uuid::Uuid::new_v4().to_string().replace('-', "")
    );
    let worktree = glm_agents::prepare_worktree(repo_path, &run_id)
        .map_err(|error| format!("Préparation du worktree impossible : {error}"))?;
    let parent = state
        .active_session
        .lock()
        .ok()
        .and_then(|value| value.clone())
        .unwrap_or_default();
    state.subagents.spawn(
        app,
        state.inner().clone(),
        parent,
        task.to_string(),
        worktree.path.to_string_lossy().into_owned(),
        profile_id,
    )
}
