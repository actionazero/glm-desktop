//! Exécution d'une génération : stream provider → outils → événements Tauri → SQLite.

use std::sync::Arc;
use std::time::{Duration, Instant};

use glm_llm::provider::Provider;
use glm_llm::{ChatEvent, Message, Role, ToolCall, Usage};
use glm_memory::Db;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::state::AppState;
use crate::tools;

pub const EVENT_TOKEN: &str = "chat://token";
pub const EVENT_THINKING: &str = "chat://thinking";
pub const EVENT_DONE: &str = "chat://done";
pub const EVENT_ERROR: &str = "chat://error";
pub const EVENT_TOOL: &str = "chat://tool";
pub const EVENT_APPROVAL: &str = "chat://approval";

const FLUSH_INTERVAL: Duration = Duration::from_millis(900);
const APPROVAL_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_TOOL_ITERATIONS: usize = 8;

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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ApprovalPayload {
    session_id: String,
    message_id: String,
    call_id: String,
    name: String,
    arguments: Value,
    requires_approval: bool,
    auto_approvable: bool,
    always_allow_enabled: bool,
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
    mut conversation: Vec<Message>,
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
    let registry = tools::definitions(&state);
    // Texte utilisateur le plus récent, pour l'extraction de mémoire à la fin.
    let memory_user = conversation
        .iter()
        .rev()
        .find(|message| message.role == Role::User)
        .map(|message| message.content.clone())
        .unwrap_or_default();
    let memory_provider = provider.clone();
    let memory_model = model.clone();
    let memory_db = db.clone();
    let memory_app = app.clone();

    tauri::async_runtime::spawn(async move {
        let mut content = String::new();
        let mut reasoning = String::new();
        let mut total_usage = Usage::default();
        let mut stopped = false;
        let mut last_flush = Instant::now();
        let mut finished = false;

        for iteration in 0..MAX_TOOL_ITERATIONS {
            let definitions: Vec<_> = registry
                .iter()
                .map(|spec| spec.definition.clone())
                .collect();
            let mut receiver = match provider
                .chat(
                    &model,
                    conversation.clone(),
                    definitions,
                    cancel_task.clone(),
                )
                .await
            {
                Ok(receiver) => receiver,
                Err(error) => {
                    let message = error.to_string();
                    persist(&db, &assistant_id, &content, &reasoning, None);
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

            let mut calls: Vec<ToolCall> = Vec::new();
            let mut iteration_text = String::new();
            let mut iteration_stopped = false;

            while let Some(event) = receiver.recv().await {
                match event {
                    ChatEvent::Token { delta } => {
                        content.push_str(&delta);
                        iteration_text.push_str(&delta);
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
                    ChatEvent::ToolCall {
                        id,
                        name,
                        arguments,
                    } => calls.push(ToolCall {
                        id,
                        name,
                        arguments,
                    }),
                    ChatEvent::Done {
                        usage,
                        stopped: was_stopped,
                    } => {
                        total_usage.prompt_tokens = total_usage
                            .prompt_tokens
                            .saturating_add(usage.prompt_tokens);
                        total_usage.eval_tokens =
                            total_usage.eval_tokens.saturating_add(usage.eval_tokens);
                        iteration_stopped = was_stopped;
                        break;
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
                        if let Ok(mut map) = generations.lock() {
                            map.remove(&session_id);
                        }
                        return;
                    }
                }
            }

            if calls.is_empty() || iteration_stopped || cancel_task.is_cancelled() {
                stopped = iteration_stopped || cancel_task.is_cancelled();
                finished = true;
                break;
            }

            for call in &mut calls {
                let duplicate = conversation.iter().any(|message| {
                    message
                        .tool_calls
                        .iter()
                        .any(|existing| existing.id == call.id)
                });
                if call.id.is_empty() || duplicate {
                    call.id = format!("{}-{iteration}-{}", call.name, call.id);
                }
            }

            conversation.push(Message::assistant_tool_calls(
                iteration_text.clone(),
                calls.clone(),
            ));

            for call in calls {
                let spec = registry
                    .iter()
                    .find(|spec| spec.definition.name == call.name);
                let mut status = "failed";
                let mut duration = None;
                let mut auto_approved = false;
                let result = match spec {
                    None => format!("Outil inconnu : {}", call.name),
                    Some(spec) if tools::requires_approval(spec, &call.arguments) => {
                        let scope = crate::approvals::auto_scope(&state, spec);
                        let approved = match scope {
                            Some(_) => {
                                auto_approved = true;
                                crate::approvals::mark_used(&state, &call.name);
                                true
                            }
                            None => {
                                request_approval(
                                    &app,
                                    &state,
                                    &session_id,
                                    &assistant_id,
                                    &call,
                                    spec,
                                )
                                .await
                            }
                        };
                        if approved {
                            let started = Instant::now();
                            let result = tools::execute(&state, spec, &call.arguments).await;
                            duration = Some(tools::elapsed_ms(started));
                            match result {
                                Ok(text) => {
                                    status = "done";
                                    text
                                }
                                Err(error) => error,
                            }
                        } else {
                            status = "denied";
                            "Appel refusé par l'utilisateur.".to_string()
                        }
                    }
                    Some(spec) => {
                        let started = Instant::now();
                        let result = tools::execute(&state, spec, &call.arguments).await;
                        duration = Some(tools::elapsed_ms(started));
                        match result {
                            Ok(text) => {
                                status = "done";
                                text
                            }
                            Err(error) => error,
                        }
                    }
                };

                let arguments = serde_json::to_string(&call.arguments).unwrap_or_default();
                if let Ok(record) = db.add_tool_call(
                    &assistant_id,
                    &call.name,
                    &arguments,
                    &result,
                    status,
                    duration,
                    auto_approved,
                ) {
                    let _ = app.emit(EVENT_TOOL, record);
                }
                conversation.push(Message::tool_result(&call, result));
            }
        }

        if !finished {
            content.push_str("\n\n_(limite de 8 itérations d'outils atteinte)_");
        }

        persist(&db, &assistant_id, &content, &reasoning, Some(total_usage));
        let cost = match (price_in, price_out) {
            (Some(input), Some(output)) => Some(
                (total_usage.prompt_tokens as f64 * input
                    + total_usage.eval_tokens as f64 * output)
                    / 1_000_000.0,
            ),
            _ => None,
        };
        let _ = db.set_message_usage(
            &assistant_id,
            Some(&provider_id),
            cost,
            Some(total_usage.prompt_tokens),
            Some(total_usage.eval_tokens),
        );
        let _ = db.touch_session(&session_id);
        crate::notifications::notify_if_enabled(
            &db,
            "Réponse prête",
            &format!(
                "{} — {}",
                model_label(&provider_id),
                total_usage.eval_tokens
            ),
        );
        let memory_assistant = if stopped {
            String::new()
        } else {
            content.clone()
        };
        let _ = app.emit(
            EVENT_DONE,
            DonePayload {
                session_id: session_id.clone(),
                message_id: assistant_id.clone(),
                content,
                reasoning,
                usage: total_usage,
                stopped,
                provider_id,
                cost_usd: cost,
            },
        );

        if !stopped {
            crate::memory::spawn_extraction(
                memory_app,
                memory_db,
                memory_provider,
                memory_model,
                memory_user,
                memory_assistant,
            );
        }

        if let Ok(mut map) = generations.lock() {
            map.remove(&session_id);
        }
    });

    cancel
}

async fn request_approval(
    app: &AppHandle,
    state: &AppState,
    session_id: &str,
    message_id: &str,
    call: &ToolCall,
    spec: &tools::ToolSpec,
) -> bool {
    let (sender, receiver) = oneshot::channel();
    {
        let Ok(mut approvals) = state.approvals.lock() else {
            return false;
        };
        approvals.insert(
            call.id.clone(),
            crate::state::PendingApproval {
                tool_name: call.name.clone(),
                sender,
            },
        );
    }
    let _ = app.emit(
        EVENT_APPROVAL,
        ApprovalPayload {
            session_id: session_id.to_string(),
            message_id: message_id.to_string(),
            call_id: call.id.clone(),
            name: call.name.clone(),
            arguments: call.arguments.clone(),
            requires_approval: true,
            auto_approvable: !crate::approvals::is_blacklisted(state, spec),
            always_allow_enabled: crate::approvals::always_allow_enabled(state),
        },
    );
    match tokio::time::timeout(APPROVAL_TIMEOUT, receiver).await {
        Ok(Ok(approved)) => approved,
        _ => {
            if let Ok(mut approvals) = state.approvals.lock() {
                approvals.remove(&call.id);
            }
            false
        }
    }
}

fn model_label(provider_id: &str) -> &str {
    match provider_id {
        "ollama-local" => "Ollama local",
        "openrouter" => "OpenRouter",
        "deepseek" => "DeepSeek",
        other => other,
    }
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
