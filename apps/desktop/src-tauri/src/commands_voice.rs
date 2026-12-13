//! Commandes Tauri : voix locale (dictée et synthèse).

use tauri::State;

use crate::state::AppState;
use crate::voice::{self, VoiceStatus};

#[tauri::command]
pub fn voice_status(state: State<'_, AppState>) -> VoiceStatus {
    voice::status(&voice::VoiceConfig::load(&state.db))
}

#[tauri::command]
pub async fn dictate(state: State<'_, AppState>, seconds: Option<u32>) -> Result<String, String> {
    let config = voice::VoiceConfig::load(&state.db);
    tauri::async_runtime::spawn_blocking(move || voice::dictate(&config, seconds.unwrap_or(8)))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn speak(text: String, state: State<'_, AppState>) -> Result<(), String> {
    let config = voice::VoiceConfig::load(&state.db);
    tauri::async_runtime::spawn_blocking(move || voice::speak(&config, &text))
        .await
        .map_err(|error| error.to_string())?
}
