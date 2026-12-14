//! `glm serve` : serveur local compatible OpenAI, en mode headless.

use std::process::ExitCode;
use std::sync::Arc;

use async_trait::async_trait;
use glm_llm::provider::ChatStream;
use glm_llm::{Message, SamplingOptions, ToolDefinition};
use glm_memory::Db;
use glm_server::{Backend, ChatError, ModelEntry, ServerConfig, ServerError};
use tokio_util::sync::CancellationToken;

use crate::args::{take_value, unknown, Global};
use crate::provider::{
    build_provider, list_all_models, open_db, resolve_target, unsloth_embedding,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServeArgs {
    pub port: u16,
    pub token: Option<String>,
}

impl Default for ServeArgs {
    fn default() -> Self {
        Self {
            port: glm_server::DEFAULT_PORT,
            token: None,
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
                parsed.token = Some(value).filter(|value| !value.trim().is_empty());
            }
            "--help" | "-h" => return Err("help".into()),
            other => return Err(unknown(other)),
        }
    }
    Ok(parsed)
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
                entry.loaded = model.loaded;
                entries.push(entry);
            }
        }
        if let Some((stored, model)) = unsloth_embedding(&self.db) {
            let mut entry = ModelEntry::new(stored.id, stored.name, model, true);
            entry.embeddings = true;
            entry.embedding_dimensions = Some(glm_llm::unsloth::DEFAULT_EMBEDDING_DIM);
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
        if let Some((stored, embed_model)) = unsloth_embedding(&self.db) {
            let prefixed = format!("{}/{}", stored.id, embed_model);
            let known = model == glm_server::EMBEDDING_MODEL_ID
                || model == glm_server::EMBEDDING_MODEL_ALIAS
                || model == embed_model
                || model == prefixed;
            if !known {
                return Err(ChatError::UnknownModel(model.to_string()));
            }
            let client = build_provider(&self.db, &stored).map_err(ChatError::Provider)?;
            return client
                .embed(&embed_model, inputs)
                .await
                .map_err(|error| ChatError::Provider(error.to_string()));
        }
        if model != glm_server::EMBEDDING_MODEL_ID && model != glm_server::EMBEDDING_MODEL_ALIAS {
            return Err(ChatError::UnknownModel(model.to_string()));
        }
        Ok(inputs
            .iter()
            .map(|text| glm_memory::local_embedding(text))
            .collect())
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
                "Usage : glm serve [--port 8765] [--token <jeton>]\n\
                 Écoute 127.0.0.1 uniquement. Sans jeton, seules les connexions locales \
                 sont acceptées. Le jeton peut aussi venir de GLM_SERVER_TOKEN."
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
    let token = parsed
        .token
        .or_else(|| std::env::var("GLM_SERVER_TOKEN").ok())
        .filter(|value| !value.trim().is_empty());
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
            token: token.clone(),
            allowed_tools: allowlist,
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
            if token.is_some() {
                "jeton Bearer requis"
            } else {
                "aucune (localhost uniquement)"
            }
        );
        println!(
            "Endpoints : /health · /v1/models · /v1/chat/completions · /v1/completions · /v1/embeddings"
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
        assert_eq!(parsed.token.as_deref(), Some("secret"));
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
        assert!(parsed.token.is_none());
    }
}
