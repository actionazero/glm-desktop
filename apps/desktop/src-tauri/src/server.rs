//! Serveur local compatible OpenAI exposé par l'application desktop (M14).
//!
//! Le backend réutilise le pipeline providers existant (clés du trousseau,
//! `num_ctx` Ollama, opt-in cloud) mais ne fournit **aucun outil** : l'API ne
//! peut donc rien exécuter sur la machine. Les options d'échantillonnage sont
//! validées contre les capacités du provider puis transmises.
//!
//! Les embeddings utilisent le repli local déterministe du RAG M9
//! (`glm_memory::local_embedding`, 256 dimensions), sans réseau.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use glm_llm::provider::{self, ChatStream, ModelInfo, Provider, ProviderConfig};
use glm_llm::{Message, SamplingOptions, ToolDefinition};
use glm_memory::Db;
use glm_server::{Backend, ChatError, ModelEntry, ServerConfig, ServerError};
use serde::Serialize;
use tokio_util::sync::CancellationToken;

use crate::commands::resolve_provider;
use crate::commands_providers::{is_local, ollama_num_ctx};
use crate::documents::{self, EmbeddingConfig};
use crate::secrets;

/// Clé du trousseau pour le jeton Bearer du serveur.
pub const TOKEN_ACCOUNT: &str = "server-token";
/// Réglage SQLite du port.
pub const PORT_KEY: &str = "server.port";
/// Réglage SQLite : exiger un jeton Bearer.
pub const TOKEN_ENABLED_KEY: &str = "server.tokenEnabled";
const LIST_TIMEOUT: Duration = Duration::from_secs(8);

fn cloud_enabled(db: &Db) -> bool {
    db.get_setting("providers.cloudEnabled")
        .ok()
        .flatten()
        .map(|value| value != "false")
        .unwrap_or(true)
}

fn parse_protocol(value: &str) -> Result<glm_llm::provider::Protocol, String> {
    match value {
        "ollama" => Ok(glm_llm::provider::Protocol::Ollama),
        "openai" => Ok(glm_llm::provider::Protocol::OpenAiCompat),
        "anthropic" => Ok(glm_llm::provider::Protocol::Anthropic),
        "google" => Ok(glm_llm::provider::Protocol::Google),
        "unsloth" => Ok(glm_llm::provider::Protocol::Unsloth),
        other => Err(format!("Protocole inconnu : {other}")),
    }
}

/// Construit un client pour le listing (l'erreur de clé est explicite).
fn client_for(db: &Db, stored: &glm_memory::Provider) -> Result<Arc<dyn Provider>, String> {
    let protocol = parse_protocol(&stored.protocol)?;
    let api_key = if protocol == glm_llm::provider::Protocol::Ollama {
        None
    } else {
        secrets::load(&stored.id)?
    };
    let config = ProviderConfig {
        id: stored.id.clone(),
        name: stored.name.clone(),
        protocol,
        base_url: stored.base_url.clone(),
        api_key,
        num_ctx: ollama_num_ctx(db, &stored.id),
    };
    Ok(provider::build(&config))
}

/// Backend de l'application : base réelle + trousseau système.
pub struct DesktopBackend {
    pub db: Arc<Db>,
}

impl DesktopBackend {
    pub fn new(db: Arc<Db>) -> Self {
        Self { db }
    }

    async fn list_provider_models(&self, stored: &glm_memory::Provider) -> Vec<ModelInfo> {
        let client = match client_for(&self.db, stored) {
            Ok(client) => client,
            Err(_) => return Vec::new(),
        };
        match tokio::time::timeout(LIST_TIMEOUT, client.list_models()).await {
            Ok(Ok(models)) => models,
            _ => Vec::new(),
        }
    }

    /// Entrée `/v1/models` du moteur d'embeddings configuré (Unsloth/OpenAI).
    fn embedding_model_entry(&self) -> Option<ModelEntry> {
        let config = EmbeddingConfig::load(&self.db);
        if !matches!(config.provider.as_str(), "unsloth" | "openai") {
            return None;
        }
        let stored = config
            .provider_id
            .as_deref()
            .and_then(|id| self.db.get_provider(id).ok().flatten());
        let provider_id = config
            .provider_id
            .clone()
            .unwrap_or_else(|| config.provider.clone());
        let provider_name = stored
            .as_ref()
            .map(|provider| provider.name.clone())
            .unwrap_or_else(|| {
                if config.provider == "unsloth" {
                    "Unsloth Studio".to_string()
                } else {
                    "OpenAI-compatible".to_string()
                }
            });
        let local = stored
            .as_ref()
            .map(is_local)
            .unwrap_or(config.provider == "unsloth");
        let mut entry = ModelEntry::new(provider_id, provider_name, config.model, local);
        entry.embeddings = true;
        entry.embedding_dimensions = config.dimensions;
        Some(entry)
    }

