//! Providers LLM (Ollama local, cloud opt-in), streaming et tool-calling.
//!
//! M1 implémente le client Ollama : `/api/chat` en NDJSON streamé, `/api/tags`
//! pour la liste des modèles. Les providers cloud arrivent au jalon M3.

pub mod anthropic;
pub mod google;
pub mod ollama;
pub mod openai;
pub mod provider;
pub mod sampling;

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
    /// Tokens d'entrée totaux facturés (hors cache si le provider les sépare).
    pub prompt_tokens: u32,
    pub eval_tokens: u32,
    /// Tokens d'entrée servis depuis le cache de prompt (OpenAI/Anthropic/Gemini).
    #[serde(default)]
    pub cached_tokens: u32,
    /// Tokens écrits dans le cache Anthropic (`cache_creation_input_tokens`).
    #[serde(default)]
    pub cache_creation_tokens: u32,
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
                cached_tokens: 0,
                cache_creation_tokens: 0,
            },
            stopped: false,
        };
        let value = serde_json::to_value(&done).expect("sérialisation");
        assert_eq!(value["type"], "done");
        assert_eq!(value["usage"]["promptTokens"], 12);
    }

    #[test]
    fn prepared_tool_payload_reuses_protocol_specific_schemas() {
        let tools = vec![
            ToolDefinition {
                name: "read_file".into(),
                description: "Lit".into(),
                parameters: serde_json::json!({ "type": "object" }),
            },
            ToolDefinition {
                name: "write_file".into(),
                description: "Écrit".into(),
                parameters: serde_json::json!({ "type": "object" }),
            },
        ];
        let prepared = crate::provider::PreparedToolPayload::default();
        let first = prepared.openai_tools(&tools);
        let second = prepared.openai_tools(&tools);
        assert_eq!(first, second);
        assert_eq!(first[0]["function"]["name"], "read_file");
        let anthropic = prepared.anthropic_tools(&tools);
        assert!(anthropic[0].get("cache_control").is_none());
        assert_eq!(anthropic[1]["cache_control"]["type"], "ephemeral");
        assert_eq!(
            prepared.google_tools(&tools)[0]["functionDeclarations"][1]["name"],
            "write_file"
        );
        assert_eq!(
            prepared.ollama_tools(&tools).expect("ollama")[0]["function"]["name"],
            "read_file"
        );
    }

    #[test]
    fn line_buffer_reassembles_split_utf8_lines() {
        let mut buffer = crate::provider::LineBuffer::default();
        let payload = "data: {\"texte\":\"été\"}\n\ndata: [DONE]\nreste";
        for chunk in payload.as_bytes().chunks(5) {
            buffer.push(chunk);
        }
        let mut lines = Vec::new();
        while let Some(line) = buffer.next_line() {
            lines.push(line);
        }
        assert_eq!(lines[0], "data: {\"texte\":\"été\"}");
        assert_eq!(lines[1], "");
        assert_eq!(lines[2], "data: [DONE]");
        assert_eq!(buffer.take_remainder().as_deref(), Some("reste"));
        assert!(buffer.take_remainder().is_none());
    }
}
