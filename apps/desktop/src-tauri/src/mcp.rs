//! Gestion des connexions MCP (un processus par serveur configuré).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use glm_mcp::McpClient;

#[derive(Default)]
pub struct McpManager {
    clients: Mutex<HashMap<String, Arc<McpClient>>>,
}

impl McpManager {
    pub fn client(&self, id: &str) -> Option<Arc<McpClient>> {
        self.clients
            .lock()
            .ok()
            .and_then(|clients| clients.get(id).cloned())
    }

    pub fn insert(&self, id: String, client: Arc<McpClient>) {
        if let Ok(mut clients) = self.clients.lock() {
            clients.insert(id, client);
        }
    }

    pub fn remove(&self, id: &str) -> Option<Arc<McpClient>> {
        self.clients
            .lock()
            .ok()
            .and_then(|mut clients| clients.remove(id))
    }

    /// Ferme tous les serveurs (arrêt de l'application).
    pub async fn close_all(&self) {
        let clients: Vec<Arc<McpClient>> = match self.clients.lock() {
            Ok(mut clients) => clients.drain().map(|(_, client)| client).collect(),
            Err(_) => Vec::new(),
        };
        for client in clients {
            client.close().await;
        }
    }
}
