//! Commandes Tauri : serveurs MCP et invocation d'outils.

use std::collections::BTreeMap;
use std::sync::Arc;

use glm_mcp::{McpClient, McpHttpClient, McpTool, ToolCallResult};
use glm_memory::McpServer;
use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::mcp::McpHandle;
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServerView {
    pub server: McpServer,
    pub connected: bool,
    pub server_name: Option<String>,
    pub tools: Vec<McpTool>,
    pub error: Option<String>,
    pub logs: Vec<String>,
}

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn view(state: &AppState, server: McpServer) -> McpServerView {
    match state.mcp.client(&server.id) {
        Some(client) => {
            let offline = state.mcp.is_offline(&server.id);
            McpServerView {
                server,
                connected: !offline,
                server_name: Some(client.server_name()),
                tools: client.tools(),
                error: offline.then(|| "Serveur MCP hors ligne (health-check).".to_string()),
                logs: client.stderr_logs(),
            }
        }
        None => McpServerView {
            server,
            connected: false,
            server_name: None,
            tools: Vec::new(),
            error: None,
            logs: Vec::new(),
        },
    }
}

/// Health-check léger toutes les 30 s : marque le serveur offline sans tuer
/// le processus ni retirer le client.
fn spawn_health_check(state: &AppState, server_id: String, handle: Arc<McpHandle>) {
    let manager = state.mcp.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            let Some(current) = manager.client(&server_id) else {
                break;
            };
            if !Arc::ptr_eq(&current, &handle) {
                break;
            }
            match current.ping().await {
                Ok(()) => manager.set_offline(&server_id, false),
                Err(_) => manager.set_offline(&server_id, true),
            }
        }
    });
}

pub(crate) async fn connect_server(
    state: &AppState,
    server: &McpServer,
) -> Result<Arc<McpHandle>, String> {
    let env: Vec<(String, String)> = server
        .env
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();

    if server.transport == "http" || server.transport == "sse" {
        let timeout = state
            .db
            .get_setting("integrations.mcpTimeoutSec")
            .ok()
            .flatten()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(30);
        let mut client = McpHttpClient::connect(&server.command, &env, timeout)
            .await
            .map_err(|error| format!("Connexion MCP HTTP impossible : {error}"))?;
        if let Ok(tools) = client.list_tools().await {
            client.tools = tools;
        }
        let handle = Arc::new(McpHandle::Http(Arc::new(client)));
        state.mcp.insert(server.id.clone(), handle.clone());
        spawn_health_check(state, server.id.clone(), handle.clone());
        return Ok(handle);
    }

    let mut client = McpClient::connect(&server.command, &server.args, &env)
        .await
        .map_err(|error| format!("Connexion MCP impossible : {error}"))?;
    if let Ok(tools) = client.list_tools().await {
        client.tools = tools;
    }
    let handle = Arc::new(McpHandle::Stdio(Arc::new(client)));
    state.mcp.insert(server.id.clone(), handle.clone());
    spawn_health_check(state, server.id.clone(), handle.clone());
    Ok(handle)
}

pub(crate) async fn ensure_connected(
    state: &AppState,
    server_id: &str,
) -> Result<Arc<McpHandle>, String> {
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

/// Appelle un outil MCP avec reconnexion automatique et backoff si la
/// connexion tombe (processus coupé, timeout, EOF).
pub(crate) async fn call_tool_resilient(
    state: &AppState,
    server_id: &str,
    tool_name: &str,
    arguments: Value,
) -> Result<ToolCallResult, String> {
    const MAX_ATTEMPTS: usize = 3;
    let mut attempt = 0usize;
    loop {
        let client = ensure_connected(state, server_id).await?;
        match client.call_tool(tool_name, arguments.clone()).await {
            Ok(result) => return Ok(result),
            Err(error) => {
                let retryable = !matches!(error, glm_mcp::McpError::Provider(_))
                    && crate::resilience::classify_error(&error.to_string()).is_retryable();
                let should_retry = retryable
                    || matches!(
                        error,
                        glm_mcp::McpError::ConnectionClosed
                            | glm_mcp::McpError::Timeout
                            | glm_mcp::McpError::Io(_)
                    );
                if let Some(old) = state.mcp.remove(server_id) {
                    old.close().await;
                }
                if !should_retry || attempt + 1 >= MAX_ATTEMPTS {
                    return Err(format!("Appel MCP échoué : {error}"));
                }
                let delay = 200u64.saturating_mul(1u64 << attempt);
                tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                attempt += 1;
            }
        }
    }
}

#[tauri::command(async)]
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
            logs: Vec::new(),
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
    call_tool_resilient(&state, &server_id, &tool_name, arguments).await
}

#[tauri::command(async)]
pub fn mcp_server_logs(
    state: State<'_, AppState>,
    server_id: String,
) -> Result<Vec<String>, String> {
    Ok(state
        .mcp
        .client(&server_id)
        .map(|client| client.stderr_logs())
        .unwrap_or_default())
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn save_mcp_server(
    state: State<'_, AppState>,
    server_id: Option<String>,
    name: String,
    command: String,
    args: Vec<String>,
    env: BTreeMap<String, String>,
    enabled: bool,
    transport: Option<String>,
) -> Result<McpServer, String> {
    let server = state
        .db
        .save_mcp_server(
            server_id.as_deref(),
            &name,
            &command,
            &args,
            &env,
            &transport.unwrap_or_else(|| "stdio".to_string()),
            enabled,
        )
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

#[cfg(test)]
mod tests {
    use super::*;
    use glm_memory::Db;

    #[test]
    fn resilient_call_reconnects_after_mock_server_drop() {
        let script = r#"
import sys, json, os
state = sys.argv[1]
for line in sys.stdin:
    try:
        msg = json.loads(line)
    except Exception:
        continue
    if "id" not in msg:
        continue
    method = msg.get("method")
    if method == "initialize":
        result = {"protocolVersion": "2024-11-05", "capabilities": {"tools": {}}, "serverInfo": {"name": "flaky", "version": "0.1"}}
    elif method == "tools/list":
        result = {"tools": [{"name": "echo", "description": "echo", "inputSchema": {"type": "object"}}]}
    elif method == "tools/call":
        if not os.path.exists(state):
            open(state, "w").write("dropped")
            sys.exit(0)
        result = {"content": [{"type": "text", "text": "recovered"}], "isError": False}
    else:
        result = {}
    print(json.dumps({"jsonrpc": "2.0", "id": msg["id"], "result": result}), flush=True)
"#;
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        let directory = tempfile::tempdir().expect("tempdir");
        let state_file = directory.path().join("dropped.flag");
        let state = AppState::new(Db::open_in_memory().expect("db"));
        let server = state
            .db
            .save_mcp_server(
                None,
                "Flaky",
                "python3",
                &[
                    "-u".to_string(),
                    "-c".to_string(),
                    script.to_string(),
                    state_file.to_string_lossy().into_owned(),
                ],
                &std::collections::BTreeMap::new(),
                "stdio",
                true,
            )
            .expect("serveur");
        let result = runtime
            .block_on(call_tool_resilient(
                &state,
                &server.id,
                "echo",
                serde_json::json!({}),
            ))
            .expect("reconnexion");
        assert_eq!(result.text, "recovered");
        assert!(state_file.exists(), "le premier processus a bien coupé");
    }
}
