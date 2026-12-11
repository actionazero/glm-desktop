//! Commandes Tauri : compétences locales.

use tauri::State;

use crate::skills::{self, Skill};
use crate::state::AppState;

#[tauri::command]
pub fn list_skills(_state: State<'_, AppState>) -> Result<Vec<Skill>, String> {
    skills::list_skills()
}

#[tauri::command]
pub fn create_skill(
    _state: State<'_, AppState>,
    name: String,
    description: String,
    content: String,
) -> Result<Skill, String> {
    skills::create_skill(&name, &description, &content)
}

#[tauri::command]
pub fn delete_skill(_state: State<'_, AppState>, skill_id: String) -> Result<(), String> {
    skills::delete_skill(&skill_id)
}
