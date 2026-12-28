//! Commandes Tauri : serveur local compatible OpenAI (M14).

use serde::Serialize;
use tauri::State;

use crate::secrets;
use crate::server::{ServerStatus, PORT_KEY, TOKEN_ACCOUNT, TOKEN_ENABLED_KEY};
use crate::state::AppState;

/// Outil du registre exposé au réglage de l'allowlist.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerToolEntry {
    pub name: String,
    pub description: String,
    pub requires_approval: bool,
    pub allowed: bool,
}

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Allowlist persistée, déjà filtrée par la politique de sécurité.
fn stored_allowlist(state: &AppState) -> Vec<String> {
    let raw = state
        .db
        .get_setting(glm_server::TOOL_ALLOWLIST_KEY)
        .ok()
        .flatten();
    glm_server::parse_tool_allowlist(raw.as_deref())
}

/// Noms éligibles du registre (hors liste noire statique).
fn eligible_tools(state: &AppState) -> Vec<String> {
    crate::tools::cached_definitions(state)
        .iter()
        .map(|spec| spec.definition.name.clone())
        .filter(|name| !glm_server::is_tool_blocked(name))
        .collect()
}

fn validate_allowlist(known: &[String], requested: &[String]) -> Result<Vec<String>, String> {
    let mut saved: Vec<String> = Vec::new();
    for name in requested {
        let name = name.trim();
        if name.is_empty() || saved.iter().any(|existing| existing == name) {
            continue;
        }
        if glm_server::is_tool_blocked(name) {
            return Err(format!(
                "L'outil « {name} » est bloqué par la politique de sécurité et ne peut jamais être exposé."
            ));
        }
        if !known.iter().any(|candidate| candidate == name) {
            return Err(format!("Outil inconnu : « {name} »."));
        }
        saved.push(name.to_string());
    }
    Ok(saved)
}

/// Allowlist effective : intersection de la liste persistée et des outils
/// éligibles **actuels** du registre. Un outil déconnecté (MCP, skill) n'est
/// donc pas relayé au prochain démarrage.
fn effective_allowlist(state: &AppState) -> Vec<String> {
    let known = eligible_tools(state);
    crate::server::ServerManager::configured_allowlist(&state.db)
        .into_iter()
        .filter(|name| known.iter().any(|candidate| candidate == name))
        .collect()
}

#[tauri::command(async)]
pub fn server_tools_catalog(state: State<'_, AppState>) -> Vec<ServerToolEntry> {
    let allowed = stored_allowlist(&state);
    crate::tools::cached_definitions(&state)
        .iter()
        .filter(|spec| !glm_server::is_tool_blocked(&spec.definition.name))
        .map(|spec| ServerToolEntry {
            allowed: allowed.contains(&spec.definition.name),
            name: spec.definition.name.clone(),
            description: spec.definition.description.clone(),
            requires_approval: spec.requires_approval,
        })
        .collect()
}

#[tauri::command(async)]
pub fn server_tool_allowlist_get(state: State<'_, AppState>) -> Vec<String> {
    stored_allowlist(&state)
}

/// Enregistre l'allowlist (`settings.server.toolAllowlist`, JSON). Les outils
/// bloqués sont refusés même si l'UI ou un client les propose.
#[tauri::command(async)]
pub fn server_tool_allowlist_set(
    state: State<'_, AppState>,
    tools: Vec<String>,
) -> Result<Vec<String>, String> {
    let saved = validate_allowlist(&eligible_tools(&state), &tools)?;
    state
        .db
        .set_setting(
            glm_server::TOOL_ALLOWLIST_KEY,
            &glm_server::serialize_tool_allowlist(&saved),
        )
        .map_err(failure)?;
    Ok(saved)
}

fn ensure_stopped(state: &AppState) -> Result<(), String> {
    if state.server.is_running() {
        return Err("Arrêtez le serveur avant de modifier le port ou le jeton.".into());
    }
    Ok(())
}

#[tauri::command(async)]
pub fn server_status(state: State<'_, AppState>) -> ServerStatus {
    state.server.status(&state.db)
}

#[tauri::command]
pub async fn server_start(state: State<'_, AppState>) -> Result<ServerStatus, String> {
    let allowed_tools = effective_allowlist(&state);
    state
        .server
        .start(state.inner().clone(), allowed_tools)
        .await
}

#[tauri::command]
pub async fn server_stop(state: State<'_, AppState>) -> Result<(), String> {
    state.server.stop().await;
    Ok(())
}

/// Génère un jeton, l'enregistre dans le trousseau et active l'authentification.
/// Le jeton est renvoyé une seule fois à l'UI, jamais journalisé ni stocké en base.
#[tauri::command(async)]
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

#[tauri::command(async)]
pub fn server_clear_token(state: State<'_, AppState>) -> Result<(), String> {
    ensure_stopped(&state)?;
    secrets::delete(TOKEN_ACCOUNT)?;
    state
        .db
        .set_setting(TOKEN_ENABLED_KEY, "false")
        .map_err(failure)
}

#[tauri::command(async)]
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
        assert_eq!(glm_server::TOOL_ALLOWLIST_KEY, "server.toolAllowlist");
    }

    #[test]
    fn allowlist_rejects_blocked_and_unknown_tools() {
        let known = vec!["read_file".to_string(), "list_files".to_string()];
        assert_eq!(
            validate_allowlist(&known, &["read_file".into(), "read_file".into()]).expect("valide"),
            vec!["read_file".to_string()]
        );
        let blocked = validate_allowlist(&known, &["run_shell".into()]).expect_err("bloqué");
        assert!(blocked.contains("bloqué"));
        let unknown = validate_allowlist(&known, &["rm_rf".into()]).expect_err("inconnu");
        assert!(unknown.contains("inconnu"));
        assert!(validate_allowlist(&known, &["read_file".into(), "mcp__x__y".into()]).is_err());
    }

    #[test]
    fn allowlist_serialization_drops_blocked_names() {
        let json = glm_server::serialize_tool_allowlist(&[
            "read_file".into(),
            "write_file".into(),
            "list_files".into(),
        ]);
        assert_eq!(json, r#"["read_file","list_files"]"#);
    }
}
