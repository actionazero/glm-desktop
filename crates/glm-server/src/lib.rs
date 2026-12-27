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
//! - `tools` / `tool_choice` suivent le protocole OpenAI : le serveur relaie
//!   les définitions au provider, émet les `tool_calls` et accepte les messages
//!   `role=tool` au tour suivant. Il **n'exécute jamais** un outil ; seuls les
//!   outils de l'allowlist (`server.toolAllowlist`) et non bloqués sont
//!   exposés (voir [`tool_policy`]).

pub mod tool_policy;

pub use tool_policy::{
    is_tool_blocked, parse_tool_allowlist, serialize_tool_allowlist, TOOL_ALLOWLIST_KEY,
};

use std::collections::{BTreeMap, HashMap, HashSet};
use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, Path as AxumPath, Query, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::stream::{self, Stream};
use glm_llm::provider::ChatStream;
use glm_llm::{ChatEvent, Message, Role, SamplingOptions, ToolCall, ToolDefinition, Usage};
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
    #[error("TLS invalide : {0}")]
    Tls(String),
}

/// Erreur renvoyée par le backend de chat.
#[derive(Debug, Clone, thiserror::Error)]
pub enum ChatError {
    #[error("modèle inconnu : {0}")]
    UnknownModel(String),
    #[error("requête invalide : {0}")]
    InvalidRequest(String),
    #[error("ressource introuvable : {0}")]
    NotFound(String),
    /// Paramètre valide mais non supporté par le provider/modèle actif.
    #[error("{message}")]
    UnsupportedParameter { param: String, message: String },
    /// Limite de débit amont (429 OpenAI).
    #[error("{0}")]
    RateLimited(String),
    #[error("{0}")]
    NotImplemented(String),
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
    /// `tools` contient uniquement les définitions validées et autorisées par
    /// l'allowlist ; le backend les transmet telles quelles au provider. Le
    /// serveur ne les exécute jamais.
    ///
    /// Le backend vérifie que chaque option demandée est supportée par le
    /// provider actif et renvoie [`ChatError::UnsupportedParameter`] sinon.
    async fn chat(
        &self,
        model: &str,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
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

    /// Recherche dans l'index de code (symboles, sémantique, extraits…).
    async fn code_search(
        &self,
        _query: &str,
        _relation: &str,
        _limit: u32,
        _max_lines: Option<u32>,
    ) -> Result<Value, ChatError> {
        Err(ChatError::InvalidRequest(
            "Recherche de code non disponible dans ce backend.".into(),
        ))
    }

    /// Recherche hybride dans les documents (RAG).
    async fn rag_search(&self, _query: &str, _limit: u32) -> Result<Value, ChatError> {
        Err(ChatError::InvalidRequest(
            "Recherche RAG non disponible dans ce backend.".into(),
        ))
    }

    /// Liste les missions internes.
    async fn missions_list(&self) -> Result<Value, ChatError> {
        Err(ChatError::InvalidRequest(
            "Missions non disponibles dans ce backend.".into(),
        ))
    }

    /// Crée une mission interne (`goal`, `acceptance`, `repo`, `verifyCommand?`, `budgetUsd?`).
    /// Un backend sans scheduler peut renvoyer `{"queued": true, "requestId": ...}`.
    async fn create_mission(&self, _payload: Value) -> Result<Value, ChatError> {
        Err(ChatError::InvalidRequest(
            "Création de mission non disponible dans ce backend.".into(),
        ))
    }

    /// État d'une demande de mission mise en file (`queued`, `accepted`, `failed`, `canceled`).
    async fn mission_request_get(&self, _id: &str) -> Result<Value, ChatError> {
        Err(ChatError::NotFound(
            "Demande de mission introuvable dans ce backend.".into(),
        ))
    }

    /// Liste les demandes de mission (filtre optionnel par statut).
    async fn mission_requests_list(
        &self,
        _status: Option<&str>,
        _limit: u32,
    ) -> Result<Value, ChatError> {
        Err(ChatError::InvalidRequest(
            "Liste des demandes de mission non disponible dans ce backend.".into(),
        ))
    }

    /// Annule une demande de mission encore en file.
    async fn mission_request_cancel(&self, _id: &str) -> Result<Value, ChatError> {
        Err(ChatError::InvalidRequest(
            "Annulation de demande de mission non disponible dans ce backend.".into(),
        ))
    }

    /// Remet en file une demande `failed` ou `canceled`.
    async fn mission_request_retry(&self, _id: &str) -> Result<Value, ChatError> {
        Err(ChatError::InvalidRequest(
            "Relance de demande de mission non disponible dans ce backend.".into(),
        ))
    }

    /// Détail d'une mission persistée.
    async fn mission_detail(&self, _id: &str) -> Result<Value, ChatError> {
        Err(ChatError::NotFound(
            "Mission introuvable dans ce backend.".into(),
        ))
    }

    /// Annule une mission (si le backend en a la capacité).
    async fn mission_cancel(&self, _id: &str) -> Result<Value, ChatError> {
        Err(ChatError::InvalidRequest(
            "Annulation de mission non disponible dans ce backend.".into(),
        ))
    }

    /// Reprend les tâches échouées d'une mission.
    async fn mission_resume(&self, _id: &str) -> Result<Value, ChatError> {
        Err(ChatError::NotImplemented(
            "Reprise de mission non disponible dans ce backend.".into(),
        ))
    }

    /// Liste les automatisations.
    async fn automations_list(&self) -> Result<Value, ChatError> {
        Err(ChatError::InvalidRequest(
            "Automatisations non disponibles dans ce backend.".into(),
        ))
    }

    /// Détail d'une automatisation.
    async fn automation_get(&self, _id: &str) -> Result<Value, ChatError> {
        Err(ChatError::NotFound(
            "Automatisation introuvable dans ce backend.".into(),
        ))
    }

    /// Lance une automatisation par identifiant.
    async fn run_automation(&self, _id: &str) -> Result<Value, ChatError> {
        Err(ChatError::InvalidRequest(
            "Exécution d'automatisation non disponible dans ce backend.".into(),
        ))
    }

    /// Compteurs d'usage persistés (survivent aux redémarrages).
    fn load_usage(&self) -> HashMap<String, TokenUsage> {
        HashMap::new()
    }

    /// Persiste les compteurs d'usage.
    fn save_usage(&self, _usage: &HashMap<String, TokenUsage>) {}

    /// Enregistre un événement d'audit applicatif (les backends sans base
    /// ignorent l'appel).
    fn record_audit(&self, _category: &str, _action: &str, _detail: &str) {}

    /// Derniers événements d'audit (journal scellé).
    async fn audit_events(&self, _limit: u32) -> Result<Value, ChatError> {
        Err(ChatError::InvalidRequest(
            "Journal d'audit non disponible dans ce backend.".into(),
        ))
    }

    /// Vérifie l'intégrité de la chaîne d'audit scellée.
    async fn audit_verify(&self) -> Result<Value, ChatError> {
        Err(ChatError::InvalidRequest(
            "Vérification du journal d'audit non disponible dans ce backend.".into(),
        ))
    }

    /// Informations de santé spécifiques au backend (fusionnées dans /health).
    async fn health(&self) -> Value {
        json!({})
    }
}

/// Portées des jetons Bearer.
pub const SCOPES: [&str; 3] = ["read", "write", "missions"];

/// Jeton limité à un sous-ensemble de portées (`read`, `write`, `missions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedToken {
    pub token: String,
    pub scopes: Vec<String>,
}

