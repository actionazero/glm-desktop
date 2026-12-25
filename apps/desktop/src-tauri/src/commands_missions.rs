//! Commandes Tauri : lecture des missions internes pour la vue Missions.

use tauri::State;

use crate::mission_runtime::{MissionDetail, MissionSummary};
use crate::state::AppState;

#[tauri::command(async)]
pub fn missions_list(state: State<'_, AppState>) -> Result<Vec<MissionSummary>, String> {
    Ok(state
        .missions
        .list()
        .iter()
        .map(|mission| mission.summary(&state.db))
        .collect())
}

#[tauri::command(async)]
pub fn mission_detail(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<MissionDetail>, String> {
    Ok(state
        .missions
        .get(&id)
        .map(|mission| mission.detail(&state.db)))
}

#[tauri::command(async)]
pub fn mission_cancel(state: State<'_, AppState>, id: String) -> Result<MissionDetail, String> {
    let mission = state.missions.cancel(&state, &id)?;
    Ok(mission.detail(&state.db))
}

#[tauri::command(async)]
pub fn mission_lessons_list(
    state: State<'_, AppState>,
    repo: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<glm_memory::MissionLesson>, String> {
    state
        .db
        .mission_lessons_for_repo(
            repo.as_deref().unwrap_or(""),
            limit.unwrap_or(50).clamp(1, 100),
        )
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn mission_lesson_update(
    state: State<'_, AppState>,
    id: i64,
    lesson: String,
) -> Result<bool, String> {
    let lesson = lesson.trim();
    let chars = lesson.chars().count();
    if chars == 0 || chars > 500 {
        return Err("La leçon doit contenir entre 1 et 500 caractères.".into());
    }
    state
        .db
        .update_mission_lesson(id, lesson)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn mission_lesson_delete(state: State<'_, AppState>, id: i64) -> Result<bool, String> {
    state
        .db
        .delete_mission_lesson(id)
        .map_err(|error| error.to_string())
}