    async fn resolve(
        &self,
        model: &str,
    ) -> Result<(Arc<dyn Provider>, String, String, String), ChatError> {
        let cloud = cloud_enabled(&self.db);
        let mut providers = self
            .db
            .list_providers()
            .map_err(|error| ChatError::Provider(error.to_string()))?
            .into_iter()
            .filter(|provider| provider.enabled && (cloud || is_local(provider)))
            .collect::<Vec<_>>();
        providers.sort_by_key(|provider| !is_local(provider));

        if let Some((prefix, rest)) = model.split_once('/') {
            if !rest.trim().is_empty() {
                if let Some(stored) = providers.iter().find(|provider| provider.id == prefix) {
                    let client = resolve_provider(&self.db, &stored.id)
                        .map_err(ChatError::InvalidRequest)?;
                    return Ok((
                        client,
                        stored.id.clone(),
                        stored.name.clone(),
                        rest.trim().to_string(),
                    ));
                }
            }
        }

        for stored in providers {
            let models = self.list_provider_models(&stored).await;
            if models.iter().any(|entry| entry.name == model) {
                let client =
                    resolve_provider(&self.db, &stored.id).map_err(ChatError::InvalidRequest)?;
                return Ok((
                    client,
                    stored.id.clone(),
                    stored.name.clone(),
                    model.to_string(),
                ));
            }
        }
        Err(ChatError::UnknownModel(model.to_string()))
    }
}

#[async_trait]
impl Backend for DesktopBackend {
    async fn models(&self) -> Vec<ModelEntry> {
        let providers = match self.db.list_providers() {
            Ok(providers) => providers,
            Err(_) => return Vec::new(),
        };
        let cloud = cloud_enabled(&self.db);
        let mut entries = Vec::new();
        for stored in providers
            .into_iter()
            .filter(|provider| provider.enabled && (cloud || is_local(provider)))
        {
            let local = is_local(&stored);
            for model in self.list_provider_models(&stored).await {
                let mut entry = ModelEntry::new(
                    stored.id.clone(),
                    stored.name.clone(),
                    model.name.clone(),
                    local,
                );
                entry.context_length = model.context_length;
                entry.tools = model.tools;
                entry.vision = model.vision;
                entry.loaded = model.loaded;
                entries.push(entry);
            }
        }
        if let Some(entry) = self.embedding_model_entry() {
            entries.push(entry);
        }
        glm_server::dedupe_models(entries)
    }

    async fn chat(
        &self,
        model: &str,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, ChatError> {
        let (client, provider_id, provider_name, model_name) = self.resolve(model).await?;
        let capabilities = client.sampling_capabilities();
        if let Some(param) = options.first_unsupported(&capabilities) {
            return Err(ChatError::UnsupportedParameter {
                param: param.to_string(),
                message: format!(
                    "Le paramètre `{param}` n'est pas pris en charge par le provider \
                     {provider_name} ({provider_id})."
                ),
            });
        }
        client
            .chat_with_options(&model_name, messages, tools, options, cancel)
            .await
            .map_err(|error| ChatError::Provider(error.to_string()))
    }

    async fn embeddings(
        &self,
        model: &str,
        inputs: Vec<String>,
    ) -> Result<Vec<Vec<f32>>, ChatError> {
        let config = EmbeddingConfig::load(&self.db);
        let provider_id = config
            .provider_id
            .clone()
            .unwrap_or_else(|| config.provider.clone());
        let known = model == glm_server::EMBEDDING_MODEL_ID
            || model == glm_server::EMBEDDING_MODEL_ALIAS
            || model == config.model
            || model == format!("{provider_id}/{}", config.model);
        if !known {
            return Err(ChatError::UnknownModel(model.to_string()));
        }
        // Unsloth (et OpenAI-compatible) : embeddings réels du provider actif.
        // Ollama/local conservent le repli local déterministe documenté.
        if config.provider == "unsloth" || config.provider == "openai" {
            return documents::provider_embed(&config, &inputs)
                .await
                .map_err(ChatError::Provider);
        }
        Ok(inputs
            .iter()
            .map(|text| glm_memory::local_embedding(text))
            .collect())
    }
}

/// État exposé aux réglages.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub running: bool,
    pub port: u16,
    pub url: String,
    pub auth_required: bool,
    pub token_hint: Option<String>,
    pub version: String,
}