/// Analyse une spécification CLI `--scoped-token <portées>:<jeton>`,
/// par exemple `read,write:sk-…`. Portées valides : `read`, `write`, `missions`.
pub fn parse_scoped_token(spec: &str) -> Result<ScopedToken, String> {
    let trimmed = spec.trim();
    let (scopes_raw, token) = trimmed
        .split_once(':')
        .ok_or_else(|| "Format attendu : <portées>:<jeton> (ex. read,write:sk-…).".to_string())?;
    let token = token.trim();
    if token.is_empty() {
        return Err("Jeton vide après les portées.".into());
    }
    let mut scopes = Vec::new();
    for raw in scopes_raw.split([',', ' ', ';']) {
        let scope = raw.trim().to_lowercase();
        if scope.is_empty() {
            continue;
        }
        if !SCOPES.contains(&scope.as_str()) {
            return Err(format!(
                "Portée inconnue : « {scope} » (valeurs : read, write, missions)."
            ));
        }
        if !scopes.iter().any(|existing| existing == &scope) {
            scopes.push(scope);
        }
    }
    if scopes.is_empty() {
        return Err("Au moins une portée est requise (read, write, missions).".into());
    }
    Ok(ScopedToken {
        token: token.to_string(),
        scopes,
    })
}

/// Certificat et clé privée PEM pour exposer le serveur en HTTPS.
#[derive(Clone)]
pub struct TlsConfig {
    pub cert_pem: Vec<u8>,
    pub key_pem: Vec<u8>,
}

impl std::fmt::Debug for TlsConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TlsConfig")
            .field("cert_pem_bytes", &self.cert_pem.len())
            .field("key_pem", &"[masqué]")
            .finish()
    }
}

/// Configuration d'un démarrage.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub port: u16,
    /// Jetons Bearer acceptés (plusieurs jetons permettent une rotation sans
    /// coupure) ; vide = aucune authentification (localhost uniquement).
    pub tokens: Vec<String>,
    /// Outils que l'API peut exposer. Vide = toute requête `tools` est refusée.
    /// Les outils bloqués sont ignorés même s'ils figurent ici (voir
    /// [`tool_policy`]).
    pub allowed_tools: Vec<String>,
    /// Configuration TLS optionnelle (HTTPS sur le même port loopback).
    pub tls: Option<TlsConfig>,
    /// Jetons à portées restreintes (en plus des jetons pleins accès).
    pub scoped_tokens: Vec<ScopedToken>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            port: DEFAULT_PORT,
            tokens: Vec::new(),
            allowed_tools: Vec::new(),
            tls: None,
            scoped_tokens: Vec::new(),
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
    start_with_listener(listener, backend, config).await
}

#[allow(deprecated)]
fn build_tls_acceptor(tls: &TlsConfig) -> Result<tokio_rustls::TlsAcceptor, ServerError> {
    use rustls::pki_types::pem::PemObject;
    use rustls::pki_types::{CertificateDer, PrivateKeyDer};

    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let certs = CertificateDer::pem_slice_iter(&tls.cert_pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| ServerError::Tls(format!("certificat PEM illisible : {error}")))?;
    if certs.is_empty() {
        return Err(ServerError::Tls(
            "aucun certificat PEM trouvé dans --tls-cert.".into(),
        ));
    }
    let key = PrivateKeyDer::from_pem_slice(&tls.key_pem)
        .map_err(|error| ServerError::Tls(format!("clé privée PEM illisible : {error}")))?;
    let mut config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|error| ServerError::Tls(error.to_string()))?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|error| ServerError::Tls(error.to_string()))?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(tokio_rustls::TlsAcceptor::from(Arc::new(config)))
}

/// Adresse distante exposée aux handlers (les implémentations `Connected`
/// étant bloquées par les règles d'orphelinage pour `SocketAddr`, on utilise
/// un type local commun aux écoutes HTTP et HTTPS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeerAddr(pub SocketAddr);

impl PeerAddr {
    pub fn ip(self) -> IpAddr {
        self.0.ip()
    }
}

impl axum::extract::connect_info::Connected<PeerAddr> for PeerAddr {
    fn connect_info(remote_addr: PeerAddr) -> Self {
        remote_addr
    }
}

struct PlainListener {
    inner: TcpListener,
}

impl axum::serve::Listener for PlainListener {
    type Io = tokio::net::TcpStream;
    type Addr = PeerAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            match self.inner.accept().await {
                Ok((stream, addr)) => return (stream, PeerAddr(addr)),
                Err(_) => {
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                }
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.inner.local_addr().map(PeerAddr)
    }
}

impl<'a> axum::extract::connect_info::Connected<axum::serve::IncomingStream<'a, PlainListener>>
    for PeerAddr
{
    fn connect_info(stream: axum::serve::IncomingStream<'a, PlainListener>) -> Self {
        *stream.remote_addr()
    }
}

