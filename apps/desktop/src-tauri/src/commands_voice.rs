//! Commandes Tauri : voix locale (dictée et synthèse).

use crate::voice::{self, VoiceStatus};

#[tauri::command]
pub fn voice_status() -> VoiceStatus {
    voice::status()
}

#[tauri::command]
pub async fn dictate(seconds: Option<u32>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || voice::dictate(seconds.unwrap_or(8)))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn speak(text: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || voice::speak(&text))
        .await
        .map_err(|error| error.to_string())?
}
