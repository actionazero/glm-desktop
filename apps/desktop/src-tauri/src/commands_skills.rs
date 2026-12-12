//! Commandes Tauri : compétences locales et bibliothèque intégrée.

use tauri::State;

use crate::skills::{self, Skill};
use crate::state::AppState;

#[tauri::command]
pub fn list_skills(_state: State<'_, AppState>) -> Result<Vec<Skill>, String> {
    skills::list_skills()
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn create_skill(
    _state: State<'_, AppState>,
    name: String,
    description: String,
    content: String,
    keywords: Option<String>,
    category: Option<String>,
    requires: Option<String>,
) -> Result<Skill, String> {
    skills::create_skill(
        &name,
        &description,
        &content,
        &keywords.unwrap_or_default(),
        category.as_deref().unwrap_or("other"),
        &requires.unwrap_or_default(),
    )
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn update_skill(
    _state: State<'_, AppState>,
    skill_id: String,
    name: String,
    description: String,
    content: String,
    keywords: Option<String>,
    category: Option<String>,
    requires: Option<String>,
) -> Result<Skill, String> {
    skills::update_skill(
        &skill_id,
        &name,
        &description,
        &content,
        &keywords.unwrap_or_default(),
        category.as_deref().unwrap_or("other"),
        &requires.unwrap_or_default(),
    )
}

#[tauri::command]
pub fn duplicate_skill(_state: State<'_, AppState>, skill_id: String) -> Result<Skill, String> {
    skills::duplicate_skill(&skill_id)
}

#[tauri::command]
pub fn restore_builtin_skills(_state: State<'_, AppState>) -> Result<usize, String> {
    skills::restore_builtin_skills()
}

#[tauri::command]
pub fn restore_builtin_skill(
    _state: State<'_, AppState>,
    skill_id: String,
) -> Result<Skill, String> {
    skills::restore_builtin_skill(&skill_id)
}

#[tauri::command]
pub fn delete_skill(_state: State<'_, AppState>, skill_id: String) -> Result<(), String> {
    skills::delete_skill(&skill_id)
}
