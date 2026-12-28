//! Client Ollama : streaming NDJSON de `/api/chat` et liste des modèles.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio_util::sync::CancellationToken;

use crate::provider::{
    ChatStream, LineBuffer, ModelInfo, PreparedToolPayload, Protocol, Provider, ProviderHealth,
};
use crate::sampling::SamplingOptions;
use crate::{ChatEvent, LlmError, Message, Role, ToolDefinition, Usage};

pub const DEFAULT_BASE_URL: &str = "http://127.0.0.1:11434";
/// Fenêtre de contexte par défaut : assez large pour un usage conversationnel
/// courant, sans dépasser la plupart des modèles locaux.
pub const DEFAULT_NUM_CTX: u32 = 32_768;
/// Plafond de sécurité pour l'agrandissement automatique.
pub const MAX_NUM_CTX: u32 = 262_144;
const MIN_NUM_CTX: u32 = 512;
const MAX_CTX_ATTEMPTS: u32 = 4;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ModelDetails {
    #[serde(default)]
    parameter_size: String,
    #[serde(default)]
    quantization_level: String,
    #[serde(default)]
    family: String,
    #[serde(default)]
    context_length: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TagEntry {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    details: ModelDetails,
    /// Capacités déclarées par Ollama (`vision`, `tools`, `thinking`…).
    #[serde(default)]
    capabilities: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct TagsResponse {
    #[serde(default)]
    models: Vec<TagEntry>,
}

#[derive(Debug, Serialize)]
struct ChatRequestBody<'a> {
    model: &'a str,
    messages: &'a [serde_json::Value],
    stream: bool,
    options: ChatOptions,
    #[serde(skip_serializing_if = "Option::is_none")]
    think: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    keep_alive: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Serialize)]
struct ChatOptions {
    temperature: f64,
    num_ctx: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    num_predict: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    stop: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    presence_penalty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frequency_penalty: Option<f64>,
    /// Jetons brouillon du décodage spéculatif (`draft_num_predict`).
    #[serde(skip_serializing_if = "Option::is_none")]
    draft_num_predict: Option<u32>,
}

impl ChatOptions {
    /// Traduit les options normalisées en options natives Ollama.
    ///
    /// Sans `temperature` demandée, la valeur historique 0.7 est conservée :
    /// le chat desktop garde exactement le même comportement.
    fn from_sampling(options: &SamplingOptions, num_ctx: u32) -> Self {
        Self {
            temperature: options.temperature.unwrap_or(0.7),
            num_ctx,
            top_p: options.top_p,
            num_predict: options.max_tokens,
            stop: options.stop.clone(),
            seed: options.seed,
            presence_penalty: options.presence_penalty,
            frequency_penalty: options.frequency_penalty,
            draft_num_predict: options.draft_num_predict,
        }
    }
}

#[derive(Debug, Deserialize, Default)]
struct OllamaMessage {
    #[serde(default)]
    content: String,
    #[serde(default)]
    thinking: String,
    #[serde(default)]
    tool_calls: Vec<OllamaToolCall>,
}

#[derive(Debug, Deserialize, Default)]
struct OllamaToolCall {
    #[serde(default)]
    id: String,
    #[serde(default)]
    function: OllamaFunction,
}

#[derive(Debug, Deserialize, Default)]
struct OllamaFunction {
    #[serde(default)]
    name: String,
    #[serde(default)]
    arguments: serde_json::Value,
}

#[derive(Debug, Deserialize, Default)]
struct OllamaChunk {
    #[serde(default)]
    message: Option<OllamaMessage>,
    #[serde(default)]
    done: bool,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    prompt_eval_count: Option<u32>,
    #[serde(default)]
    eval_count: Option<u32>,
}

/// Client HTTP minimal pour un serveur Ollama local.
#[derive(Debug, Clone)]
pub struct OllamaClient {
    base_url: String,
    http: reqwest::Client,
    num_ctx: u32,
}

impl OllamaClient {
    pub fn new(base_url: Option<String>) -> Self {
        Self::with_num_ctx(base_url, None)
    }

    /// Construit un client avec une fenêtre de contexte explicite.
    pub fn with_num_ctx(base_url: Option<String>, num_ctx: Option<u32>) -> Self {
        let base_url = base_url
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
        let base_url = base_url.trim_end_matches('/').to_string();
        let http = crate::provider::shared_http_client();
        let num_ctx = num_ctx
            .unwrap_or(DEFAULT_NUM_CTX)
            .clamp(MIN_NUM_CTX, MAX_NUM_CTX);
        Self {
            base_url,
            http,
            num_ctx,
        }
    }

