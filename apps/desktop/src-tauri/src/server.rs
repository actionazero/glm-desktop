//! Serveur local compatible OpenAI exposé par l'application desktop (M14).
//!
//! Le backend réutilise le pipeline providers existant (clés du trousseau,
//! `num_ctx` Ollama, opt-in cloud) mais ne fournit **aucun outil** : l'API ne
//! peut donc rien exécuter sur la machine. Les options d'échantillonnage sont
//! validées contre les capacités du provider puis transmises.
//!
//! Les embeddings utilisent le repli local déterministe du RAG M9
//! (`glm_memory::local_embedding`, 256 dimensions), sans réseau.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use glm_llm::provider::{self, ChatStream, ModelInfo, Provider};
use glm_llm::{Message, SamplingOptions, ToolDefinition};
use glm_memory::Db;
use glm_server::{Backend, ChatError, ModelEntry, ServerConfig, ServerError, TokenUsage};
use serde::Serialize;
use tokio_util::sync::CancellationToken;

use crate::commands::resolve_provider;
use crate::commands_providers::{is_local, ollama_num_ctx};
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

/// Construit un client pour le listing (l'erreur de clé est explicite).
fn client_for(db: &Db, stored: &glm_memory::Provider) -> Result<Arc<dyn Provider>, String> {
    let config =
        crate::commands_providers::provider_config(db, stored, ollama_num_ctx(db, &stored.id))?;
    Ok(provider::build(&config))
}

/// Backend de l'application : base réelle + trousseau système.
pub struct DesktopBackend {
    pub db: Arc<Db>,
    pub state: Option<crate::state::AppState>,
}

