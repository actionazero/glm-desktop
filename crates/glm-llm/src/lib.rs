//! Providers LLM (Ollama local, cloud opt-in), streaming et tool-calling.
//!
//! Implémenté au jalon M1 : client Ollama `/api/chat`, événements de stream.

/// Rôles normalisés d'un message de chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}
