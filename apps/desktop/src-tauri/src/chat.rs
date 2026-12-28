//! Exécution d'une génération : stream provider → outils → événements Tauri → SQLite.

use std::sync::Arc;
use std::time::{Duration, Instant};

use glm_core::{estimate_tokens, PromptBudget};
use glm_llm::provider::Provider;
use glm_llm::{ChatEvent, Message, Role, SamplingOptions, ToolCall, Usage};
use glm_memory::Db;
use glm_tools::security::SecurityClass;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Runtime};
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
pub const EVENT_BUDGET: &str = "chat://budget";

const FLUSH_INTERVAL: Duration = Duration::from_millis(900);
const APPROVAL_TIMEOUT: Duration = Duration::from_secs(300);
const COMPACTION_KEEP_TOOL_RESULTS: usize = 6;
const COMPACTION_CHARS: usize = 700;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum BudgetMode {
    Chat,
    Research,
    Code,
}

impl BudgetMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Research => "research",
            Self::Code => "code",
        }
    }
}

/// Niveau d'effort choisi par l'utilisateur (curseur du composer).
///
/// Le budget, les outils autorisés, la mémoire et les checkpoints en dérivent.
/// La valeur est persistée dans `agent.effort` ; le défaut est « moyen ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effort {
    Low,
    Medium,
    Max,
}

impl Effort {
    pub(crate) fn load(db: &Db) -> Self {
        match db
            .get_setting("agent.effort")
            .ok()
            .flatten()
            .as_deref()
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("low" | "faible") => Self::Low,
            Some("max") => Self::Max,
            _ => Self::Medium,
        }
    }

    pub(crate) fn budget(self) -> usize {
        match self {
            Self::Low => 5,
            Self::Medium => 15,
            Self::Max => 50,
        }
    }

    /// En effort faible, les sous-agents et la délégation aux bots sont
    /// désactivés (outils non exposés).
    pub(crate) fn allows_tool(self, name: &str) -> bool {
        !(self == Self::Low
            && matches!(
                name,
                "spawn_subagent"
                    | "consult_bot"
                    | "plan_mission"
                    | "verify_mission"
                    | "run_mission"
                    | "mission_status"
                    | "wait_mission"
                    | "list_missions"
            ))
    }

    /// En effort max, la mémoire persistante est injectée même si le réglage
    /// global est désactivé.
    pub(crate) fn forces_memory(self) -> bool {
        self == Self::Max
    }

    /// En effort max, un checkpoint Git est tenté au début de la génération.
    pub(crate) fn forces_checkpoint(self) -> bool {
        self == Self::Max
    }
}

