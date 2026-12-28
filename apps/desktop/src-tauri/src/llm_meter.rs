//! Enveloppe un provider pour enregistrer la consommation des appels LLM
//! d'orchestration (planificateur, vérificateur, replan, revue de merge).
//!
//! L'enveloppe est transparente pour l'appelant : elle relaie les événements
//! du stream et écrit la consommation dans `orchestration_calls` avant de
//! transmettre l'événement `Done`, afin qu'un appelant qui termine sur `Done`
//! puisse immédiatement lire le coût.

use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use glm_llm::provider::{
    ChatStream, ModelInfo, PreparedToolPayload, Protocol, Provider, ProviderHealth,
};
use glm_llm::{ChatEvent, LlmError, Message, SamplingOptions, ToolDefinition};
use glm_memory::Db;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub struct MeteredProvider {
    inner: Arc<dyn Provider>,
    db: Arc<Db>,
    kind: String,
    mission_id: Option<String>,
    session_id: Option<String>,
    provider_id: String,
}

impl MeteredProvider {
    pub fn new(
        inner: Arc<dyn Provider>,
        db: Arc<Db>,
        kind: impl Into<String>,
        mission_id: Option<String>,
        session_id: Option<String>,
        provider_id: impl Into<String>,
    ) -> Self {
        Self {
            inner,
            db,
            kind: kind.into(),
            mission_id,
            session_id,
            provider_id: provider_id.into(),
        }
    }
}

pub fn metered_provider(
    inner: Arc<dyn Provider>,
    db: Arc<Db>,
    kind: impl Into<String>,
    mission_id: Option<String>,
    session_id: Option<String>,
    provider_id: impl Into<String>,
) -> Arc<dyn Provider> {
    Arc::new(MeteredProvider::new(
        inner,
        db,
        kind,
        mission_id,
        session_id,
        provider_id,
    ))
}

#[async_trait]
impl Provider for MeteredProvider {
    fn protocol(&self) -> Protocol {
        self.inner.protocol()
    }

    fn base_url(&self) -> String {
        self.inner.base_url()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
        self.inner.list_models().await
    }

    async fn chat_with_options(
        &self,
        model: &str,
        messages: Vec<Message>,
        tools: Vec<glm_llm::ToolDefinition>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        let started = Instant::now();
        let source = self
            .inner
            .chat_with_options(model, messages, tools, options, cancel)
            .await?;
        let (sender, receiver) = mpsc::unbounded_channel();
        let db = self.db.clone();
        let kind = self.kind.clone();
        let mission_id = self.mission_id.clone();
        let session_id = self.session_id.clone();
        let provider_id = self.provider_id.clone();
        let model = model.to_string();
        tauri::async_runtime::spawn(async move {
            let mut source = source;
            while let Some(event) = source.recv().await {
                if let ChatEvent::Done { usage, .. } = &event {
                    let cost = crate::commands_providers::estimate_cost(
                        &model,
                        usage.prompt_tokens,
                        usage.eval_tokens,
                    );
                    let _ = db.record_orchestration_call(
                        &kind,
                        mission_id.as_deref(),
                        session_id.as_deref(),
                        &provider_id,
                        &model,
                        usage.prompt_tokens,
                        usage.eval_tokens,
                        cost,
                        Some(started.elapsed().as_millis() as u64),
                    );
                    let _ = sender.send(event);
                    break;
                }
                if sender.send(event).is_err() {
                    // Le consommateur a abandonné le stream : on continue à
                    // lire jusqu'à Done pour comptabiliser l'usage déjà émis.
                    continue;
                }
            }
        });
        Ok(receiver)
    }

    async fn chat_shared(
        &self,
        model: &str,
        messages: Arc<Vec<Message>>,
        tools: Arc<Vec<ToolDefinition>>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        let started = Instant::now();
        let source = self
            .inner
            .chat_shared(model, messages, tools, options, cancel)
            .await?;
        let (sender, receiver) = mpsc::unbounded_channel();
        let db = self.db.clone();
        let kind = self.kind.clone();
        let mission_id = self.mission_id.clone();
        let session_id = self.session_id.clone();
        let provider_id = self.provider_id.clone();
        let model = model.to_string();
        tauri::async_runtime::spawn(async move {
            let mut source = source;
            while let Some(event) = source.recv().await {
                if let ChatEvent::Done { usage, .. } = &event {
                    let cost = crate::commands_providers::estimate_cost(
                        &model,
                        usage.prompt_tokens,
                        usage.eval_tokens,
                    );
                    let _ = db.record_orchestration_call(
                        &kind,
                        mission_id.as_deref(),
                        session_id.as_deref(),
                        &provider_id,
                        &model,
                        usage.prompt_tokens,
                        usage.eval_tokens,
                        cost,
                        Some(started.elapsed().as_millis() as u64),
                    );
                    let _ = sender.send(event);
                    break;
                }
                if sender.send(event).is_err() {
                    continue;
                }
            }
        });
        Ok(receiver)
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
        let started = Instant::now();
        let source = self
            .inner
            .chat_shared_prepared(model, messages, tools, prepared, options, cancel)
            .await?;
        let (sender, receiver) = mpsc::unbounded_channel();
        let db = self.db.clone();
        let kind = self.kind.clone();
        let mission_id = self.mission_id.clone();
        let session_id = self.session_id.clone();
        let provider_id = self.provider_id.clone();
        let model = model.to_string();
        tauri::async_runtime::spawn(async move {
            let mut source = source;
            while let Some(event) = source.recv().await {
                if let ChatEvent::Done { usage, .. } = &event {
                    let cost = crate::commands_providers::estimate_cost(
                        &model,
                        usage.prompt_tokens,
                        usage.eval_tokens,
                    );
                    let _ = db.record_orchestration_call(
                        &kind,
                        mission_id.as_deref(),
                        session_id.as_deref(),
                        &provider_id,
                        &model,
                        usage.prompt_tokens,
                        usage.eval_tokens,
                        cost,
                        Some(started.elapsed().as_millis() as u64),
                    );
                    let _ = sender.send(event);
                    break;
                }
                if sender.send(event).is_err() {
                    continue;
                }
            }
        });
        Ok(receiver)
    }

    async fn test_connection(&self) -> Result<ProviderHealth, LlmError> {
        self.inner.test_connection().await
    }
}