struct TlsListener {
    inner: TcpListener,
    acceptor: tokio_rustls::TlsAcceptor,
}

impl<'a> axum::extract::connect_info::Connected<axum::serve::IncomingStream<'a, TlsListener>>
    for PeerAddr
{
    fn connect_info(stream: axum::serve::IncomingStream<'a, TlsListener>) -> Self {
        *stream.remote_addr()
    }
}

impl axum::serve::Listener for TlsListener {
    type Io = tokio_rustls::server::TlsStream<tokio::net::TcpStream>;
    type Addr = PeerAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            let (stream, addr) = match self.inner.accept().await {
                Ok(pair) => pair,
                Err(_) => {
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                    continue;
                }
            };
            match self.acceptor.accept(stream).await {
                Ok(stream) => return (stream, PeerAddr(addr)),
                Err(_) => continue,
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.inner.local_addr().map(PeerAddr)
    }
}

/// Démarre le serveur sur un listener déjà ouvert (port 0 = éphémère).
pub async fn start_with_listener(
    listener: TcpListener,
    backend: Arc<dyn Backend>,
    config: ServerConfig,
) -> Result<RunningServer, ServerError> {
    let addr = listener
        .local_addr()
        .map_err(|error| ServerError::Io(error.to_string()))?;
    let tls_acceptor = match config.tls.as_ref() {
        Some(tls) => Some(build_tls_acceptor(tls)?),
        None => None,
    };
    let scheme = if tls_acceptor.is_some() {
        "https"
    } else {
        "http"
    };
    let cancel = CancellationToken::new();
    let task_cancel = cancel.clone();
    let app = router(backend, config, addr.to_string());
    let task = tokio::spawn(async move {
        let service = app.into_make_service_with_connect_info::<PeerAddr>();
        match tls_acceptor {
            Some(acceptor) => {
                let tls_listener = TlsListener {
                    inner: listener,
                    acceptor,
                };
                let _ = axum::serve(tls_listener, service)
                    .with_graceful_shutdown(async move { task_cancel.cancelled().await })
                    .await;
            }
            None => {
                let plain_listener = PlainListener { inner: listener };
                let _ = axum::serve(plain_listener, service)
                    .with_graceful_shutdown(async move { task_cancel.cancelled().await })
                    .await;
            }
        }
    });
    Ok(RunningServer {
        port: addr.port(),
        url: format!("{scheme}://{BIND_ADDR}:{}", addr.port()),
        cancel,
        task,
    })
}

fn router(backend: Arc<dyn Backend>, config: ServerConfig, bind: String) -> Router {
    let allowed_tools = config
        .allowed_tools
        .iter()
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty() && !tool_policy::is_tool_blocked(name))
        .collect();
    let mut tokens: Vec<TokenEntry> = Vec::new();
    let mut push_token = |token: &str, scopes: Vec<String>| {
        let token = token.trim();
        if token.is_empty() || tokens.iter().any(|existing| existing.token == token) {
            return;
        }
        let label = format!("token-{}", tokens.len() + 1);
        let all_scopes = SCOPES
            .iter()
            .map(|scope| scope.to_string())
            .collect::<Vec<_>>();
        let scopes = if scopes.is_empty() {
            all_scopes
        } else {
            scopes
        };
        tokens.push(TokenEntry {
            token: token.to_string(),
            label,
            scopes: scopes.into_iter().collect(),
        });
    };
    for token in config.tokens {
        push_token(&token, Vec::new());
    }
    for scoped in config.scoped_tokens {
        push_token(&scoped.token, scoped.scopes);
    }
    let persisted_usage = backend.load_usage();
    let state = Arc::new(ServerState {
        backend,
        tokens,
        allowed_tools,
        bind,
        usage: std::sync::Mutex::new(persisted_usage),
    });
    Router::new()
        .route("/health", get(health))
        .route("/v1/models", get(models))
        .route("/v1/chat/completions", post(chat_completions))
        .route("/v1/completions", post(completions))
        .route("/v1/embeddings", post(embeddings))
        .route("/v1/code/search", get(code_search))
        .route("/v1/rag/search", get(rag_search))
        .route("/v1/missions", get(missions_list).post(create_mission))
        .route("/v1/mission-requests", get(mission_requests_list))
        .route("/v1/mission-requests/{id}", get(mission_request_get))
        .route(
            "/v1/mission-requests/{id}/cancel",
            post(mission_request_cancel),
        )
        .route(
            "/v1/mission-requests/{id}/retry",
            post(mission_request_retry),
        )
        .route("/v1/missions/{id}", get(mission_detail))
        .route("/v1/missions/{id}/cancel", post(mission_cancel))
        .route("/v1/missions/{id}/resume", post(mission_resume))
        .route("/v1/automations", get(automations_list))
        .route("/v1/automations/{id}", get(automation_get))
        .route("/v1/automations/{id}/run", post(run_automation))
        .route("/v1/usage", get(usage))
        .route("/v1/audit", get(audit_log))
        .route("/v1/audit/verify", get(audit_verify))
        .layer(middleware::from_fn_with_state(state.clone(), track_request))
        .with_state(state)
}

/// Trace d'usage par jeton : requêtes, endpoints et dernière activité.
async fn track_request(
    State(state): State<Arc<ServerState>>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path().to_string();
    let method = request.method().as_str().to_string();
    let started = std::time::Instant::now();
    let label = match token_label(&state, request.headers()) {
        Some(label) => Some(label),
        None if state.tokens.is_empty() => Some("local".to_string()),
        None => None,
    };
    let response = next.run(request).await;
    if path != "/health" {
        if let Some(label) = label.as_deref() {
            {
                if let Ok(mut usage) = state.usage.lock() {
                    let scopes: HashSet<String> = state
                        .tokens
                        .iter()
                        .find(|entry| entry.label == label)
                        .map(|entry| entry.scopes.clone())
                        .unwrap_or_else(|| SCOPES.iter().map(|scope| scope.to_string()).collect());
                    let entry = usage
                        .entry(label.to_string())
                        .or_insert_with(|| TokenUsage {
                            scopes: {
                                let mut list = scopes.iter().cloned().collect::<Vec<_>>();
                                list.sort();
                                list
                            },
                            ..TokenUsage::default()
                        });
                    entry.requests = entry.requests.saturating_add(1);
                    *entry.endpoints.entry(path.clone()).or_default() += 1;
                    entry.last_used_at = Some(epoch_seconds());
                }
            }
            persist_usage(&state);
        }
        if path != "/v1/audit" {
            let status = response.status().as_u16();
            state.backend.record_audit(
                "api",
                &format!("{method} {path}"),
                &format!(
                    "HTTP {status} · {} ms · jeton {}",
                    started.elapsed().as_millis(),
                    label.as_deref().unwrap_or("inconnu")
                ),
            );
        }
    }
    response
}