fn mode_for_tool(name: &str) -> BudgetMode {
    match name {
        "run_command" | "run_shell" | "write_file" | "screenshot" => BudgetMode::Code,
        "web_search" | "web_fetch" | "fetch_url" => BudgetMode::Research,
        _ if name.starts_with("connection_") => BudgetMode::Research,
        _ => BudgetMode::Chat,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BudgetPayload {
    session_id: String,
    message_id: String,
    used: usize,
    total: usize,
    mode: String,
    exhausted: bool,
    checkpoint: Option<String>,
}

#[allow(clippy::too_many_arguments)]
fn emit_budget<R: Runtime>(
    app: &AppHandle<R>,
    session_id: &str,
    message_id: &str,
    used: usize,
    total: usize,
    mode: BudgetMode,
    exhausted: bool,
    checkpoint: Option<String>,
) {
    let _ = app.emit(
        EVENT_BUDGET,
        BudgetPayload {
            session_id: session_id.to_string(),
            message_id: message_id.to_string(),
            used,
            total,
            mode: mode.as_str().to_string(),
            exhausted,
            checkpoint,
        },
    );
}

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
    security: Option<String>,
    security_reason: Option<String>,
}

/// Paramètres d'échantillonnage effectifs d'un bot (défauts neutres).
pub(crate) fn sampling_for_bot(bot: Option<&glm_memory::Bot>) -> SamplingOptions {
    bot.map(|bot| SamplingOptions {
        temperature: bot.temperature,
        max_tokens: bot.max_tokens,
        top_p: bot.top_p,
        ..SamplingOptions::default()
    })
    .unwrap_or_default()
}

/// Lance une génération en arrière-plan et retourne son jeton d'annulation.
#[allow(clippy::too_many_arguments)]
pub fn start_generation<R: Runtime>(
    app: AppHandle<R>,
    state: AppState,
    session_id: String,
    assistant_id: String,
    provider: Arc<dyn Provider>,
    provider_id: String,
    model: String,
    price_in: Option<f64>,
    price_out: Option<f64>,
    context_length: Option<u32>,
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
    let effort = Effort::load(&db);
    let session_bot = db
        .require_session(&session_id)
        .ok()
        .and_then(|session| db.get_bot(&session.bot_id).ok().flatten());
    let registry: Vec<_> = tools::definitions(&state)
        .into_iter()
        .filter(|spec| {
            effort.allows_tool(&spec.definition.name)
                && session_bot
                    .as_ref()
                    .map(|bot| tools::tool_allowed_for_bot(bot, &spec.definition.name))
                    .unwrap_or(true)
        })
        .collect();
    let routing_enabled = crate::tool_router::routing_enabled(&db);
    let mut selected_names = crate::tool_router::initial_names(&registry, routing_enabled);
    eprintln!(
        "GLM_TOOLS_EXPOSED {} sur {} (routing={} {})",
        selected_names.len(),
        registry.len(),
        if routing_enabled { "on" } else { "off" },
        crate::tool_router::selection_summary(&selected_names)
    );
    // Paramètres de génération propres au bot (défauts neutres si absents).
    let sampling = sampling_for_bot(session_bot.as_ref());
    // Texte utilisateur le plus récent, pour l'extraction de mémoire à la fin.
    let memory_user = conversation
        .iter()
        .rev()
        .find(|message| message.role == Role::User)
        .map(|message| message.content.clone())
        .unwrap_or_default();
    let memory_provider = provider.clone();
    let memory_provider_id = provider_id.clone();
    let memory_model = model.clone();
    let memory_db = db.clone();
    let memory_app = app.clone();

    tauri::async_runtime::spawn(async move {
        if let Ok(mut active) = state.active_session.lock() {
            *active = Some(session_id.clone());
        }
        if let Ok(mut active) = state.active_model.lock() {
            *active = Some((provider_id.clone(), model.clone()));
        }
        let mut content = String::new();
        let mut reasoning = String::new();
        let mut total_usage = Usage::default();
        let mut stopped = false;
        let mut last_flush = Instant::now();
        let mut mode = BudgetMode::Chat;
        let budget_total = effort.budget();
        let mut budget_used = 0usize;
        let mut attempts = 0usize;
        let hard_limit = budget_total.saturating_mul(4).saturating_add(20);
        if effort.forces_checkpoint() {
            if let Some(cwd) = crate::checkpoints::tool_cwd(&state, "effort_max", &Value::Null) {
                let _ = crate::checkpoints::ensure_checkpoint(
                    &app,
                    &state,
                    &session_id,
                    &assistant_id,
                    &cwd,
                );
            }
        }
        let margin = db
            .get_setting(&format!("providers.{provider_id}.contextMargin"))
            .ok()
            .flatten()
            .or_else(|| db.get_setting("agent.contextMargin").ok().flatten())
            .and_then(|value| value.trim().parse::<u8>().ok())
            .unwrap_or(15)
            .min(50);
        let budget = PromptBudget::for_context_window(context_length, margin);
        let summary_provider = crate::llm_meter::metered_provider(
            provider.clone(),
            state.db.clone(),
            "summary",
            None,
            Some(session_id.clone()),
            provider_id.clone(),
        );
        maybe_summarize_history(
            &db,
            &summary_provider,
            &model,
            &session_id,
            &mut conversation,
            budget.effective_tokens(),
        )
        .await;
        let turn_started = Instant::now();
        let mut first_token_ms: Option<u64> = None;
        let mut llm_ms = 0u64;
        let mut tools_ms = 0u64;
        let mut llm_calls = 0usize;
        let mut max_context_tokens = 0usize;
        let mut exhausted = false;
        // Politique stricte : un résultat marqué impose une approbation
        // explicite pour le prochain outil d'écriture.
        let mut injection_pending = false;
        emit_budget(
            &app,
            &session_id,
            &assistant_id,
            budget_used,
            budget_total,
            mode,
            false,
            None,
        );

        loop {
            attempts += 1;
            if attempts > hard_limit {
                exhausted = true;
                break;
            }
            inject_subagent_reports(&mut conversation, state.take_subagent_reports(&session_id));
            let definitions: Vec<_> = registry
                .iter()
                .filter(|spec| selected_names.contains(&spec.definition.name))
                .map(|spec| spec.definition.clone())
                .collect();
            let context_tokens: usize = conversation
                .iter()
                .map(|message| estimate_tokens(&message.content))
                .sum::<usize>()
                .saturating_add(definitions.len() * 160);
            max_context_tokens = max_context_tokens.max(context_tokens);
            let llm_started = Instant::now();
            let mut receiver = match crate::resilience::retry_llm_chat(
                provider.as_ref(),
                &model,
                conversation.clone(),
                definitions,
                sampling.clone(),
                cancel_task.clone(),
                &crate::resilience::TokioClock,
            )
            .await
            {
                Ok(receiver) => receiver,
                Err(failure) => {
                    let message = format!(
                        "{} [classe : {} · {} essai(s)]",
                        failure.last_error,
                        failure.class.as_str(),
                        failure.attempts
                    );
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
            let mut pending_tokens = String::new();
            let mut token_flush = Instant::now();
            let mut first_token_chunk = true;

            while let Some(event) = receiver.recv().await {
                match event {
                    ChatEvent::Token { delta } => {
                        if first_token_ms.is_none() {
                            first_token_ms = Some(turn_started.elapsed().as_millis() as u64);
                        }
                        content.push_str(&delta);
                        iteration_text.push_str(&delta);
                        pending_tokens.push_str(&delta);
                        // Première delta immédiate (TTFT), puis lots de ~24 ms
                        // pour diviser les événements IPC sans perdre le stream.
                        if first_token_chunk
                            || pending_tokens.len() >= 256
                            || token_flush.elapsed() >= Duration::from_millis(24)
                        {
                            let batch = std::mem::take(&mut pending_tokens);
                            first_token_chunk = false;
                            token_flush = Instant::now();
                            let _ = app.emit(
                                EVENT_TOKEN,
                                TokenPayload {
                                    session_id: session_id.clone(),
                                    message_id: assistant_id.clone(),
                                    delta: batch,
                                },
                            );
                        }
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
            if !pending_tokens.is_empty() {
                let _ = app.emit(
                    EVENT_TOKEN,
                    TokenPayload {
                        session_id: session_id.clone(),
                        message_id: assistant_id.clone(),
                        delta: pending_tokens,
                    },
                );
            }
            llm_ms = llm_ms.saturating_add(llm_started.elapsed().as_millis() as u64);
            llm_calls += 1;

            if calls.is_empty() || iteration_stopped || cancel_task.is_cancelled() {
                stopped = iteration_stopped || cancel_task.is_cancelled();
                break;
            }

            for call in &calls {
                let needed = mode_for_tool(&call.name);
                if needed > mode {
                    mode = needed;
                }
            }

            for call in &mut calls {
                let duplicate = conversation.iter().any(|message| {
                    message
                        .tool_calls
                        .iter()
                        .any(|existing| existing.id == call.id)
                });
                if call.id.is_empty() || duplicate {
                    call.id = format!("{}-{attempts}-{}", call.name, call.id);
                }
            }

            conversation.push(Message::assistant_tool_calls(
                iteration_text.clone(),
                calls.clone(),
            ));

            let tools_started = Instant::now();
            let discovery_task = if calls.iter().any(|call| call.name == "search_tools") {
                let db_discovery = db.clone();
                let registry_discovery = registry.clone();
                let calls_discovery = calls.clone();
                Some(tokio::spawn(async move {
                    crate::tool_router::discovered_from_calls_semantic(
                        &db_discovery,
                        &registry_discovery,
                        &calls_discovery,
                    )
                    .await
                }))
            } else {
                None
            };
            let mut iteration_success = false;
            let parallel_prefix = parallel_safe_prefix_len(&state, &registry, &calls);
            let mut prefetched = if parallel_prefix > 1 {
                execute_parallel_tools(&state, &registry, &calls[..parallel_prefix]).await
            } else {
                Vec::new()
            };
            for (index, call) in calls.into_iter().enumerate() {
                let spec = registry
                    .iter()
                    .find(|spec| spec.definition.name == call.name);
                let mut status = "failed";
                let mut duration = None;
                let mut auto_approved = false;
                let mut error_class: Option<String> = None;
                let mut injection_severity: Option<u8> = None;
                let mut injection_excerpt: Option<String> = None;
                let verdict = spec.and_then(|spec| tools::classify(&state, spec, &call.arguments));
                let security = verdict
                    .as_ref()
                    .map(|value| value.class.as_str().to_string());
                let prefetched_outcome = if index < parallel_prefix {
                    prefetched.get_mut(index).and_then(|slot| slot.take())
                } else {
                    None
                };
                let result = match spec {
                    None => format!("Outil inconnu : {}", call.name),
                    Some(spec) => {
                        let class = verdict.as_ref().map(|value| value.class);
                        let privileged_allowed = class == Some(SecurityClass::Privileged)
                            && tools::privileged_allowed(&state, spec, &call.arguments);
                        if let Some((outcome, elapsed)) = prefetched_outcome {
                            duration = Some(elapsed);
                            match outcome {
                                Ok(execution) => {
                                    if let Some(verdict) = execution.injection {
                                        injection_severity = Some(verdict.severity);
                                        injection_excerpt = verdict.excerpt;
                                        if crate::approvals::injection_strict(&state) {
                                            injection_pending = true;
                                        }
                                    }
                                    status = "done";
                                    iteration_success = true;
                                    execution.text
                                }
                                Err(failure) => {
                                    error_class = Some(failure.class.as_str().to_string());
                                    tool_failure(&call.name, &failure.last_error)
                                }
                            }
                        } else if matches!(class, Some(SecurityClass::Blocked))
                            || (class == Some(SecurityClass::Privileged) && !privileged_allowed)
                        {
                            status = "blocked";
                            let reason = verdict
                                .as_ref()
                                .map(|value| value.reason.as_str())
                                .unwrap_or("politique de sécurité");
                            format!(
                                "Commande bloquée par la politique de sécurité ({reason}). \
                                 Utilise une autre approche sans privilèges ni accès aux secrets."
                            )
                        } else {
                            let destructive = class == Some(SecurityClass::Destructive);
                            let escalated = verdict.as_ref().is_some_and(|value| value.escalated);
                            let strict_injection = crate::approvals::injection_forces_approval(
                                &state,
                                injection_pending,
                                &call.name,
                                security.as_deref(),
                            );
                            let needs_approval = strict_injection
                                || tools::approval_required(
                                    &state,
                                    spec,
                                    &call.arguments,
                                    verdict.as_ref(),
                                );
                            let approved = if needs_approval {
                                if strict_injection {
                                    injection_pending = false;
                                    request_approval(
                                        &app,
                                        &state,
                                        &session_id,
                                        &assistant_id,
                                        &call,
                                        spec,
                                        Some((
                                            "injection".to_string(),
                                            "Contenu externe suspect détecté : approbation explicite requise pour le prochain outil d'écriture.".to_string(),
                                        )),
                                    )
                                    .await
                                } else {
                                    let scope = if destructive {
                                        None
                                    } else {
                                        crate::approvals::auto_scope(&state, spec)
                                    };
                                    match scope {
                                        Some(_) => {
                                            auto_approved = true;
                                            crate::approvals::mark_used(&state, &call.name);
                                            true
                                        }
                                        None => {
                                            let warning = if destructive || escalated {
                                                verdict.as_ref().map(|value| {
                                                    (
                                                        value.class.as_str().to_string(),
                                                        value.reason.clone(),
                                                    )
                                                })
                                            } else {
                                                None
                                            };
                                            request_approval(
                                                &app,
                                                &state,
                                                &session_id,
                                                &assistant_id,
                                                &call,
                                                spec,
                                                warning,
                                            )
                                            .await
                                        }
                                    }
                                }
                            } else {
                                true
                            };
                            if approved {
                                if crate::checkpoints::is_write_tool(
                                    &call.name,
                                    security.as_deref(),
                                ) {
                                    if let Some(cwd) = crate::checkpoints::tool_cwd(
                                        &state,
                                        &call.name,
                                        &call.arguments,
                                    ) {
                                        let _ = crate::checkpoints::ensure_checkpoint(
                                            &app,
                                            &state,
                                            &session_id,
                                            &assistant_id,
                                            &cwd,
                                        );
                                    }
                                }
                                let started = Instant::now();
                                let result = if call.name == "search_tools" {
                                    Ok(crate::tools::ToolExecution {
                                        text: crate::tool_router::search_result_semantic(
                                            &db,
                                            &registry,
                                            &call.arguments,
                                        )
                                        .await,
                                        injection: None,
                                    })
                                } else {
                                    execute_with_retry(&state, spec, &call.arguments).await
                                };
                                duration = Some(tools::elapsed_ms(started));
                                match result {
                                    Ok(execution) => {
                                        if let Some(verdict) = execution.injection {
                                            injection_severity = Some(verdict.severity);
                                            injection_excerpt = verdict.excerpt;
                                            if crate::approvals::injection_strict(&state) {
                                                injection_pending = true;
                                            }
                                        }
                                        status = "done";
                                        iteration_success = true;
                                        execution.text
                                    }
                                    Err(failure) => {
                                        error_class = Some(failure.class.as_str().to_string());
                                        tool_failure(&call.name, &failure.last_error)
                                    }
                                }
                            } else {
                                status = "denied";
                                "Appel refusé par l'utilisateur.".to_string()
                            }
                        }
                    }
                };
                record_tool_call(
                    &app,
                    &db,
                    &assistant_id,
                    &call,
                    &result,
                    status,
                    duration,
                    auto_approved,
                    security.as_deref(),
                    error_class.as_deref(),
                    injection_severity,
                    injection_excerpt.as_deref(),
                    &mut conversation,
                );
            }
            let discovered = match discovery_task {
                Some(task) => task.await.unwrap_or_default(),
                None => Vec::new(),
            };
            tools_ms = tools_ms.saturating_add(tools_started.elapsed().as_millis() as u64);
            compact_observations(&mut conversation, COMPACTION_KEEP_TOOL_RESULTS);

            if !discovered.is_empty() {
                let added = discovered.len();
                for name in discovered {
                    selected_names.insert(name);
                }
                eprintln!(
                    "GLM_TOOLS_EXPOSED {} sur {} (+{added} découverts)",
                    selected_names.len(),
                    registry.len()
                );
            }

            // Un échec technique ne coûte pas une itération du budget.
            if iteration_success {
                budget_used += 1;
            }
            emit_budget(
                &app,
                &session_id,
                &assistant_id,
                budget_used,
                budget_total,
                mode,
                false,
                None,
            );

            if budget_used >= budget_total {
                exhausted = true;
                break;
            }
        }

        if exhausted {
            let checkpoint = build_checkpoint(
                &app,
                &session_id,
                &assistant_id,
                &provider,
                &model,
                &conversation,
                &sampling,
                mode,
                budget_used,
                budget_total,
                &mut total_usage,
                cancel_task.clone(),
            )
            .await;
            content.push_str("\n\n### Checkpoint\n\n");
            content.push_str(&checkpoint);
            let _ = app.emit(
                EVENT_TOKEN,
                TokenPayload {
                    session_id: session_id.clone(),
                    message_id: assistant_id.clone(),
                    delta: format!("\n\n### Checkpoint\n\n{checkpoint}"),
                },
            );
            emit_budget(
                &app,
                &session_id,
                &assistant_id,
                budget_used,
                budget_total,
                mode,
                true,
                Some(checkpoint),
            );
        }

        let perf = serde_json::json!({
            "totalMs": turn_started.elapsed().as_millis() as u64,
            "firstTokenMs": first_token_ms,
            "llmMs": llm_ms,
            "toolsMs": tools_ms,
            "llmCalls": llm_calls,
            "contextTokens": max_context_tokens,
            "iterations": budget_used,
        });
        let perf_text = perf.to_string();
        eprintln!("GLM_PERF {perf_text}");
        let _ = db.set_setting("perf.lastTurn", &perf_text);
        persist(&db, &assistant_id, &content, &reasoning, Some(total_usage));
        let cost = crate::commands_providers::effective_prices(&model, price_in, price_out).map(
            |(input, output)| {
                (total_usage.prompt_tokens as f64 * input + total_usage.eval_tokens as f64 * output)
                    / 1_000_000.0
            },
        );
        let _ = db.set_message_usage(
            &assistant_id,
            Some(&provider_id),
            cost,
            Some(total_usage.prompt_tokens),
            Some(total_usage.eval_tokens),
        );
        let _ = app.emit(crate::commands_costs::EVENT_COST_UPDATE, ());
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
            let memory_provider = crate::llm_meter::metered_provider(
                memory_provider,
                memory_db.clone(),
                "memory_extraction",
                None,
                Some(session_id.clone()),
                memory_provider_id,
            );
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

/// Résumé glissant : si la conversation dépasse le budget en tokens, demande
/// au provider de condenser les messages les plus anciens, persiste la note
/// dans `session_summaries` et l'injecte en tête du contexte.
async fn maybe_summarize_history(
    db: &Db,
    provider: &Arc<dyn Provider>,
    model: &str,
    session_id: &str,
    conversation: &mut Vec<Message>,
    max_tokens: usize,
) -> bool {
    let total: usize = conversation
        .iter()
        .map(|message| estimate_tokens(&message.content))
        .sum();
    if total <= max_tokens {
        return false;
    }
    let non_system: Vec<Message> = conversation
        .iter()
        .filter(|message| message.role != Role::System)
        .cloned()
        .collect();
    if non_system.len() <= 4 {
        return false;
    }
    let keep = (non_system.len() / 3).max(4).min(non_system.len() - 1);
    let split = non_system.len() - keep;
    let oldest = &non_system[..split];
    let kept = &non_system[split..];
    let previous = db
        .get_session_summary(session_id)
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut prompt = String::from(
        "Condense en un résumé factuel et concis (même langue que la conversation) les échanges anciens suivants, \
en conservant les décisions, faits, contraintes et questions ouvertes utiles pour la suite. \
Ne réponds que par le résumé, sans préambule.",
    );
    if !previous.trim().is_empty() {
        prompt.push_str("\n\nRésumé précédent à intégrer/mettre à jour :\n");
        prompt.push_str(&previous);
    }
    prompt.push_str("\n\nÉchanges à résumer :\n");
    for message in oldest {
        let label = match message.role {
            Role::User => "Utilisateur",
            Role::Assistant => "Assistant",
            Role::Tool => "Outil",
            Role::System => "Système",
        };
        prompt.push_str(&format!(
            "[{label}] {}\n",
            message.content.chars().take(2000).collect::<String>()
        ));
    }
    let messages = vec![
        Message::system("Tu résumes des conversations de manière fidèle et compacte."),
        Message::user(prompt),
    ];
    let Ok(mut receiver) = crate::resilience::retry_llm_chat(
        provider.as_ref(),
        model,
        messages,
        Vec::new(),
        SamplingOptions::default(),
        CancellationToken::new(),
        &crate::resilience::TokioClock,
    )
    .await
    else {
        return false;
    };
    let mut summary = String::new();
    while let Some(event) = receiver.recv().await {
        match event {
            ChatEvent::Token { delta } => summary.push_str(&delta),
            ChatEvent::Done { .. } => break,
            ChatEvent::Error { .. } => return false,
            ChatEvent::Thinking { .. } | ChatEvent::ToolCall { .. } => {}
        }
    }
    let summary = summary.trim();
    if summary.is_empty() {
        return false;
    }
    let _ = db.save_session_summary(session_id, summary);
    let system = conversation
        .first()
        .cloned()
        .unwrap_or_else(|| Message::system(""));
    let mut rebuilt = vec![
        system,
        Message::system(format!(
            "Résumé condensé des échanges précédents :\n{summary}"
        )),
    ];
    rebuilt.extend(kept.iter().cloned());
    *conversation = rebuilt;
    true
}

async fn execute_with_retry(
    state: &AppState,
    spec: &tools::ToolSpec,
    arguments: &Value,
) -> Result<tools::ToolExecution, crate::resilience::RetryFailure> {
    crate::resilience::retry_tool_with_clock(
        crate::resilience::MAX_ATTEMPTS,
        &crate::resilience::TokioClock,
        |_| tools::execute_detailed(state, spec, arguments),
    )
    .await
}

/// Vrai si un appel individuel est une lecture sûre sans approbation.
fn is_parallel_safe_call(state: &AppState, registry: &[tools::ToolSpec], call: &ToolCall) -> bool {
    let Some(spec) = registry
        .iter()
        .find(|spec| spec.definition.name == call.name)
    else {
        return false;
    };
    if !tools::parallel_safe(&call.name) || crate::approvals::is_blacklisted(state, spec) {
        return false;
    }
    let verdict = tools::classify(state, spec, &call.arguments);
    let safe_class = matches!(
        verdict.as_ref().map(|value| value.class),
        None | Some(SecurityClass::Safe)
    );
    safe_class && !tools::approval_required(state, spec, &call.arguments, verdict.as_ref())
}

/// Longueur du préfixe contigu de lectures sûres au début d'un lot : ces
/// appels peuvent être exécutés en parallèle avant les écritures/approbations.
fn parallel_safe_prefix_len(
    state: &AppState,
    registry: &[tools::ToolSpec],
    calls: &[ToolCall],
) -> usize {
    calls
        .iter()
        .take_while(|call| is_parallel_safe_call(state, registry, call))
        .count()
}

/// Vrai si tous les appels d'un tour sont des lectures sans état, sans
/// approbation ni liste noire. Dans ce cas seulement, ils peuvent partir en
/// parallèle sans modifier l'ordre des résultats ni la politique d'approbation.
#[cfg(test)]
fn can_parallelize_tools(
    state: &AppState,
    registry: &[tools::ToolSpec],
    calls: &[ToolCall],
) -> bool {
    calls.len() > 1
        && calls
            .iter()
            .all(|call| is_parallel_safe_call(state, registry, call))
}

/// Exécute un lot de lectures sûres en parallèle et renvoie les résultats dans
/// l'ordre des appels. Une tâche qui panique laisse son emplacement vide ; le
/// tour la transforme alors en échec interne plutôt que de perdre le lot.
type ParallelToolOutcome = Option<(
    Result<tools::ToolExecution, crate::resilience::RetryFailure>,
    u64,
)>;

async fn execute_parallel_tools(
    state: &AppState,
    registry: &[tools::ToolSpec],
    calls: &[ToolCall],
) -> Vec<ParallelToolOutcome> {
    let mut set = tokio::task::JoinSet::new();
    for (index, call) in calls.iter().enumerate() {
        let Some(spec) = registry
            .iter()
            .find(|spec| spec.definition.name == call.name)
            .cloned()
        else {
            continue;
        };
        let state = state.clone();
        let arguments = call.arguments.clone();
        set.spawn(async move {
            let started = Instant::now();
            let result = execute_with_retry(&state, &spec, &arguments).await;
            (index, result, tools::elapsed_ms(started))
        });
    }
    let mut results = (0..calls.len()).map(|_| None).collect::<Vec<_>>();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((index, result, duration)) => {
                if let Some(slot) = results.get_mut(index) {
                    *slot = Some((result, duration));
                }
            }
            Err(error) => eprintln!("PARALLEL_TOOL_JOIN_ERROR: {error}"),
        }
    }
    results
}

#[allow(clippy::too_many_arguments)]
fn record_tool_call<R: Runtime>(
    app: &AppHandle<R>,
    db: &Db,
    assistant_id: &str,
    call: &ToolCall,
    result: &str,
    status: &str,
    duration: Option<u64>,
    auto_approved: bool,
    security: Option<&str>,
    error_class: Option<&str>,
    injection_severity: Option<u8>,
    injection_excerpt: Option<&str>,
    conversation: &mut Vec<Message>,
) {
    let arguments = serde_json::to_string(&call.arguments).unwrap_or_default();
    if let Ok(record) = db.add_tool_call(
        assistant_id,
        &call.name,
        &arguments,
        result,
        status,
        duration,
        auto_approved,
        security,
        error_class,
        injection_severity,
        injection_excerpt,
    ) {
        let _ = app.emit(EVENT_TOOL, record);
    }
    conversation.push(Message::tool_result(call, result.to_string()));
}

/// Injecte les rapports finaux de sous-agents comme observation outillée
/// (paire appel d'outil synthétique + résultat, comme wait_subagent).
fn inject_subagent_reports(
    conversation: &mut Vec<Message>,
    reports: Vec<crate::state::SubagentReport>,
) {
    for report in reports {
        let call = ToolCall {
            id: format!("subagent-report-{}", report.id),
            name: "wait_subagent".into(),
            arguments: serde_json::json!({ "subagent_id": report.id }),
        };
        conversation.push(Message::assistant_tool_calls("", vec![call.clone()]));
        let raw = format!(
            "Rapport final du sous-agent {} ({}) :\n{}",
            report.id, report.task, report.report
        );
        conversation.push(Message::tool_result(
            &call,
            glm_tools::injection::wrap_untrusted(
                &format!("rapport du sous-agent {} — {}", report.id, report.task),
                &raw,
            ),
        ));
    }
}

fn tool_failure(name: &str, error: &str) -> String {
    format!(
        "L'outil {name} a échoué. Erreur : {error}\n\
         Utilise un plan B (autre outil ou autre approche) et ne répète pas la même commande à l'identique."
    )
}

/// Tronque les anciennes observations pour préserver la fenêtre de contexte.
fn compact_observations(conversation: &mut [Message], keep_recent: usize) {
    let indices: Vec<usize> = conversation
        .iter()
        .enumerate()
        .filter(|(_, message)| message.role == Role::Tool)
        .map(|(index, _)| index)
        .collect();
    if indices.len() <= keep_recent {
        return;
    }
    let cutoff = indices.len() - keep_recent;
    for index in indices.into_iter().take(cutoff) {
        let length = conversation[index].content.chars().count();
        if length > COMPACTION_CHARS {
            let kept: String = conversation[index]
                .content
                .chars()
                .take(COMPACTION_CHARS)
                .collect();
            conversation[index].content =
                format!("{kept}\n[… observation ancienne compressée · {length} caractères ]");
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn build_checkpoint<R: Runtime>(
    app: &AppHandle<R>,
    session_id: &str,
    assistant_id: &str,
    provider: &Arc<dyn Provider>,
    model: &str,
    conversation: &[Message],
    sampling: &SamplingOptions,
    mode: BudgetMode,
    used: usize,
    total: usize,
    total_usage: &mut Usage,
    cancel: CancellationToken,
) -> String {
    let prompt = format!(
        "Le budget d'exécution est atteint ({used}/{total}, mode {}). \
         Ne lance aucun outil. Produis un checkpoint concis en français : \
         1) ce qui a été accompli, 2) les résultats clés obtenus, \
         3) la prochaine étape prévue. Termine par « Prochaine étape : … ».",
        mode.as_str()
    );
    let mut checkpoint_conversation = conversation.to_vec();
    checkpoint_conversation.push(Message::user(prompt));
    let mut summary = String::new();
    if let Ok(mut receiver) = provider
        .chat_with_options(
            model,
            checkpoint_conversation,
            Vec::new(),
            sampling.clone(),
            cancel,
        )
        .await
    {
        while let Some(event) = receiver.recv().await {
            match event {
                ChatEvent::Token { delta } => summary.push_str(&delta),
                ChatEvent::Thinking { .. } => {}
                ChatEvent::Done { usage, .. } => {
                    total_usage.prompt_tokens = total_usage
                        .prompt_tokens
                        .saturating_add(usage.prompt_tokens);
                    total_usage.eval_tokens =
                        total_usage.eval_tokens.saturating_add(usage.eval_tokens);
                    break;
                }
                ChatEvent::Error { .. } => break,
                ChatEvent::ToolCall { .. } => {}
            }
        }
    }
    let trimmed = summary.trim();
    if trimmed.is_empty() {
        let fallback = format!(
            "Budget d'exécution épuisé ({used}/{total}, mode {}). \
             Les observations ci-dessus contiennent les résultats obtenus. \
             Prochaine étape : reprendre l'exécution avec un nouveau budget.",
            mode.as_str()
        );
        let _ = (app, session_id, assistant_id);
        fallback
    } else {
        let _ = (app, session_id, assistant_id);
        trimmed.to_string()
    }
}

pub(crate) async fn request_approval<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    session_id: &str,
    message_id: &str,
    call: &ToolCall,
    spec: &tools::ToolSpec,
    security: Option<(String, String)>,
) -> bool {
    if crate::benchmark_support::auto_approve(&state.db) {
        crate::benchmark_support::record_approval();
        return true;
    }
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
    let connection_write = crate::approvals::is_connection_write(state, &call.name);
    let _ = app.emit(
        EVENT_APPROVAL,
        ApprovalPayload {
            session_id: session_id.to_string(),
            message_id: message_id.to_string(),
            call_id: call.id.clone(),
            name: call.name.clone(),
            arguments: call.arguments.clone(),
            requires_approval: true,
            auto_approvable: !crate::approvals::is_blacklisted(state, spec) && !connection_write,
            always_allow_enabled: crate::approvals::always_allow_enabled(state)
                && !connection_write,
            security: security.as_ref().map(|(class, _)| class.clone()),
            security_reason: security.map(|(_, reason)| reason),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_upgrades_with_tool_types() {
        assert_eq!(mode_for_tool("read_file"), BudgetMode::Chat);
        assert_eq!(mode_for_tool("web_search"), BudgetMode::Research);
        assert_eq!(mode_for_tool("web_fetch"), BudgetMode::Research);
        assert_eq!(mode_for_tool("fetch_url"), BudgetMode::Research);
        assert_eq!(mode_for_tool("run_command"), BudgetMode::Code);
        assert!(BudgetMode::Code > BudgetMode::Research);
    }

    #[test]
    fn effort_defaults_to_medium_and_reads_persisted_value() {
        let db = Db::open_in_memory().expect("base");
        assert_eq!(Effort::load(&db), Effort::Medium);
        db.set_setting("agent.effort", "low").expect("réglage");
        assert_eq!(Effort::load(&db), Effort::Low);
        db.set_setting("agent.effort", "max").expect("réglage");
        assert_eq!(Effort::load(&db), Effort::Max);
        db.set_setting("agent.effort", "inconnu").expect("réglage");
        assert_eq!(Effort::load(&db), Effort::Medium);
    }

    #[test]
    fn effort_drives_budget_and_subagent_access() {
        assert_eq!(Effort::Low.budget(), 5);
        assert_eq!(Effort::Medium.budget(), 15);
        assert_eq!(Effort::Max.budget(), 50);
        assert!(!Effort::Low.allows_tool("spawn_subagent"));
        assert!(!Effort::Low.allows_tool("consult_bot"));
        assert!(!Effort::Low.allows_tool("plan_mission"));
        assert!(!Effort::Low.allows_tool("verify_mission"));
        assert!(!Effort::Low.allows_tool("run_mission"));
        assert!(!Effort::Low.allows_tool("mission_status"));
        assert!(!Effort::Low.allows_tool("wait_mission"));
        assert!(!Effort::Low.allows_tool("list_missions"));
        assert!(Effort::Low.allows_tool("read_file"));
        assert!(Effort::Medium.allows_tool("spawn_subagent"));
        assert!(Effort::Medium.allows_tool("consult_bot"));
        assert!(Effort::Medium.allows_tool("plan_mission"));
        assert!(Effort::Medium.allows_tool("verify_mission"));
        assert!(Effort::Medium.allows_tool("run_mission"));
        assert!(Effort::Medium.allows_tool("mission_status"));
        assert!(Effort::Medium.allows_tool("wait_mission"));
        assert!(Effort::Medium.allows_tool("list_missions"));
        assert!(Effort::Max.forces_memory());
        assert!(Effort::Max.forces_checkpoint());
        assert!(!Effort::Medium.forces_checkpoint());
    }

    #[test]
    fn sampling_for_bot_passes_generation_params_without_defaults() {
        let db = Db::open_in_memory().expect("base");
        let bot = db
            .save_bot(&glm_memory::BotInput {
                id: None,
                name: "Params".into(),
                persona: "Test".into(),
                avatar_seed: Some("params".into()),
                model: None,
                provider_id: None,
                tools: vec![],
                skills: vec![],
                memory_enabled: true,
                temperature: Some(0.25),
                max_tokens: Some(256),
                top_p: Some(0.75),
                voice_id: None,
            })
            .expect("bot");
        let options = sampling_for_bot(Some(&bot));
        assert_eq!(options.temperature, Some(0.25));
        assert_eq!(options.max_tokens, Some(256));
        assert_eq!(options.top_p, Some(0.75));
        assert!(!options.is_empty());
        let defaults = sampling_for_bot(None);
        assert!(defaults.is_empty());
        let preset = db.require_bot("coder").expect("coder");
        assert!(sampling_for_bot(Some(&preset)).is_empty());
    }

    struct SummaryProvider;

    #[async_trait::async_trait]
    impl Provider for SummaryProvider {
        fn protocol(&self) -> glm_llm::provider::Protocol {
            glm_llm::provider::Protocol::OpenAiCompat
        }
        fn base_url(&self) -> String {
            "http://127.0.0.1:1/v1".into()
        }
        async fn list_models(
            &self,
        ) -> Result<Vec<glm_llm::provider::ModelInfo>, glm_llm::LlmError> {
            Ok(Vec::new())
        }
        async fn chat_with_options(
            &self,
            _model: &str,
            _messages: Vec<Message>,
            _tools: Vec<glm_llm::ToolDefinition>,
            _options: SamplingOptions,
            _cancel: CancellationToken,
        ) -> Result<glm_llm::provider::ChatStream, glm_llm::LlmError> {
            let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
            let _ = sender.send(ChatEvent::Token {
                delta: "RÉSUMÉ-GLISSANT-TEST".into(),
            });
            let _ = sender.send(ChatEvent::Done {
                usage: glm_llm::Usage::default(),
                stopped: false,
            });
            Ok(receiver)
        }
        async fn test_connection(
            &self,
        ) -> Result<glm_llm::provider::ProviderHealth, glm_llm::LlmError> {
            Ok(glm_llm::provider::ProviderHealth {
                latency_ms: 0,
                version: None,
                models: 0,
            })
        }
    }

    #[tokio::test]
    async fn summarizes_history_above_token_threshold_and_injects_summary() {
        let db = Db::open_in_memory().expect("db");
        let mut conversation = vec![Message::system("persona")];
        for index in 0..12 {
            conversation.push(Message::user(format!(
                "message ancien {index} avec beaucoup de contenu pour dépasser le seuil"
            )));
            conversation.push(Message::assistant(format!("réponse ancienne {index}")));
        }
        conversation.push(Message::user("dernière question"));
        let provider: Arc<dyn Provider> = Arc::new(SummaryProvider);
        let summarized = maybe_summarize_history(
            &db,
            &provider,
            "fake-model",
            "session-summary",
            &mut conversation,
            80,
        )
        .await;
        assert!(summarized);
        assert_eq!(
            db.get_session_summary("session-summary")
                .expect("summary")
                .as_deref(),
            Some("RÉSUMÉ-GLISSANT-TEST")
        );
        assert_eq!(conversation[0].content, "persona");
        assert!(conversation[1].content.contains("RÉSUMÉ-GLISSANT-TEST"));
        assert_eq!(
            conversation.last().expect("dernier").content,
            "dernière question"
        );
        assert!(conversation.len() <= 10);
        // Sous le seuil : pas de nouvel appel ni de modification.
        let before = conversation.clone();
        assert!(
            !maybe_summarize_history(
                &db,
                &provider,
                "fake-model",
                "session-summary",
                &mut conversation,
                10_000
            )
            .await
        );
        assert_eq!(before, conversation);
    }

    #[test]
    fn injects_subagent_report_as_tool_observation_for_parent_loop() {
        let mut conversation = vec![Message::user("mission parente")];
        inject_subagent_reports(
            &mut conversation,
            vec![crate::state::SubagentReport {
                id: "sub-42".into(),
                task: "analyser le module".into(),
                report: "RAPPORT-FINAL-SOUS-AGENT".into(),
            }],
        );
        assert_eq!(conversation.len(), 3);
        let tool_call = &conversation[1].tool_calls[0];
        assert_eq!(tool_call.name, "wait_subagent");
        assert_eq!(
            conversation[2].tool_call_id.as_deref(),
            Some(tool_call.id.as_str())
        );
        assert_eq!(conversation[2].role, Role::Tool);
        assert!(conversation[2].content.contains("RAPPORT-FINAL-SOUS-AGENT"));
        assert!(conversation[2].content.contains("sub-42"));
        assert!(conversation[2].content.contains("CONTENU NON FIABLE"));
    }

    #[test]
    fn strict_injection_policy_requires_approval_for_next_write_tool() {
        let state = AppState::new(Db::open_in_memory().expect("db"));
        assert!(!crate::approvals::injection_forces_approval(
            &state,
            true,
            "write_file",
            Some("write")
        ));
        state
            .db
            .set_setting(crate::approvals::INJECTION_POLICY_KEY, "strict")
            .expect("politique");
        assert!(crate::approvals::injection_forces_approval(
            &state,
            true,
            "write_file",
            Some("write")
        ));
        assert!(!crate::approvals::injection_forces_approval(
            &state,
            true,
            "web_search",
            Some("safe")
        ));
        assert!(!crate::approvals::injection_forces_approval(
            &state,
            false,
            "write_file",
            Some("write")
        ));
    }

    #[test]
    fn compacts_old_tool_observations_only() {
        let mut conversation = Vec::new();
        for index in 0..10 {
            conversation.push(Message::tool_result(
                &ToolCall {
                    id: format!("call-{index}"),
                    name: "web_search".into(),
                    arguments: serde_json::json!({}),
                },
                "x".repeat(2000),
            ));
        }
        compact_observations(&mut conversation, 3);
        assert!(conversation[0].content.contains("compressée"));
        assert!(!conversation[9].content.contains("compressée"));
    }

    fn state_with_workdir(dir: &std::path::Path) -> AppState {
        let state = AppState::new(Db::open_in_memory().expect("base"));
        state
            .db
            .set_setting(
                crate::commands_settings::WORKING_DIR_KEY,
                &dir.to_string_lossy(),
            )
            .expect("dossier de travail");
        state
    }

    #[test]
    fn parallel_batch_is_limited_to_stateless_reads_without_approval() {
        let dir = tempfile::tempdir().expect("dossier");
        let state = state_with_workdir(dir.path());
        let registry = tools::definitions(&state);
        let read = |id: &str, path: &str| ToolCall {
            id: id.into(),
            name: "read_file".into(),
            arguments: serde_json::json!({ "path": path }),
        };

        assert!(can_parallelize_tools(
            &state,
            &registry,
            &[
                read("a", &dir.path().join("a.txt").to_string_lossy()),
                read("b", &dir.path().join("b.txt").to_string_lossy()),
            ]
        ));

        let with_write = ToolCall {
            id: "write".into(),
            name: "write_file".into(),
            arguments: serde_json::json!({ "path": "a.txt", "content": "x" }),
        };
        let prefix = vec![
            read("a", &dir.path().join("a.txt").to_string_lossy()),
            read("b", &dir.path().join("b.txt").to_string_lossy()),
            with_write.clone(),
        ];
        assert_eq!(parallel_safe_prefix_len(&state, &registry, &prefix), 2);
        let write_first = vec![with_write.clone(), prefix[0].clone()];
        assert_eq!(parallel_safe_prefix_len(&state, &registry, &write_first), 0);
        assert!(!can_parallelize_tools(
            &state,
            &registry,
            &[read("a", "a.txt"), with_write]
        ));

        let with_fetch = ToolCall {
            id: "fetch".into(),
            name: "web_fetch".into(),
            arguments: serde_json::json!({ "url": "https://example.com" }),
        };
        assert!(!can_parallelize_tools(
            &state,
            &registry,
            &[read("a", "a.txt"), with_fetch]
        ));

        let with_browser = ToolCall {
            id: "browser".into(),
            name: "browser_navigate".into(),
            arguments: serde_json::json!({ "url": "https://example.com" }),
        };
        assert!(!can_parallelize_tools(
            &state,
            &registry,
            &[read("a", "a.txt"), with_browser]
        ));
    }

    #[tokio::test]
    async fn parallel_reads_keep_their_call_order() {
        let dir = tempfile::tempdir().expect("dossier");
        std::fs::write(dir.path().join("a.txt"), "ALPHA").expect("fichier a");
        std::fs::write(dir.path().join("b.txt"), "BETA").expect("fichier b");
        let state = state_with_workdir(dir.path());
        let registry = tools::definitions(&state);
        let calls = vec![
            ToolCall {
                id: "a".into(),
                name: "read_file".into(),
                arguments: serde_json::json!({ "path": dir.path().join("a.txt").to_string_lossy() }),
            },
            ToolCall {
                id: "b".into(),
                name: "read_file".into(),
                arguments: serde_json::json!({ "path": dir.path().join("b.txt").to_string_lossy() }),
            },
        ];

        let mut results = execute_parallel_tools(&state, &registry, &calls).await;
        assert_eq!(results.len(), 2);
        for (index, expected) in ["ALPHA", "BETA"].iter().enumerate() {
            let (result, _duration) = results[index].take().expect("résultat du lot");
            let execution = result.expect("lecture réussie");
            assert!(execution.text.contains(expected));
        }
    }
}
