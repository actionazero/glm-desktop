//! Commandes Tauri : Studio Git & fichiers (M12).
//!
//! Toutes les commandes sont bornées au dossier de travail. Les lectures
//! (arbre, fichier, recherche, Git) sont directes ; les écritures
//! (`studio_save_file`, `studio_apply_hunk`, stash) exigent
//! `approved: true`, que l'UI n'envoie qu'après confirmation explicite.

use tauri::State;

use crate::state::AppState;
use crate::studio::{
    self, ContentSearchOptions, GitBlameView, GitBranchesView, GitCommitResult, GitDiffView,
    GitLogView, GitStashView, GitStatusView, HunkApplyResult, HunkDirection, HunkRequest,
    StudioContentSearch, StudioFile, StudioList, StudioReplaceResult, StudioSaveResult,
    StudioSearch, Workspace,
};

#[tauri::command(async)]
pub fn studio_list_dir(state: State<'_, AppState>, path: String) -> Result<StudioList, String> {
    Workspace::open(&state)?.list_dir(&path)
}

#[tauri::command(async)]
pub fn studio_search_files(
    state: State<'_, AppState>,
    query: String,
) -> Result<StudioSearch, String> {
    Workspace::open(&state)?.search_files(&query)
}

#[tauri::command(async)]
pub fn studio_search_content(
    state: State<'_, AppState>,
    query: String,
    case_sensitive: Option<bool>,
    regex: Option<bool>,
) -> Result<StudioContentSearch, String> {
    let options = ContentSearchOptions {
        case_sensitive: case_sensitive.unwrap_or(false),
        regex: regex.unwrap_or(false),
    };
    Workspace::open(&state)?.search_content(&query, &options)
}

#[tauri::command(async)]
pub fn studio_replace_content(
    state: State<'_, AppState>,
    query: String,
    replacement: String,
    case_sensitive: Option<bool>,
    regex: Option<bool>,
    paths: Vec<String>,
    approved: bool,
) -> Result<StudioReplaceResult, String> {
    let options = ContentSearchOptions {
        case_sensitive: case_sensitive.unwrap_or(false),
        regex: regex.unwrap_or(false),
    };
    Workspace::open(&state)?.replace_content(&query, &replacement, &options, &paths, approved)
}

#[tauri::command(async)]
pub fn studio_read_file(state: State<'_, AppState>, path: String) -> Result<StudioFile, String> {
    Workspace::open(&state)?.read_file(&path)
}

#[tauri::command(async)]
pub fn studio_save_file(
    state: State<'_, AppState>,
    path: String,
    content: String,
    expected_mtime: i64,
    approved: bool,
) -> Result<StudioSaveResult, String> {
    let workspace = Workspace::open(&state)?;
    workspace.save_text(&state, &path, &content, expected_mtime, approved)
}

/// Charge utile d'application de hunk (camelCase côté TypeScript).
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HunkPayload {
    pub path: String,
    pub old_start: usize,
    pub new_start: usize,
    pub old_lines: Vec<String>,
    pub new_lines: Vec<String>,
    pub direction: String,
    pub approved: bool,
}

#[tauri::command(async)]
pub fn studio_apply_hunk(
    state: State<'_, AppState>,
    request: HunkPayload,
) -> Result<HunkApplyResult, String> {
    let direction = match request.direction.as_str() {
        "apply" => HunkDirection::Apply,
        "revert" => HunkDirection::Revert,
        other => return Err(format!("Direction de hunk inconnue : {other}")),
    };
    let workspace = Workspace::open(&state)?;
    workspace.apply_hunk(
        &state,
        &HunkRequest {
            path: request.path,
            old_start: request.old_start,
            new_start: request.new_start,
            old_lines: request.old_lines,
            new_lines: request.new_lines,
            direction,
            approved: request.approved,
        },
    )
}

#[tauri::command]
pub async fn studio_git_available(state: State<'_, AppState>) -> Result<bool, String> {
    let workspace = Workspace::open(&state)?;
    Ok(studio::is_repo_root(&workspace).await)
}

#[tauri::command]
pub async fn studio_git_status(state: State<'_, AppState>) -> Result<GitStatusView, String> {
    let workspace = Workspace::open(&state)?;
    studio::status_view(&workspace).await
}

#[tauri::command]
pub async fn studio_git_log(state: State<'_, AppState>) -> Result<GitLogView, String> {
    let workspace = Workspace::open(&state)?;
    studio::log_view(&workspace).await
}

#[tauri::command]
pub async fn studio_git_branches(state: State<'_, AppState>) -> Result<GitBranchesView, String> {
    let workspace = Workspace::open(&state)?;
    studio::branches_view(&workspace).await
}

#[tauri::command]
pub async fn studio_git_blame(
    state: State<'_, AppState>,
    path: String,
) -> Result<GitBlameView, String> {
    let workspace = Workspace::open(&state)?;
    studio::blame_view(&workspace, &path).await
}

#[tauri::command]
pub async fn studio_git_stash_list(state: State<'_, AppState>) -> Result<GitStashView, String> {
    let workspace = Workspace::open(&state)?;
    studio::stash_view(&workspace).await
}

#[tauri::command]
pub async fn studio_git_stash_push(
    state: State<'_, AppState>,
    message: Option<String>,
    approved: bool,
) -> Result<String, String> {
    let workspace = Workspace::open(&state)?;
    studio::stash_push(&workspace, message.as_deref(), approved).await
}

#[tauri::command]
pub async fn studio_git_stash_pop(
    state: State<'_, AppState>,
    index: u32,
    approved: bool,
) -> Result<String, String> {
    let workspace = Workspace::open(&state)?;
    studio::stash_pop(&workspace, index, approved).await
}

#[tauri::command]
pub async fn studio_git_diff(
    state: State<'_, AppState>,
    staged: bool,
    path: Option<String>,
) -> Result<GitDiffView, String> {
    let workspace = Workspace::open(&state)?;
    studio::diff_view(&workspace, staged, path.as_deref()).await
}

#[tauri::command]
pub async fn studio_git_stage(
    state: State<'_, AppState>,
    paths: Vec<String>,
    approved: bool,
) -> Result<GitStatusView, String> {
    let workspace = Workspace::open(&state)?;
    studio::stage_paths(&workspace, &paths, true, approved).await
}

#[tauri::command]
pub async fn studio_git_unstage(
    state: State<'_, AppState>,
    paths: Vec<String>,
    approved: bool,
) -> Result<GitStatusView, String> {
    let workspace = Workspace::open(&state)?;
    studio::stage_paths(&workspace, &paths, false, approved).await
}

#[tauri::command]
pub async fn studio_git_commit(
    state: State<'_, AppState>,
    message: String,
    amend: bool,
    approved: bool,
) -> Result<GitCommitResult, String> {
    let workspace = Workspace::open(&state)?;
    studio::commit(&workspace, &message, amend, approved).await
}
