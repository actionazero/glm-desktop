//! Serveur HTTP local compatible OpenAI, partagé par l'application desktop
//! (`Réglages → Serveur local`) et la CLI (`glm serve`).
//!
//! - Écoute **127.0.0.1 uniquement** ; un port occupé remonte une erreur claire.
//! - Authentification optionnelle par jeton Bearer ; sans jeton, seules les
//!   connexions locales sont acceptées. Le jeton n'est jamais journalisé.
//! - Endpoints réels : `GET /health`, `GET /v1/models`,
//!   `POST /v1/chat/completions` (JSON ou SSE), `POST /v1/completions` et
//!   `POST /v1/embeddings`.
//! - Les paramètres d'échantillonnage supportés par le provider actif
//!   (`temperature`, `top_p`, `max_tokens`, `stop`, `seed`,
//!   `presence_penalty`, `frequency_penalty`) sont transmis ; les autres sont
//!   refusés en 400 `unsupported_parameter`, jamais ignorés.
//! - `tools` / `tool_choice` sont acceptés puis ignorés : aucun outil n'est
//!   exposé par cette API.

use std::collections::HashSet;
use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::stream::{self, Stream};
use glm_llm::provider::ChatStream;
use glm_llm::{ChatEvent, Message, Role, SamplingOptions, Usage};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// Adresse d'écoute : jamais exposée au réseau local.
pub const BIND_ADDR: &str = "127.0.0.1";
/// Port par défaut du serveur compatible OpenAI.
pub const DEFAULT_PORT: u16 = 8765;
/// Taille maximale d'une requête JSON (8 Mio, images comprises).
const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
/// Identifiant OpenAI du modèle d'embeddings local (RAG M9).
pub const EMBEDDING_MODEL_ID: &str = "glm-local/embedding";
/// Alias historique stocké avec les vecteurs RAG.
pub const EMBEDDING_MODEL_ALIAS: &str = "local-hash-256";
/// Dimension du vecteur local, alignée sur `LOCAL_EMBEDDING_DIM` du RAG M9.
pub const EMBEDDING_DIMENSIONS: usize = 256;
/// Nombre maximal d'entrées dans une requête d'embeddings.
const MAX_EMBEDDING_INPUTS: usize = 64;
/// Longueur maximale d'une entrée d'embeddings (caractères).
const MAX_EMBEDDING_CHARS: usize = 8_192;
/// Longueur maximale cumulée d'une requête d'embeddings (caractères).
const MAX_EMBEDDING_TOTAL_CHARS: usize = 65_536;

/// Erreur du serveur (démarrage ou requête).
#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    #[error("port {0} déjà utilisé sur {BIND_ADDR}")]
    PortInUse(u16),
    #[error("port invalide : {0} (1024–65535)")]
    InvalidPort(u16),
    #[error("écoute impossible : {0}")]
    Io(String),
}

/// Erreur renvoyée par le backend de chat.
#[derive(Debug, Clone, thiserror::Error)]
pub enum ChatError {
    #[error("modèle inconnu : {0}")]
    UnknownModel(String),
    #[error("requête invalide : {0}")]
    InvalidRequest(String),
    /// Paramètre valide mais non supporté par le provider/modèle actif.
    #[error("{message}")]
    UnsupportedParameter { param: String, message: String },
    /// Limite de débit amont (429 OpenAI).
    #[error("{0}")]
    RateLimited(String),
    #[error("provider indisponible : {0}")]
    Provider(String),
}

/// Modèle exposé par `GET /v1/models`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelEntry {
    /// Identifiant OpenAI : `<provider_id>/<modèle>`.
    pub id: String,
    pub provider_id: String,
    pub provider: String,
    pub model: String,
    pub local: bool,
    pub context_length: Option<u32>,
    pub tools: bool,
    pub vision: bool,
    pub embeddings: bool,
}

impl ModelEntry {
    pub fn new(
        provider_id: impl Into<String>,
        provider: impl Into<String>,
        model: impl Into<String>,
        local: bool,
    ) -> Self {
        let provider_id = provider_id.into();
        let model = model.into();
        Self {
            id: format!("{provider_id}/{model}"),
            provider_id,
            provider: provider.into(),
            model,
            local,
            context_length: None,
            tools: false,
            vision: false,
            embeddings: false,
        }
    }

    /// Entrée virtuelle du modèle d'embeddings local (RAG M9).
    pub fn embedding() -> Self {
        Self {
            id: EMBEDDING_MODEL_ID.to_string(),
            provider_id: "glm-local".to_string(),
            provider: "GLM local".to_string(),
            model: "embedding".to_string(),
            local: true,
            context_length: None,
            tools: false,
            vision: false,
            embeddings: true,
        }
    }
}