fn persist_usage(state: &ServerState) {
    let snapshot = state
        .usage
        .lock()
        .map(|usage| usage.clone())
        .unwrap_or_default();
    state.backend.save_usage(&snapshot);
}

/// Retrouve le libellé du jeton Bearer porté par la requête (sans journaliser
/// le secret).
fn token_label(state: &ServerState, headers: &HeaderMap) -> Option<String> {
    let provided = bearer_token(headers)?;
    state
        .tokens
        .iter()
        .find(|entry| secure_eq(provided, &entry.token))
        .map(|entry| entry.label.clone())
}

/// Jeton aléatoire (v4) destiné au trousseau système.
pub fn generate_token() -> String {
    format!(
        "sk-glm-{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    )
}

#[derive(Debug, Clone)]
struct TokenEntry {
    token: String,
    label: String,
    scopes: HashSet<String>,
}

#[derive(Debug, Clone)]
struct AuthInfo {
    label: String,
    scopes: HashSet<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TokenUsage {
    scopes: Vec<String>,
    requests: u64,
    chat_requests: u64,
    errors: u64,
    endpoints: BTreeMap<String, u64>,
    last_used_at: Option<i64>,
}

struct ServerState {
    backend: Arc<dyn Backend>,
    tokens: Vec<TokenEntry>,
    /// Allowlist effective (outils bloqués déjà retirés).
    allowed_tools: HashSet<String>,
    bind: String,
    usage: std::sync::Mutex<HashMap<String, TokenUsage>>,
}

fn epoch_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn record_usage(
    state: &ServerState,
    label: &str,
    scopes: &HashSet<String>,
    chat: bool,
    error: bool,
) {
    {
        if let Ok(mut usage) = state.usage.lock() {
            let entry = usage
                .entry(label.to_string())
                .or_insert_with(|| TokenUsage {
                    scopes: {
                        let mut list = scopes.iter().cloned().collect::<Vec<_>>();
                        list.sort();
                        list
                    },
                    ..TokenUsage::default()
                });
            if chat {
                entry.chat_requests = entry.chat_requests.saturating_add(1);
            }
            if error {
                entry.errors = entry.errors.saturating_add(1);
            }
            entry.last_used_at = Some(epoch_seconds());
        }
    }
    persist_usage(state);
}

fn require_scope(auth: &AuthInfo, scope: &str) -> Result<(), ApiError> {
    if auth.scopes.contains(scope) {
        Ok(())
    } else {
        Err(ApiError::forbidden(format!(
            "Portée « {scope} » requise pour cette route (jeton {} : {}).",
            auth.label,
            auth.scopes.iter().cloned().collect::<Vec<_>>().join(", ")
        )))
    }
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
    /// `tools` demandés alors qu'aucun outil n'est autorisé.
    fn tools_not_enabled() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: "Aucun outil n'est autorisé par le serveur : activez une allowlist dans Réglages → Serveur local, puis redémarrez le serveur.".into(),
            error_type: "invalid_request_error",
            param: Some("tools".into()),
            code: Some("tools_not_enabled"),
        }
    }
    /// Outil absent de l'allowlist ou du registre exposé.
    fn tool_not_allowed(name: &str) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: format!("L'outil « {name} » n'est pas autorisé par l'allowlist du serveur."),
            error_type: "invalid_request_error",
            param: Some("tools".into()),
            code: Some("tool_not_allowed"),
        }
    }
    /// Outil de la liste noire : jamais exposé, même si l'allowlist le cite.
    fn tool_blocked(name: &str) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: format!(
                "L'outil « {name} » est bloqué par la politique de sécurité du serveur et ne peut jamais être exposé."
            ),
            error_type: "invalid_request_error",
            param: Some("tools".into()),
            code: Some("tool_blocked"),
        }
    }
    fn upstream(error: ChatError) -> Self {
        match error {
            ChatError::UnknownModel(model) => Self::not_found(format!("Modèle inconnu : {model}")),
            ChatError::InvalidRequest(message) => Self::bad_request(message),
            ChatError::NotFound(message) => Self {
                status: StatusCode::NOT_FOUND,
                message,
                error_type: "invalid_request_error",
                param: None,
                code: Some("not_found"),
            },
            ChatError::UnsupportedParameter { param, message } => {
                Self::unsupported_parameter(&param, message)
            }
            ChatError::RateLimited(message) => Self::rate_limited(message),
            ChatError::NotImplemented(message) => Self {
                status: StatusCode::NOT_IMPLEMENTED,
                message,
                error_type: "invalid_request_error",
                param: None,
                code: Some("not_implemented"),
            },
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

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// Vérifie le jeton et l'origine. Sans jeton, seule la boucle locale passe.
fn authorize(state: &ServerState, headers: &HeaderMap, peer: IpAddr) -> Result<AuthInfo, ApiError> {
    if !state.tokens.is_empty() {
        let provided = bearer_token(headers).unwrap_or("");
        for expected in &state.tokens {
            if secure_eq(provided, &expected.token) {
                let auth = AuthInfo {
                    label: expected.label.clone(),
                    scopes: expected.scopes.clone(),
                };
                return Ok(auth);
            }
        }
        return Err(ApiError::unauthorized());
    }
    if !is_loopback(peer) {
        return Err(ApiError::forbidden(
            "Aucun jeton configuré : seules les connexions locales sont acceptées.",
        ));
    }
    let auth = AuthInfo {
        label: "local".into(),
        scopes: SCOPES.iter().map(|scope| scope.to_string()).collect(),
    };
    Ok(auth)
}

async fn health(State(state): State<Arc<ServerState>>) -> Json<Value> {
    let mut payload = json!({
        "status": "ok",
        "object": "health",
        "service": "glm-desktop",
        "version": env!("CARGO_PKG_VERSION"),
        "bind": state.bind,
    });
    let extra = state.backend.health().await;
    if let (Some(target), Some(extra)) = (payload.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            target.entry(key.clone()).or_insert_with(|| value.clone());
        }
    }
    Json(payload)
}

async fn models(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "read") {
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
        think: None,
        ..SamplingOptions::default()
    })
}

