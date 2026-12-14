//! Abstraction multi-providers : trait unique et catalogue de modèles normalisé.

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::sampling::{SamplingCapabilities, SamplingOptions};
use crate::{ChatEvent, LlmError, Message, ToolDefinition};

pub type ChatStream = mpsc::UnboundedReceiver<ChatEvent>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    #[serde(rename = "ollama")]
    Ollama,
    #[serde(rename = "openai")]
    OpenAiCompat,
    #[serde(rename = "anthropic")]
    Anthropic,
    #[serde(rename = "google")]
    Google,
    /// Studio local Unsloth (API OpenAI-compatible, outils désactivés côté
    /// serveur avec `enable_tools: false`).
    #[serde(rename = "unsloth")]
    Unsloth,
}

/// Modèle exposé par un provider (enrichi par le catalogue local).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub name: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub parameter_size: String,
    #[serde(default)]
    pub quantization: String,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub context_length: Option<u32>,
    #[serde(default)]
    pub vision: bool,
    #[serde(default)]
    pub tools: bool,
    /// Prix indicatifs en dollars par million de tokens.
    #[serde(default)]
    pub price_in: Option<f64>,
    #[serde(default)]
    pub price_out: Option<f64>,
    /// Chargé en mémoire côté studio (Unsloth : `loaded` dans `/v1/models`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loaded: Option<bool>,
}

impl ModelInfo {
    pub fn simple(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }
}

/// Configuration d'un provider (la clé n'est jamais sérialisée vers l'UI).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub protocol: Protocol,
    pub base_url: String,
    #[serde(skip_serializing, default)]
    pub api_key: Option<String>,
    /// Fenêtre de contexte demandée (tokens), utilisée par Ollama (`num_ctx`).
    #[serde(default)]
    pub num_ctx: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderHealth {
    pub latency_ms: u128,
    pub version: Option<String>,
    pub models: usize,
}

#[async_trait]
pub trait Provider: Send + Sync {
    fn protocol(&self) -> Protocol;
    fn base_url(&self) -> String;
    async fn list_models(&self) -> Result<Vec<ModelInfo>, LlmError>;

    /// Paramètres réellement transmissibles par ce provider.
    fn sampling_capabilities(&self) -> SamplingCapabilities {
        SamplingCapabilities::for_protocol(self.protocol())
    }

    /// Chat avec les options d'échantillonnage par défaut (comportement
    /// historique de l'application desktop).
    async fn chat(
        &self,
        model: &str,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        self.chat_with_options(model, messages, tools, SamplingOptions::default(), cancel)
            .await
    }

    /// Chat en transmettant explicitement les options d'échantillonnage.
    async fn chat_with_options(
        &self,
        model: &str,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError>;

    async fn test_connection(&self) -> Result<ProviderHealth, LlmError>;

    /// Vrai si le provider expose des embeddings (`/v1/embeddings`).
    fn supports_embeddings(&self) -> bool {
        false
    }

    /// Calcule des embeddings pour chaque entrée, dans l'ordre.
    ///
    /// Refus explicite par défaut : un provider sans endpoint d'embeddings ne
    /// fabrique jamais de vecteurs silencieusement.
    async fn embed(&self, model: &str, _inputs: Vec<String>) -> Result<Vec<Vec<f32>>, LlmError> {
        Err(LlmError::Provider(format!(
            "Embeddings non pris en charge par ce provider ({model})."
        )))
    }
}

/// Construit le client correspondant au protocole configuré.
pub fn build(config: &ProviderConfig) -> Arc<dyn Provider> {
    match config.protocol {
        Protocol::Ollama => Arc::new(crate::ollama::OllamaProvider::new(
            &config.base_url,
            config.api_key.clone(),
            config.num_ctx,
        )),
        Protocol::OpenAiCompat => Arc::new(crate::openai::OpenAiProvider::new(
            &config.base_url,
            config.api_key.clone(),
        )),
        Protocol::Anthropic => Arc::new(crate::anthropic::AnthropicProvider::new(
            &config.base_url,
            config.api_key.clone(),
        )),
        Protocol::Google => Arc::new(crate::google::GoogleProvider::new(
            &config.base_url,
            config.api_key.clone(),
        )),
        Protocol::Unsloth => Arc::new(crate::unsloth::UnslothProvider::new(
            &config.base_url,
            config.api_key.clone(),
        )),
    }
}

/// Convertit un message normalisé en contenu OpenAI (texte + images).
pub(crate) fn openai_content(message: &Message) -> serde_json::Value {
    if message.images.is_empty() {
        return serde_json::Value::String(message.content.clone());
    }
    let mut parts = vec![serde_json::json!({
        "type": "text",
        "text": message.content
    })];
    for image in &message.images {
        parts.push(serde_json::json!({
            "type": "image_url",
            "image_url": { "url": format!("data:image/png;base64,{image}") }
        }));
    }
    serde_json::Value::Array(parts)
}

pub(crate) fn trim_trailing_slash(url: &str) -> String {
    url.trim_end_matches('/').to_string()
}

/// Extrait les vecteurs d'une réponse `/v1/embeddings` (`data[].embedding`),
/// en respectant `index` lorsqu'il est fourni.
pub(crate) fn parse_embedding_vectors(
    payload: &serde_json::Value,
) -> Result<Vec<Vec<f32>>, LlmError> {
    let entries = payload
        .get("data")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| LlmError::Provider("Réponse d'embeddings sans tableau `data`.".into()))?;
    let mut indexed: Vec<(usize, Vec<f32>)> = Vec::with_capacity(entries.len());
    for (position, entry) in entries.iter().enumerate() {
        let vector = entry
            .get("embedding")
            .and_then(serde_json::Value::as_array)
            .and_then(|values| {
                values
                    .iter()
                    .map(|value| value.as_f64().map(|number| number as f32))
                    .collect::<Option<Vec<f32>>>()
            })
            .ok_or_else(|| {
                LlmError::Provider("Vecteur d'embedding invalide dans la réponse.".into())
            })?;
        let index = entry
            .get("index")
            .and_then(serde_json::Value::as_u64)
            .map(|value| value as usize)
            .unwrap_or(position);
        indexed.push((index, vector));
    }
    indexed.sort_by_key(|(index, _)| *index);
    Ok(indexed.into_iter().map(|(_, vector)| vector).collect())
}
