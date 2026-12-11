//! Commandes Tauri : serveurs MCP et invocation d'outils.

use std::collections::BTreeMap;
use std::sync::Arc;

use glm_mcp::{McpClient, McpTool, ToolCallResult};
use glm_memory::McpServer;
use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServerView {
    pub server: McpServer,
    pub connected: bool,
    pub server_name: Option<String>,
    pub tools: Vec<McpTool>,
    pub error: Option<String>,
}

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn view(state: &AppState, server: McpServer) -> McpServerView {
    match state.mcp.client(&server.id) {
        Some(client) => McpServerView {
            server,
            connected: true,
            server_name: Some(client.server_name.clone()),
            tools: client.tools.clone(),
            error: None,
        },
        None => McpServerView {
            server,
            connected: false,
            server_name: None,
            tools: Vec::new(),
            error: None,
        },
    }
}

async fn connect_server(state: &AppState, server: &McpServer) -> Result<Arc<McpClient>, String> {
    let env: Vec<(String, String)> = server
        .env
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();

    let mut client = McpClient::connect(&server.command, &server.args, &env)
        .await
        .map_err(|error| format!("Connexion MCP impossible : {error}"))?;
    if let Ok(tools) = client.list_tools().await {
        client.tools = tools;
    }
    let client = Arc::new(client);
    state.mcp.insert(server.id.clone(), client.clone());
    Ok(client)
}

async fn ensure_connected(state: &AppState, server_id: &str) -> Result<Arc<McpClient>, String> {
    if let Some(client) = state.mcp.client(server_id) {
        return Ok(client);
    }
    let server = state
        .db
        .get_mcp_server(server_id)
        .map_err(failure)?
        .ok_or_else(|| "Serveur MCP introuvable.".to_string())?;
    if !server.enabled {
        return Err("Ce serveur MCP est désactivé.".into());
    }
    connect_server(state, &server).await
}

#[tauri::command]
pub fn list_mcp_servers(state: State<'_, AppState>) -> Result<Vec<McpServerView>, String> {
    let servers = state.db.list_mcp_servers().map_err(failure)?;
    Ok(servers
        .into_iter()
        .map(|server| view(&state, server))
        .collect())
}

#[tauri::command]
pub async fn connect_mcp_server(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<McpServerView, String> {
    if state.mcp.client(&server_id).is_some() {
        if let Some(server) = state.db.get_mcp_server(&server_id).map_err(failure)? {
            return Ok(view(&state, server));
        }
    }
    let server = state
        .db
        .get_mcp_server(&server_id)
        .map_err(failure)?
        .ok_or_else(|| "Serveur MCP introuvable.".to_string())?;
    match connect_server(&state, &server).await {
        Ok(_) => Ok(view(&state, server)),
        Err(error) => Ok(McpServerView {
            server,
            connected: false,
            server_name: None,
            tools: Vec::new(),
            error: Some(error),
        }),
    }
}

#[tauri::command]
pub async fn disconnect_mcp_server(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<(), String> {
    if let Some(client) = state.mcp.remove(&server_id) {
        client.close().await;
    }
    Ok(())
}

#[tauri::command]
pub async fn call_mcp_tool(
    state: State<'_, AppState>,
    server_id: String,
    tool_name: String,
    arguments: Value,
) -> Result<ToolCallResult, String> {
    let client = ensure_connected(&state, &server_id).await?;
    client
        .call_tool(&tool_name, arguments)
        .await
        .map_err(|error| format!("Appel MCP échoué : {error}"))
}

#[tauri::command]
pub fn save_mcp_server(
    state: State<'_, AppState>,
    server_id: Option<String>,
    name: String,
    command: String,
    args: Vec<String>,
    env: BTreeMap<String, String>,
    enabled: bool,
) -> Result<McpServer, String> {
    let server = state
        .db
        .save_mcp_server(server_id.as_deref(), &name, &command, &args, &env, enabled)
        .map_err(failure)?;
    if let Some(client) = state.mcp.remove(&server.id) {
        tauri::async_runtime::spawn(async move {
            client.close().await;
        });
    }
    Ok(server)
}

#[tauri::command]
pub async fn delete_mcp_server(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<(), String> {
    if let Some(client) = state.mcp.remove(&server_id) {
        client.close().await;
    }
    state.db.delete_mcp_server(&server_id).map_err(failure)
}
