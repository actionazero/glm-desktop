//! Abstraction multi-providers : trait unique et catalogue de modèles normalisé.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::sampling::{SamplingCapabilities, SamplingOptions};
use crate::{ChatEvent, LlmError, Message, ToolDefinition};

pub type ChatStream = mpsc::UnboundedReceiver<ChatEvent>;
static SHARED_HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

/// Client HTTP partagé par tous les providers : pool de connexions, HTTP/2,
/// keep-alive et TCP_NODELAY réutilisés entre les tours et les consultations.
pub fn shared_http_client() -> reqwest::Client {
    SHARED_HTTP_CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(10))
                .pool_idle_timeout(Duration::from_secs(300))
                .pool_max_idle_per_host(16)
                .tcp_nodelay(true)
                .tcp_keepalive(Duration::from_secs(60))
                // HTTP/2 (ALPN) : multiplexage et compression d'en-têtes HPACK
                // pour les providers cloud, avec repli HTTP/1.1 automatique.
                .http2_adaptive_window(true)
                .http2_keep_alive_interval(Duration::from_secs(30))
                .http2_keep_alive_while_idle(true)
                .build()
                .expect("client HTTP partagé")
        })
        .clone()
}

/// Tampon de lignes réutilisable pour les flux SSE et NDJSON : les octets
/// reçus sont accumulés sans conversion UTF-8 du chunk entier ; seule la ligne
/// complète est décodée puis consommée.
#[derive(Default)]
pub struct LineBuffer {
    bytes: Vec<u8>,
}

impl LineBuffer {
    pub fn push(&mut self, chunk: &[u8]) {
        self.bytes.extend_from_slice(chunk);
    }

    /// Ligne complète suivante (sans `\n` ni `\r`), ou `None` si le chunk ne
    /// contient pas encore de fin de ligne.
    pub fn next_line(&mut self) -> Option<String> {
        let position = self.bytes.iter().position(|byte| *byte == b'\n')?;
        let text = String::from_utf8_lossy(&self.bytes[..position])
            .trim()
            .to_string();
        self.bytes.drain(..=position);
        Some(text)
    }

    /// Fin de flux non terminée par un saut de ligne.
    pub fn take_remainder(&mut self) -> Option<String> {
        if self.bytes.is_empty() {
            return None;
        }
        let text = String::from_utf8_lossy(&self.bytes).trim().to_string();
        self.bytes.clear();
        (!text.is_empty()).then_some(text)
    }
}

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
    /// Maintien du modèle et du cache KV/prompt Ollama entre les tours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_alive: Option<String>,
    /// Nombre de jetons brouillon par pas (`draft_num_predict`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft_num_predict: Option<u32>,
    /// Alias de modèles Ollama préparés avec un brouillon séparé
    /// (`glm-spec-*` → modèle de base).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_aliases: Vec<(String, String)>,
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

    /// Variante sans copie de l'historique ni des outils : les providers
    /// natifs sérialisent la requête avant de lancer la tâche réseau, de sorte
    /// que l'`Arc` est relâché dès le retour du flux. Le comportement par
    /// défaut reste compatible avec les implémentations de test.
    async fn chat_shared(
        &self,
        model: &str,
        messages: Arc<Vec<Message>>,
        tools: Arc<Vec<ToolDefinition>>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        self.chat_with_options(
            model,
            (*messages).clone(),
            (*tools).clone(),
            options,
            cancel,
        )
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
}

/// Construit le client correspondant au protocole configuré.
pub fn build(config: &ProviderConfig) -> Arc<dyn Provider> {
    match config.protocol {
        Protocol::Ollama => Arc::new(crate::ollama::OllamaProvider::with_runtime(
            &config.base_url,
            config.api_key.clone(),
            config.num_ctx,
            config.keep_alive.clone(),
            config.draft_num_predict,
            config.model_aliases.clone(),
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
