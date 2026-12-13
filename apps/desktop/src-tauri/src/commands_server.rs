//! Commandes Tauri : serveur local compatible OpenAI (M14).

use tauri::State;

use crate::secrets;
use crate::server::{ServerStatus, PORT_KEY, TOKEN_ACCOUNT, TOKEN_ENABLED_KEY};
use crate::state::AppState;

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn ensure_stopped(state: &AppState) -> Result<(), String> {
    if state.server.is_running() {
        return Err("Arrêtez le serveur avant de modifier le port ou le jeton.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn server_status(state: State<'_, AppState>) -> ServerStatus {
    state.server.status(&state.db)
}

#[tauri::command]
pub async fn server_start(state: State<'_, AppState>) -> Result<ServerStatus, String> {
    state.server.start(state.db.clone()).await
}

#[tauri::command]
pub async fn server_stop(state: State<'_, AppState>) -> Result<(), String> {
    state.server.stop().await;
    Ok(())
}

/// Génère un jeton, l'enregistre dans le trousseau et active l'authentification.
/// Le jeton est renvoyé une seule fois à l'UI, jamais journalisé ni stocké en base.
#[tauri::command]
pub fn server_generate_token(state: State<'_, AppState>) -> Result<String, String> {
    ensure_stopped(&state)?;
    let token = glm_server::generate_token();
    secrets::store(TOKEN_ACCOUNT, "GLM Desktop — serveur local", &token)?;
    state
        .db
        .set_setting(TOKEN_ENABLED_KEY, "true")
        .map_err(failure)?;
    Ok(token)
}

#[tauri::command]
pub fn server_clear_token(state: State<'_, AppState>) -> Result<(), String> {
    ensure_stopped(&state)?;
    secrets::delete(TOKEN_ACCOUNT)?;
    state
        .db
        .set_setting(TOKEN_ENABLED_KEY, "false")
        .map_err(failure)
}

#[tauri::command]
pub fn server_set_port(state: State<'_, AppState>, port: u16) -> Result<(), String> {
    ensure_stopped(&state)?;
    if port < 1024 {
        return Err("Choisissez un port entre 1024 et 65535.".into());
    }
    glm_server::validate_port(port).map_err(failure)?;
    state
        .db
        .set_setting(PORT_KEY, &port.to_string())
        .map_err(failure)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_refuses_privileged_values() {
        assert!(glm_server::validate_port(80).is_err());
        assert_eq!(glm_server::validate_port(8765).expect("port"), 8765);
    }

    #[test]
    fn server_settings_keys_are_stable() {
        assert_eq!(PORT_KEY, "server.port");
        assert_eq!(TOKEN_ENABLED_KEY, "server.tokenEnabled");
        assert_eq!(TOKEN_ACCOUNT, "server-token");
    }
}
