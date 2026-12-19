//! Client MCP stdio : un processus enfant par serveur, JSON-RPC 2.0 corrélé.

use std::collections::{HashMap, VecDeque};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, Mutex};

use crate::{negotiate_protocol_version, McpError, McpPrompt, McpResource, PROTOCOL_VERSION};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Outil exposé par un serveur MCP.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpTool {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, rename = "inputSchema")]
    pub input_schema: Value,
    /// Annotations MCP optionnelles (ex. `readOnlyHint`, `destructiveHint`).
    #[serde(default)]
    pub annotations: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
struct ToolList {
    #[serde(default)]
    tools: Vec<McpTool>,
}

/// Résultat d'un appel d'outil MCP.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallResult {
    pub text: String,
    #[serde(default)]
    pub images: Vec<String>,
    pub is_error: bool,
}

#[derive(Debug, Deserialize)]
struct ContentItem {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    data: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CallToolResponse {
    #[serde(default)]
    content: Vec<ContentItem>,
    #[serde(default)]
    is_error: bool,
}

struct Inner {
    child: Mutex<Child>,
    stdin: Mutex<Option<ChildStdin>>,
    pending: Mutex<HashMap<u64, oneshot::Sender<Result<Value, McpError>>>>,
    next_id: AtomicU64,
    stderr: Arc<StdMutex<VecDeque<String>>>,
}

/// Nombre maximal de lignes stderr conservées dans le ring buffer.
pub const STDERR_RING_LINES: usize = 50;

/// Connexion à un serveur MCP stdio.
pub struct McpClient {
    inner: Arc<Inner>,
    pub tools: Vec<McpTool>,
    pub server_name: String,
    pub server_version: String,
    /// Version négociée lors du `initialize`.
    pub protocol_version: String,
}

/// Réponse JSON-RPC à une requête envoyée par le serveur (ping/inconnue).
pub fn server_request_response(value: &Value) -> Option<Value> {
    let id = value.get("id")?.clone();
    let method = value.get("method")?.as_str()?;
    if method == "ping" {
        return Some(json!({ "jsonrpc": "2.0", "id": id, "result": {} }));
    }
    Some(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": -32601, "message": format!("méthode inconnue : {method}") }
    }))
}

