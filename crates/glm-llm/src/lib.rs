//! Providers LLM (Ollama local, Unsloth Studio local, cloud opt-in),
//! streaming et tool-calling.
//!
//! M1 implémente le client Ollama : `/api/chat` en NDJSON streamé, `/api/tags`
//! pour la liste des modèles. Les providers cloud arrivent au jalon M3.
//! v2.3.0 ajoute Unsloth Studio : API OpenAI-compatible locale
//! (`/v1/models`, `/v1/chat/completions`, `/v1/embeddings`).

pub mod anthropic;
pub mod google;
pub mod ollama;
pub mod openai;
pub mod provider;
pub mod sampling;
pub mod unsloth;

pub use sampling::{SamplingCapabilities, SamplingOptions};

use serde::{Deserialize, Serialize};

/// Rôles normalisés d'un message de chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

/// Message envoyé au modèle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
    /// Images jointes (base64), uniquement sur les messages utilisateur.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

impl Message {
    pub fn tool_result(call: &ToolCall, content: impl Into<String>) -> Self {
        Self {
            role: Role::Tool,
            content: content.into(),
            images: Vec::new(),
            tool_calls: Vec::new(),
            tool_call_id: Some(call.id.clone()),
            tool_name: Some(call.name.clone()),
        }
    }

    pub fn assistant_tool_calls(content: impl Into<String>, calls: Vec<ToolCall>) -> Self {
        Self {
            role: Role::Assistant,
            content: content.into(),
            images: Vec::new(),
            tool_calls: calls,
            tool_call_id: None,
            tool_name: None,
        }
    }
}

impl Message {
    pub fn new(role: Role, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            images: Vec::new(),
            tool_calls: Vec::new(),
            tool_call_id: None,
            tool_name: None,
        }
    }

    pub fn system(content: impl Into<String>) -> Self {
        Self::new(Role::System, content)
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self::new(Role::User, content)
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new(Role::Assistant, content)
    }
}

/// Consommation de tokens rapportée par le provider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub prompt_tokens: u32,
    pub eval_tokens: u32,
}

/// Événement normalisé d'un stream de chat, identique quel que soit le provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ChatEvent {
    Token {
        delta: String,
    },
    Thinking {
        delta: String,
    },
    ToolCall {
        id: String,
        name: String,
        arguments: serde_json::Value,
    },
    Done {
        usage: Usage,
        stopped: bool,
    },
    Error {
        message: String,
    },
}

/// Erreur de la couche LLM.
#[derive(Debug, thiserror::Error)]
pub enum LlmError {
    #[error("requête HTTP : {0}")]
    Http(#[from] reqwest::Error),
    #[error("réponse illisible : {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Provider(String),
    /// 401/403 : clé absente ou refusée, à reconfigurer.
    #[error("{0}")]
    Unauthorized(String),
    /// Le serveur local ne répond pas (connexion refusée, DNS, timeout).
    #[error("{0}")]
    Unreachable(String),
    /// Modèle absent ou non chargé côté serveur.
    #[error("{0}")]
    ModelNotLoaded(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_serializes_role_in_lowercase() {
        let message = Message::user("bonjour");
        let value = serde_json::to_value(&message).expect("sérialisation");
        assert_eq!(value["role"], "user");
        assert_eq!(value["content"], "bonjour");
    }

    #[test]
    fn chat_event_is_tagged_and_camel_case() {
        let event = ChatEvent::Token {
            delta: "salut".into(),
        };
        let value = serde_json::to_value(&event).expect("sérialisation");
        assert_eq!(value["type"], "token");
        assert_eq!(value["delta"], "salut");

        let done = ChatEvent::Done {
            usage: Usage {
                prompt_tokens: 12,
                eval_tokens: 34,
            },
            stopped: false,
        };
        let value = serde_json::to_value(&done).expect("sérialisation");
        assert_eq!(value["type"], "done");
        assert_eq!(value["usage"]["promptTokens"], 12);
    }
}
