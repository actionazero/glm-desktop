//! Commandes Tauri : sous-agents (liste, annulation, lancement avec profil).

use std::path::Path;

use tauri::{AppHandle, State};

use glm_memory::{SubagentTemplate, SubagentTemplateInput};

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

/// Reprend un sous-agent interrompu avec la même mission et le journal précédent.
#[tauri::command]
pub async fn subagent_resume(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<SubagentView, String> {
    let view = state
        .subagents
        .get(&id)
        .await
        .ok_or_else(|| "Sous-agent introuvable.".to_string())?;
    if view.status != "interrupted" && view.status != "failed" && view.status != "stopped" {
        return Err("Ce sous-agent n'est pas interrompu.".into());
    }
    if !Path::new(&view.worktree).is_dir() {
        return Err(format!(
            "Le worktree de reprise est introuvable : {}",
            view.worktree
        ));
    }
    let task = crate::subagents::resume_task_text(&view);
    state.subagents.spawn(
        app,
        state.inner().clone(),
        view.parent_session.clone(),
        task,
        view.worktree.clone(),
        view.template_id.clone(),
        view.profile_id.clone(),
    )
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
    template_id: Option<String>,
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
        template_id,
        profile_id,
    )
}

#[tauri::command(async)]
pub fn subagent_templates_list(
    state: State<'_, AppState>,
) -> Result<Vec<SubagentTemplate>, String> {
    state
        .db
        .list_subagent_templates()
        .map_err(|error| error.to_string())
}

fn validate_template_tools(state: &AppState, requested: &[String]) -> Result<(), String> {
    let known: Vec<String> = crate::tools::cached_definitions(state)
        .iter()
        .map(|spec| spec.definition.name.clone())
        .collect();
    for tool in requested {
        let tool = tool.trim();
        if tool.is_empty() || tool == glm_core::NONE_ALLOWLIST {
            continue;
        }
        if !known.iter().any(|name| name == tool) {
            return Err(format!("Outil inconnu : « {tool} »."));
        }
    }
    Ok(())
}

#[tauri::command(async)]
pub fn subagent_template_save(
    state: State<'_, AppState>,
    template: SubagentTemplateInput,
) -> Result<SubagentTemplate, String> {
    validate_template_tools(&state, &template.tools)?;
    let mut template = template;
    template.default_model = template
        .default_model
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    state
        .db
        .save_subagent_template(&template)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn subagent_template_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state
        .db
        .delete_subagent_template(&id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn subagent_templates_restore(state: State<'_, AppState>) -> Result<usize, String> {
    state
        .db
        .restore_builtin_subagent_templates()
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn subagent_max_parallel_get(state: State<'_, AppState>) -> Result<u32, String> {
    Ok(crate::subagents::max_parallel(&state.db) as u32)
}

#[tauri::command(async)]
pub fn subagent_max_parallel_set(state: State<'_, AppState>, value: u32) -> Result<u32, String> {
    crate::subagents::set_max_parallel(&state.db, value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_memory::Db;

    #[test]
    fn template_rejects_unknown_tools_and_accepts_registry_tools() {
        let state = AppState::new(Db::open_in_memory().expect("base"));
        assert!(validate_template_tools(&state, &["read_file".into()]).is_ok());
        assert!(validate_template_tools(&state, &["__none__".into()]).is_ok());
        assert!(validate_template_tools(&state, &["rm_rf".into()]).is_err());
    }
}
