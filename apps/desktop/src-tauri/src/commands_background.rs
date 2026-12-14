//! Commandes Tauri : tâches d'arrière-plan et fermeture de l'application.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{Manager, State};

use crate::background::BackgroundTaskView;
use crate::state::AppState;

pub static ALLOW_CLOSE: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub async fn background_list(
    state: State<'_, AppState>,
) -> Result<Vec<BackgroundTaskView>, String> {
    Ok(state.background.list().await)
}

#[tauri::command(async)]
pub fn background_cancel(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    Ok(state.background.cancel(&id))
}

#[tauri::command(async)]
pub fn background_cancel_all(state: State<'_, AppState>) -> Result<(), String> {
    state.background.cancel_all();
    Ok(())
}

/// Ferme l'application, en annulant éventuellement les tâches en cours.
///
/// Les tâches d'arrière-plan sont des processus indépendants : lorsqu'elles
/// sont laissées en daemon, elles survivent à la fermeture. Les serveurs MCP,
/// le terminal et les connecteurs sont toujours arrêtés proprement.
#[tauri::command]
pub async fn quit_app(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    cancel_tasks: bool,
) -> Result<(), String> {
    if cancel_tasks {
        state.background.cancel_all();
    }
    state.terminal.close_all();
    state.connections.stop_whatsapp().await;
    state.mcp.close_all().await;
    ALLOW_CLOSE.store(true, Ordering::Relaxed);
    app.exit(0);
    Ok(())
}

/// Compte les tâches encore actives (utilisé par l'UI avant fermeture).
#[tauri::command(async)]
pub fn background_running(state: State<'_, AppState>) -> usize {
    state.background.running_count()
}

/// Ouvre l'aperçu navigateur sur l'URL donnée.
#[tauri::command]
pub fn open_browser_preview(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    url: String,
) -> Result<(), String> {
    if let Ok(mut slot) = state.browser_url.lock() {
        *slot = url.clone();
    }
    let _ = app.emit("browser://preview", serde_json::json!({ "url": url }));
    Ok(())
}

/// Récupère la dernière URL utilisée par le navigateur.
#[tauri::command]
pub fn browser_current_url(state: State<'_, AppState>) -> String {
    state
        .browser_url
        .lock()
        .map(|value| value.clone())
        .unwrap_or_default()
}

trait EmitterExt {
    fn emit(&self, event: &str, payload: serde_json::Value) -> tauri::Result<()>;
}

impl<R: tauri::Runtime> EmitterExt for tauri::AppHandle<R> {
    fn emit(&self, event: &str, payload: serde_json::Value) -> tauri::Result<()> {
        use tauri::Emitter;
        Emitter::emit(self, event, payload)
    }
}

#[allow(dead_code)]
fn _assert_manager_trait(app: &tauri::AppHandle) {
    let _ = app.state::<AppState>();
}
