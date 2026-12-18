//! Commandes Tauri : voix locale (dictée, synthèse et mode conversation).
//!
//! La dictée ponctuelle (`dictate`) et la lecture simple (`speak`) restent
//! inchangées. Le mode conversation ajoute une écoute continue avec VAD, une
//! transcription automatique et une lecture Piper annulable (barge-in).

use tauri::{AppHandle, State};

use crate::conversation::VoiceSessionStatus;
use crate::state::AppState;
use crate::voice::{self, VoiceStatus};

fn app_handle(state: &State<'_, AppState>) -> Option<AppHandle> {
    state
        .app_handle
        .lock()
        .ok()
        .and_then(|handle| handle.clone())
}

#[tauri::command(async)]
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
pub async fn speak(
    text: String,
    voice_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let mut config = voice::VoiceConfig::load(&state.db);
    if let Some(voice_id) = voice_id
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        config.piper_voice = Some(voice_id);
    }
    tauri::async_runtime::spawn_blocking(move || voice::speak(&config, &text))
        .await
        .map_err(|error| error.to_string())?
}

/// Démarre l'écoute continue (mode conversation).
#[tauri::command(async)]
pub fn voice_conversation_start(state: State<'_, AppState>) -> Result<VoiceSessionStatus, String> {
    let app = app_handle(&state);
    state.voice.start(app)
}

/// Arrête l'écoute et la lecture en cours.
#[tauri::command(async)]
pub fn voice_conversation_stop(state: State<'_, AppState>) -> VoiceSessionStatus {
    let app = app_handle(&state);
    state.voice.stop(app)
}

/// Statut courant (état visible, niveau, file de lecture, dernière transcription).
#[tauri::command(async)]
pub fn voice_conversation_status(state: State<'_, AppState>) -> VoiceSessionStatus {
    state.voice.status()
}

/// Interrompt la lecture en cours (bouton UI ou barge-in manuel).
#[tauri::command(async)]
pub fn voice_interrupt(state: State<'_, AppState>) -> VoiceSessionStatus {
    let app = app_handle(&state);
    state.voice.interrupt(app)
}

/// Pousse une transcription (moteur externe ou test du pipeline).
#[tauri::command(async)]
pub fn voice_push_transcript(text: String, state: State<'_, AppState>) -> VoiceSessionStatus {
    let app = app_handle(&state);
    state.voice.push_transcript(&text, app)
}

/// Lit un texte complet, découpé en phrases, de façon annulable.
#[tauri::command(async)]
pub fn voice_speak_text(
    text: String,
    voice_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let app = app_handle(&state);
    state.voice.set_voice_override(voice_id);
    state.voice.speak_text(&text, app)
}

/// Arrête la lecture ponctuelle d'un message (sans barge-in).
#[tauri::command(async)]
pub fn voice_speak_stop(state: State<'_, AppState>) -> VoiceSessionStatus {
    let app = app_handle(&state);
    state.voice.stop_speaking(app)
}

/// Lecture au fil de l'eau : reçoit un delta de génération et joue les
/// phrases complètes dès qu'elles sont disponibles.
#[tauri::command(async)]
pub fn voice_speak_push(
    delta: String,
    voice_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let app = app_handle(&state);
    state.voice.set_voice_override(voice_id);
    state.voice.speak_push(&delta, app)
}

/// Fin de génération : lit le reliquat et rend l'écoute.
#[tauri::command(async)]
pub fn voice_speak_flush(
    voice_id: Option<String>,
    state: State<'_, AppState>,
) -> VoiceSessionStatus {
    let app = app_handle(&state);
    state.voice.set_voice_override(voice_id);
    state.voice.speak_flush(app)
}

/// Voix Piper installées dans le dossier de données de l'application.
#[tauri::command(async)]
pub fn list_piper_voices() -> Vec<String> {
    voice::installed_piper_voices()
}