/// Comportement demandé par `tool_choice`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToolChoice {
    Auto,
    None,
}

impl ToolChoice {
    fn exposes_tools(self) -> bool {
        matches!(self, Self::Auto)
    }
}

fn unknown_tool_field(scope: &str, field: &str) -> ApiError {
    ApiError::invalid_parameter(
        "tools",
        format!("Champ inconnu `{field}` dans {scope} : la requête est refusée, aucun paramètre n'est ignoré."),
    )
}

/// Valide le tableau `tools` au format OpenAI et applique l'allowlist.
///
/// - structure stricte (`type: "function"`, `function.name`, JSON Schema
///   objet) ; tout champ inconnu est refusé ;
/// - 32 outils et 64 Kio maximum ;
/// - noms uniques et conformes à la grammaire OpenAI ;
/// - liste noire prioritaire, puis allowlist.
fn parse_tools(
    value: Option<&Value>,
    allowed: &HashSet<String>,
) -> Result<Vec<ToolDefinition>, ApiError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    let Value::Array(items) = value else {
        return Err(ApiError::invalid_parameter(
            "tools",
            "`tools` doit être un tableau de définitions de fonctions.",
        ));
    };
    if items.is_empty() {
        return Ok(Vec::new());
    }
    if allowed.is_empty() {
        return Err(ApiError::tools_not_enabled());
    }
    if items.len() > tool_policy::MAX_TOOLS {
        return Err(ApiError::invalid_parameter(
            "tools",
            format!("`tools` accepte au plus {} outils.", tool_policy::MAX_TOOLS),
        ));
    }
    let size = serde_json::to_string(value)
        .map(|json| json.len())
        .unwrap_or(0);
    if size > tool_policy::MAX_TOOLS_BYTES {
        return Err(ApiError::invalid_parameter(
            "tools",
            format!(
                "`tools` est limité à {} Kio.",
                tool_policy::MAX_TOOLS_BYTES / 1024
            ),
        ));
    }

    let mut definitions = Vec::with_capacity(items.len());
    let mut names = HashSet::new();
    for (index, item) in items.iter().enumerate() {
        let Some(object) = item.as_object() else {
            return Err(ApiError::invalid_parameter(
                "tools",
                format!("`tools[{index}]` doit être un objet."),
            ));
        };
        for field in object.keys() {
            if !matches!(field.as_str(), "type" | "function") {
                return Err(unknown_tool_field(&format!("`tools[{index}]`"), field));
            }
        }
        match object.get("type").and_then(Value::as_str) {
            Some("function") => {}
            Some(other) => {
                return Err(ApiError::unsupported_parameter(
                    "tools",
                    format!(
                        "Type d'outil non pris en charge à l'index {index} : `{other}` (seul `function` l'est)."
                    ),
                ))
            }
            None => {
                return Err(ApiError::invalid_parameter(
                    "tools",
                    format!("`tools[{index}].type` est requis et doit valoir `function`."),
                ))
            }
        }
        let Some(function) = object.get("function").and_then(Value::as_object) else {
            return Err(ApiError::invalid_parameter(
                "tools",
                format!("`tools[{index}].function` doit être un objet."),
            ));
        };
        for field in function.keys() {
            if !matches!(field.as_str(), "name" | "description" | "parameters") {
                return Err(unknown_tool_field(
                    &format!("`tools[{index}].function`"),
                    field,
                ));
            }
        }
        let Some(name) = function.get("name").and_then(Value::as_str) else {
            return Err(ApiError::invalid_parameter(
                "tools",
                format!("`tools[{index}].function.name` est requis et doit être une chaîne."),
            ));
        };
        let name = name.trim();
        if !tool_policy::is_valid_tool_name(name) {
            return Err(ApiError::invalid_parameter(
                "tools",
                format!(
                    "Nom d'outil invalide à l'index {index} : « {name} » (1–{0} caractères [a-zA-Z0-9_-]).",
                    tool_policy::MAX_TOOL_NAME_CHARS
                ),
            ));
        }
        if !names.insert(name.to_string()) {
            return Err(ApiError::invalid_parameter(
                "tools",
                format!("Nom d'outil en double : « {name} »."),
            ));
        }
        let description = match function.get("description") {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(text)) => {
                if text.chars().count() > tool_policy::MAX_TOOL_DESCRIPTION_CHARS {
                    return Err(ApiError::invalid_parameter(
                        "tools",
                        format!(
                            "La description de « {name} » est limitée à {} caractères.",
                            tool_policy::MAX_TOOL_DESCRIPTION_CHARS
                        ),
                    ));
                }
                text.clone()
            }
            Some(_) => {
                return Err(ApiError::invalid_parameter(
                    "tools",
                    format!("`tools[{index}].function.description` doit être une chaîne."),
                ))
            }
        };
        let parameters = match function.get("parameters") {
            None | Some(Value::Null) => json!({ "type": "object", "properties": {} }),
            Some(Value::Object(schema)) => {
                if let Some(kind) = schema.get("type").and_then(Value::as_str) {
                    if kind != "object" {
                        return Err(ApiError::invalid_parameter(
                            "tools",
                            format!(
                                "`tools[{index}].function.parameters` doit être un JSON Schema d'objet (type `object`)."
                            ),
                        ));
                    }
                }
                Value::Object(schema.clone())
            }
            Some(_) => {
                return Err(ApiError::invalid_parameter(
                    "tools",
                    format!("`tools[{index}].function.parameters` doit être un JSON Schema objet."),
                ))
            }
        };
        if tool_policy::is_tool_blocked(name) {
            return Err(ApiError::tool_blocked(name));
        }
        if !allowed.contains(name) {
            return Err(ApiError::tool_not_allowed(name));
        }
        definitions.push(ToolDefinition {
            name: name.to_string(),
            description,
            parameters,
        });
    }
    Ok(definitions)
}