    pub fn num_ctx(&self) -> u32 {
        self.num_ctx
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Vrai si le serveur Ollama répond.
    pub async fn ping(&self) -> bool {
        match self
            .http
            .get(format!("{}/api/tags", self.base_url))
            .send()
            .await
        {
            Ok(response) => response.status().is_success(),
            Err(_) => false,
        }
    }

    /// Liste les modèles installés (vide si Ollama est injoignable).
    pub async fn list_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
        let response = self
            .http
            .get(format!("{}/api/tags", self.base_url))
            .send()
            .await?
            .error_for_status()?;
        let tags: TagsResponse = response.json().await?;
        Ok(tags
            .models
            .into_iter()
            .map(|entry| ModelInfo {
                name: entry.name,
                size: entry.size,
                parameter_size: entry.details.parameter_size,
                quantization: entry.details.quantization_level,
                family: entry.details.family,
                context_length: entry.details.context_length,
                vision: entry.capabilities.iter().any(|value| value == "vision"),
                tools: entry.capabilities.iter().any(|value| value == "tools"),
                ..ModelInfo::default()
            })
            .collect())
    }

    /// Lit le Modelfile effectif d'un modèle (`/api/show`).
    pub async fn modelfile(&self, model: &str) -> Result<String, LlmError> {
        let response = self
            .http
            .post(format!("{}/api/show", self.base_url))
            .json(&serde_json::json!({ "model": model }))
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            let detail = response.text().await.unwrap_or_default();
            return Err(LlmError::Provider(format!(
                "Ollama /api/show {model} a répondu {status} — {detail}"
            )));
        }
        let body: serde_json::Value = response.json().await?;
        let modelfile = body
            .get("modelfile")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        if modelfile.trim().is_empty() {
            return Err(LlmError::Provider(format!(
                "Modelfile introuvable pour {model}."
            )));
        }
        Ok(modelfile)
    }

    /// Démarre une génération et renvoie le flux d'événements normalisés.
    ///
    /// L'abandon du [`CancellationToken`] interrompt la requête HTTP, puis émet
    /// un `Done { stopped: true }` pour que l'appelant persiste le texte partiel.
    pub fn spawn_chat(
        self: Arc<Self>,
        model: String,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
        cancel: CancellationToken,
    ) -> UnboundedReceiver<ChatEvent> {
        self.spawn_chat_with_options(model, messages, tools, SamplingOptions::default(), cancel)
    }

    /// Variante avec options d'échantillonnage explicites.
    pub fn spawn_chat_with_options(
        self: Arc<Self>,
        model: String,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> UnboundedReceiver<ChatEvent> {
        let (converted, tool_payload) = prepare_ollama_payload(&messages, &tools);
        self.spawn_chat_prepared(model, converted, tool_payload, options, cancel)
    }

    /// Variante sans copie de l'historique : la requête est convertie en JSON
    /// avant le lancement de la tâche réseau.
    pub fn spawn_chat_shared(
        self: Arc<Self>,
        model: String,
        messages: &[Message],
        tools: &[ToolDefinition],
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> UnboundedReceiver<ChatEvent> {
        let (converted, tool_payload) = prepare_ollama_payload(messages, tools);
        self.spawn_chat_prepared(model, converted, tool_payload, options, cancel)
    }

    fn spawn_chat_prepared(
        self: Arc<Self>,
        model: String,
        converted: Vec<serde_json::Value>,
        tool_payload: Option<Vec<serde_json::Value>>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> UnboundedReceiver<ChatEvent> {
        let (sender, receiver) = unbounded_channel();
        tokio::spawn(async move {
            if let Err(error) = self
                .stream_chat_prepared(&model, converted, tool_payload, &options, &cancel, &sender)
                .await
            {
                let _ = sender.send(ChatEvent::Error {
                    message: error.to_string(),
                });
            }
        });
        receiver
    }

    async fn stream_chat_prepared(
        &self,
        model: &str,
        converted: Vec<serde_json::Value>,
        tool_payload: Option<Vec<serde_json::Value>>,
        sampling: &SamplingOptions,
        cancel: &CancellationToken,
        sender: &UnboundedSender<ChatEvent>,
    ) -> Result<(), LlmError> {
        let mut num_ctx = self.num_ctx;
        let mut attempts = 0;
        let response = loop {
            let body = ChatRequestBody {
                model,
                messages: &converted,
                stream: true,
                options: ChatOptions::from_sampling(sampling, num_ctx),
                think: sampling.think,
                keep_alive: sampling.keep_alive.clone(),
                tools: tool_payload.clone(),
            };
            eprintln!("OLLAMA_CHAT model={model} num_ctx={num_ctx}");
            let response = self
                .http
                .post(format!("{}/api/chat", self.base_url))
                .json(&body)
                .send()
                .await?;

            let status = response.status();
            if status.is_success() {
                break response;
            }

            let detail = response.text().await.unwrap_or_default();
            if is_context_overflow(&detail) && attempts < MAX_CTX_ATTEMPTS {
                let next = num_ctx.saturating_mul(2).min(MAX_NUM_CTX);
                if next > num_ctx {
                    eprintln!(
                        "OLLAMA_NUM_CTX_OVERFLOW model={model} from={num_ctx} to={next} detail={detail}"
                    );
                    num_ctx = next;
                    attempts += 1;
                    continue;
                }
            }
            if is_context_overflow(&detail) {
                let model_limit =
                    ollama_model_context_length(&self.http, &self.base_url, model).await;
                return Err(LlmError::Provider(context_overflow_message(
                    model,
                    num_ctx,
                    model_limit,
                    &detail,
                )));
            }
            return Err(LlmError::Provider(format!(
                "Ollama a répondu {status} — {detail}"
            )));
        };

        let mut stream = response.bytes_stream();
        let mut buffer = LineBuffer::default();
        let mut usage = Usage::default();
        let mut done_sent = false;

        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    if !done_sent {
                        let _ = sender.send(ChatEvent::Done { usage, stopped: true });
                    }
                    return Ok(());
                }
                next = stream.next() => {
                    let Some(chunk) = next else { break };
                    let bytes = match chunk {
                        Ok(bytes) => bytes,
                        Err(error) => {
                            if cancel.is_cancelled() {
                                let _ = sender.send(ChatEvent::Done { usage, stopped: true });
                                return Ok(());
                            }
                            return Err(error.into());
                        }
                    };
                    buffer.push(&bytes);

                    while let Some(line) = buffer.next_line() {
                        for event in parse_line(&line)? {
                            if let ChatEvent::Done { usage: reported, .. } = &event {
                                usage = *reported;
                                done_sent = true;
                            }
                            let _ = sender.send(event);
                        }
                    }
                }
            }
        }

        if let Some(rest) = buffer.take_remainder() {
            for event in parse_line(&rest)? {
                if let ChatEvent::Done {
                    usage: reported, ..
                } = &event
                {
                    usage = *reported;
                    done_sent = true;
                }
                let _ = sender.send(event);
            }
        }

        if !done_sent {
            let _ = sender.send(ChatEvent::Done {
                usage,
                stopped: cancel.is_cancelled(),
            });
        }

        Ok(())
    }
}

