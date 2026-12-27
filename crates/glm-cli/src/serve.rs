//! `glm serve` : serveur local compatible OpenAI, en mode headless.

use std::collections::HashMap;
use std::process::ExitCode;
use std::sync::Arc;

use async_trait::async_trait;
use glm_llm::provider::ChatStream;
use glm_llm::{Message, SamplingOptions, ToolDefinition};
use glm_memory::Db;
use glm_server::{
    Backend, ChatError, ModelEntry, ScopedToken, ServerConfig, ServerError, TokenUsage,
};
use tokio_util::sync::CancellationToken;

use crate::args::{take_value, unknown, Global};
use crate::provider::{list_all_models, open_db, resolve_target};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServeArgs {
    pub port: u16,
    pub tokens: Vec<String>,
    pub scoped_tokens: Vec<ScopedToken>,
    pub tls_cert: Option<String>,
    pub tls_key: Option<String>,
}

impl Default for ServeArgs {
    fn default() -> Self {
        Self {
            port: glm_server::DEFAULT_PORT,
            tokens: Vec::new(),
            scoped_tokens: Vec::new(),
            tls_cert: None,
            tls_key: None,
        }
    }
}

pub fn parse_serve(args: &[String]) -> Result<ServeArgs, String> {
    let mut parsed = ServeArgs::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--port" | "-p" => {
                let value = take_value(args, &mut index, "--port")?;
                parsed.port = value
                    .parse::<u16>()
                    .map_err(|_| format!("Port invalide : {value}"))?;
            }
            "--token" | "-t" => {
                let value = take_value(args, &mut index, "--token")?;
                let token = value.trim();
                if !token.is_empty() && !parsed.tokens.iter().any(|existing| existing == token) {
                    parsed.tokens.push(token.to_string());
                }
            }
            "--scoped-token" => {
                let value = take_value(args, &mut index, "--scoped-token")?;
                let parsed_token = glm_server::parse_scoped_token(&value)?;
                if !parsed_token.token.is_empty()
                    && !parsed
                        .scoped_tokens
                        .iter()
                        .any(|existing| existing.token == parsed_token.token)
                    && !parsed.tokens.contains(&parsed_token.token)
                {
                    parsed.scoped_tokens.push(parsed_token);
                }
            }
            "--tls-cert" => {
                let value = take_value(args, &mut index, "--tls-cert")?;
                parsed.tls_cert = Some(value).filter(|value| !value.trim().is_empty());
            }
            "--tls-key" => {
                let value = take_value(args, &mut index, "--tls-key")?;
                parsed.tls_key = Some(value).filter(|value| !value.trim().is_empty());
            }
            "--help" | "-h" => return Err("help".into()),
            other => return Err(unknown(other)),
        }
    }
    if parsed.tls_cert.is_some() != parsed.tls_key.is_some() {
        return Err("--tls-cert et --tls-key doivent être fournis ensemble.".into());
    }
    Ok(parsed)
}

/// Combine les jetons CLI et les variables d'environnement (`GLM_SERVER_TOKENS`
/// séparés par des virgules/retours à la ligne, puis `GLM_SERVER_TOKEN`).
fn resolve_tokens(
    cli_tokens: Vec<String>,
    env_tokens: Option<String>,
    env_single: Option<String>,
) -> Vec<String> {
    let mut tokens = cli_tokens;
    if tokens.is_empty() {
        if let Some(raw) = env_tokens {
            for token in raw.split([',', '\n', '\r']) {
                let token = token.trim();
                if !token.is_empty() && !tokens.iter().any(|existing| existing == token) {
                    tokens.push(token.to_string());
                }
            }
        }
        if tokens.is_empty() {
            if let Some(token) = env_single {
                let token = token.trim();
                if !token.is_empty() {
                    tokens.push(token.to_string());
                }
            }
        }
    }
    tokens
}

fn load_tls(args: &ServeArgs) -> Result<Option<glm_server::TlsConfig>, String> {
    match (&args.tls_cert, &args.tls_key) {
        (Some(cert), Some(key)) => {
            let cert_pem = std::fs::read(cert).map_err(|error| {
                format!("Lecture du certificat TLS impossible ({cert}) : {error}")
            })?;
            let key_pem = std::fs::read(key)
                .map_err(|error| format!("Lecture de la clé TLS impossible ({key}) : {error}"))?;
            Ok(Some(glm_server::TlsConfig { cert_pem, key_pem }))
        }
        _ => Ok(None),
    }
}