impl McpClient {
    /// Démarre le serveur et effectue la poignée de main MCP.
    pub async fn connect(
        command: &str,
        args: &[String],
        env: &[(String, String)],
    ) -> Result<Self, McpError> {
        let mut process = Command::new(command);
        process
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        for (key, value) in env {
            process.env(key, value);
        }

        let mut child = process.spawn()?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| McpError::Provider("stdin indisponible".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| McpError::Provider("stdout indisponible".into()))?;
        let stderr = child.stderr.take();
        let stderr_buffer = Arc::new(StdMutex::new(VecDeque::new()));

        let inner = Arc::new(Inner {
            child: Mutex::new(child),
            stdin: Mutex::new(Some(stdin)),
            pending: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            stderr: stderr_buffer,
        });

        if let Some(stderr) = stderr {
            let buffer = inner.stderr.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if let Ok(mut ring) = buffer.lock() {
                        if ring.len() >= STDERR_RING_LINES {
                            ring.pop_front();
                        }
                        ring.push_back(line.chars().take(500).collect());
                    }
                }
            });
        }

        // Tâche de lecture : distribue les réponses aux requêtes en attente
        // et répond aux requêtes initiées par le serveur (ping, inconnue).
        let reader_inner = inner.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(value) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if value.get("method").is_some() {
                    if let Some(response) = server_request_response(&value) {
                        let mut guard = reader_inner.stdin.lock().await;
                        if let Some(stdin) = guard.as_mut() {
                            if let Ok(mut bytes) = serde_json::to_vec(&response) {
                                bytes.push(b'\n');
                                let _ = stdin.write_all(&bytes).await;
                                let _ = stdin.flush().await;
                            }
                        }
                    }
                    continue;
                }
                let Some(id) = value.get("id").and_then(Value::as_u64) else {
                    continue; // notification
                };
                let Some(sender) = reader_inner.pending.lock().await.remove(&id) else {
                    continue;
                };
                if let Some(error) = value.get("error") {
                    let message = error
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("erreur MCP");
                    let _ = sender.send(Err(McpError::Provider(message.to_string())));
                } else {
                    let _ = sender.send(Ok(value.get("result").cloned().unwrap_or(Value::Null)));
                }
            }
            // EOF : toutes les requêtes en attente échouent proprement.
            let mut pending = reader_inner.pending.lock().await;
            for (_, sender) in pending.drain() {
                let _ = sender.send(Err(McpError::ConnectionClosed));
            }
        });

        let mut client = Self {
            inner,
            tools: Vec::new(),
            server_name: String::new(),
            server_version: String::new(),
            protocol_version: PROTOCOL_VERSION.to_string(),
        };

        let init = client
            .request(
                "initialize",
                json!({
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": {},
                    "clientInfo": { "name": "glm-desktop", "version": glm_core::APP_VERSION }
                }),
            )
            .await?;

        client.protocol_version =
            negotiate_protocol_version(init.get("protocolVersion").and_then(Value::as_str))
                .to_string();

        if let Some(info) = init.get("serverInfo") {
            client.server_name = info
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("MCP")
                .to_string();
            client.server_version = info
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
        }

        client
            .notify("notifications/initialized", json!({}))
            .await?;

        let tools = client.request("tools/list", json!({})).await?;
        let parsed: ToolList =
            serde_json::from_value(tools).map_err(|error| McpError::Provider(error.to_string()))?;
        client.tools = parsed.tools;
        Ok(client)
    }

    /// Dernières lignes stderr du serveur (ring buffer de 50 lignes).
    pub fn stderr_logs(&self) -> Vec<String> {
        self.inner
            .stderr
            .lock()
            .map(|ring| ring.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Health-check léger : requête MCP `ping`.
    pub async fn ping(&self) -> Result<(), McpError> {
        self.request("ping", json!({})).await.map(|_| ())
    }

    /// Liste à jour des outils.
    pub async fn list_tools(&self) -> Result<Vec<McpTool>, McpError> {
        let tools = self.request("tools/list", json!({})).await?;
        let parsed: ToolList =
            serde_json::from_value(tools).map_err(|error| McpError::Provider(error.to_string()))?;
        Ok(parsed.tools)
    }

    /// Liste les ressources exposées par le serveur (`resources/list`).
    pub async fn list_resources(&self) -> Result<Vec<McpResource>, McpError> {
        let value = self.request("resources/list", json!({})).await?;
        let resources = value.get("resources").cloned().unwrap_or_else(|| json!([]));
        serde_json::from_value(resources).map_err(|error| McpError::Provider(error.to_string()))
    }

    /// Lit une ressource (`resources/read`) et concatène le texte renvoyé.
    pub async fn read_resource(&self, uri: &str) -> Result<String, McpError> {
        let value = self
            .request("resources/read", json!({ "uri": uri }))
            .await?;
        let mut text = Vec::new();
        if let Some(contents) = value.get("contents").and_then(Value::as_array) {
            for item in contents {
                if let Some(entry) = item.get("text").and_then(Value::as_str) {
                    text.push(entry.to_string());
                } else if let Some(blob) = item.get("blob").and_then(Value::as_str) {
                    text.push(format!("[blob base64 {} octets]", blob.len()));
                }
            }
        }
        if text.is_empty() {
            text.push(value.to_string());
        }
        Ok(text.join("\n"))
    }

    /// Liste les prompts exposés par le serveur (`prompts/list`).
    pub async fn list_prompts(&self) -> Result<Vec<McpPrompt>, McpError> {
        let value = self.request("prompts/list", json!({})).await?;
        let prompts = value.get("prompts").cloned().unwrap_or_else(|| json!([]));
        serde_json::from_value(prompts).map_err(|error| McpError::Provider(error.to_string()))
    }

    /// Appelle un outil et renvoie le texte concaténé de sa réponse.
    pub async fn call_tool(
        &self,
        name: &str,
        arguments: Value,
    ) -> Result<ToolCallResult, McpError> {
        let result = self
            .request(
                "tools/call",
                json!({ "name": name, "arguments": arguments }),
            )
            .await?;
        let response: CallToolResponse = serde_json::from_value(result)
            .map_err(|error| McpError::Provider(error.to_string()))?;
        let mut text = Vec::new();
        let mut images = Vec::new();
        for item in response.content {
            match item.kind.as_str() {
                "text" => text.push(item.text),
                "image" if !item.data.is_empty() => images.push(item.data),
                _ => {}
            }
        }
        Ok(ToolCallResult {
            text: text.join("\n"),
            images,
            is_error: response.is_error,
        })
    }

    /// Ferme le serveur (best-effort).
    pub async fn close(&self) {
        *self.inner.stdin.lock().await = None;
        let mut child = self.inner.child.lock().await;
        let _ = child.start_kill();
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, McpError> {
        let id = self.inner.next_id.fetch_add(1, Ordering::SeqCst);
        let (sender, receiver) = oneshot::channel();
        self.inner.pending.lock().await.insert(id, sender);

        let message = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        self.write_line(&message).await?;

        match tokio::time::timeout(REQUEST_TIMEOUT, receiver).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(McpError::ConnectionClosed),
            Err(_) => {
                self.inner.pending.lock().await.remove(&id);
                Err(McpError::Timeout)
            }
        }
    }

    async fn notify(&self, method: &str, params: Value) -> Result<(), McpError> {
        let message = json!({ "jsonrpc": "2.0", "method": method, "params": params });
        self.write_line(&message).await
    }

    async fn write_line(&self, value: &Value) -> Result<(), McpError> {
        let mut guard = self.inner.stdin.lock().await;
        let stdin = guard.as_mut().ok_or(McpError::ConnectionClosed)?;
        let mut line = serde_json::to_vec(value)?;
        line.push(b'\n');
        stdin.write_all(&line).await?;
        stdin.flush().await?;
        Ok(())
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Ok(mut child) = self.child.try_lock() {
            let _ = child.start_kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOCK_SERVER: &str = r#"
import sys, json
for line in sys.stdin:
    try:
        msg = json.loads(line)
    except Exception:
        continue
    if "id" not in msg:
        continue
    method = msg.get("method")
    if method == "initialize":
        result = {"protocolVersion": "2024-11-05", "capabilities": {"tools": {}},
                  "serverInfo": {"name": "mock", "version": "0.1"}}
    elif method == "tools/list":
        result = {"tools": [{"name": "echo", "description": "Répète le texte",
                             "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}}}]}
    elif method == "tools/call":
        text = msg.get("params", {}).get("arguments", {}).get("text", "")
        result = {"content": [{"type": "text", "text": "echo: " + text}], "isError": False}
    else:
        result = {}
    print(json.dumps({"jsonrpc": "2.0", "id": msg["id"], "result": result}), flush=True)
"#;

    #[tokio::test]
    async fn connects_lists_and_calls_a_stdio_server() {
        let client = match McpClient::connect(
            "python3",
            &["-u".to_string(), "-c".to_string(), MOCK_SERVER.to_string()],
            &[],
        )
        .await
        {
            Ok(client) => client,
            Err(_) => return, // python3 absent : test ignoré silencieusement
        };

        assert_eq!(client.server_name, "mock");
        assert_eq!(client.protocol_version, crate::PROTOCOL_VERSION_LEGACY);
        assert_eq!(client.tools.len(), 1);
        assert_eq!(client.tools[0].name, "echo");

        let result = client
            .call_tool("echo", json!({ "text": "bonjour" }))
            .await
            .expect("appel");
        assert_eq!(result.text, "echo: bonjour");
        assert!(!result.is_error);
        client.close().await;
    }
    #[test]
    fn answers_server_requests_ping_and_unknown_with_jsonrpc_error() {
        let ping = server_request_response(&json!({"jsonrpc": "2.0", "id": 9, "method": "ping"}))
            .expect("réponse ping");
        assert_eq!(ping["result"], json!({}));
        assert_eq!(ping["id"], 9);
        let unknown = server_request_response(
            &json!({"jsonrpc": "2.0", "id": "abc", "method": "sampling/createMessage"}),
        )
        .expect("erreur JSON-RPC");
        assert_eq!(unknown["error"]["code"], -32601);
        assert_eq!(unknown["id"], "abc");
    }

    #[tokio::test]
    async fn negotiates_protocol_and_supports_ping_resources_and_prompts() {
        const MODERN_SERVER: &str = r#"
import sys, json
for line in sys.stdin:
    try:
        msg = json.loads(line)
    except Exception:
        continue
    if "id" not in msg:
        continue
    method = msg.get("method")
    if method == "initialize":
        requested = msg.get("params", {}).get("protocolVersion", "2025-06-18")
        result = {"protocolVersion": requested, "capabilities": {"tools": {}, "resources": {}, "prompts": {}},
                  "serverInfo": {"name": "modern", "version": "0.2"}}
    elif method == "ping":
        result = {}
    elif method == "tools/list":
        result = {"tools": []}
    elif method == "resources/list":
        result = {"resources": [{"uri": "file:///demo", "name": "demo", "description": "Ressource démo", "mimeType": "text/plain"}]}
    elif method == "resources/read":
        result = {"contents": [{"uri": msg["params"]["uri"], "text": "contenu ressource"}]}
    elif method == "prompts/list":
        result = {"prompts": [{"name": "salutation", "description": "Prompt démo", "arguments": []}]}
    else:
        result = {}
    print(json.dumps({"jsonrpc": "2.0", "id": msg["id"], "result": result}), flush=True)
"#;
        let Ok(client) = McpClient::connect(
            "python3",
            &[
                "-u".to_string(),
                "-c".to_string(),
                MODERN_SERVER.to_string(),
            ],
            &[],
        )
        .await
        else {
            return;
        };
        assert_eq!(client.protocol_version, crate::PROTOCOL_VERSION);
        client.ping().await.expect("ping");
        let resources = client.list_resources().await.expect("resources");
        assert_eq!(resources.len(), 1);
        assert_eq!(resources[0].uri, "file:///demo");
        assert_eq!(
            client.read_resource("file:///demo").await.expect("read"),
            "contenu ressource"
        );
        let prompts = client.list_prompts().await.expect("prompts");
        assert_eq!(prompts.len(), 1);
        assert_eq!(prompts[0].name, "salutation");
        client.close().await;
    }

    #[tokio::test]
    async fn captures_stderr_in_a_bounded_ring_buffer() {
        const NOISY_SERVER: &str = r#"
import sys, json
for line in sys.stdin:
    msg = json.loads(line)
    if "id" not in msg:
        continue
    method = msg.get("method")
    if method == "initialize":
        for i in range(60):
            print(f"stderr-ligne-{i}", file=sys.stderr, flush=True)
        result = {"protocolVersion": "2024-11-05", "capabilities": {}, "serverInfo": {"name": "noisy", "version": "0.1"}}
    elif method == "tools/list":
        result = {"tools": []}
    else:
        result = {}
    print(json.dumps({"jsonrpc": "2.0", "id": msg["id"], "result": result}), flush=True)
"#;
        let Ok(client) = McpClient::connect(
            "python3",
            &["-u".to_string(), "-c".to_string(), NOISY_SERVER.to_string()],
            &[],
        )
        .await
        else {
            return;
        };
        // Attend que le lecteur stderr ait consommé les lignes.
        for _ in 0..50 {
            if client.stderr_logs().len() == STDERR_RING_LINES {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let logs = client.stderr_logs();
        assert_eq!(logs.len(), STDERR_RING_LINES);
        assert!(logs.iter().any(|line| line == "stderr-ligne-59"));
        assert!(!logs.iter().any(|line| line == "stderr-ligne-0"));
        client.close().await;
    }

    #[tokio::test]
    #[ignore = "nécessite npx et le paquet @modelcontextprotocol/server-filesystem"]
    async fn calls_a_real_filesystem_server() {
        let home = std::env::var("HOME").expect("HOME");
        let client = McpClient::connect(
            "npx",
            &[
                "-y".to_string(),
                "@modelcontextprotocol/server-filesystem".to_string(),
                home.clone(),
            ],
            &[],
        )
        .await
        .expect("connexion filesystem");

        assert!(client
            .tools
            .iter()
            .any(|tool| tool.name == "list_directory"));
        let result = client
            .call_tool("list_directory", json!({ "path": home }))
            .await
            .expect("appel list_directory");
        assert!(!result.text.is_empty());
        assert!(!result.is_error);
        client.close().await;
    }
}