/// Prépare les messages et outils Ollama en JSON, sans retenir les `Message`.
fn prepare_ollama_payload(
    messages: &[Message],
    tools: &[ToolDefinition],
) -> (Vec<serde_json::Value>, Option<Vec<serde_json::Value>>) {
    let converted = messages.iter().map(ollama_message).collect();
    let tool_payload = (!tools.is_empty()).then(|| {
        tools
            .iter()
            .map(|tool| {
                serde_json::json!({
                    "type": "function",
                    "function": {
                        "name": tool.name,
                        "description": tool.description,
                        "parameters": tool.parameters,
                    }
                })
            })
            .collect()
    });
    (converted, tool_payload)
}

/// Convertit une ligne NDJSON d'Ollama en événements normalisés.
fn ollama_message(message: &Message) -> serde_json::Value {
    if message.role == Role::Tool {
        return serde_json::json!({
            "role": "tool",
            "content": message.content,
            "tool_name": message.tool_name,
        });
    }
    if !message.tool_calls.is_empty() {
        return serde_json::json!({
            "role": "assistant",
            "content": message.content,
            "tool_calls": message
                .tool_calls
                .iter()
                .map(|call| serde_json::json!({
                    "function": { "name": call.name, "arguments": call.arguments }
                }))
                .collect::<Vec<_>>(),
        });
    }
    let role = match message.role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::Tool => "tool",
    };
    let mut value = serde_json::json!({ "role": role, "content": message.content });
    if !message.images.is_empty() {
        value["images"] = serde_json::json!(message.images);
    }
    value
}

/// Détecte les erreurs de fenêtre de contexte renvoyées par Ollama.
///
/// Lorsqu'un prompt dépasse `num_ctx`, Ollama tronque la liste des messages
/// avant de rendre le template de chat. Le template Qwen3.5 lève alors
/// « No user query found in messages » : c'est aussi un dépassement de
/// contexte, qui doit déclencher l'agrandissement automatique de `num_ctx`.
pub fn is_context_overflow(detail: &str) -> bool {
    let detail = detail.to_lowercase();
    detail.contains("exceeds the available context size")
        || detail.contains("exceeds the context length")
        || detail.contains("input length exceeds the context")
        || detail.contains("context length exceeded")
        || (detail.contains("context") && detail.contains("exceed"))
        || detail.contains("no user query found in messages")
}

/// Limite de contexte annoncée par Ollama pour ce modèle, si disponible.
async fn ollama_model_context_length(
    http: &reqwest::Client,
    base_url: &str,
    model: &str,
) -> Option<u32> {
    let response = http
        .post(format!("{base_url}/api/show"))
        .json(&serde_json::json!({ "model": model }))
        .send()
        .await
        .ok()?;
    let value: serde_json::Value = response.json().await.ok()?;
    value
        .get("model_info")
        .and_then(serde_json::Value::as_object)
        .and_then(|info| {
            info.iter()
                .find(|(key, _)| key.ends_with(".context_length"))
                .and_then(|(_, value)| value.as_u64())
        })
        .map(|value| value as u32)
}