/// Fournit les modèles et les générations au serveur.
#[async_trait]
pub trait Backend: Send + Sync {
    /// Modèles disponibles (appelé à chaque `GET /v1/models`).
    async fn models(&self) -> Vec<ModelEntry>;
    /// Lance une génération pour `model` (identifiant OpenAI ou nom nu).
    ///
    /// Le backend vérifie que chaque option demandée est supportée par le
    /// provider actif et renvoie [`ChatError::UnsupportedParameter`] sinon.
    async fn chat(
        &self,
        model: &str,
        messages: Vec<Message>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, ChatError>;

    /// Calcule des embeddings locaux (256 dimensions par défaut).
    ///
    /// Seul [`EMBEDDING_MODEL_ID`] (ou son alias) est accepté ; tout autre
    /// modèle renvoie [`ChatError::UnknownModel`].
    async fn embeddings(
        &self,
        model: &str,
        inputs: Vec<String>,
    ) -> Result<Vec<Vec<f32>>, ChatError>;
}

/// Configuration d'un démarrage.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub port: u16,
    /// Jeton Bearer attendu ; `None` = aucune authentification (localhost).
    pub token: Option<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            port: DEFAULT_PORT,
            token: None,
        }
    }
}

/// Serveur en cours d'exécution.
#[derive(Debug)]
pub struct RunningServer {
    pub port: u16,
    pub url: String,
    cancel: CancellationToken,
    task: JoinHandle<()>,
}

impl RunningServer {
    /// Arrête le serveur et attend la fin de la tâche.
    pub async fn stop(self) {
        self.cancel.cancel();
        let _ = self.task.await;
    }
}

/// Vérifie qu'un port est dans la plage autorisée (non privilégiée).
pub fn validate_port(port: u16) -> Result<u16, ServerError> {
    if port < 1024 {
        Err(ServerError::InvalidPort(port))
    } else {
        Ok(port)
    }
}

/// Ouvre l'écoute sur `127.0.0.1:<port>` ; `0` choisit un port libre (tests).
pub async fn bind(port: u16) -> Result<TcpListener, ServerError> {
    if port != 0 {
        validate_port(port)?;
    }
    TcpListener::bind((BIND_ADDR, port))
        .await
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::AddrInUse => ServerError::PortInUse(port),
            _ => ServerError::Io(error.to_string()),
        })
}

/// Démarre le serveur sur le port demandé.
pub async fn start(
    backend: Arc<dyn Backend>,
    config: ServerConfig,
) -> Result<RunningServer, ServerError> {
    let listener = bind(config.port).await?;
    start_with_listener(listener, backend, config.token).await
}

/// Démarre le serveur sur un listener déjà ouvert (port 0 = éphémère).
pub async fn start_with_listener(
    listener: TcpListener,
    backend: Arc<dyn Backend>,
    token: Option<String>,
) -> Result<RunningServer, ServerError> {
    let addr = listener
        .local_addr()
        .map_err(|error| ServerError::Io(error.to_string()))?;
    let cancel = CancellationToken::new();
    let task_cancel = cancel.clone();
    let app = router(backend, token, addr.to_string());
    let task = tokio::spawn(async move {
        let service = app.into_make_service_with_connect_info::<SocketAddr>();
        let _ = axum::serve(listener, service)
            .with_graceful_shutdown(async move { task_cancel.cancelled().await })
            .await;
    });
    Ok(RunningServer {
        port: addr.port(),
        url: format!("http://{BIND_ADDR}:{}", addr.port()),
        cancel,
        task,
    })
}

fn router(backend: Arc<dyn Backend>, token: Option<String>, bind: String) -> Router {
    let state = Arc::new(ServerState {
        backend,
        token,
        bind,
    });
    Router::new()
        .route("/health", get(health))
        .route("/v1/models", get(models))
        .route("/v1/chat/completions", post(chat_completions))
        .route("/v1/completions", post(completions))
        .route("/v1/embeddings", post(embeddings))
        .with_state(state)
}

