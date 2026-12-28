//! Comparateur de modèles : même prompt envoyé à deux modèles en parallèle,
//! streaming normalisé, statistiques et enregistrement dans une conversation.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use glm_llm::provider::Provider;
use glm_llm::{ChatEvent, Message, SamplingOptions, Usage};
use glm_memory::{NewMessage, Session};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tokio_util::sync::CancellationToken;

use crate::state::AppState;

pub const EVENT_DELTA: &str = "compare://delta";
pub const EVENT_DONE: &str = "compare://done";

#[derive(Default)]
pub struct CompareManager {
    runs: Mutex<HashMap<String, CompareRun>>,
}

struct CompareRun {
    cancel: CancellationToken,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareTarget {
    pub provider_id: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CompareDelta {
    comparison_id: String,
    side: String,
    delta: String,
    thinking: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CompareDone {
    comparison_id: String,
    side: String,
    provider_id: String,
    model: String,
    content: String,
    reasoning: String,
    usage: Usage,
    latency_ms: u64,
    first_token_ms: Option<u64>,
    stopped: bool,
    cost_usd: f64,
    error: Option<String>,
}

pub fn validate_compare_request(
    prompt: &str,
    a: &CompareTarget,
    b: &CompareTarget,
) -> Result<String, String> {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err("Prompt vide : saisissez une demande à comparer.".into());
    }
    if prompt.chars().count() > 32_000 {
        return Err("Prompt trop long (32 000 caractères maximum).".into());
    }
    for target in [a, b] {
        if target.provider_id.trim().is_empty() || target.model.trim().is_empty() {
            return Err("Sélectionnez un provider et un modèle pour chaque côté.".into());
        }
    }
    if a.provider_id.trim() == b.provider_id.trim() && a.model.trim() == b.model.trim() {
        return Err("Choisissez deux modèles différents pour la comparaison.".into());
    }
    Ok(prompt.to_string())
}

impl CompareManager {
    pub fn cancel(&self, comparison_id: &str) -> bool {
        let runs = self.runs.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(run) = runs.get(comparison_id) {
            run.cancel.cancel();
            return true;
        }
        false
    }

    fn finish_side(&self, comparison_id: &str, remaining: &Arc<AtomicUsize>) {
        if remaining.fetch_sub(1, Ordering::SeqCst) <= 1 {
            let mut runs = self.runs.lock().unwrap_or_else(|p| p.into_inner());
            runs.remove(comparison_id);
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_side(
    app: AppHandle,
    state: AppState,
    comparison_id: String,
    side: &'static str,
    target: CompareTarget,
    provider: Arc<dyn Provider>,
    prompt: String,
    cancel: CancellationToken,
    remaining: Arc<AtomicUsize>,
    manager: Arc<CompareManager>,
    run_id: String,
) {
    let started = Instant::now();
    let provider_id = target.provider_id.clone();
    let model = target.model.clone();
    let provider = crate::llm_meter::metered_provider(
        provider,
        state.db.clone(),
        "compare",
        None,
        None,
        provider_id.clone(),
    );
    let mut content = String::new();
    let mut reasoning = String::new();
    let mut usage = Usage::default();
    let mut first_token_ms: Option<u64> = None;
    let mut stopped = false;
    let mut error: Option<String> = None;

    let stream = provider
        .chat_with_options(
            &model,
            vec![Message::user(prompt)],
            Vec::new(),
            SamplingOptions::default(),
            cancel.clone(),
        )
        .await;
    match stream {
        Ok(mut receiver) => {
            while let Some(event) = receiver.recv().await {
                match event {
                    ChatEvent::Token { delta } => {
                        if first_token_ms.is_none() {
                            first_token_ms = Some(started.elapsed().as_millis() as u64);
                        }
                        content.push_str(&delta);
                        crate::output::trim_tail(&mut content, 200_000);
                        let _ = app.emit(
                            EVENT_DELTA,
                            CompareDelta {
                                comparison_id: comparison_id.clone(),
                                side: side.to_string(),
                                delta,
                                thinking: false,
                            },
                        );
                    }
                    ChatEvent::Thinking { delta } => {
                        reasoning.push_str(&delta);
                        let _ = app.emit(
                            EVENT_DELTA,
                            CompareDelta {
                                comparison_id: comparison_id.clone(),
                                side: side.to_string(),
                                delta,
                                thinking: true,
                            },
                        );
                    }
                    ChatEvent::ToolCall { .. } => {}
                    ChatEvent::Done {
                        usage: done_usage,
                        stopped: was_stopped,
                    } => {
                        usage = done_usage;
                        stopped = was_stopped || cancel.is_cancelled();
                        break;
                    }
                    ChatEvent::Error { message } => {
                        error = Some(message);
                        break;
                    }
                }
            }
        }
        Err(stream_error) => error = Some(stream_error.to_string()),
    }
    if cancel.is_cancelled() {
        stopped = true;
    }
    let cost_usd =
        crate::commands_providers::estimate_cost(&model, usage.prompt_tokens, usage.eval_tokens);
    if error.is_none() && content.trim().is_empty() && !stopped {
        error = Some("Réponse vide du modèle.".into());
    }
    let latency_ms = started.elapsed().as_millis() as u64;
    let _ = app.emit(
        EVENT_DONE,
        CompareDone {
            comparison_id,
            side: side.to_string(),
            provider_id,
            model,
            content,
            reasoning,
            usage,
            latency_ms,
            first_token_ms,
            stopped,
            cost_usd,
            error,
        },
    );
    manager.finish_side(&run_id, &remaining);
}

#[tauri::command]
pub async fn model_compare_start(
    app: AppHandle,
    state: State<'_, AppState>,
    prompt: String,
    target_a: CompareTarget,
    target_b: CompareTarget,
) -> Result<String, String> {
    let prompt = validate_compare_request(&prompt, &target_a, &target_b)?;
    let provider_a =
        crate::commands_providers::resolve_provider_cached(&state, target_a.provider_id.trim())?;
    let provider_b =
        crate::commands_providers::resolve_provider_cached(&state, target_b.provider_id.trim())?;
    let comparison_id = uuid::Uuid::new_v4().to_string();
    let cancel = CancellationToken::new();
    let remaining = Arc::new(AtomicUsize::new(2));
    {
        let mut runs = state
            .compare
            .runs
            .lock()
            .map_err(|error| error.to_string())?;
        runs.insert(
            comparison_id.clone(),
            CompareRun {
                cancel: cancel.clone(),
            },
        );
    }
    for (side, target, provider) in [("a", target_a, provider_a), ("b", target_b, provider_b)] {
        let app = app.clone();
        let state = state.inner().clone();
        let id = comparison_id.clone();
        let prompt = prompt.clone();
        let cancel = cancel.clone();
        let remaining = remaining.clone();
        let manager = state.compare.clone();
        let run_id = comparison_id.clone();
        tauri::async_runtime::spawn(async move {
            run_side(
                app,
                state,
                id,
                side,
                CompareTarget {
                    provider_id: target.provider_id.trim().to_string(),
                    model: target.model.trim().to_string(),
                },
                provider,
                prompt,
                cancel,
                remaining,
                manager,
                run_id,
            )
            .await;
        });
    }
    Ok(comparison_id)
}

/// Annule une comparaison en cours.
#[tauri::command(async)]
pub fn model_compare_cancel(
    state: State<'_, AppState>,
    comparison_id: String,
) -> Result<bool, String> {
    Ok(state.compare.cancel(&comparison_id))
}

/// Enregistre la réponse retenue dans une nouvelle conversation.
#[allow(clippy::too_many_arguments)]
#[tauri::command(async)]
pub fn model_compare_save_session(
    state: State<'_, AppState>,
    prompt: String,
    provider_id: Option<String>,
    model: String,
    content: String,
    reasoning: Option<String>,
    prompt_tokens: Option<u32>,
    eval_tokens: Option<u32>,
    cost_usd: Option<f64>,
) -> Result<Session, String> {
    let prompt = prompt.trim();
    if prompt.is_empty() || content.trim().is_empty() {
        return Err("Conversation vide : prompt et réponse requis.".into());
    }
    let model = model.trim();
    if model.is_empty() {
        return Err("Modèle manquant.".into());
    }
    let title = glm_core::derive_title(prompt);
    let session = state
        .db
        .create_session(&title, Some(model), glm_core::DEFAULT_BOT_ID)
        .map_err(|error| error.to_string())?;
    state
        .db
        .append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: prompt,
            reasoning: None,
            model: None,
        })
        .map_err(|error| error.to_string())?;
    let assistant = state
        .db
        .append_message(NewMessage {
            session_id: &session.id,
            role: "assistant",
            content: &content,
            reasoning: reasoning
                .as_deref()
                .filter(|value| !value.trim().is_empty()),
            model: Some(model),
        })
        .map_err(|error| error.to_string())?;
    state
        .db
        .update_message(
            &assistant.id,
            &content,
            reasoning
                .as_deref()
                .filter(|value| !value.trim().is_empty()),
            prompt_tokens,
            eval_tokens,
        )
        .map_err(|error| error.to_string())?;
    state
        .db
        .set_message_provider_cost(&assistant.id, provider_id.as_deref(), cost_usd)
        .map_err(|error| error.to_string())?;
    state
        .db
        .require_session(&session.id)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(provider: &str, model: &str) -> CompareTarget {
        CompareTarget {
            provider_id: provider.into(),
            model: model.into(),
        }
    }

    #[test]
    fn validates_compare_requests() {
        let a = target("ollama-local", "gemma4:e2b");
        let b = target("ollama-local", "lfm3:1.7b");
        assert_eq!(
            validate_compare_request("  Explique Rust ", &a, &b).expect("valide"),
            "Explique Rust"
        );
        assert!(validate_compare_request("", &a, &b).is_err());
        assert!(validate_compare_request("test", &a, &a).is_err());
        assert!(validate_compare_request("test", &target("", "x"), &b).is_err());
        assert!(validate_compare_request(&"x".repeat(32_001), &a, &b).is_err());
    }
}