/// Valide `tool_choice`. `auto` et `none` sont supportés ; `required` et le
/// forçage d'une fonction précise sont refusés explicitement en 400.
fn parse_tool_choice(value: Option<&Value>) -> Result<ToolChoice, ApiError> {
    let Some(value) = value else {
        return Ok(ToolChoice::Auto);
    };
    match value {
        Value::Null => Ok(ToolChoice::Auto),
        Value::String(choice) => match choice.as_str() {
            "auto" => Ok(ToolChoice::Auto),
            "none" => Ok(ToolChoice::None),
            "required" => Err(ApiError::unsupported_parameter(
                "tool_choice",
                "`tool_choice: \"required\"` n'est pas pris en charge par ce serveur ; utilisez `auto` ou `none`.",
            )),
            other => Err(ApiError::invalid_parameter(
                "tool_choice",
                format!("Valeur `tool_choice` inconnue : `{other}` (auto, none, required ou objet fonction)."),
            )),
        },
        Value::Object(object) => {
            for field in object.keys() {
                if !matches!(field.as_str(), "type" | "function") {
                    return Err(ApiError::invalid_parameter(
                        "tool_choice",
                        format!(
                            "Champ inconnu `{field}` dans `tool_choice` : la requête est refusée."
                        ),
                    ));
                }
            }
            let kind = object.get("type").and_then(Value::as_str);
            if kind != Some("function") {
                return Err(ApiError::invalid_parameter(
                    "tool_choice",
                    "`tool_choice.type` doit valoir `function`.",
                ));
            }
            let name = object
                .get("function")
                .and_then(Value::as_object)
                .and_then(|function| function.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            Err(ApiError::unsupported_parameter(
                "tool_choice",
                format!(
                    "Forcer une fonction précise (`{name}`) n'est pas pris en charge ; utilisez `auto` ou `none`."
                ),
            ))
        }
        _ => Err(ApiError::invalid_parameter(
            "tool_choice",
            "`tool_choice` doit être `auto`, `none`, `required` ou un objet fonction.",
        )),
    }
}

/// Convertit les `tool_calls` d'un message assistant OpenAI en appels
/// normalisés. `arguments` reste une chaîne JSON côté API ; elle est analysée
/// en `Value` pour le provider.
fn parse_wire_tool_calls(value: Option<&Value>, index: usize) -> Result<Vec<ToolCall>, ApiError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    let Value::Array(items) = value else {
        return Err(ApiError::invalid_parameter(
            "messages",
            format!("`messages[{index}].tool_calls` doit être un tableau."),
        ));
    };
    let mut calls = Vec::with_capacity(items.len());
    for (position, item) in items.iter().enumerate() {
        let Some(object) = item.as_object() else {
            return Err(ApiError::invalid_parameter(
                "messages",
                format!("`messages[{index}].tool_calls[{position}]` doit être un objet."),
            ));
        };
        for field in object.keys() {
            if !matches!(field.as_str(), "id" | "type" | "function") {
                return Err(ApiError::invalid_parameter(
                    "messages",
                    format!(
                        "Champ inconnu `{field}` dans `messages[{index}].tool_calls[{position}]`."
                    ),
                ));
            }
        }
        if let Some(kind) = object.get("type").and_then(Value::as_str) {
            if kind != "function" {
                return Err(ApiError::unsupported_parameter(
                    "messages",
                    format!(
                        "Type de tool_call non pris en charge à l'index {index}.{position} : `{kind}`."
                    ),
                ));
            }
        }
        let id = object
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|id| !id.is_empty());
        let Some(id) = id else {
            return Err(ApiError::invalid_parameter(
                "messages",
                format!("`messages[{index}].tool_calls[{position}].id` est requis."),
            ));
        };
        let Some(function) = object.get("function").and_then(Value::as_object) else {
            return Err(ApiError::invalid_parameter(
                "messages",
                format!("`messages[{index}].tool_calls[{position}].function` est requis."),
            ));
        };
        for field in function.keys() {
            if !matches!(field.as_str(), "name" | "arguments") {
                return Err(ApiError::invalid_parameter(
                    "messages",
                    format!(
                        "Champ inconnu `{field}` dans `messages[{index}].tool_calls[{position}].function`."
                    ),
                ));
            }
        }
        let name = function
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty());
        let Some(name) = name else {
            return Err(ApiError::invalid_parameter(
                "messages",
                format!("`messages[{index}].tool_calls[{position}].function.name` est requis."),
            ));
        };
        let arguments = match function.get("arguments") {
            None | Some(Value::Null) => Value::Object(serde_json::Map::new()),
            Some(Value::String(raw)) => {
                serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.clone()))
            }
            Some(value @ Value::Object(_)) => value.clone(),
            Some(_) => {
                return Err(ApiError::invalid_parameter(
                    "messages",
                    format!(
                        "`messages[{index}].tool_calls[{position}].function.arguments` doit être une chaîne JSON."
                    ),
                ))
            }
        };
        calls.push(ToolCall {
            id: id.to_string(),
            name: name.to_string(),
            arguments,
        });
    }
    Ok(calls)
}

