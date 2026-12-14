//! Commandes Tauri : connecteurs applicatifs.

use glm_connect::{oauth_provider, ConnectorConfig, ConnectorId, StoredToken};
use tauri::{AppHandle, Emitter, State};

use crate::connections::{ConnectionView, OAuthResult, EVENT_OAUTH, EVENT_UPDATE};
use crate::state::AppState;

fn parse(id: &str) -> Result<ConnectorId, String> {
    ConnectorId::from_str(id).ok_or_else(|| format!("Connecteur inconnu : {id}"))
}

#[tauri::command(async)]
pub fn connections_list(state: State<'_, AppState>) -> Result<Vec<ConnectionView>, String> {
    state.connections.list()
}

#[tauri::command(async)]
pub fn connection_get(state: State<'_, AppState>, id: String) -> Result<ConnectionView, String> {
    state.connections.get(parse(&id)?)
}

#[tauri::command(async)]
pub fn connection_save_config(
    state: State<'_, AppState>,
    id: String,
    config: ConnectorConfig,
) -> Result<ConnectionView, String> {
    state.connections.save_config(parse(&id)?, config)
}

#[tauri::command(async)]
pub fn connection_set_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<ConnectionView, String> {
    let connector = parse(&id)?;
    state.connections.set_enabled(connector, enabled)?;
    state.connections.get(connector)
}

#[tauri::command(async)]
pub fn connection_set_send_allowed(
    state: State<'_, AppState>,
    id: String,
    allowed: bool,
) -> Result<ConnectionView, String> {
    let connector = parse(&id)?;
    state.connections.set_send_allowed(connector, allowed)?;
    state.connections.get(connector)
}

#[tauri::command(async)]
pub fn connection_set_token(
    state: State<'_, AppState>,
    id: String,
    token: String,
) -> Result<ConnectionView, String> {
    let connector = parse(&id)?;
    let token = token.trim();
    if token.is_empty() {
        return Err("Le jeton est vide.".into());
    }
    state
        .connections
        .store_secret(connector, StoredToken::bearer(token))?;
    state.connections.get(connector)
}

#[tauri::command(async)]
pub fn connection_set_password(
    state: State<'_, AppState>,
    id: String,
    username: String,
    password: String,
) -> Result<ConnectionView, String> {
    let connector = parse(&id)?;
    if connector != ConnectorId::Imap {
        return Err("Ce connecteur n'utilise pas de mot de passe.".into());
    }
    if username.trim().is_empty() || password.is_empty() {
        return Err("Identifiant et mot de passe requis.".into());
    }
    let record = state
        .db
        .ensure_connection(connector.as_str())
        .map_err(|error| error.to_string())?;
    let mut config: ConnectorConfig = serde_json::from_str(&record.config).unwrap_or_default();
    config.username = username.trim().to_string();
    let raw = serde_json::to_string(&config).map_err(|error| error.to_string())?;
    state
        .db
        .update_connection_config(connector.as_str(), &raw)
        .map_err(|error| error.to_string())?;
    state
        .connections
        .store_secret(connector, StoredToken::password(&password))?;
    state.connections.get(connector)
}

#[tauri::command]
pub async fn connection_test(
    state: State<'_, AppState>,
    id: String,
) -> Result<ConnectionView, String> {
    let view = state.connections.test(parse(&id)?).await?;
    Ok(view)
}

#[tauri::command(async)]
pub fn connection_disconnect(
    state: State<'_, AppState>,
    id: String,
) -> Result<ConnectionView, String> {
    let connector = parse(&id)?;
    state.connections.disconnect(connector)?;
    state.connections.get(connector)
}

#[tauri::command(async)]
pub fn connection_purge(state: State<'_, AppState>, id: String) -> Result<ConnectionView, String> {
    let connector = parse(&id)?;
    state.connections.purge(connector)?;
    state.connections.get(connector)
}