/// Backend du serveur : lit la base et le trousseau comme l'application.
pub struct CliBackend {
    db: Arc<Db>,
}

impl CliBackend {
    pub fn new(db: Arc<Db>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl Backend for CliBackend {
    async fn models(&self) -> Vec<ModelEntry> {
        let mut entries = Vec::new();
        for provider in list_all_models(&self.db).await {
            for model in provider.models {
                let mut entry = ModelEntry::new(
                    provider.provider_id.clone(),
                    provider.provider_name.clone(),
                    model.name.clone(),
                    provider.local,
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
        let target = resolve_target(&self.db, Some(model), None)
            .await
            .map_err(ChatError::UnknownModel)?;
        let capabilities = target.client.sampling_capabilities();
        if let Some(param) = options.first_unsupported(&capabilities) {
            return Err(ChatError::UnsupportedParameter {
                param: param.to_string(),
                message: format!(
                    "Le paramètre `{param}` n'est pas pris en charge par le provider \
                     {} ({}).",
                    target.provider_name, target.provider_id
                ),
            });
        }
        target
            .client
            .chat_with_options(&target.model, messages, tools, options, cancel)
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
                "documentId": hit.document_id, "name": hit.name, "path": hit.path,
                "seq": hit.seq, "section": hit.section, "page": hit.page,
                "bm25": hit.bm25, "content": hit.content,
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
                serde_json::json!({
                    "id": state.get("id"), "goal": state.get("goal"),
                    "status": state.get("status"), "repo": state.get("repo"),
                    "createdAt": state.get("createdAt"), "updatedAt": state.get("updatedAt"),
                })
            })
            .collect::<Vec<_>>();
        Ok(serde_json::json!({ "missions": missions }))
    }

    async fn automations_list(&self) -> Result<serde_json::Value, ChatError> {
        let automations = self
            .db
            .list_automations()
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?;
        Ok(serde_json::json!({ "automations": automations }))
    }

    async fn create_mission(
        &self,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, ChatError> {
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
        if let Some(budget) = budget_usd {
            if !budget.is_finite() || budget <= 0.0 {
                return Err(ChatError::InvalidRequest(
                    "budgetUsd doit être un nombre strictement positif.".into(),
                ));
            }
        }
        let request = self
            .db
            .enqueue_mission_request(
                &repo,
                &goal,
                &acceptance,
                verify_command.as_deref(),
                budget_usd,
            )
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?;
        Ok(serde_json::json!({
            "queued": true,
            "requestId": request.id,
            "status": request.status,
            "request": request,
        }))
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

    async fn run_automation(&self, id: &str) -> Result<serde_json::Value, ChatError> {
        let automation = self
            .db
            .get_automation(id)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?
            .ok_or_else(|| {
                ChatError::InvalidRequest(format!("Automatisation introuvable : {id}"))
            })?;
        if automation.action_kind == "mission" {
            return Err(ChatError::NotImplemented(
                "Action « mission » non prise en charge par glm serve : utilisez l'application \
                 desktop ou une automatisation d'action prompt."
                    .into(),
            ));
        }
        let profile = match automation.profile_id.as_deref() {
            Some(profile_id) => match self.db.get_subagent_profile(profile_id) {
                Ok(Some(profile)) if profile.active => Some(profile),
                Ok(Some(profile)) => {
                    return Err(ChatError::InvalidRequest(format!(
                        "Le profil « {} » est désactivé.",
                        profile.name
                    )))
                }
                _ => {
                    return Err(ChatError::InvalidRequest(format!(
                        "Profil de sous-agent introuvable : {profile_id}"
                    )))
                }
            },
            None => None,
        };
        let provider_id = profile
            .as_ref()
            .and_then(|profile| profile.provider_id.as_deref());
        let model = profile
            .as_ref()
            .and_then(|profile| profile.model.as_deref());
        let target = resolve_target(&self.db, model, provider_id)
            .await
            .map_err(ChatError::InvalidRequest)?;
        let system_prompt = profile.map(|profile| profile.system_prompt);
        let (run_id, content) = crate::library::run_with_provider_trigger(
            &self.db,
            &automation,
            system_prompt,
            target.client,
            &target.model,
            false,
            "api",
            None,
        )
        .await
        .map_err(ChatError::Provider)?;
        Ok(serde_json::json!({
            "automationId": automation.id,
            "runId": run_id,
            "queued": false,
            "provider": target.provider_id,
            "model": target.model,
            "content": content,
        }))
    }

    async fn mission_detail(&self, id: &str) -> Result<serde_json::Value, ChatError> {
        let raw = self
            .db
            .get_mission_state(id)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?
            .ok_or_else(|| ChatError::NotFound(format!("Mission introuvable : {id}")))?;
        serde_json::from_str(&raw).map_err(|error| ChatError::InvalidRequest(error.to_string()))
    }

    async fn mission_cancel(&self, id: &str) -> Result<serde_json::Value, ChatError> {
        let raw = self
            .db
            .get_mission_state(id)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?
            .ok_or_else(|| ChatError::NotFound(format!("Mission introuvable : {id}")))?;
        let mut state: serde_json::Value = serde_json::from_str(&raw)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?;
        let status = state
            .get("status")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if matches!(status, "done" | "failed" | "canceled" | "replaced") {
            return Ok(state);
        }
        let now = glm_memory::now_ms();
        if let Some(object) = state.as_object_mut() {
            object.insert("status".into(), serde_json::json!("canceled"));
            object.insert("finishedAt".into(), serde_json::json!(now));
            object.insert(
                "error".into(),
                serde_json::json!("Mission annulée via le serveur headless."),
            );
            if let Some(events) = object
                .get_mut("events")
                .and_then(serde_json::Value::as_array_mut)
            {
                events.push(serde_json::json!({
                    "at": now,
                    "kind": "canceled",
                    "message": "Mission annulée via glm serve.",
                }));
            }
        }
        let serialized = serde_json::to_string(&state)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?;
        self.db
            .save_mission_state(id, &serialized)
            .map_err(|error| ChatError::InvalidRequest(error.to_string()))?;
        Ok(state)
    }

    async fn mission_resume(&self, _id: &str) -> Result<serde_json::Value, ChatError> {
        Err(ChatError::NotImplemented(
            "Reprise de mission non prise en charge par glm serve : elle nécessite \
             l'application desktop (scheduler et sous-agents)."
                .into(),
        ))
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

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("Runtime tokio : {error}"))
}

pub fn run(global: &Global, args: &[String]) -> ExitCode {
    let parsed = match parse_serve(args) {
        Ok(parsed) => parsed,
        Err(error) if error == "help" => {
            println!(
                "Usage : glm serve [--port 8765] [--token <jeton>]... [--scoped-token <portées>:<jeton>]...\n\
                 [--tls-cert <pem> --tls-key <pem>]\n\
                 Écoute 127.0.0.1 uniquement. Sans jeton, seules les connexions locales \
                 sont acceptées. --token est répétable (accès complet) ; --scoped-token limite \
                 un jeton à read, write et/ou missions (ex. --scoped-token read:sk-…). \
                 Les jetons pleins peuvent aussi venir de GLM_SERVER_TOKENS ou GLM_SERVER_TOKEN. \
                 TLS active HTTPS avec le certificat et la clé PEM fournis."
            );
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let db = match open_db(global) {
        Ok(db) => db,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let tokens = resolve_tokens(
        parsed.tokens.clone(),
        std::env::var("GLM_SERVER_TOKENS").ok(),
        std::env::var("GLM_SERVER_TOKEN").ok(),
    );
    let tls = match load_tls(&parsed) {
        Ok(tls) => tls,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let tls_enabled = tls.is_some();
    let allowlist = glm_server::parse_tool_allowlist(
        db.get_setting(glm_server::TOOL_ALLOWLIST_KEY)
            .ok()
            .flatten()
            .as_deref(),
    );
    let runtime = match runtime() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let tool_count = allowlist.len();
    runtime.block_on(async move {
        let backend = Arc::new(CliBackend::new(Arc::new(db)));
        let config = ServerConfig {
            port: parsed.port,
            tokens: tokens.clone(),
            allowed_tools: allowlist,
            tls,
            scoped_tokens: parsed.scoped_tokens.clone(),
        };
        let server = match glm_server::start(backend, config).await {
            Ok(server) => server,
            Err(ServerError::PortInUse(port)) => {
                eprintln!(
                    "Port {port} déjà utilisé sur 127.0.0.1 : choisissez un autre port avec --port."
                );
                return ExitCode::FAILURE;
            }
            Err(error) => {
                eprintln!("Démarrage impossible : {error}");
                return ExitCode::FAILURE;
            }
        };
        println!("Serveur local GLM Desktop : {}", server.url);
        println!(
            "Authentification : {}",
            match tokens.len() {
                0 => "aucune (localhost uniquement)".to_string(),
                1 => "jeton Bearer requis".to_string(),
                count => format!("{count} jetons Bearer acceptés"),
            }
        );
        if tls_enabled {
            println!("TLS : actif (HTTPS, certificat PEM fourni)");
        }
        println!(
            "Endpoints : /health · /v1/models · /v1/chat/completions · /v1/completions · /v1/embeddings · /v1/code/search · /v1/rag/search · /v1/missions · /v1/automations · /v1/usage"
        );
        println!(
            "Outils exposés : {} (allowlist lue au démarrage)",
            tool_count
        );
        println!("Ctrl+C pour arrêter.");
        let _ = tokio::signal::ctrl_c().await;
        println!("\nArrêt du serveur…");
        server.stop().await;
        ExitCode::SUCCESS
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn parses_port_and_token() {
        let parsed = parse_serve(&args(&["--port", "9123", "--token", "secret"])).expect("analyse");
        assert_eq!(parsed.port, 9123);
        assert_eq!(parsed.tokens, vec!["secret"]);
        assert_eq!(parse_serve(&[]).expect("défaut").port, 8765);
    }

    #[test]
    fn rejects_invalid_ports_and_options() {
        assert!(parse_serve(&args(&["--port", "abc"])).is_err());
        assert!(parse_serve(&args(&["--port"])).is_err());
        assert!(parse_serve(&args(&["--inconnu"])).is_err());
        assert_eq!(parse_serve(&args(&["-h"])).expect_err("aide"), "help");
    }

    #[test]
    fn empty_tokens_mean_no_authentication() {
        let parsed = parse_serve(&args(&["--token", ""])).expect("analyse");
        assert!(parsed.tokens.is_empty());
    }

    #[test]
    fn parses_scoped_tokens_and_rejects_invalid_scopes() {
        let parsed = parse_serve(&args(&[
            "--scoped-token",
            "read,missions:lecteur-secret",
            "--token",
            "complet",
        ]))
        .expect("analyse");
        assert_eq!(parsed.scoped_tokens.len(), 1);
        assert_eq!(parsed.scoped_tokens[0].token, "lecteur-secret");
        assert_eq!(parsed.scoped_tokens[0].scopes, vec!["read", "missions"]);
        assert_eq!(parsed.tokens, vec!["complet"]);
        assert!(parse_serve(&args(&["--scoped-token", "read:complet"])).is_ok());
        assert!(parse_serve(&args(&["--scoped-token", "admin:secret"])).is_err());
        assert!(parse_serve(&args(&["--scoped-token", "sans-deux-points"])).is_err());
    }

    #[test]
    fn accepts_multiple_tokens_tls_and_environment_tokens() {
        let parsed = parse_serve(&args(&[
            "--token",
            "secret-a",
            "--token",
            "secret-b",
            "--token",
            "secret-a",
            "--tls-cert",
            "cert.pem",
            "--tls-key",
            "key.pem",
        ]))
        .expect("analyse");
        assert_eq!(parsed.tokens, vec!["secret-a", "secret-b"]);
        assert_eq!(parsed.tls_cert.as_deref(), Some("cert.pem"));
        assert_eq!(parsed.tls_key.as_deref(), Some("key.pem"));
        assert!(parse_serve(&args(&["--tls-cert", "cert.pem"])).is_err());
        assert_eq!(
            resolve_tokens(Vec::new(), Some(" a, b\nc ".into()), Some("ignored".into())),
            vec!["a", "b", "c"]
        );
        assert_eq!(
            resolve_tokens(vec!["cli".into()], Some("a".into()), Some("b".into())),
            vec!["cli"]
        );
        assert_eq!(
            resolve_tokens(Vec::new(), None, Some("single".into())),
            vec!["single"]
        );
    }

    #[tokio::test]
    async fn cli_backend_returns_explicit_not_implemented_for_missions_and_mission_actions() {
        let db = Arc::new(Db::open_in_memory().expect("db"));
        db.save_automation(&glm_memory::AutomationInput {
            id: None,
            name: "Mission auto".into(),
            description: String::new(),
            prompt: "But".into(),
            profile_id: None,
            trigger_kind: "cron".into(),
            trigger_config: serde_json::json!({"expression": "0 8 * * *"}),
            enabled: true,
            next_run_at: None,
            action_kind: "mission".into(),
            action_config: serde_json::json!({"repo": "/repo", "goal": "But"}),
        })
        .expect("automation");
        let backend = CliBackend::new(db.clone());
        let queued = backend
            .create_mission(serde_json::json!({
                "goal": "But",
                "repo": "/repo",
                "acceptance": "tests verts",
                "verifyCommand": "cargo test",
                "budgetUsd": 2.0
            }))
            .await
            .expect("queue");
        assert_eq!(queued.get("queued").and_then(|v| v.as_bool()), Some(true));
        let request_id = queued
            .get("requestId")
            .and_then(|v| v.as_str())
            .expect("requestId")
            .to_string();
        let status = backend
            .mission_request_get(&request_id)
            .await
            .expect("statut");
        assert_eq!(
            status.get("status").and_then(|v| v.as_str()),
            Some("queued")
        );
        assert_eq!(
            status.get("verifyCommand").and_then(|v| v.as_str()),
            Some("cargo test")
        );
        assert!(matches!(
            backend
                .mission_request_get("inconnue")
                .await
                .expect_err("404"),
            ChatError::NotFound(_)
        ));
        let listed = backend
            .mission_requests_list(Some("queued"), 10)
            .await
            .expect("liste");
        let rows = listed
            .get("requests")
            .and_then(|value| value.as_array())
            .expect("requests");
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].get("id").and_then(|value| value.as_str()),
            Some(request_id.as_str())
        );
        let canceled = backend
            .mission_request_cancel(&request_id)
            .await
            .expect("cancel");
        assert_eq!(
            canceled.get("status").and_then(|value| value.as_str()),
            Some("canceled")
        );
        assert!(backend.mission_request_cancel(&request_id).await.is_err());
        let retried = backend
            .mission_request_retry(&request_id)
            .await
            .expect("retry");
        assert_eq!(
            retried.get("status").and_then(|value| value.as_str()),
            Some("queued")
        );
        assert!(backend.mission_request_retry(&request_id).await.is_err());
        assert!(matches!(
            backend
                .mission_request_retry("inconnue")
                .await
                .expect_err("404"),
            ChatError::NotFound(_)
        ));
        assert!(backend
            .create_mission(serde_json::json!({"goal": "But"}))
            .await
            .is_err());
        let id = db.list_automations().expect("list")[0].id.clone();
        let error = backend
            .run_automation(&id)
            .await
            .expect_err("action mission");
        assert!(matches!(error, ChatError::NotImplemented(_)), "{error}");
        let error = backend
            .run_automation("inconnu")
            .await
            .expect_err("inconnue");
        assert!(matches!(error, ChatError::InvalidRequest(_)), "{error}");
        let error = backend.mission_resume("m1").await.expect_err("resume 501");
        assert!(matches!(error, ChatError::NotImplemented(_)), "{error}");
        let health = backend.health().await;
        assert_eq!(
            health.get("schemaVersion").and_then(|v| v.as_u64()),
            Some(46)
        );
        let verify = backend.audit_verify().await.expect("verify");
        assert_eq!(verify.get("ok").and_then(|v| v.as_bool()), Some(true));
    }
}