/// Gestion du cycle de vie du serveur.
#[derive(Default)]
pub struct ServerManager {
    running: Mutex<Option<glm_server::RunningServer>>,
}

impl ServerManager {
    fn configured_port(db: &Db) -> u16 {
        db.get_setting(PORT_KEY)
            .ok()
            .flatten()
            .and_then(|value| value.trim().parse::<u16>().ok())
            .filter(|port| *port >= 1024)
            .unwrap_or(glm_server::DEFAULT_PORT)
    }

    fn token_enabled(db: &Db) -> bool {
        db.get_setting(TOKEN_ENABLED_KEY)
            .ok()
            .flatten()
            .map(|value| value == "true")
            .unwrap_or(false)
    }

    /// Allowlist lue au démarrage : `server.toolAllowlist` (JSON). Les outils
    /// bloqués sont retirés même si la base les contient.
    pub(crate) fn configured_allowlist(db: &Db) -> Vec<String> {
        let raw = db
            .get_setting(glm_server::TOOL_ALLOWLIST_KEY)
            .ok()
            .flatten();
        glm_server::parse_tool_allowlist(raw.as_deref())
    }

    /// Jeton configuré (trousseau), chargé à la demande.
    fn configured_token(db: &Db) -> Result<Option<String>, String> {
        if Self::token_enabled(db) {
            secrets::load(TOKEN_ACCOUNT)
        } else {
            Ok(None)
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
            .lock()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }

    pub fn status(&self, db: &Db) -> ServerStatus {
        let running = self
            .running
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|server| server.port));
        let port = running.unwrap_or_else(|| Self::configured_port(db));
        let token = Self::configured_token(db).unwrap_or(None);
        ServerStatus {
            running: running.is_some(),
            port,
            url: format!("http://{}:{port}", glm_server::BIND_ADDR),
            auth_required: token.is_some(),
            token_hint: token.as_deref().map(secrets::hint),
            version: glm_core::APP_VERSION.to_string(),
        }
    }

    pub async fn start(
        &self,
        db: Arc<Db>,
        allowed_tools: Vec<String>,
    ) -> Result<ServerStatus, String> {
        if let Ok(guard) = self.running.lock() {
            if guard.is_some() {
                return Ok(self.status(&db));
            }
        }
        let port = Self::configured_port(&db);
        let token = if Self::token_enabled(&db) {
            match secrets::load(TOKEN_ACCOUNT)? {
                Some(token) => Some(token),
                None => {
                    // Jeton activé mais absent du trousseau : on en régénère un
                    // et on échoue clairement si le Secret Service est absent.
                    let token = glm_server::generate_token();
                    secrets::store(TOKEN_ACCOUNT, "GLM Desktop — serveur local", &token)?;
                    Some(token)
                }
            }
        } else {
            None
        };
        let backend = Arc::new(DesktopBackend::new(db.clone()));
        let server = glm_server::start(
            backend,
            ServerConfig {
                port,
                token: token.clone(),
                allowed_tools,
            },
        )
        .await
        .map_err(|error| match error {
            ServerError::PortInUse(port) => format!(
                "Le port {port} est déjà utilisé. Choisissez un autre port dans les réglages."
            ),
            other => other.to_string(),
        })?;
        let mut server = Some(server);
        let stored = match self.running.lock() {
            Ok(mut guard) => {
                if guard.is_none() {
                    *guard = server.take();
                    true
                } else {
                    false
                }
            }
            Err(_) => false,
        };
        if !stored {
            if let Some(server) = server {
                server.stop().await;
            }
        }
        Ok(self.status(&db))
    }

    pub async fn stop(&self) {
        let server = self.running.lock().ok().and_then(|mut guard| guard.take());
        if let Some(server) = server {
            server.stop().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_uses_settings_defaults_and_never_exposes_the_token() {
        let db = Db::open_in_memory().expect("base");
        let manager = ServerManager::default();
        let status = manager.status(&db);
        assert!(!status.running);
        assert_eq!(status.port, glm_server::DEFAULT_PORT);
        assert_eq!(status.url, "http://127.0.0.1:8765");
        assert!(!status.auth_required);
        assert!(status.token_hint.is_none());

        db.set_setting(PORT_KEY, "9123").expect("port");
        assert_eq!(manager.status(&db).port, 9123);
    }

    #[test]
    fn local_embeddings_match_the_server_dimensions() {
        let vector = glm_memory::local_embedding("Le marsupial bondit.");
        assert_eq!(vector.len(), glm_server::EMBEDDING_DIMENSIONS);
        assert_eq!(vector.len(), glm_memory::LOCAL_EMBEDDING_DIM);
    }

    #[test]
    fn unsloth_protocol_and_local_flag_are_recognized() {
        assert_eq!(
            parse_protocol("unsloth").expect("protocole"),
            glm_llm::provider::Protocol::Unsloth
        );
    }

    #[test]
    fn embedding_model_entry_uses_the_active_unsloth_engine() {
        let db = Arc::new(Db::open_in_memory().expect("base"));
        let backend = DesktopBackend::new(db.clone());
        assert!(backend.embedding_model_entry().is_none());

        db.set_setting("documents.embedProvider", "unsloth")
            .expect("provider");
        let entry = backend.embedding_model_entry().expect("entrée embeddings");
        assert_eq!(
            entry.id,
            "unsloth-local/sentence-transformers:unsloth/bge-small-en-v1.5"
        );
        assert!(entry.embeddings);
        assert!(entry.local);
        assert_eq!(entry.embedding_dimensions, Some(384));
    }

    /// Stub HTTP minimal : répond une fois à `/v1/embeddings`.
    fn spawn_embeddings_stub() -> u16 {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").expect("stub");
        let port = listener.local_addr().expect("adresse").port();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("connexion");
            let mut buffer = [0u8; 8192];
            let _ = stream.read(&mut buffer);
            let body = serde_json::json!({
                "object": "list",
                "data": [{ "index": 0, "embedding": [0.1, 0.2, 0.3, 0.4] }],
                "model": "sentence-transformers:unsloth/bge-small-en-v1.5"
            })
            .to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
        });
        port
    }

    #[tokio::test]
    async fn unsloth_embeddings_are_routed_to_the_real_provider() {
        let port = spawn_embeddings_stub();
        let db = Arc::new(Db::open_in_memory().expect("base"));
        db.save_provider(
            Some("unsloth-local"),
            "Unsloth Studio (local)",
            "unsloth",
            &format!("http://127.0.0.1:{port}/v1"),
            true,
        )
        .expect("provider");
        db.set_setting("documents.embedProvider", "unsloth")
            .expect("provider embeddings");
        db.set_setting(
            "documents.embedModel",
            "sentence-transformers:unsloth/bge-small-en-v1.5",
        )
        .expect("modèle");
        let backend = DesktopBackend::new(db);
        let vectors = Backend::embeddings(
            &backend,
            glm_server::EMBEDDING_MODEL_ID,
            vec!["ping".into()],
        )
        .await
        .expect("embeddings Unsloth");
        assert_eq!(vectors, vec![vec![0.1, 0.2, 0.3, 0.4]]);
    }

    #[test]
    fn port_setting_is_validated() {
        let db = Db::open_in_memory().expect("base");
        db.set_setting(PORT_KEY, "80").expect("port");
        assert_eq!(
            ServerManager::configured_port(&db),
            glm_server::DEFAULT_PORT
        );
        db.set_setting(PORT_KEY, "abc").expect("port");
        assert_eq!(
            ServerManager::configured_port(&db),
            glm_server::DEFAULT_PORT
        );
    }

    #[test]
    fn tool_allowlist_is_read_from_settings_and_never_includes_blocked_tools() {
        let db = Db::open_in_memory().expect("base");
        assert!(ServerManager::configured_allowlist(&db).is_empty());

        db.set_setting(
            glm_server::TOOL_ALLOWLIST_KEY,
            r#"["read_file","run_shell","mcp__x__write","list_files","read_file"]"#,
        )
        .expect("allowlist");
        assert_eq!(
            ServerManager::configured_allowlist(&db),
            vec!["read_file".to_string(), "list_files".to_string()]
        );
    }
}
