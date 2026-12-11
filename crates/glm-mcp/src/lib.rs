//! Client MCP (stdio, HTTP) et serveur MCP exposant les outils de GLM.
//!
//! Implémenté au jalon M3.

/// Transport d'un serveur MCP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Stdio,
    Http,
}
