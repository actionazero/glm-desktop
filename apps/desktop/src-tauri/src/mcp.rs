//! Gestion des connexions MCP (stdio ou streamable HTTP).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use glm_mcp::{McpClient, McpError, McpHttpClient, McpPrompt, McpTool, ToolCallResult};

#[derive(Clone)]
pub enum McpHandle {
    Stdio(Arc<McpClient>),
    Http(Arc<McpHttpClient>),
}

impl McpHandle {
    pub fn tools(&self) -> Vec<McpTool> {
        match self {
            McpHandle::Stdio(client) => client.tools.clone(),
            McpHandle::Http(client) => client.tools.clone(),
        }
    }

    pub fn server_name(&self) -> String {
        match self {
            McpHandle::Stdio(client) => client.server_name.clone(),
            McpHandle::Http(client) => client.server_name.clone(),
        }
    }

    pub async fn call_tool(
        &self,
        name: &str,
        arguments: serde_json::Value,
    ) -> Result<ToolCallResult, McpError> {
        match self {
            McpHandle::Stdio(client) => client.call_tool(name, arguments).await,
            McpHandle::Http(client) => client.call_tool(name, arguments).await,
        }
    }

    pub fn stderr_logs(&self) -> Vec<String> {
        match self {
            McpHandle::Stdio(client) => client.stderr_logs(),
            McpHandle::Http(_) => Vec::new(),
        }
    }

    pub async fn ping(&self) -> Result<(), McpError> {
        match self {
            McpHandle::Stdio(client) => client.ping().await,
            McpHandle::Http(client) => client.ping().await,
        }
    }

    pub async fn read_resource(&self, uri: &str) -> Result<String, McpError> {
        match self {
            McpHandle::Stdio(client) => client.read_resource(uri).await,
            McpHandle::Http(client) => client.read_resource(uri).await,
        }
    }

    pub async fn list_prompts(&self) -> Result<Vec<McpPrompt>, McpError> {
        match self {
            McpHandle::Stdio(client) => client.list_prompts().await,
            McpHandle::Http(client) => client.list_prompts().await,
        }
    }

    pub async fn close(&self) {
        match self {
            McpHandle::Stdio(client) => client.close().await,
            McpHandle::Http(client) => client.close().await,
        }
    }
}

#[derive(Default)]
pub struct McpManager {
    clients: Mutex<HashMap<String, Arc<McpHandle>>>,
    offline: Mutex<HashSet<String>>,
    generation: AtomicU64,
}

impl McpManager {
    pub fn client(&self, id: &str) -> Option<Arc<McpHandle>> {
        self.clients
            .lock()
            .ok()
            .and_then(|clients| clients.get(id).cloned())
    }

    pub fn insert(&self, id: String, client: Arc<McpHandle>) {
        if let Ok(mut clients) = self.clients.lock() {
            clients.insert(id.clone(), client);
        }
        if let Ok(mut offline) = self.offline.lock() {
            offline.remove(&id);
        }
        self.generation.fetch_add(1, Ordering::Relaxed);
    }

    /// Compteur de génération incrémenté à chaque changement des outils MCP.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    pub fn is_offline(&self, id: &str) -> bool {
        self.offline
            .lock()
            .map(|offline| offline.contains(id))
            .unwrap_or(false)
    }

    pub fn set_offline(&self, id: &str, offline: bool) {
        if let Ok(mut set) = self.offline.lock() {
            if offline {
                set.insert(id.to_string());
            } else {
                set.remove(id);
            }
        }
    }

    pub fn tools(&self) -> Vec<(String, Vec<McpTool>)> {
        self.clients
            .lock()
            .map(|clients| {
                clients
                    .iter()
                    .map(|(id, client)| (id.clone(), client.tools()))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn remove(&self, id: &str) -> Option<Arc<McpHandle>> {
        if let Ok(mut offline) = self.offline.lock() {
            offline.remove(id);
        }
        let removed = self
            .clients
            .lock()
            .ok()
            .and_then(|mut clients| clients.remove(id));
        if removed.is_some() {
            self.generation.fetch_add(1, Ordering::Relaxed);
        }
        removed
    }

    pub async fn close_all(&self) {
        let clients: Vec<Arc<McpHandle>> = match self.clients.lock() {
            Ok(mut clients) => clients.drain().map(|(_, client)| client).collect(),
            Err(_) => Vec::new(),
        };
        for client in clients {
            client.close().await;
        }
        self.generation.fetch_add(1, Ordering::Relaxed);
    }
}