#[derive(Debug, Deserialize)]
struct WireMessage {
    #[serde(default)]
    role: String,
    #[serde(default)]
    content: Value,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    tool_calls: Option<Value>,
    #[serde(default)]
    tool_call_id: Option<String>,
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
    let mut messages: Vec<Message> = Vec::new();
    for (index, message) in wire.iter().enumerate() {
        let (text, images) = wire_content(&message.content);
        // Les résultats d'outils suivent le protocole OpenAI : ils gardent leur
        // `tool_call_id` et leur nom, et sont transmis au provider tels quels.
        if message.role == "tool" {
            let id = message
                .tool_call_id
                .as_deref()
                .map(str::trim)
                .filter(|id| !id.is_empty());
            let Some(id) = id else {
                return Err(ApiError::invalid_parameter(
                    "messages",
                    format!(
                        "`messages[{index}].tool_call_id` est requis pour un message `role=tool`."
                    ),
                ));
            };
            if !images.is_empty() {
                return Err(ApiError::bad_request(format!(
                    "images non prises en charge pour ce rôle (index {index})"
                )));
            }
            let mut out = Message::new(Role::Tool, text);
            out.tool_call_id = Some(id.to_string());
            out.tool_name = message
                .name
                .as_deref()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string);
            messages.push(out);
            continue;
        }
        if message.role == "function" {
            let text = format!(
                "[function result{}]\n{text}",
                message
                    .name
                    .as_deref()
                    .map(|name| format!(" {name}"))
                    .unwrap_or_default()
            );
            if text.trim().is_empty() && images.is_empty() {
                continue;
            }
            if !images.is_empty() {
                return Err(ApiError::bad_request(format!(
                    "images non prises en charge pour ce rôle (index {index})"
                )));
            }
            messages.push(Message::new(Role::User, text));
            continue;
        }
        let role = match message.role.as_str() {
            "system" | "developer" => Role::System,
            "user" => Role::User,
            "assistant" => Role::Assistant,
            other => {
                return Err(ApiError::bad_request(format!(
                    "rôle inconnu à l'index {index} : {other}"
                )))
            }
        };
        if message.tool_calls.is_some() && role != Role::Assistant {
            return Err(ApiError::invalid_parameter(
                "messages",
                format!(
                    "`messages[{index}].tool_calls` n'est valide que pour un message assistant."
                ),
            ));
        }
        let tool_calls = parse_wire_tool_calls(message.tool_calls.as_ref(), index)?;
        if text.trim().is_empty() && images.is_empty() && tool_calls.is_empty() {
            continue;
        }
        if role != Role::User && !images.is_empty() {
            return Err(ApiError::bad_request(format!(
                "images non prises en charge pour ce rôle (index {index})"
            )));
        }
        let mut out = if tool_calls.is_empty() {
            Message::new(role, text)
        } else {
            Message::assistant_tool_calls(text, tool_calls)
        };
        out.images = images;
        messages.push(out);
    }
    if !messages.iter().any(|message| {
        message.role != Role::System
            && (!message.content.trim().is_empty()
                || !message.tool_calls.is_empty()
                || message.role == Role::Tool)
    }) {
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
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "write") {
        return error.into_response();
    }
    record_usage(&state, &auth.label, &auth.scopes, true, false);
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
    // Les outils sont validés avant tout appel au provider : structure OpenAI,
    // liste noire prioritaire, puis allowlist. `tool_choice: none` retire les
    // définitions du corps provider.
    let tools = match parse_tools(value.get("tools"), &state.allowed_tools) {
        Ok(tools) => tools,
        Err(error) => return error.into_response(),
    };
    let tool_choice = match parse_tool_choice(value.get("tool_choice")) {
        Ok(choice) => choice,
        Err(error) => return error.into_response(),
    };
    let provider_tools = if tool_choice.exposes_tools() {
        tools
    } else {
        Vec::new()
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
    let receiver = match state
        .backend
        .chat(&model, messages, provider_tools, options, cancel)
        .await
    {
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

/// Arguments d'un outil au format OpenAI : toujours une **chaîne JSON**.
fn tool_arguments(arguments: &Value) -> String {
    match arguments {
        Value::String(raw) => raw.clone(),
        other => serde_json::to_string(other).unwrap_or_else(|_| "{}".into()),
    }
}

fn tool_call_json(call: &ToolCall) -> Value {
    json!({
        "id": call.id,
        "type": "function",
        "function": {
            "name": call.name,
            "arguments": tool_arguments(&call.arguments),
        }
    })
}

async fn collect_response(
    mut receiver: UnboundedReceiver<ChatEvent>,
    id: String,
    model: String,
) -> Result<Json<Value>, ApiError> {
    let mut content = String::new();
    let mut tool_calls: Vec<ToolCall> = Vec::new();
    let mut usage = Usage::default();
    let mut stopped = false;
    while let Some(event) = receiver.recv().await {
        match event {
            ChatEvent::Token { delta } => content.push_str(&delta),
            ChatEvent::Thinking { .. } => {}
            ChatEvent::ToolCall {
                id,
                name,
                arguments,
            } => tool_calls.push(ToolCall {
                id,
                name,
                arguments,
            }),
            ChatEvent::Done {
                usage: completed,
                stopped: cancelled,
            } => {
                usage = completed;
                stopped = cancelled;
            }
            ChatEvent::Error { message } => {
                return Err(ApiError::upstream(ChatError::Provider(message)))
            }
        }
    }
    let finish = if !tool_calls.is_empty() && !stopped {
        "tool_calls"
    } else {
        "stop"
    };
    let message = if tool_calls.is_empty() {
        json!({ "role": "assistant", "content": content })
    } else {
        json!({
            "role": "assistant",
            "content": if content.is_empty() { Value::Null } else { Value::String(content) },
            "tool_calls": tool_calls.iter().map(tool_call_json).collect::<Vec<_>>(),
        })
    };
    Ok(Json(json!({
        "id": id,
        "object": "chat.completion",
        "created": unix_seconds(),
        "model": model,
        "choices": [{
            "index": 0,
            "message": message,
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
    tool_index: usize,
    tool_calls_sent: bool,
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
        tool_index: 0,
        tool_calls_sent: false,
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
                    Some(ChatEvent::ToolCall {
                        id,
                        name,
                        arguments,
                    }) => {
                        let index = state.tool_index;
                        state.tool_index += 1;
                        state.tool_calls_sent = true;
                        let data = chunk_payload(
                            &state.id,
                            state.created,
                            &state.model,
                            json!({
                                "tool_calls": [{
                                    "index": index,
                                    "id": id,
                                    "type": "function",
                                    "function": {
                                        "name": name,
                                        "arguments": tool_arguments(&arguments),
                                    }
                                }]
                            }),
                            None,
                            None,
                        );
                        return Some((Ok::<_, Infallible>(Event::default().data(data)), state));
                    }
                    Some(ChatEvent::Done { usage, stopped }) => {
                        state.usage = usage;
                        state.final_emitted = true;
                        let finish = if state.tool_calls_sent && !stopped {
                            "tool_calls"
                        } else {
                            "stop"
                        };
                        let data = chunk_payload(
                            &state.id,
                            state.created,
                            &state.model,
                            json!({}),
                            Some(finish),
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
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "write") {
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
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "write") {
        return error.into_response();
    }
    record_usage(&state, &auth.label, &auth.scopes, true, false);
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
        .chat(
            &model,
            vec![Message::user(prompt)],
            Vec::new(),
            options,
            cancel,
        )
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

fn backend_json(
    result: Result<Value, ChatError>,
    state: &ServerState,
    auth: &AuthInfo,
) -> Response {
    match result {
        Ok(value) => Json(value).into_response(),
        Err(error) => {
            record_usage(state, &auth.label, &auth.scopes, false, true);
            ApiError::upstream(error).into_response()
        }
    }
}

async fn code_search(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "read") {
        return error.into_response();
    }
    let query = params
        .get("q")
        .or_else(|| params.get("query"))
        .map(|value| value.trim())
        .unwrap_or("");
    if query.is_empty() {
        return ApiError::bad_request("Paramètre `q` requis.").into_response();
    }
    let relation = params
        .get("relation")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .unwrap_or("symbols");
    let limit = params
        .get("limit")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(20)
        .clamp(1, 100);
    let max_lines = params
        .get("max_lines")
        .and_then(|value| value.parse::<u32>().ok());
    let result = state
        .backend
        .code_search(query, relation, limit, max_lines)
        .await;
    backend_json(result, &state, &auth)
}

async fn rag_search(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "read") {
        return error.into_response();
    }
    let query = params
        .get("q")
        .or_else(|| params.get("query"))
        .map(|value| value.trim())
        .unwrap_or("");
    if query.is_empty() {
        return ApiError::bad_request("Paramètre `q` requis.").into_response();
    }
    let limit = params
        .get("limit")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(8)
        .clamp(1, 50);
    let result = state.backend.rag_search(query, limit).await;
    backend_json(result, &state, &auth)
}

async fn missions_list(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "read") {
        return error.into_response();
    }
    let result = state.backend.missions_list().await;
    backend_json(result, &state, &auth)
}

async fn create_mission(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "missions") {
        return error.into_response();
    }
    if body.len() > MAX_BODY_BYTES {
        return ApiError::bad_request("Requête trop volumineuse.").into_response();
    }
    let payload: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(error) => {
            return ApiError::bad_request(format!("JSON invalide : {error}")).into_response()
        }
    };
    let result = state.backend.create_mission(payload).await;
    match result {
        Ok(value) => {
            if value.get("queued").and_then(Value::as_bool) == Some(true) {
                (StatusCode::ACCEPTED, Json(value)).into_response()
            } else {
                Json(value).into_response()
            }
        }
        Err(error) => {
            record_usage(&state, &auth.label, &auth.scopes, false, true);
            ApiError::upstream(error).into_response()
        }
    }
}

async fn mission_detail(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "read") {
        return error.into_response();
    }
    let result = state.backend.mission_detail(&id).await;
    backend_json(result, &state, &auth)
}

async fn mission_request_get(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "read") {
        return error.into_response();
    }
    let result = state.backend.mission_request_get(&id).await;
    backend_json(result, &state, &auth)
}

async fn mission_requests_list(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "read") {
        return error.into_response();
    }
    let status = params
        .get("status")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty());
    let limit = params
        .get("limit")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(20)
        .clamp(1, 100);
    let result = state.backend.mission_requests_list(status, limit).await;
    backend_json(result, &state, &auth)
}

async fn mission_request_cancel(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "missions") {
        return error.into_response();
    }
    let result = state.backend.mission_request_cancel(&id).await;
    backend_json(result, &state, &auth)
}

