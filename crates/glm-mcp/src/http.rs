//! Client MCP « streamable HTTP » (JSON-RPC sur POST, réponses JSON ou SSE).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::sync::Mutex;

use crate::{
    negotiate_protocol_version, McpError, McpPrompt, McpResource, McpTool, ToolCallResult,
    PROTOCOL_VERSION,
};

#[derive(Debug, Clone, serde::Deserialize)]
struct ToolList {
    #[serde(default)]
    tools: Vec<McpTool>,
}

#[derive(Debug, serde::Deserialize)]
struct ContentItem {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    data: String,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CallToolResponse {
    #[serde(default)]
    content: Vec<ContentItem>,
    #[serde(default)]
    is_error: bool,
}

pub struct McpHttpClient {
    http: reqwest::Client,
    url: String,
    headers: Vec<(String, String)>,
    session: Mutex<Option<String>>,
    next_id: AtomicU64,
    timeout: Duration,
    pub tools: Vec<McpTool>,
    pub server_name: String,
    pub server_version: String,
    pub protocol_version: String,
}

impl McpHttpClient {
    pub async fn connect(
        url: &str,
        headers: &[(String, String)],
        timeout_secs: u64,
    ) -> Result<Self, McpError> {
        let timeout = Duration::from_secs(timeout_secs.clamp(1, 600));
        let client = Self {
            http: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(8))
                .timeout(timeout)
                .build()?,
            url: url.trim().to_string(),
            headers: headers.to_vec(),
            session: Mutex::new(None),
            next_id: AtomicU64::new(1),
            timeout,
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
            .await?
            .ok_or_else(|| McpError::Provider("réponse initialize vide".into()))?;

        let mut client = client;
        client.protocol_version =
            negotiate_protocol_version(init.get("protocolVersion").and_then(Value::as_str))
                .to_string();
        if let Some(info) = init.get("serverInfo") {
            client.server_name = info
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("MCP HTTP")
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
        let tools = client
            .request("tools/list", json!({}))
            .await?
            .ok_or_else(|| McpError::Provider("réponse tools/list vide".into()))?;
        let parsed: ToolList =
            serde_json::from_value(tools).map_err(|error| McpError::Provider(error.to_string()))?;
        client.tools = parsed.tools;
        Ok(client)
    }

    pub async fn ping(&self) -> Result<(), McpError> {
        self.request("ping", json!({})).await.map(|_| ())
    }

    pub async fn list_tools(&self) -> Result<Vec<McpTool>, McpError> {
        let tools = self
            .request("tools/list", json!({}))
            .await?
            .ok_or_else(|| McpError::Provider("réponse vide".into()))?;
        let parsed: ToolList =
            serde_json::from_value(tools).map_err(|error| McpError::Provider(error.to_string()))?;
        Ok(parsed.tools)
    }

    pub async fn list_resources(&self) -> Result<Vec<McpResource>, McpError> {
        let value = self
            .request("resources/list", json!({}))
            .await?
            .ok_or_else(|| McpError::Provider("réponse vide".into()))?;
        let resources = value.get("resources").cloned().unwrap_or_else(|| json!([]));
        serde_json::from_value(resources).map_err(|error| McpError::Provider(error.to_string()))
    }

    pub async fn read_resource(&self, uri: &str) -> Result<String, McpError> {
        let value = self
            .request("resources/read", json!({ "uri": uri }))
            .await?
            .ok_or_else(|| McpError::Provider("réponse vide".into()))?;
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

    pub async fn list_prompts(&self) -> Result<Vec<McpPrompt>, McpError> {
        let value = self
            .request("prompts/list", json!({}))
            .await?
            .ok_or_else(|| McpError::Provider("réponse vide".into()))?;
        let prompts = value.get("prompts").cloned().unwrap_or_else(|| json!([]));
        serde_json::from_value(prompts).map_err(|error| McpError::Provider(error.to_string()))
    }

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
            .await?
            .ok_or_else(|| McpError::Provider("réponse vide".into()))?;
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

    pub async fn close(&self) {}

    async fn notify(&self, method: &str, params: Value) -> Result<(), McpError> {
        let body = json!({ "jsonrpc": "2.0", "method": method, "params": params });
        let mut request = self
            .http
            .post(&self.url)
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json")
            .json(&body);
        if let Some(session) = self.session.lock().await.clone() {
            request = request.header("Mcp-Session-Id", session);
        }
        for (key, value) in &self.headers {
            request = request.header(key, value);
        }
        let response = request.send().await?;
        if !response.status().is_success() && response.status().as_u16() != 202 {
            return Err(McpError::Provider(format!(
                "notification MCP HTTP : {}",
                response.status()
            )));
        }
        Ok(())
    }

    async fn request(&self, method: &str, params: Value) -> Result<Option<Value>, McpError> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let body = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        let mut request = self
            .http
            .post(&self.url)
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json")
            .json(&body);
        if let Some(session) = self.session.lock().await.clone() {
            request = request.header("Mcp-Session-Id", session);
        }
        for (key, value) in &self.headers {
            request = request.header(key, value);
        }

        let response = request.send().await?;
        if let Some(session) = response
            .headers()
            .get("mcp-session-id")
            .and_then(|value| value.to_str().ok())
        {
            *self.session.lock().await = Some(session.to_string());
        }
        let status = response.status();
        if !status.is_success() {
            let detail = response.text().await.unwrap_or_default();
            return Err(McpError::Provider(format!(
                "MCP HTTP {status} — {}",
                detail.chars().take(300).collect::<String>()
            )));
        }

        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string();

        if content_type.contains("text/event-stream") {
            let mut stream = response.bytes_stream();
            let mut buffer = String::new();
            loop {
                let next = tokio::time::timeout(self.timeout, stream.next()).await;
                let Some(chunk) = (match next {
                    Ok(chunk) => chunk,
                    Err(_) => return Err(McpError::Timeout),
                }) else {
                    break;
                };
                let bytes = chunk?;
                buffer.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(position) = buffer.find('\n') {
                    let line: String = buffer.drain(..=position).collect();
                    if let Some(result) = parse_sse_line(line.trim(), id)? {
                        return Ok(Some(result));
                    }
                }
            }
            let rest = buffer.trim();
            if !rest.is_empty() {
                if let Some(result) = parse_sse_line(rest, id)? {
                    return Ok(Some(result));
                }
            }
            Err(McpError::Provider("flux SSE terminé sans réponse".into()))
        } else {
            let value: Value = response.json().await?;
            if let Some(error) = value.get("error") {
                return Err(McpError::Provider(
                    error
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("erreur MCP HTTP")
                        .to_string(),
                ));
            }
            if value.get("id").and_then(Value::as_u64) == Some(id) || value.get("result").is_some()
            {
                Ok(value.get("result").cloned())
            } else {
                Ok(None)
            }
        }
    }
}

fn parse_sse_line(line: &str, id: u64) -> Result<Option<Value>, McpError> {
    let Some(payload) = line.strip_prefix("data:") else {
        return Ok(None);
    };
    let payload = payload.trim();
    if payload.is_empty() {
        return Ok(None);
    }
    let value: Value = serde_json::from_str(payload)?;
    if value.get("id").and_then(Value::as_u64) != Some(id) {
        return Ok(None);
    }
    if let Some(error) = value.get("error") {
        return Err(McpError::Provider(
            error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("erreur MCP HTTP")
                .to_string(),
        ));
    }
    Ok(value.get("result").cloned())
}

/// Le client est déjà `Send + Sync` via ses champs.
pub type SharedMcpHttpClient = Arc<McpHttpClient>;