/// Jeton aléatoire (v4) destiné au trousseau système.
pub fn generate_token() -> String {
    format!(
        "sk-glm-{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    )
}

struct ServerState {
    backend: Arc<dyn Backend>,
    token: Option<String>,
    bind: String,
}

/// Erreur HTTP au format OpenAI.
struct ApiError {
    status: StatusCode,
    message: String,
    error_type: &'static str,
    param: Option<String>,
    code: Option<&'static str>,
}

impl ApiError {
    fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
            error_type: "invalid_request_error",
            param: None,
            code: None,
        }
    }
    fn invalid_parameter(param: &str, message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
            error_type: "invalid_request_error",
            param: Some(param.to_string()),
            code: Some("invalid_parameter_value"),
        }
    }
    fn unsupported_parameter(param: &str, message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
            error_type: "invalid_request_error",
            param: Some(param.to_string()),
            code: Some("unsupported_parameter"),
        }
    }
    fn unauthorized() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: "Jeton Bearer absent ou invalide.".into(),
            error_type: "invalid_request_error",
            param: None,
            code: Some("invalid_api_key"),
        }
    }
    fn forbidden(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            message: message.into(),
            error_type: "permission_error",
            param: None,
            code: None,
        }
    }
    fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
            error_type: "invalid_request_error",
            param: Some("model".into()),
            code: Some("model_not_found"),
        }
    }
    fn rate_limited(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            message: message.into(),
            error_type: "rate_limit_error",
            param: None,
            code: Some("rate_limit_exceeded"),
        }
    }
    fn upstream(error: ChatError) -> Self {
        match error {
            ChatError::UnknownModel(model) => Self::not_found(format!("Modèle inconnu : {model}")),
            ChatError::InvalidRequest(message) => Self::bad_request(message),
            ChatError::UnsupportedParameter { param, message } => {
                Self::unsupported_parameter(&param, message)
            }
            ChatError::RateLimited(message) => Self::rate_limited(message),
            ChatError::Provider(message) => Self {
                status: StatusCode::BAD_GATEWAY,
                message,
                error_type: "upstream_error",
                param: None,
                code: Some("provider_error"),
            },
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = json!({
            "error": {
                "message": self.message,
                "type": self.error_type,
                "param": self.param,
                "code": self.code,
            }
        });
        (self.status, Json(body)).into_response()
    }
}

fn secure_eq(left: &str, right: &str) -> bool {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        difference |= a ^ b;
    }
    difference == 0
}

fn is_loopback(peer: IpAddr) -> bool {
    match peer {
        IpAddr::V4(ip) => ip.is_loopback(),
        IpAddr::V6(ip) => ip.is_loopback(),
    }
}

/// Vérifie le jeton et l'origine. Sans jeton, seule la boucle locale passe.
fn authorize(state: &ServerState, headers: &HeaderMap, peer: IpAddr) -> Result<(), ApiError> {
    if let Some(expected) = state.token.as_deref().filter(|value| !value.is_empty()) {
        let provided = headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(str::trim)
            .unwrap_or("");
        if !secure_eq(provided, expected) {
            return Err(ApiError::unauthorized());
        }
        return Ok(());
    }
    if !is_loopback(peer) {
        return Err(ApiError::forbidden(
            "Aucun jeton configuré : seules les connexions locales sont acceptées.",
        ));
    }
    Ok(())
}

async fn health(State(state): State<Arc<ServerState>>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "object": "health",
        "service": "glm-desktop",
        "version": env!("CARGO_PKG_VERSION"),
        "bind": state.bind,
    }))
}

async fn models(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if let Err(error) = authorize(&state, &headers, connect.0.ip()) {
        return error.into_response();
    }
    let mut entries = state.backend.models().await;
    if !entries.iter().any(|entry| entry.id == EMBEDDING_MODEL_ID) {
        entries.push(ModelEntry::embedding());
    }
    let data: Vec<Value> = entries
        .iter()
        .map(|entry| {
            let mut payload = json!({
                "id": entry.id,
                "object": "model",
                "created": 0,
                "owned_by": entry.provider_id,
                "provider": entry.provider,
                "model": entry.model,
                "local": entry.local,
                "context_length": entry.context_length,
                "vision": entry.vision,
                "tools": entry.tools,
                "embeddings": entry.embeddings,
                "capabilities": {
                    "vision": entry.vision,
                    "tools": entry.tools,
                    "embeddings": entry.embeddings,
                },
            });
            if entry.embeddings {
                payload["embedding_dimensions"] = json!(EMBEDDING_DIMENSIONS);
            }
            payload
        })
        .collect();
    Json(json!({ "object": "list", "data": data })).into_response()
}

#[derive(Debug, Deserialize)]
struct ChatRequest {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    messages: Vec<WireMessage>,
    #[serde(default)]
    stream: bool,
    /// Accepté puis ignoré : aucun outil n'est exposé par cette API.
    #[serde(default)]
    #[allow(dead_code)]
    tools: Option<Value>,
    #[serde(default)]
    #[allow(dead_code)]
    tool_choice: Option<Value>,
}

/// Valide et extrait un nombre borné.
fn number_parameter(
    body: &Value,
    param: &str,
    min: f64,
    max: f64,
) -> Result<Option<f64>, ApiError> {
    let Some(value) = body.get(param) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(number) = value.as_f64() else {
        return Err(ApiError::invalid_parameter(
            param,
            format!("`{param}` doit être un nombre."),
        ));
    };
    if !number.is_finite() || number < min || number > max {
        return Err(ApiError::invalid_parameter(
            param,
            format!("`{param}` doit être compris entre {min} et {max}."),
        ));
    }
    Ok(Some(number))
}