impl DesktopBackend {
    pub fn with_state(state: crate::state::AppState) -> Self {
        Self {
            db: state.db.clone(),
            state: Some(state),
        }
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
                    let client = match self.state.as_ref() {
                        Some(state) => {
                            crate::commands_providers::resolve_provider_cached(state, &stored.id)
                        }
                        None => resolve_provider(&self.db, &stored.id),
                    }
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
                let client = match self.state.as_ref() {
                    Some(state) => {
                        crate::commands_providers::resolve_provider_cached(state, &stored.id)
                    }
                    None => resolve_provider(&self.db, &stored.id),
                }
                .map_err(ChatError::InvalidRequest)?;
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
                entries.push(entry);
            }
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
        let client = crate::llm_meter::metered_provider(
            client,
            self.db.clone(),
            "server",
            None,
            None,
            provider_id.clone(),
        );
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
        if model != glm_server::EMBEDDING_MODEL_ID && model != glm_server::EMBEDDING_MODEL_ALIAS {
            return Err(ChatError::UnknownModel(model.to_string()));
        }
        Ok(inputs
            .iter()
            .map(|text| glm_memory::local_embedding(text))
            .collect())
    }

    async fn code_search(
        &self,
        query: &str,
        relation: &str,
        limit: u32,
        max_lines: Option<u32>,
    ) -> Result<serde_json::Value, ChatError> {
        glm_memory::code_search_json(&self.db, query, relation, limit, max_lines)
            .map_err(ChatError::InvalidRequest)
    }

    async fn rag_search(&self, query: &str, limit: u32) -> Result<serde_json::Value, ChatError> {
        let hits = self
            .db
            .search_document_chunks_fts(query, limit)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?;
        Ok(serde_json::json!({
            "query": query,
            "hits": hits.into_iter().map(|hit| serde_json::json!({
                "documentId": hit.document_id,
                "name": hit.name,
                "path": hit.path,
                "seq": hit.seq,
                "section": hit.section,
                "page": hit.page,
                "bm25": hit.bm25,
                "content": hit.content,
            })).collect::<Vec<_>>()
        }))
    }

    async fn missions_list(&self) -> Result<serde_json::Value, ChatError> {
        let raw = self
            .db
            .list_mission_states()
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?;
        let missions = raw
            .into_iter()
            .filter_map(|state| serde_json::from_str::<serde_json::Value>(&state).ok())
            .map(|state| {
                let tasks = state
                    .get("tasks")
                    .and_then(serde_json::Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                serde_json::json!({
                    "id": state.get("id"),
                    "goal": state.get("goal"),
                    "status": state.get("status"),
                    "repo": state.get("repo"),
                    "createdAt": state.get("createdAt"),
                    "updatedAt": state.get("updatedAt"),
                    "finishedAt": state.get("finishedAt"),
                    "tasksTotal": tasks.len(),
                    "tasksDone": tasks.iter().filter(|task| task.get("status").and_then(serde_json::Value::as_str) == Some("done")).count(),
                    "tasksFailed": tasks.iter().filter(|task| task.get("status").and_then(serde_json::Value::as_str) == Some("failed")).count(),
                    "verifyCommand": state.get("verifyCommand"),
                    "error": state.get("error"),
                })
            })
            .collect::<Vec<_>>();
        Ok(serde_json::json!({ "missions": missions }))
    }

    async fn create_mission(
        &self,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, ChatError> {
        let Some(state) = self.state.clone() else {
            return Err(ChatError::InvalidRequest(
                "Création de mission indisponible sans état applicatif.".into(),
            ));
        };
        let goal = payload
            .get("goal")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| ChatError::InvalidRequest("Champ `goal` requis.".into()))?
            .to_string();
        let repo = payload
            .get("repo")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| ChatError::InvalidRequest("Champ `repo` requis.".into()))?
            .to_string();
        let acceptance = payload
            .get("acceptance")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let verify_command = payload
            .get("verifyCommand")
            .or_else(|| payload.get("verify_command"))
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let budget_usd = payload
            .get("budgetUsd")
            .or_else(|| payload.get("budget_usd"))
            .and_then(serde_json::Value::as_f64);
        let app = state
            .app_handle
            .lock()
            .ok()
            .and_then(|value| value.clone())
            .ok_or_else(|| ChatError::InvalidRequest("Application indisponible.".into()))?;
        let mission = state
            .missions
            .start(
                app,
                state.clone(),
                goal,
                acceptance,
                verify_command,
                repo,
                budget_usd,
            )
            .await
            .map_err(ChatError::InvalidRequest)?;
        serde_json::to_value(mission.detail(&state.db))
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))
    }

    async fn automations_list(&self) -> Result<serde_json::Value, ChatError> {
        let automations = self
            .db
            .list_automations()
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?;
        serde_json::to_value(serde_json::json!({ "automations": automations }))
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))
    }

    async fn run_automation(&self, id: &str) -> Result<serde_json::Value, ChatError> {
        let Some(state) = self.state.clone() else {
            return Err(ChatError::InvalidRequest(
                "Exécution d'automatisation indisponible sans état applicatif.".into(),
            ));
        };
        let app = state
            .app_handle
            .lock()
            .ok()
            .and_then(|value| value.clone())
            .ok_or_else(|| ChatError::InvalidRequest("Application indisponible.".into()))?;
        let run = state
            .automation
            .run_now(&state, &app, id)
            .map_err(ChatError::InvalidRequest)?;
        Ok(serde_json::json!({
            "automationId": id,
            "queued": run.is_none(),
            "runId": run.map(|run| run.id),
        }))
    }

    async fn mission_detail(&self, id: &str) -> Result<serde_json::Value, ChatError> {
        if let Some(state) = &self.state {
            let mission = state
                .missions
                .get(id)
                .ok_or_else(|| ChatError::NotFound(format!("Mission introuvable : {id}")))?;
            return serde_json::to_value(mission.detail(&state.db))
                .map_err(|error| ChatError::InvalidRequest(error.to_string()));
        }
        let raw = self
            .db
            .get_mission_state(id)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?
            .ok_or_else(|| ChatError::NotFound(format!("Mission introuvable : {id}")))?;
        serde_json::from_str(&raw).map_err(|error| ChatError::InvalidRequest(error.to_string()))
    }

    async fn mission_cancel(&self, id: &str) -> Result<serde_json::Value, ChatError> {
        let state = self.state.as_ref().ok_or_else(|| {
            ChatError::NotImplemented(
                "Annulation de mission indisponible sans état applicatif.".into(),
            )
        })?;
        let mission = state
            .missions
            .cancel(state, id)
            .map_err(ChatError::InvalidRequest)?;
        serde_json::to_value(mission.detail(&state.db))
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))
    }

    async fn mission_request_get(&self, id: &str) -> Result<serde_json::Value, ChatError> {
        let request = self
            .db
            .get_mission_request(id)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?
            .ok_or_else(|| ChatError::NotFound(format!("Demande de mission introuvable : {id}")))?;
        serde_json::to_value(request).map_err(|error| ChatError::InvalidRequest(error.to_string()))
    }

    async fn mission_requests_list(
        &self,
        status: Option<&str>,
        limit: u32,
    ) -> Result<serde_json::Value, ChatError> {
        let requests = self
            .db
            .list_mission_requests(status, limit.clamp(1, 200))
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?;
        Ok(serde_json::json!({ "requests": requests }))
    }

    async fn mission_request_cancel(&self, id: &str) -> Result<serde_json::Value, ChatError> {
        let request = self
            .db
            .get_mission_request(id)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?
            .ok_or_else(|| ChatError::NotFound(format!("Demande de mission introuvable : {id}")))?;
        if request.status != "queued" {
            return Err(ChatError::InvalidRequest(format!(
                "Demande déjà traitée ({}) : annulation impossible.",
                request.status
            )));
        }
        self.db
            .finish_mission_request(id, "canceled", None, None)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?;
        let updated = self
            .db
            .get_mission_request(id)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?
            .ok_or_else(|| ChatError::NotFound(format!("Demande de mission introuvable : {id}")))?;
        serde_json::to_value(updated).map_err(|error| ChatError::InvalidRequest(error.to_string()))
    }

    async fn mission_request_retry(&self, id: &str) -> Result<serde_json::Value, ChatError> {
        let request = self
            .db
            .get_mission_request(id)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?
            .ok_or_else(|| ChatError::NotFound(format!("Demande de mission introuvable : {id}")))?;
        if request.status != "failed" && request.status != "canceled" {
            return Err(ChatError::InvalidRequest(format!(
                "Demande non relançable ({}) : seules les demandes échouées ou annulées peuvent être relancées.",
                request.status
            )));
        }
        if !self
            .db
            .requeue_mission_request(id)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?
        {
            return Err(ChatError::InvalidRequest("Demande non relançable.".into()));
        }
        let updated = self
            .db
            .get_mission_request(id)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?
            .ok_or_else(|| ChatError::NotFound(format!("Demande de mission introuvable : {id}")))?;
        serde_json::to_value(updated).map_err(|error| ChatError::InvalidRequest(error.to_string()))
    }

    async fn mission_resume(&self, id: &str) -> Result<serde_json::Value, ChatError> {
        let state = self.state.as_ref().ok_or_else(|| {
            ChatError::NotImplemented(
                "Reprise de mission indisponible sans état applicatif.".into(),
            )
        })?;
        let app = state
            .app_handle
            .lock()
            .ok()
            .and_then(|value| value.clone())
            .ok_or_else(|| ChatError::InvalidRequest("Application indisponible.".into()))?;
        let mission = state
            .missions
            .resume_failed(&app, state, id, None)
            .await
            .map_err(ChatError::InvalidRequest)?;
        serde_json::to_value(mission.detail(&state.db))
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))
    }

    async fn automation_get(&self, id: &str) -> Result<serde_json::Value, ChatError> {
        let automation = self
            .db
            .get_automation(id)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?
            .ok_or_else(|| ChatError::NotFound(format!("Automatisation introuvable : {id}")))?;
        serde_json::to_value(automation)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))
    }

    fn load_usage(&self) -> HashMap<String, TokenUsage> {
        self.db
            .get_setting("server.usage")
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    fn save_usage(&self, usage: &HashMap<String, TokenUsage>) {
        if let Ok(raw) = serde_json::to_string(usage) {
            let _ = self.db.set_setting("server.usage", &raw);
        }
    }

    fn record_audit(&self, category: &str, action: &str, detail: &str) {
        let _ = self.db.record_audit_event(category, action, detail);
    }

    async fn audit_events(&self, limit: u32) -> Result<serde_json::Value, ChatError> {
        let events = self
            .db
            .list_audit_events(limit)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?;
        Ok(serde_json::json!({ "events": events }))
    }

    async fn audit_verify(&self) -> Result<serde_json::Value, ChatError> {
        let report = self
            .db
            .verify_audit_chain()
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?;
        serde_json::to_value(report).map_err(|error| ChatError::InvalidRequest(error.to_string()))
    }

    async fn health(&self) -> serde_json::Value {
        serde_json::json!({
            "schemaVersion": self.db.schema_version().ok(),
            "missions": self.db.list_mission_states().map(|list| list.len()).unwrap_or(0),
            "automations": self.db.list_automations().map(|list| list.len()).unwrap_or(0),
        })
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
        state: crate::state::AppState,
        allowed_tools: Vec<String>,
    ) -> Result<ServerStatus, String> {
        let db = state.db.clone();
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
        let backend = Arc::new(DesktopBackend::with_state(state.clone()));
        let server = glm_server::start(
            backend,
            ServerConfig {
                port,
                tokens: token.clone().into_iter().collect(),
                allowed_tools,
                tls: None,
                scoped_tokens: Vec::new(),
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