#[tauri::command]
pub async fn connections_reevaluate(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let mut connected = 0;
    for id in ConnectorId::ALL {
        if state
            .connections
            .get(id)
            .map(|view| view.status == "connected")
            .unwrap_or(false)
        {
            match state.connections.test(id).await {
                Ok(view) if view.status == "connected" => connected += 1,
                _ => {}
            }
        }
    }
    let _ = app.emit(EVENT_UPDATE, ());
    Ok(connected)
}

#[tauri::command(async)]
pub fn connection_oauth_start(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    client_id: String,
    client_secret: String,
) -> Result<String, String> {
    let connector = parse(&id)?;
    let mut provider = oauth_provider(connector)
        .ok_or_else(|| format!("{} ne propose pas OAuth2.", connector.label()))?;
    if let Ok(record) = state.db.ensure_connection(connector.as_str()) {
        if let Ok(config) = serde_json::from_str::<ConnectorConfig>(&record.config) {
            if let Some(value) = config.extra.get("oauthAuthorizeUrl") {
                if !value.trim().is_empty() {
                    provider.authorize_url = value.trim().to_string();
                }
            }
            if let Some(value) = config.extra.get("oauthTokenUrl") {
                if !value.trim().is_empty() {
                    provider.token_url = value.trim().to_string();
                }
            }
            if let Some(value) = config.extra.get("oauthScope") {
                if !value.trim().is_empty() {
                    provider.scope = value.trim().to_string();
                }
            }
        }
    }
    if client_id.trim().is_empty() || client_secret.trim().is_empty() {
        return Err("Identifiant et secret OAuth requis.".into());
    }
    let connector_id = connector.as_str().to_string();
    let db = state.db.clone();
    let app_handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result =
            glm_connect::oauth_loopback(&provider, client_id.trim(), client_secret.trim(), true);
        match result {
            Ok(token) => {
                let store = crate::secrets::store(
                    &format!("connection/{connector_id}"),
                    &format!("GLM Desktop — connexion {connector_id}"),
                    &serde_json::to_string(&token).unwrap_or_default(),
                );
                let message = match store {
                    Ok(()) => {
                        let _ = db.set_connection_state(&connector_id, "connected", None);
                        let _ = db.add_connection_log(&connector_id, "success", "OAuth connecté");
                        "Connexion OAuth réussie.".to_string()
                    }
                    Err(error) => {
                        let _ = db.set_connection_state(&connector_id, "error", Some(&error));
                        error
                    }
                };
                let _ = app_handle.emit(
                    EVENT_OAUTH,
                    OAuthResult {
                        id: connector_id,
                        ok: !message.starts_with("Secret Service"),
                        message,
                    },
                );
            }
            Err(error) => {
                let message = error.to_string();
                let _ = db.set_connection_state(&connector_id, "error", Some(&message));
                let _ = db.add_connection_log(&connector_id, "error", &message);
                let _ = app_handle.emit(
                    EVENT_OAUTH,
                    OAuthResult {
                        id: connector_id,
                        ok: false,
                        message,
                    },
                );
            }
        }
        let _ = app_handle.emit(EVENT_UPDATE, ());
    });
    Ok("Connexion OAuth démarrée : le navigateur va s'ouvrir.".into())
}

#[tauri::command]
pub async fn connection_whatsapp_start(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    if parse(&id)? != ConnectorId::Whatsapp {
        return Err("Connecteur WhatsApp attendu.".into());
    }
    let record = state
        .db
        .ensure_connection("whatsapp")
        .map_err(|error| error.to_string())?;
    let config: ConnectorConfig = serde_json::from_str(&record.config).unwrap_or_default();
    let command = config.extra.get("gatewayCommand").cloned();
    state.connections.start_whatsapp(app, command).await
}

#[tauri::command]
pub async fn connection_whatsapp_stop(state: State<'_, AppState>) -> Result<(), String> {
    state.connections.stop_whatsapp().await;
    Ok(())
}

#[tauri::command(async)]
pub fn connection_events(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<glm_memory::ConnectionEvent>, String> {
    state
        .db
        .connection_events(limit.unwrap_or(30))
        .map_err(|error| error.to_string())
}