/// Extrait `max_tokens` (entier strictement positif).
fn max_tokens_parameter(body: &Value) -> Result<Option<u32>, ApiError> {
    let Some(value) = body.get("max_tokens") else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(number) = value.as_u64() else {
        return Err(ApiError::invalid_parameter(
            "max_tokens",
            "`max_tokens` doit être un entier positif.",
        ));
    };
    if number == 0 || number > u32::MAX as u64 {
        return Err(ApiError::invalid_parameter(
            "max_tokens",
            "`max_tokens` doit être compris entre 1 et 4294967295.",
        ));
    }
    Ok(Some(number as u32))
}

/// Extrait `seed` (entier signé sur 64 bits).
fn seed_parameter(body: &Value) -> Result<Option<i64>, ApiError> {
    let Some(value) = body.get("seed") else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(number) = value.as_i64() else {
        return Err(ApiError::invalid_parameter(
            "seed",
            "`seed` doit être un entier.",
        ));
    };
    Ok(Some(number))
}

/// Extrait `stop` (chaîne ou tableau de chaînes, 4 séquences de 256
/// caractères maximum comme l'API OpenAI).
fn stop_parameter(body: &Value) -> Result<Vec<String>, ApiError> {
    let Some(value) = body.get("stop") else {
        return Ok(Vec::new());
    };
    let items: Vec<Value> = match value {
        Value::Null => return Ok(Vec::new()),
        Value::String(text) => vec![Value::String(text.clone())],
        Value::Array(items) => items.clone(),
        _ => {
            return Err(ApiError::invalid_parameter(
                "stop",
                "`stop` doit être une chaîne ou un tableau de chaînes.",
            ))
        }
    };
    if items.len() > 4 {
        return Err(ApiError::invalid_parameter(
            "stop",
            "`stop` accepte au plus 4 séquences.",
        ));
    }
    let mut stops = Vec::with_capacity(items.len());
    for item in items {
        let Some(text) = item.as_str() else {
            return Err(ApiError::invalid_parameter(
                "stop",
                "`stop` doit être une chaîne ou un tableau de chaînes.",
            ));
        };
        if text.is_empty() {
            return Err(ApiError::invalid_parameter(
                "stop",
                "Les séquences `stop` ne peuvent pas être vides.",
            ));
        }
        if text.chars().count() > 256 {
            return Err(ApiError::invalid_parameter(
                "stop",
                "Chaque séquence `stop` est limitée à 256 caractères.",
            ));
        }
        stops.push(text.to_string());
    }
    Ok(stops)
}

/// Valide tous les paramètres d'échantillonnage connus d'une requête.
fn sampling_from_body(body: &Value) -> Result<SamplingOptions, ApiError> {
    Ok(SamplingOptions {
        temperature: number_parameter(body, "temperature", 0.0, 2.0)?,
        top_p: number_parameter(body, "top_p", 0.0, 1.0)?,
        max_tokens: max_tokens_parameter(body)?,
        stop: stop_parameter(body)?,
        seed: seed_parameter(body)?,
        presence_penalty: number_parameter(body, "presence_penalty", -2.0, 2.0)?,
        frequency_penalty: number_parameter(body, "frequency_penalty", -2.0, 2.0)?,
    })
}

#[derive(Debug, Deserialize)]
struct WireMessage {
    #[serde(default)]
    role: String,
    #[serde(default)]
    content: Value,
    #[serde(default)]
    name: Option<String>,
}

