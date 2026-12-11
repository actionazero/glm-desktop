//! État partagé de l'application.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use glm_llm::ollama::{OllamaClient, DEFAULT_BASE_URL};
use glm_memory::Db;
use tokio_util::sync::CancellationToken;

use crate::fleet::FleetManager;
use crate::mcp::McpManager;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub ollama: Arc<OllamaClient>,
    /// Générations en cours, indexées par identifiant de session.
    pub generations: Arc<Mutex<HashMap<String, CancellationToken>>>,
    /// Connexions MCP actives.
    pub mcp: Arc<McpManager>,
    /// Exécutions d'agents en cours.
    pub fleet: Arc<FleetManager>,
}

impl AppState {
    pub fn new(db: Db) -> Self {
        let base_url = std::env::var("OLLAMA_HOST")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());

        Self {
            db: Arc::new(db),
            ollama: Arc::new(OllamaClient::new(Some(base_url))),
            generations: Arc::new(Mutex::new(HashMap::new())),
            mcp: Arc::new(McpManager::default()),
            fleet: Arc::new(FleetManager::default()),
        }
    }
}
