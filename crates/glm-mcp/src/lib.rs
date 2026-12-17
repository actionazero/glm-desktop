//! Client et serveur MCP (Model Context Protocol) de GLM Desktop.
//!
//! M3 implémente le transport **stdio** (JSON-RPC 2.0), le plus répandu pour
//! les serveurs locaux. Le transport HTTP/streamable suivra avec le reste de
//! l'écosystème ; voir `docs/DECISIONS.md`.

pub mod client;
pub mod http;
pub mod server;

pub use client::{McpClient, McpTool, ToolCallResult};
pub use http::McpHttpClient;
pub use server::serve_stdio;

/// Version du protocole MCP annoncée par le client et le serveur.
pub const PROTOCOL_VERSION: &str = "2025-06-18";
/// Version historique toujours acceptée pour compatibilité.
pub const PROTOCOL_VERSION_LEGACY: &str = "2024-11-05";

/// Négocie la version du protocole : accepte 2025-06-18 et 2024-11-05,
/// retombe sur la version courante pour une demande absente/inconnue.
pub fn negotiate_protocol_version(requested: Option<&str>) -> &'static str {
    match requested {
        Some(PROTOCOL_VERSION_LEGACY) => PROTOCOL_VERSION_LEGACY,
        _ => PROTOCOL_VERSION,
    }
}

/// Ressource exposée par un serveur MCP (`resources/list`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpResource {
    pub uri: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, rename = "mimeType")]
    pub mime_type: Option<String>,
}

/// Prompt exposé par un serveur MCP (`prompts/list`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpPrompt {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub arguments: serde_json::Value,
}

#[derive(Debug, thiserror::Error)]
pub enum McpError {
    #[error("processus MCP : {0}")]
    Io(#[from] std::io::Error),
    #[error("message JSON-RPC invalide : {0}")]
    Json(#[from] serde_json::Error),
    #[error("transport HTTP MCP : {0}")]
    Http(#[from] reqwest::Error),
    #[error("le serveur MCP ne répond pas (délai dépassé)")]
    Timeout,
    #[error("connexion MCP fermée")]
    ConnectionClosed,
    #[error("serveur MCP : {0}")]
    Provider(String),
}