async fn mission_request_retry(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "missions") {
        return error.into_response();
    }
    let result = state.backend.mission_request_retry(&id).await;
    backend_json(result, &state, &auth)
}

async fn mission_cancel(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "missions") {
        return error.into_response();
    }
    let result = state.backend.mission_cancel(&id).await;
    backend_json(result, &state, &auth)
}

async fn mission_resume(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "missions") {
        return error.into_response();
    }
    let result = state.backend.mission_resume(&id).await;
    backend_json(result, &state, &auth)
}

async fn audit_verify(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "read") {
        return error.into_response();
    }
    let result = state.backend.audit_verify().await;
    backend_json(result, &state, &auth)
}

async fn automation_get(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "read") {
        return error.into_response();
    }
    let result = state.backend.automation_get(&id).await;
    backend_json(result, &state, &auth)
}

async fn automations_list(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "read") {
        return error.into_response();
    }
    let result = state.backend.automations_list().await;
    backend_json(result, &state, &auth)
}

async fn run_automation(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "missions") {
        return error.into_response();
    }
    let result = state.backend.run_automation(&id).await;
    backend_json(result, &state, &auth)
}

async fn audit_log(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "read") {
        return error.into_response();
    }
    let limit = params
        .get("limit")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(50)
        .clamp(1, 500);
    let result = state.backend.audit_events(limit).await;
    backend_json(result, &state, &auth)
}

async fn usage(
    State(state): State<Arc<ServerState>>,
    connect: ConnectInfo<PeerAddr>,
    headers: HeaderMap,
) -> Response {
    let auth = match authorize(&state, &headers, connect.0.ip()) {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };
    if let Err(error) = require_scope(&auth, "read") {
        return error.into_response();
    }
    let entries = state
        .tokens
        .iter()
        .map(|entry| {
            let usage = state
                .usage
                .lock()
                .ok()
                .and_then(|map| map.get(&entry.label).cloned())
                .unwrap_or_default();
            let hint: String = entry
                .token
                .chars()
                .rev()
                .take(4)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            json!({
                "label": entry.label,
                "hint": hint,
                "scopes": usage.scopes,
                "requests": usage.requests,
                "chatRequests": usage.chat_requests,
                "errors": usage.errors,
                "endpoints": usage.endpoints,
                "lastUsedAt": usage.last_used_at,
            })
        })
        .collect::<Vec<_>>();
    Json(json!({ "authRequired": !state.tokens.is_empty(), "tokens": entries })).into_response()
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