/// Message d'erreur actionnable quand `num_ctx` ne suffit toujours pas.
fn context_overflow_message(
    model: &str,
    num_ctx: u32,
    model_limit: Option<u32>,
    detail: &str,
) -> String {
    let limit = match model_limit {
        Some(limit) => format!("limite du modèle : {limit} tokens"),
        None => format!("plafond de l'application : {MAX_NUM_CTX} tokens"),
    };
    format!(
        "Contexte trop grand pour le modèle « {model} » : Ollama a refusé la requête \
         même avec une fenêtre de {num_ctx} tokens ({limit}). Augmentez « Taille du contexte \
         (tokens) » dans Réglages → Modèles ou réduisez la conversation. Détail Ollama : {detail}"
    )
}

fn parse_line(line: &str) -> Result<Vec<ChatEvent>, LlmError> {
    let line = line.trim();
    if line.is_empty() {
        return Ok(Vec::new());
    }

    let chunk: OllamaChunk = serde_json::from_str(line)?;

    if let Some(error) = chunk.error {
        return Err(LlmError::Provider(error));
    }

    // Ollama peut renvoyer `done: true` **et** les `tool_calls` dans le même
    // message final. On traite donc le message avant le `Done`.
    let mut events = Vec::new();
    if let Some(message) = chunk.message {
        if !message.thinking.is_empty() {
            events.push(ChatEvent::Thinking {
                delta: message.thinking,
            });
        }
        if !message.content.is_empty() {
            events.push(ChatEvent::Token {
                delta: message.content,
            });
        }
        for (index, call) in message.tool_calls.into_iter().enumerate() {
            if call.function.name.is_empty() {
                continue;
            }
            let id = if call.id.trim().is_empty() {
                format!("{}-{index}", call.function.name)
            } else {
                call.id
            };
            events.push(ChatEvent::ToolCall {
                id,
                name: call.function.name,
                arguments: call.function.arguments,
            });
        }
    }

    if chunk.done {
        events.push(ChatEvent::Done {
            usage: Usage {
                prompt_tokens: chunk.prompt_eval_count.unwrap_or(0),
                eval_tokens: chunk.eval_count.unwrap_or(0),
                cached_tokens: 0,
                cache_creation_tokens: 0,
            },
            stopped: false,
        });
    }
    Ok(events)
}

fn short_slug(value: &str, max: usize) -> String {
    let slug: String = value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = slug.trim_matches('-').replace("--", "-");
    trimmed.chars().take(max).collect::<String>()
}

/// Nom déterministe du modèle dérivé embarquant un brouillon séparé.
fn speculative_alias_name(base: &str, draft: &str, tokens: u32) -> String {
    format!(
        "glm-spec-{}-{}-d{tokens}",
        short_slug(base, 24),
        short_slug(draft, 20)
    )
}

/// Extrait le chemin du blob GGUF depuis le Modelfile d'un modèle brouillon.
fn draft_blob_from_modelfile(modelfile: &str) -> Option<String> {
    modelfile.lines().find_map(|line| {
        let trimmed = line.trim();
        let path = trimmed.strip_prefix("FROM ")?.trim();
        (!path.is_empty() && !path.starts_with("http")).then(|| path.to_string())
    })
}