fn wire_content(value: &Value) -> (String, Vec<String>) {
    match value {
        Value::String(text) => (text.clone(), Vec::new()),
        Value::Array(parts) => {
            let mut text = String::new();
            let mut images = Vec::new();
            for part in parts {
                match part {
                    Value::String(value) => push_text(&mut text, value),
                    Value::Object(object) => {
                        let kind = object.get("type").and_then(Value::as_str).unwrap_or("");
                        if kind == "text" || kind == "input_text" {
                            if let Some(value) = object.get("text").and_then(Value::as_str) {
                                push_text(&mut text, value);
                            }
                        } else if kind == "image_url" {
                            if let Some(url) = object
                                .get("image_url")
                                .and_then(|image| image.get("url"))
                                .and_then(Value::as_str)
                                .or_else(|| object.get("image_url").and_then(Value::as_str))
                            {
                                if let Some((_, payload)) = url.split_once("base64,") {
                                    if !payload.trim().is_empty() {
                                        images.push(payload.trim().to_string());
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            (text, images)
        }
        _ => (String::new(), Vec::new()),
    }
}

fn push_text(target: &mut String, value: &str) {
    if !target.is_empty() {
        target.push_str("\n\n");
    }
    target.push_str(value);
}

fn convert_messages(wire: &[WireMessage]) -> Result<Vec<Message>, ApiError> {
    if wire.is_empty() {
        return Err(ApiError::bad_request(
            "`messages` est vide : au moins un message est requis.",
        ));
    }
    let mut messages = Vec::new();
    for (index, message) in wire.iter().enumerate() {
        let (text, images) = wire_content(&message.content);
        let role = match message.role.as_str() {
            "system" | "developer" => Role::System,
            "user" => Role::User,
            "assistant" => Role::Assistant,
            // Sans support des outils, les résultats d'outils sont présentés
            // comme du contexte utilisateur.
            "tool" | "function" => Role::User,
            other => {
                return Err(ApiError::bad_request(format!(
                    "rôle inconnu à l'index {index} : {other}"
                )))
            }
        };
        let text = match message.role.as_str() {
            "tool" => format!(
                "[tool result{}]\n{text}",
                message
                    .name
                    .as_deref()
                    .map(|name| format!(" {name}"))
                    .unwrap_or_default()
            ),
            "function" => format!(
                "[function result{}]\n{text}",
                message
                    .name
                    .as_deref()
                    .map(|name| format!(" {name}"))
                    .unwrap_or_default()
            ),
            _ => text,
        };
        if text.trim().is_empty() && images.is_empty() {
            continue;
        }
        if role != Role::User && !images.is_empty() {
            return Err(ApiError::bad_request(format!(
                "images non prises en charge pour ce rôle (index {index})"
            )));
        }
        let mut out = Message::new(role, text);
        out.images = images;
        messages.push(out);
    }
    if !messages
        .iter()
        .any(|message| message.role != Role::System && !message.content.trim().is_empty())
    {
        return Err(ApiError::bad_request(
            "`messages` ne contient aucun message exploitable.",
        ));
    }
    Ok(messages)
}

fn unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn completion_id() -> String {
    format!("chatcmpl-{}", Uuid::new_v4().simple())
}

fn chunk_payload(
    id: &str,
    created: i64,
    model: &str,
    delta: Value,
    finish: Option<&str>,
    usage: Option<Value>,
) -> String {
    serde_json::to_string(&json!({
        "id": id,
        "object": "chat.completion.chunk",
        "created": created,
        "model": model,
        "choices": [{
            "index": 0,
            "delta": delta,
            "finish_reason": finish,
        }],
        "usage": usage,
    }))
    .unwrap_or_default()
}

fn usage_payload(usage: Usage) -> Value {
    json!({
        "prompt_tokens": usage.prompt_tokens,
        "completion_tokens": usage.eval_tokens,
        "total_tokens": usage.prompt_tokens.saturating_add(usage.eval_tokens),
    })
}

async fn chat_completions(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(error) = authorize(&state, &headers, connect.0.ip()) {
        return error.into_response();
    }
    if body.len() > MAX_BODY_BYTES {
        return ApiError::bad_request("Requête trop volumineuse (8 Mio maximum).").into_response();
    }
    let value: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(error) => {
            return ApiError::bad_request(format!("JSON invalide : {error}")).into_response()
        }
    };
    let options = match sampling_from_body(&value) {
        Ok(options) => options,
        Err(error) => return error.into_response(),
    };
    let request: ChatRequest = match serde_json::from_value(value) {
        Ok(request) => request,
        Err(error) => {
            return ApiError::bad_request(format!("JSON invalide : {error}")).into_response()
        }
    };
    let Some(model) = request
        .model
        .as_deref()
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .map(str::to_string)
    else {
        return ApiError::bad_request("`model` est requis.").into_response();
    };
    let messages = match convert_messages(&request.messages) {
        Ok(messages) => messages,
        Err(error) => return error.into_response(),
    };
    let cancel = CancellationToken::new();
    let receiver = match state.backend.chat(&model, messages, options, cancel).await {
        Ok(receiver) => receiver,
        Err(error) => return ApiError::upstream(error).into_response(),
    };
    let id = completion_id();
    if request.stream {
        stream_response(receiver, id, model).into_response()
    } else {
        collect_response(receiver, id, model).await.into_response()
    }
}

async fn collect_response(
    mut receiver: UnboundedReceiver<ChatEvent>,
    id: String,
    model: String,
) -> Result<Json<Value>, ApiError> {
    let mut content = String::new();
    let mut usage = Usage::default();
    let mut finish = "stop".to_string();
    while let Some(event) = receiver.recv().await {
        match event {
            ChatEvent::Token { delta } => content.push_str(&delta),
            ChatEvent::Thinking { .. } => {}
            ChatEvent::ToolCall { .. } => {}
            ChatEvent::Done {
                usage: completed,
                stopped,
            } => {
                usage = completed;
                if stopped {
                    finish = "stop".into();
                }
            }
            ChatEvent::Error { message } => {
                return Err(ApiError::upstream(ChatError::Provider(message)))
            }
        }
    }
    Ok(Json(json!({
        "id": id,
        "object": "chat.completion",
        "created": unix_seconds(),
        "model": model,
        "choices": [{
            "index": 0,
            "message": { "role": "assistant", "content": content },
            "finish_reason": finish,
        }],
        "usage": {
            "prompt_tokens": usage.prompt_tokens,
            "completion_tokens": usage.eval_tokens,
            "total_tokens": usage.prompt_tokens.saturating_add(usage.eval_tokens),
        },
    })))
}

struct SseState {
    receiver: UnboundedReceiver<ChatEvent>,
    id: String,
    model: String,
    created: i64,
    role_sent: bool,
    final_emitted: bool,
    done_sent: bool,
    usage: Usage,
}

fn stream_response(
    receiver: UnboundedReceiver<ChatEvent>,
    id: String,
    model: String,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let state = SseState {
        receiver,
        id,
        model,
        created: unix_seconds(),
        role_sent: false,
        final_emitted: false,
        done_sent: false,
        usage: Usage::default(),
    };
    let events = stream::unfold(state, |mut state| async move {
        if state.done_sent {
            return None;
        }
        if !state.role_sent {
            state.role_sent = true;
            let data = chunk_payload(
                &state.id,
                state.created,
                &state.model,
                json!({ "role": "assistant", "content": "" }),
                None,
                None,
            );
            return Some((Ok::<_, Infallible>(Event::default().data(data)), state));
        }
        if !state.final_emitted {
            loop {
                match state.receiver.recv().await {
                    Some(ChatEvent::Token { delta }) => {
                        let data = chunk_payload(
                            &state.id,
                            state.created,
                            &state.model,
                            json!({ "content": delta }),
                            None,
                            None,
                        );
                        return Some((Ok::<_, Infallible>(Event::default().data(data)), state));
                    }
                    Some(ChatEvent::Thinking { .. }) => continue,
                    Some(ChatEvent::ToolCall { .. }) => continue,
                    Some(ChatEvent::Done { usage, .. }) => {
                        state.usage = usage;
                        state.final_emitted = true;
                        let data = chunk_payload(
                            &state.id,
                            state.created,
                            &state.model,
                            json!({}),
                            Some("stop"),
                            Some(usage_payload(usage)),
                        );
                        return Some((Ok::<_, Infallible>(Event::default().data(data)), state));
                    }
                    Some(ChatEvent::Error { message }) => {
                        let data = serde_json::to_string(&json!({
                            "error": {
                                "message": message,
                                "type": "upstream_error",
                                "param": Value::Null,
                                "code": "provider_error",
                            }
                        }))
                        .unwrap_or_default();
                        state.final_emitted = true;
                        state.done_sent = true;
                        return Some((Ok::<_, Infallible>(Event::default().data(data)), state));
                    }
                    None => {
                        state.final_emitted = true;
                        break;
                    }
                }
            }
        }
        // Fin du flux : dernier événement `[DONE]`, comme l'API OpenAI.
        state.done_sent = true;
        Some((Ok::<_, Infallible>(Event::default().data("[DONE]")), state))
    });
    Sse::new(events).keep_alive(KeepAlive::default())
}

/// Extrait et valide le modèle d'embeddings demandé.
fn embedding_model(body: &Value) -> Result<String, ApiError> {
    let Some(value) = body.get("model").filter(|value| !value.is_null()) else {
        return Err(ApiError::bad_request("`model` est requis."));
    };
    let Some(text) = value.as_str() else {
        return Err(ApiError::invalid_parameter(
            "model",
            "`model` doit être une chaîne.",
        ));
    };
    let model = text.trim();
    if model.is_empty() {
        return Err(ApiError::bad_request("`model` est requis."));
    }
    Ok(model.to_string())
}

/// Extrait `dimensions` (1–256), avec un message conforme sur le paramètre.
fn embedding_dimensions(body: &Value) -> Result<usize, ApiError> {
    let Some(value) = body.get("dimensions").filter(|value| !value.is_null()) else {
        return Ok(EMBEDDING_DIMENSIONS);
    };
    let Some(number) = value.as_u64() else {
        return Err(ApiError::invalid_parameter(
            "dimensions",
            format!("`dimensions` doit être un entier entre 1 et {EMBEDDING_DIMENSIONS}."),
        ));
    };
    if !(1..=EMBEDDING_DIMENSIONS as u64).contains(&number) {
        return Err(ApiError::invalid_parameter(
            "dimensions",
            format!("`dimensions` doit être compris entre 1 et {EMBEDDING_DIMENSIONS}."),
        ));
    }
    Ok(number as usize)
}

/// Extrait `encoding_format` (seul `float` est produit).
fn embedding_encoding_format(body: &Value) -> Result<(), ApiError> {
    let Some(value) = body.get("encoding_format").filter(|value| !value.is_null()) else {
        return Ok(());
    };
    let Some(format) = value.as_str() else {
        return Err(ApiError::invalid_parameter(
            "encoding_format",
            "`encoding_format` doit être une chaîne.",
        ));
    };
    if !format.is_empty() && format != "float" {
        return Err(ApiError::unsupported_parameter(
            "encoding_format",
            "Seul `encoding_format: \"float\"` est pris en charge.",
        ));
    }
    Ok(())
}

/// Extrait `input` (chaîne ou tableau de chaînes) avec des bornes explicites.
fn embedding_inputs(value: &Value) -> Result<Vec<String>, ApiError> {
    let items: Vec<Value> = match value {
        Value::String(text) => vec![Value::String(text.clone())],
        Value::Array(items) => items.clone(),
        _ => {
            return Err(ApiError::invalid_parameter(
                "input",
                "`input` doit être une chaîne ou un tableau de chaînes.",
            ))
        }
    };
    if items.is_empty() {
        return Err(ApiError::invalid_parameter(
            "input",
            "`input` ne peut pas être vide.",
        ));
    }
    if items.len() > MAX_EMBEDDING_INPUTS {
        return Err(ApiError::invalid_parameter(
            "input",
            format!("`input` accepte au plus {MAX_EMBEDDING_INPUTS} entrées."),
        ));
    }
    let mut inputs = Vec::with_capacity(items.len());
    let mut total = 0usize;
    for item in items {
        let Some(text) = item.as_str() else {
            return Err(ApiError::invalid_parameter(
                "input",
                "`input` doit être une chaîne ou un tableau de chaînes.",
            ));
        };
        if text.trim().is_empty() {
            return Err(ApiError::invalid_parameter(
                "input",
                "Les entrées `input` ne peuvent pas être vides.",
            ));
        }
        let length = text.chars().count();
        if length > MAX_EMBEDDING_CHARS {
            return Err(ApiError::invalid_parameter(
                "input",
                format!("Chaque entrée `input` est limitée à {MAX_EMBEDDING_CHARS} caractères."),
            ));
        }
        total += length;
        if total > MAX_EMBEDDING_TOTAL_CHARS {
            return Err(ApiError::invalid_parameter(
                "input",
                format!("`input` est limité à {MAX_EMBEDDING_TOTAL_CHARS} caractères au total."),
            ));
        }
        inputs.push(text.to_string());
    }
    Ok(inputs)
}

/// Tronque puis renormalise L2 un vecteur (dimensions OpenAI).
fn truncate_and_normalize(vector: &[f32], dimensions: usize) -> Vec<f32> {
    let mut truncated = vector[..vector.len().min(dimensions)].to_vec();
    let norm = truncated
        .iter()
        .map(|value| (*value as f64) * (*value as f64))
        .sum::<f64>()
        .sqrt();
    if norm > 0.0 {
        for value in &mut truncated {
            *value = (*value as f64 / norm) as f32;
        }
    }
    truncated
}

/// Estimation de tokens alignée sur le RAG (4 caractères par token).
fn estimated_tokens(inputs: &[String]) -> u32 {
    inputs
        .iter()
        .map(|text| (text.chars().count().div_ceil(4)).max(1) as u32)
        .fold(0u32, u32::saturating_add)
}

async fn embeddings(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(error) = authorize(&state, &headers, connect.0.ip()) {
        return error.into_response();
    }
    if body.len() > MAX_BODY_BYTES {
        return ApiError::bad_request("Requête trop volumineuse (8 Mio maximum).").into_response();
    }
    let value: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(error) => {
            return ApiError::bad_request(format!("JSON invalide : {error}")).into_response()
        }
    };
    let model = match embedding_model(&value) {
        Ok(model) => model,
        Err(error) => return error.into_response(),
    };
    if model != EMBEDDING_MODEL_ID && model != EMBEDDING_MODEL_ALIAS {
        return ApiError::not_found(format!(
            "Modèle d'embeddings inconnu : {model} (utilisez {EMBEDDING_MODEL_ID})."
        ))
        .into_response();
    }
    if let Err(error) = embedding_encoding_format(&value) {
        return error.into_response();
    }
    let dimensions = match embedding_dimensions(&value) {
        Ok(dimensions) => dimensions,
        Err(error) => return error.into_response(),
    };
    let input = value.get("input").cloned().unwrap_or(Value::Null);
    let inputs = match embedding_inputs(&input) {
        Ok(inputs) => inputs,
        Err(error) => return error.into_response(),
    };
    let prompt_tokens = estimated_tokens(&inputs);
    let vectors = match state.backend.embeddings(&model, inputs.clone()).await {
        Ok(vectors) => vectors,
        Err(error) => return ApiError::upstream(error).into_response(),
    };
    if vectors.len() != inputs.len() {
        return ApiError::upstream(ChatError::Provider(
            "Le backend n'a pas renvoyé un vecteur par entrée.".into(),
        ))
        .into_response();
    }
    let data: Vec<Value> = vectors
        .iter()
        .enumerate()
        .map(|(index, vector)| {
            json!({
                "object": "embedding",
                "index": index,
                "embedding": truncate_and_normalize(vector, dimensions),
            })
        })
        .collect();
    Json(json!({
        "object": "list",
        "data": data,
        "model": model,
        "usage": {
            "prompt_tokens": prompt_tokens,
            "total_tokens": prompt_tokens,
        },
    }))
    .into_response()
}

#[derive(Debug, Deserialize)]
struct CompletionRequest {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    prompt: Value,
    #[serde(default)]
    stream: bool,
}

async fn completions(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(error) = authorize(&state, &headers, connect.0.ip()) {
        return error.into_response();
    }
    let value: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(error) => {
            return ApiError::bad_request(format!("JSON invalide : {error}")).into_response()
        }
    };
    let options = match sampling_from_body(&value) {
        Ok(options) => options,
        Err(error) => return error.into_response(),
    };
    let request: CompletionRequest = match serde_json::from_value(value) {
        Ok(request) => request,
        Err(error) => {
            return ApiError::bad_request(format!("JSON invalide : {error}")).into_response()
        }
    };
    let Some(model) = request
        .model
        .as_deref()
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .map(str::to_string)
    else {
        return ApiError::bad_request("`model` est requis.").into_response();
    };
    let prompt = match &request.prompt {
        Value::String(prompt) => prompt.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n\n"),
        _ => {
            return ApiError::bad_request("`prompt` doit être une chaîne ou une liste.")
                .into_response()
        }
    };
    if prompt.trim().is_empty() {
        return ApiError::bad_request("`prompt` est vide.").into_response();
    }
    let cancel = CancellationToken::new();
    let mut receiver = match state
        .backend
        .chat(&model, vec![Message::user(prompt)], options, cancel)
        .await
    {
        Ok(receiver) => receiver,
        Err(error) => return ApiError::upstream(error).into_response(),
    };
    let id = format!("cmpl-{}", Uuid::new_v4().simple());
    if request.stream {
        return text_stream_response(receiver, id, model).into_response();
    }
    let mut content = String::new();
    while let Some(event) = receiver.recv().await {
        match event {
            ChatEvent::Token { delta } => content.push_str(&delta),
            ChatEvent::Error { message } => {
                return ApiError::upstream(ChatError::Provider(message)).into_response()
            }
            _ => {}
        }
    }
    Json(json!({
        "id": id,
        "object": "text_completion",
        "created": unix_seconds(),
        "model": model,
        "choices": [{
            "index": 0,
            "text": content,
            "finish_reason": "stop",
        }],
        "usage": { "prompt_tokens": 0, "completion_tokens": 0, "total_tokens": 0 },
    }))
    .into_response()
}

fn text_stream_response(
    receiver: UnboundedReceiver<ChatEvent>,
    id: String,
    model: String,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let events = stream::unfold((false, receiver), move |(finished, mut receiver)| {
        let id = id.clone();
        let model = model.clone();
        async move {
            if finished {
                return None;
            }
            loop {
                match receiver.recv().await {
                    Some(ChatEvent::Token { delta }) => {
                        let data = serde_json::to_string(&json!({
                            "id": id,
                            "object": "text_completion",
                            "created": unix_seconds(),
                            "model": model,
                            "choices": [{ "index": 0, "text": delta, "finish_reason": null }],
                        }))
                        .unwrap_or_default();
                        return Some((
                            Ok::<_, Infallible>(Event::default().data(data)),
                            (false, receiver),
                        ));
                    }
                    Some(ChatEvent::Done { .. }) | None => {
                        let done = Event::default().data("[DONE]");
                        return Some((Ok::<_, Infallible>(done), (true, receiver)));
                    }
                    Some(ChatEvent::Error { message }) => {
                        let data = serde_json::to_string(&json!({
                                "error": { "message": message, "type": "upstream_error", "code": "provider_error" }
                            }))
                            .unwrap_or_default();
                        return Some((
                            Ok::<_, Infallible>(Event::default().data(data)),
                            (true, receiver),
                        ));
                    }
                    _ => continue,
                }
            }
        }
    });
    Sse::new(events).keep_alive(KeepAlive::default())
}

/// Rend un modèle sans doublons (utile aux backends qui agrègent plusieurs
/// providers).
pub fn dedupe_models(entries: Vec<ModelEntry>) -> Vec<ModelEntry> {
    let mut seen = HashSet::new();
    entries
        .into_iter()
        .filter(|entry| seen.insert(entry.id.clone()))
        .collect()
}

#[cfg(test)]
mod tests;
