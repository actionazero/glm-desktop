//! Exécution d'une génération : stream Ollama → événements Tauri → SQLite.

use std::sync::Arc;
use std::time::{Duration, Instant};

use glm_llm::provider::Provider;
use glm_llm::{ChatEvent, Message, Usage};
use glm_memory::Db;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

use crate::state::AppState;

pub const EVENT_TOKEN: &str = "chat://token";
pub const EVENT_THINKING: &str = "chat://thinking";
pub const EVENT_DONE: &str = "chat://done";
pub const EVENT_ERROR: &str = "chat://error";

const FLUSH_INTERVAL: Duration = Duration::from_millis(900);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TokenPayload {
    session_id: String,
    message_id: String,
    delta: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DonePayload {
    session_id: String,
    message_id: String,
    content: String,
    reasoning: String,
    usage: Usage,
    stopped: bool,
    provider_id: String,
    cost_usd: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ErrorPayload {
    session_id: String,
    message_id: String,
    message: String,
}

/// Lance une génération en arrière-plan et retourne son jeton d'annulation.
#[allow(clippy::too_many_arguments)]
pub fn start_generation(
    app: AppHandle,
    state: AppState,
    session_id: String,
    assistant_id: String,
    provider: Arc<dyn Provider>,
    provider_id: String,
    model: String,
    price_in: Option<f64>,
    price_out: Option<f64>,
    conversation: Vec<Message>,
) -> CancellationToken {
    let cancel = CancellationToken::new();

    {
        let mut generations = state
            .generations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(previous) = generations.insert(session_id.clone(), cancel.clone()) {
            previous.cancel();
        }
    }

    let db = state.db.clone();
    let generations = state.generations.clone();
    let cancel_task = cancel.clone();

    tauri::async_runtime::spawn(async move {
        let mut content = String::new();
        let mut reasoning = String::new();
        let mut last_flush = Instant::now();

        let mut receiver = match provider.chat(&model, conversation, cancel_task).await {
            Ok(receiver) => receiver,
            Err(error) => {
                let message = error.to_string();
                persist(&db, &assistant_id, "", "", None);
                let _ = app.emit(
                    EVENT_ERROR,
                    ErrorPayload {
                        session_id: session_id.clone(),
                        message_id: assistant_id.clone(),
                        message,
                    },
                );
                if let Ok(mut map) = generations.lock() {
                    map.remove(&session_id);
                }
                return;
            }
        };

        while let Some(event) = receiver.recv().await {
            match event {
                ChatEvent::Token { delta } => {
                    content.push_str(&delta);
                    let _ = app.emit(
                        EVENT_TOKEN,
                        TokenPayload {
                            session_id: session_id.clone(),
                            message_id: assistant_id.clone(),
                            delta,
                        },
                    );
                    if last_flush.elapsed() >= FLUSH_INTERVAL {
                        persist(&db, &assistant_id, &content, &reasoning, None);
                        last_flush = Instant::now();
                    }
                }
                ChatEvent::Thinking { delta } => {
                    reasoning.push_str(&delta);
                    let _ = app.emit(
                        EVENT_THINKING,
                        TokenPayload {
                            session_id: session_id.clone(),
                            message_id: assistant_id.clone(),
                            delta,
                        },
                    );
                }
                ChatEvent::Done { usage, stopped } => {
                    persist(&db, &assistant_id, &content, &reasoning, Some(usage));
                    let cost = match (price_in, price_out) {
                        (Some(input), Some(output)) => Some(
                            (usage.prompt_tokens as f64 * input
                                + usage.eval_tokens as f64 * output)
                                / 1_000_000.0,
                        ),
                        _ => None,
                    };
                    let _ = db.set_message_usage(
                        &assistant_id,
                        Some(&provider_id),
                        cost,
                        Some(usage.prompt_tokens),
                        Some(usage.eval_tokens),
                    );
                    let _ = db.touch_session(&session_id);
                    let _ = app.emit(
                        EVENT_DONE,
                        DonePayload {
                            session_id: session_id.clone(),
                            message_id: assistant_id.clone(),
                            content,
                            reasoning,
                            usage,
                            stopped,
                            provider_id: provider_id.clone(),
                            cost_usd: cost,
                        },
                    );
                    break;
                }
                ChatEvent::ToolCall { .. } => {
                    // Le tool-calling automatique est branché au jalon M8.
                }
                ChatEvent::Error { message } => {
                    persist(&db, &assistant_id, &content, &reasoning, None);
                    let _ = app.emit(
                        EVENT_ERROR,
                        ErrorPayload {
                            session_id: session_id.clone(),
                            message_id: assistant_id.clone(),
                            message,
                        },
                    );
                    break;
                }
            }
        }

        if let Ok(mut map) = generations.lock() {
            map.remove(&session_id);
        }
    });

    cancel
}

fn persist(db: &Db, message_id: &str, content: &str, reasoning: &str, usage: Option<Usage>) {
    let reasoning = if reasoning.is_empty() {
        None
    } else {
        Some(reasoning)
    };
    let _ = db.update_message(
        message_id,
        content,
        reasoning,
        usage.map(|value| value.prompt_tokens),
        usage.map(|value| value.eval_tokens),
    );
}