/// Construit le Modelfile du modèle dérivé : conserve le modèle cible (toutes
/// ses lignes FROM/TEMPLATE/RENDERER/PARSER/LICENCE) et remplace le brouillon
/// et `draft_num_predict`.
fn build_speculative_modelfile(base_modelfile: &str, draft_blob: &str, tokens: u32) -> String {
    let mut lines: Vec<String> = base_modelfile
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !(trimmed.starts_with("DRAFT ") || trimmed.starts_with("PARAMETER draft_num_predict"))
        })
        .map(str::to_string)
        .collect();
    let insertion = lines
        .iter()
        .rposition(|line| line.trim_start().starts_with("FROM "))
        .map(|index| index + 1)
        .unwrap_or(0);
    lines.insert(insertion, format!("DRAFT {draft_blob}"));
    lines.insert(
        insertion + 1,
        format!("PARAMETER draft_num_predict {tokens}"),
    );
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Crée (ou réutilise) un modèle dérivé Ollama embarquant le brouillon séparé
/// `draft` avec `draft_num_predict = tokens`. Retourne le nom de l'alias.
pub async fn ensure_speculative_alias(
    base_url: &str,
    model: &str,
    draft: &str,
    tokens: u32,
) -> Result<String, String> {
    let base_url = base_url.trim_end_matches('/').to_string();
    let client = OllamaClient::new(Some(base_url.clone()));
    let draft_blob = if Path::new(draft).is_file() {
        draft.to_string()
    } else {
        let draft_modelfile = client
            .modelfile(draft)
            .await
            .map_err(|error| error.to_string())?;
        draft_blob_from_modelfile(&draft_modelfile)
            .ok_or_else(|| "brouillon sans chemin de blob FROM exploitable".to_string())?
    };
    let alias = speculative_alias_name(model, draft, tokens);
    if let Ok(existing) = client.modelfile(&alias).await {
        if existing.contains(&format!("DRAFT {draft_blob}")) {
            return Ok(alias);
        }
    }
    let base_modelfile = client
        .modelfile(model)
        .await
        .map_err(|error| error.to_string())?;
    let modelfile = build_speculative_modelfile(&base_modelfile, &draft_blob, tokens);
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "glm-spec-{}-{unique}.Modelfile",
        std::process::id()
    ));
    std::fs::write(&path, modelfile).map_err(|error| error.to_string())?;
    let output = tokio::process::Command::new("ollama")
        .args(["create", alias.as_str(), "-f"])
        .arg(&path)
        .env("OLLAMA_HOST", &base_url)
        .output()
        .await;
    let _ = std::fs::remove_file(&path);
    let output = output.map_err(|error| format!("ollama create indisponible : {error}"))?;
    if output.status.success() {
        Ok(alias)
    } else {
        Err(format!(
            "ollama create a échoué : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Implémentation du trait `Provider` pour Ollama (aucune régression).
#[derive(Clone)]
pub struct OllamaProvider {
    client: Arc<OllamaClient>,
    base_url: String,
    keep_alive: Option<String>,
    draft_num_predict: Option<u32>,
    aliases: HashMap<String, String>,
}

impl OllamaProvider {
    pub fn new(base_url: &str, _api_key: Option<String>, num_ctx: Option<u32>) -> Self {
        Self::with_runtime(base_url, _api_key, num_ctx, None, None, Vec::new())
    }

    pub fn with_runtime(
        base_url: &str,
        _api_key: Option<String>,
        num_ctx: Option<u32>,
        keep_alive: Option<String>,
        draft_num_predict: Option<u32>,
        model_aliases: Vec<(String, String)>,
    ) -> Self {
        let base_url = base_url.trim_end_matches('/').to_string();
        Self {
            client: Arc::new(OllamaClient::with_num_ctx(Some(base_url.clone()), num_ctx)),
            base_url,
            keep_alive: keep_alive.filter(|value| !value.trim().is_empty()),
            draft_num_predict,
            aliases: model_aliases.into_iter().collect(),
        }
    }
}

impl OllamaProvider {
    fn effective_request(
        &self,
        model: &str,
        options: SamplingOptions,
    ) -> (String, SamplingOptions) {
        let mut options = options;
        if options.keep_alive.is_none() {
            options.keep_alive = self.keep_alive.clone();
        }
        if options.draft_num_predict.is_none() {
            options.draft_num_predict = self.draft_num_predict;
        }
        let effective_model = self
            .aliases
            .get(model)
            .cloned()
            .unwrap_or_else(|| model.to_string());
        (effective_model, options)
    }
}

#[async_trait::async_trait]
impl Provider for OllamaProvider {
    fn protocol(&self) -> Protocol {
        Protocol::Ollama
    }

    fn base_url(&self) -> String {
        self.base_url.clone()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
        self.client.list_models().await
    }

    async fn chat_with_options(
        &self,
        model: &str,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        let (effective_model, options) = self.effective_request(model, options);
        let (converted, tool_payload) = prepare_ollama_payload(&messages, &tools);
        Ok(self.client.clone().spawn_chat_prepared(
            effective_model,
            converted,
            tool_payload,
            options,
            cancel,
        ))
    }

    async fn chat_shared(
        &self,
        model: &str,
        messages: Arc<Vec<Message>>,
        tools: Arc<Vec<ToolDefinition>>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        let (effective_model, options) = self.effective_request(model, options);
        let (converted, tool_payload) = prepare_ollama_payload(&messages, &tools);
        Ok(self.client.clone().spawn_chat_prepared(
            effective_model,
            converted,
            tool_payload,
            options,
            cancel,
        ))
    }

    async fn chat_shared_prepared(
        &self,
        model: &str,
        messages: Arc<Vec<Message>>,
        tools: Arc<Vec<ToolDefinition>>,
        prepared: Option<&PreparedToolPayload>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        let (effective_model, options) = self.effective_request(model, options);
        let converted: Vec<serde_json::Value> = messages.iter().map(ollama_message).collect();
        let tool_payload = match prepared {
            Some(prepared) => prepared.ollama_tools(&tools),
            None => prepare_ollama_payload(&messages, &tools).1,
        };
        Ok(self.client.clone().spawn_chat_prepared(
            effective_model,
            converted,
            tool_payload,
            options,
            cancel,
        ))
    }

    async fn test_connection(&self) -> Result<ProviderHealth, LlmError> {
        let started = std::time::Instant::now();
        let models = self.client.list_models().await?;
        Ok(ProviderHealth {
            latency_ms: started.elapsed().as_millis(),
            version: None,
            models: models.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_content_token() {
        let events =
            parse_line(r#"{"message":{"role":"assistant","content":"Bonjour"},"done":false}"#)
                .expect("parsing");
        assert_eq!(
            events,
            vec![ChatEvent::Token {
                delta: "Bonjour".into()
            }]
        );
    }

    #[test]
    fn parses_thinking_token() {
        let events = parse_line(
            r#"{"message":{"role":"assistant","content":"","thinking":"je réfléchis"}}"#,
        )
        .expect("parsing");
        assert_eq!(
            events,
            vec![ChatEvent::Thinking {
                delta: "je réfléchis".into()
            }]
        );
    }

    #[test]
    fn parses_done_with_usage() {
        let events =
            parse_line(r#"{"done":true,"prompt_eval_count":18,"eval_count":42}"#).expect("parsing");
        assert_eq!(
            events,
            vec![ChatEvent::Done {
                usage: Usage {
                    prompt_tokens: 18,
                    eval_tokens: 42,
                    cached_tokens: 0,
                    cache_creation_tokens: 0,
                },
                stopped: false
            }]
        );
    }

    #[test]
    fn parses_tool_calls_in_the_final_done_chunk() {
        let events = parse_line(
            r#"{"message":{"role":"assistant","content":"","tool_calls":[{"id":"call_1","function":{"index":0,"name":"read_file","arguments":{"path":"notes.txt"}}}]},"done":true,"done_reason":"stop","prompt_eval_count":232,"eval_count":41}"#,
        )
        .expect("parsing");
        assert_eq!(
            events,
            vec![
                ChatEvent::ToolCall {
                    id: "call_1".into(),
                    name: "read_file".into(),
                    arguments: serde_json::json!({"path": "notes.txt"}),
                },
                ChatEvent::Done {
                    usage: Usage {
                        prompt_tokens: 232,
                        eval_tokens: 41,
                        cached_tokens: 0,
                        cache_creation_tokens: 0,
                    },
                    stopped: false
                },
            ]
        );
    }

    #[test]
    fn generates_a_stable_tool_call_id_when_ollama_omits_it() {
        let events = parse_line(
            r#"{"message":{"tool_calls":[{"function":{"name":"list_files","arguments":{}}}]},"done":true}"#,
        )
        .expect("parsing");
        assert_eq!(
            events[0],
            ChatEvent::ToolCall {
                id: "list_files-0".into(),
                name: "list_files".into(),
                arguments: serde_json::json!({}),
            }
        );
    }

    #[test]
    fn reports_provider_errors() {
        let error = parse_line(r#"{"error":"model not found"}"#).expect_err("erreur attendue");
        assert!(error.to_string().contains("model not found"));
    }

    #[test]
    fn ignores_empty_lines() {
        assert!(parse_line("   ").expect("parsing").is_empty());
    }

    #[test]
    fn parses_tags_response() {
        let tags: TagsResponse = serde_json::from_str(
            r#"{"models":[{"name":"qwen2.5:1.5b","size":986000000,
                "details":{"parameter_size":"1.5B","quantization_level":"Q4_K_M","family":"qwen2"}}]}"#,
        )
        .expect("tags");
        assert_eq!(tags.models.len(), 1);
        assert_eq!(tags.models[0].details.parameter_size, "1.5B");
    }

    #[test]
    fn normalizes_base_url() {
        let client = OllamaClient::new(Some("http://localhost:11434/".into()));
        assert_eq!(client.base_url(), "http://localhost:11434");
    }

    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Petit serveur HTTP qui capture le corps des requêtes puis répond.
    fn mock_ollama(
        responses: Vec<(u16, &'static str)>,
    ) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("port libre");
        let address = listener.local_addr().expect("adresse");
        let handle = std::thread::spawn(move || {
            let mut bodies = Vec::new();
            for (status, body) in responses {
                let (mut stream, _) = listener.accept().expect("connexion");
                let mut buffer = Vec::new();
                let mut chunk = [0u8; 1024];
                let (header_end, content_length) = loop {
                    let read = stream.read(&mut chunk).expect("lecture");
                    if read == 0 {
                        break (0, 0);
                    }
                    buffer.extend_from_slice(&chunk[..read]);
                    let text = String::from_utf8_lossy(&buffer).to_string();
                    if let Some(position) = text.find("\r\n\r\n") {
                        let headers = &text[..position];
                        let length = headers
                            .lines()
                            .find_map(|line| {
                                let (name, value) = line.split_once(':')?;
                                if name.eq_ignore_ascii_case("content-length") {
                                    value.trim().parse::<usize>().ok()
                                } else {
                                    None
                                }
                            })
                            .unwrap_or(0);
                        break (position + 4, length);
                    }
                };
                while buffer.len() < header_end + content_length {
                    let read = stream.read(&mut chunk).expect("lecture corps");
                    if read == 0 {
                        break;
                    }
                    buffer.extend_from_slice(&chunk[..read]);
                }
                bodies.push(String::from_utf8_lossy(&buffer[header_end..]).to_string());
                let reason = if status == 200 { "OK" } else { "Bad Request" };
                let response = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).expect("réponse");
            }
            bodies
        });
        (format!("http://{address}"), handle)
    }

    async fn collect(client: Arc<OllamaClient>, model: &str) -> (String, Option<String>) {
        let mut receiver = client.spawn_chat(
            model.to_string(),
            vec![Message::user("Bonjour")],
            Vec::new(),
            CancellationToken::new(),
        );
        let mut text = String::new();
        let mut error = None;
        while let Some(event) = receiver.recv().await {
            match event {
                ChatEvent::Token { delta } => text.push_str(&delta),
                ChatEvent::Done { .. } => break,
                ChatEvent::Error { message } => {
                    error = Some(message);
                    break;
                }
                _ => {}
            }
        }
        (text, error)
    }

    #[tokio::test]
    async fn injects_num_ctx_in_native_request() {
        let ok = "{\"message\":{\"role\":\"assistant\",\"content\":\"OK\"},\"done\":false}\n{\"done\":true,\"prompt_eval_count\":3,\"eval_count\":1}\n";
        let (base, server) = mock_ollama(vec![(200, ok)]);
        let client = Arc::new(OllamaClient::with_num_ctx(Some(base), Some(8192)));
        let (text, error) = collect(client, "qwen2.5:1.5b").await;
        let bodies = server.join().expect("serveur");
        assert!(error.is_none(), "erreur : {error:?}");
        assert_eq!(text, "OK");
        assert!(
            bodies[0].contains("\"num_ctx\":8192"),
            "corps : {}",
            bodies[0]
        );
        assert!(bodies[0].contains("\"options\""));
    }

    #[tokio::test]
    async fn sampling_options_are_written_to_the_native_request() {
        let ok = "{\"message\":{\"role\":\"assistant\",\"content\":\"OK\"},\"done\":false}\n{\"done\":true}\n";
        let (base, server) = mock_ollama(vec![(200, ok)]);
        let client = Arc::new(OllamaClient::with_num_ctx(Some(base), Some(4096)));
        let options = SamplingOptions {
            temperature: Some(0.25),
            top_p: Some(0.5),
            max_tokens: Some(77),
            stop: vec!["FIN".into()],
            seed: Some(123),
            presence_penalty: Some(0.5),
            frequency_penalty: Some(-0.25),
            think: Some(false),
            keep_alive: Some("30m".into()),
            draft_num_predict: Some(4),
        };
        let mut receiver = client.spawn_chat_with_options(
            "qwen2.5:1.5b".into(),
            vec![Message::user("Bonjour")],
            Vec::new(),
            options,
            CancellationToken::new(),
        );
        while let Some(event) = receiver.recv().await {
            if matches!(event, ChatEvent::Done { .. } | ChatEvent::Error { .. }) {
                break;
            }
        }
        let bodies = server.join().expect("serveur");
        let body = &bodies[0];
        assert!(body.contains("\"temperature\":0.25"), "corps : {body}");
        assert!(body.contains("\"top_p\":0.5"), "corps : {body}");
        assert!(body.contains("\"num_predict\":77"), "corps : {body}");
        assert!(body.contains("\"stop\":[\"FIN\"]"), "corps : {body}");
        assert!(body.contains("\"seed\":123"), "corps : {body}");
        assert!(body.contains("\"presence_penalty\":0.5"), "corps : {body}");
        assert!(
            body.contains("\"frequency_penalty\":-0.25"),
            "corps : {body}"
        );
        assert!(body.contains("\"think\":false"), "corps : {body}");
        assert!(body.contains("\"keep_alive\":\"30m\""), "corps : {body}");
        assert!(body.contains("\"draft_num_predict\":4"), "corps : {body}");
    }

    #[test]
    fn speculative_modelfile_and_alias_are_deterministic() {
        let base = "# commentaire\nFROM /blobs/base\nDRAFT /blobs/old-draft\nFROM /blobs/vision\nTEMPLATE {{ .Prompt }}\nPARAMETER temperature 1\nPARAMETER draft_num_predict 3\nLICENSE \"MIT\"\n";
        let built = build_speculative_modelfile(base, "/blobs/lfm3", 4);
        assert!(!built.contains("/blobs/old-draft"), "{built}");
        assert!(built.contains("DRAFT /blobs/lfm3"), "{built}");
        assert!(built.contains("PARAMETER draft_num_predict 4"), "{built}");
        assert!(!built.contains("PARAMETER draft_num_predict 3"), "{built}");
        assert!(built.contains("FROM /blobs/base"), "{built}");
        assert!(built.contains("FROM /blobs/vision"), "{built}");
        assert!(built.contains("TEMPLATE {{ .Prompt }}"), "{built}");
        assert_eq!(
            draft_blob_from_modelfile("# Modelfile\nFROM /home/x/blob\nTEMPLATE x\n"),
            Some("/home/x/blob".to_string())
        );
        assert_eq!(
            speculative_alias_name("gemma4:e2b", "lfm3:1.7b", 4),
            "glm-spec-gemma4-e2b-lfm3-1-7b-d4"
        );
    }

    #[tokio::test]
    async fn doubles_num_ctx_on_template_error_over_32k() {
        let truncated = "{\"error\":\"While executing CallExpression at line 79, column 24 in source:\\n...\\nError: Jinja Exception: No user query found in messages.\"}";
        let ok = "{\"message\":{\"role\":\"assistant\",\"content\":\"OK\"},\"done\":false}\n{\"done\":true}\n";
        let (base, server) = mock_ollama(vec![(500, truncated), (200, ok)]);
        let client = Arc::new(OllamaClient::with_num_ctx(Some(base), Some(32768)));
        let (text, error) = collect(client, "gemma4:e2b").await;
        let bodies = server.join().expect("serveur");
        assert!(error.is_none(), "erreur : {error:?}");
        assert_eq!(text, "OK");
        assert_eq!(bodies.len(), 2);
        assert!(
            bodies[0].contains("\"num_ctx\":32768"),
            "corps 1 : {}",
            bodies[0]
        );
        assert!(
            bodies[1].contains("\"num_ctx\":65536"),
            "corps 2 : {}",
            bodies[1]
        );
    }

    #[tokio::test]
    async fn doubles_num_ctx_when_context_is_exceeded() {
        let overflow = "{\"error\":\"the input length exceeds the available context size\"}";
        let ok = "{\"message\":{\"role\":\"assistant\",\"content\":\"OK\"},\"done\":false}\n{\"done\":true}\n";
        let (base, server) = mock_ollama(vec![(400, overflow), (200, ok)]);
        let client = Arc::new(OllamaClient::with_num_ctx(Some(base), Some(1024)));
        let (text, error) = collect(client, "qwen2.5:1.5b").await;
        let bodies = server.join().expect("serveur");
        assert!(error.is_none(), "erreur : {error:?}");
        assert_eq!(text, "OK");
        assert_eq!(bodies.len(), 2);
        assert!(
            bodies[0].contains("\"num_ctx\":1024"),
            "corps 1 : {}",
            bodies[0]
        );
        assert!(
            bodies[1].contains("\"num_ctx\":2048"),
            "corps 2 : {}",
            bodies[1]
        );
    }

    #[test]
    fn parses_ollama_capabilities_and_context_length() {
        let payload = r#"{"models":[{"name":"vision-tools:latest","size":1,
            "details":{"parameter_size":"7B","quantization_level":"Q4","family":"llama","context_length":131072},
            "capabilities":["completion","vision","tools"]}]}"#;
        let tags: TagsResponse = serde_json::from_str(payload).expect("tags");
        let entry = &tags.models[0];
        assert_eq!(entry.details.context_length, Some(131_072));
        assert!(entry.capabilities.iter().any(|value| value == "vision"));
        assert!(entry.capabilities.iter().any(|value| value == "tools"));
    }

    #[test]
    fn detects_context_overflow_errors() {
        assert!(is_context_overflow(
            "{\"error\":\"the input length exceeds the available context size\"}"
        ));
        assert!(is_context_overflow("context length exceeded"));
        assert!(is_context_overflow(
            "Error: Jinja Exception: No user query found in messages."
        ));
        assert!(!is_context_overflow("model not found"));
        let message = context_overflow_message("qwen3:8b", 32768, Some(32768), "détail");
        assert!(message.contains("Taille du contexte"));
        assert!(message.contains("32768"));
        assert!(message.contains("limite du modèle"));
        let message = context_overflow_message("qwen3:8b", 32768, None, "détail");
        assert!(message.contains("plafond de l'application"));
    }

    #[tokio::test]
    #[ignore = "nécessite un serveur Ollama local avec au moins un modèle"]
    async fn streams_from_a_live_ollama() {
        use crate::Message;

        let client = std::sync::Arc::new(OllamaClient::new(None));
        let models = client.list_models().await.expect("liste des modèles");
        assert!(!models.is_empty(), "aucun modèle installé");

        let model = std::env::var("GLM_TEST_MODEL").unwrap_or_else(|_| models[0].name.clone());
        let mut receiver = client.spawn_chat(
            model,
            vec![Message::user("Réponds uniquement par le mot OK.")],
            Vec::new(),
            CancellationToken::new(),
        );

        let mut text = String::new();
        while let Some(event) = receiver.recv().await {
            match event {
                ChatEvent::Token { delta } => text.push_str(&delta),
                ChatEvent::Done { .. } => break,
                ChatEvent::Error { message } => panic!("erreur Ollama : {message}"),
                ChatEvent::Thinking { .. } | ChatEvent::ToolCall { .. } => {}
            }
        }

        assert!(text.to_uppercase().contains("OK"), "réponse : {text:?}");
    }
}
