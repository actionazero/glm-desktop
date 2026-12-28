//! Exécution d'une génération : stream provider → outils → événements Tauri → SQLite.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glm_core::{estimate_tokens, PromptBudget};
use glm_llm::provider::{PreparedToolPayload, Provider};
use glm_llm::{ChatEvent, Message, Role, SamplingOptions, ToolCall, ToolDefinition, Usage};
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

const FLUSH_INTERVAL: Duration = Duration::from_millis(2_500);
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

/// Élément d'un lot nécessitant une approbation groupée.
pub(crate) type GroupApprovalEntry<'a> =
    (&'a ToolCall, &'a tools::ToolSpec, Option<(String, String)>);

/// Appel en attente d'approbation avec son indice dans le lot.
type IndexedApprovalEntry<'a> = (
    usize,
    &'a ToolCall,
    &'a tools::ToolSpec,
    Option<(String, String)>,
);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ApprovalCallPayload {
    call_id: String,
    name: String,
    arguments: Value,
    security: Option<String>,
    security_reason: Option<String>,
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
    /// Liste complète lorsqu'un lot d'outils est approuvé en une fois.
    calls: Vec<ApprovalCallPayload>,
    workspace_approvable: bool,
    workspace_root: Option<String>,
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
    let effort = Effort::load(&db);
    let session_bot = db
        .require_session(&session_id)
        .ok()
        .and_then(|session| db.get_bot(&session.bot_id).ok().flatten());
    let registry: Vec<_> = tools::cached_definitions(&state)
        .iter()
        .filter(|spec| {
            effort.allows_tool(&spec.definition.name)
                && session_bot
                    .as_ref()
                    .map(|bot| tools::tool_allowed_for_bot(bot, &spec.definition.name))
                    .unwrap_or(true)
        })
        .cloned()
        .collect();
    let routing_enabled = crate::tool_router::routing_enabled(&db);
    let preselect_enabled = crate::tool_router::preselect_enabled(&db);
    let initial_query = conversation
        .iter()
        .rev()
        .find(|message| message.role == Role::User)
        .map(|message| message.content.clone())
        .unwrap_or_default();
    let mut selected_names = crate::tool_router::initial_names_for_query(
        &registry,
        routing_enabled,
        preselect_enabled,
        &initial_query,
    );
    eprintln!(
        "GLM_TOOLS_EXPOSED {} sur {} (routing={} preselect={} {})",
        selected_names.len(),
        registry.len(),
        if routing_enabled { "on" } else { "off" },
        if preselect_enabled { "on" } else { "off" },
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
        let spawn_started = Instant::now();
        let keyring_ms = state.last_keyring_ms.swap(0, Ordering::Relaxed);
        let mut conversation = Arc::new(conversation);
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
        // Compaction déterministe immédiate (aucun aller-retour réseau) : les
        // vieux résultats d'outils sont tronqués puis les échanges les plus
        // anciens sont retirés pour tenir dans la fenêtre. Le résumé LLM, s'il
        // est utile, tourne en arrière-plan et ne bloque jamais le premier token.
        let max_history_tokens = budget.effective_tokens();
        let history_tokens_before = conversation_tokens(&conversation);
        // Vérifie l'empreinte du résumé avant de cloner les messages anciens :
        // une conversation déjà résumée ne paie ni allocation ni appel.
        let summary_candidate = match older_summary_fingerprint(
            &conversation,
            history_tokens_before,
            max_history_tokens,
        ) {
            Some(fingerprint) => {
                let key = summary_fingerprint_key(&session_id);
                let cached = db
                    .get_setting(&key)
                    .ok()
                    .flatten()
                    .as_deref()
                    .is_some_and(|value| value == fingerprint);
                if cached {
                    crate::state::CacheCounters::inc(&state.cache_counters.summary_hits);
                    Vec::new()
                } else {
                    crate::state::CacheCounters::inc(&state.cache_counters.summary_misses);
                    older_messages_to_summarize(
                        &conversation,
                        history_tokens_before,
                        max_history_tokens,
                    )
                }
            }
            None => Vec::new(),
        };
        compact_history_deterministically(Arc::make_mut(&mut conversation), max_history_tokens);
        if !summary_candidate.is_empty() {
            let summary_provider = crate::llm_meter::metered_provider(
                provider.clone(),
                state.db.clone(),
                "summary",
                None,
                Some(session_id.clone()),
                provider_id.clone(),
            );
            spawn_background_summary(
                db.clone(),
                summary_provider,
                model.clone(),
                session_id.clone(),
                summary_candidate,
            );
        }
        let turn_started = Instant::now();
        let prep_ms = spawn_started.elapsed().as_millis() as u64;
        let mut approval_ms = 0u64;
        let mut first_token_ms: Option<u64> = None;
        let mut llm_ms = 0u64;
        let mut tools_ms = 0u64;
        let mut llm_calls = 0usize;
        let mut max_context_tokens = 0usize;
        let mut exhausted = false;
        let mut tool_definitions: Arc<Vec<ToolDefinition>> = Arc::new(
            registry
                .iter()
                .filter(|spec| selected_names.contains(&spec.definition.name))
                .map(|spec| spec.definition.clone())
                .collect(),
        );
        let mut context_tokens_est =
            conversation_tokens(&conversation) + tool_definitions.len() * 160;
        let mut last_persisted_chars = 0usize;
        let mut prepared_tools = PreparedToolPayload::default();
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
            let injected_tokens = inject_subagent_reports(
                Arc::make_mut(&mut conversation),
                state.take_subagent_reports(&session_id),
            );
            context_tokens_est = context_tokens_est.saturating_add(injected_tokens);
            max_context_tokens = max_context_tokens.max(context_tokens_est);
            let llm_started = Instant::now();
            let mut receiver = match crate::resilience::retry_llm_chat_prepared(
                provider.as_ref(),
                &model,
                conversation.clone(),
                tool_definitions.clone(),
                Some(&prepared_tools),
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
                    persist_async(
                        db.clone(),
                        assistant_id.clone(),
                        content.clone(),
                        reasoning.clone(),
                        None,
                    )
                    .await;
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
            let mut pending_thinking = String::new();
            let mut thinking_flush = Instant::now();
            let mut first_thinking_chunk = true;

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
                            let chars = content.len().saturating_add(reasoning.len());
                            if chars != last_persisted_chars {
                                persist_async(
                                    db.clone(),
                                    assistant_id.clone(),
                                    content.clone(),
                                    reasoning.clone(),
                                    None,
                                )
                                .await;
                                last_persisted_chars = chars;
                            }
                            last_flush = Instant::now();
                        }
                    }
                    ChatEvent::Thinking { delta } => {
                        reasoning.push_str(&delta);
                        pending_thinking.push_str(&delta);
                        // Même regroupement que les tokens : première delta
                        // immédiate puis lots ~24 ms / 256 caractères pour
                        // éviter les rafales IPC des modèles à raisonnement.
                        if first_thinking_chunk
                            || pending_thinking.len() >= 256
                            || thinking_flush.elapsed() >= Duration::from_millis(24)
                        {
                            let batch = std::mem::take(&mut pending_thinking);
                            first_thinking_chunk = false;
                            thinking_flush = Instant::now();
                            let _ = app.emit(
                                EVENT_THINKING,
                                TokenPayload {
                                    session_id: session_id.clone(),
                                    message_id: assistant_id.clone(),
                                    delta: batch,
                                },
                            );
                        }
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
                        total_usage.cached_tokens = total_usage
                            .cached_tokens
                            .saturating_add(usage.cached_tokens);
                        total_usage.cache_creation_tokens = total_usage
                            .cache_creation_tokens
                            .saturating_add(usage.cache_creation_tokens);
                        iteration_stopped = was_stopped;
                        break;
                    }
                    ChatEvent::Error { message } => {
                        persist_async(
                            db.clone(),
                            assistant_id.clone(),
                            content.clone(),
                            reasoning.clone(),
                            None,
                        )
                        .await;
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
            if !pending_thinking.is_empty() {
                let _ = app.emit(
                    EVENT_THINKING,
                    TokenPayload {
                        session_id: session_id.clone(),
                        message_id: assistant_id.clone(),
                        delta: std::mem::take(&mut pending_thinking),
                    },
                );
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

            Arc::make_mut(&mut conversation).push(Message::assistant_tool_calls(
                iteration_text.clone(),
                calls.clone(),
            ));
            context_tokens_est = context_tokens_est
                .saturating_add(estimate_tokens(&iteration_text))
                .saturating_add(
                    calls
                        .iter()
                        .map(|call| {
                            estimate_tokens(&call.name)
                                + estimate_tokens(&call.arguments.to_string())
                        })
                        .sum::<usize>(),
                );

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

            // Approbations groupées : dans un même lot, toutes les demandes
            // explicites (hors injection stricte) sont présentées en une seule
            // confirmation. Les portées automatiques (session, persistante,
            // confiance, dossier approuvé) restent évaluées par le flux normal.
            let mut group_decisions: HashMap<usize, bool> = HashMap::new();
            let strict_context = injection_pending || crate::approvals::injection_strict(&state);
            if !strict_context {
                let mut group_items: Vec<IndexedApprovalEntry<'_>> = Vec::new();
                for (index, call) in calls.iter().enumerate() {
                    let Some(spec) = registry
                        .iter()
                        .find(|spec| spec.definition.name == call.name)
                    else {
                        continue;
                    };
                    let verdict = tools::classify(&state, spec, &call.arguments);
                    let class = verdict.as_ref().map(|value| value.class);
                    let privileged_allowed = class == Some(SecurityClass::Privileged)
                        && tools::privileged_allowed(&state, spec, &call.arguments);
                    if matches!(class, Some(SecurityClass::Blocked))
                        || (class == Some(SecurityClass::Privileged) && !privileged_allowed)
                    {
                        continue;
                    }
                    if !tools::approval_required(&state, spec, &call.arguments, verdict.as_ref()) {
                        continue;
                    }
                    let destructive = class == Some(SecurityClass::Destructive);
                    let escalated = verdict.as_ref().is_some_and(|value| value.escalated);
                    let scope = if destructive || escalated {
                        None
                    } else {
                        auto_approval_scope(&state, &session_id, call, spec, verdict.as_ref())
                    };
                    if scope.is_some() {
                        continue;
                    }
                    let warning = if destructive || escalated {
                        verdict
                            .as_ref()
                            .map(|value| (value.class.as_str().to_string(), value.reason.clone()))
                    } else {
                        None
                    };
                    group_items.push((index, call, spec, warning));
                }
                if group_items.len() > 1 {
                    let request_items: Vec<_> = group_items
                        .iter()
                        .map(|(_, call, spec, warning)| (*call, *spec, warning.clone()))
                        .collect();
                    let approval_started = Instant::now();
                    let approved = request_group_approval(
                        &app,
                        &state,
                        &session_id,
                        &assistant_id,
                        &request_items,
                    )
                    .await;
                    approval_ms =
                        approval_ms.saturating_add(approval_started.elapsed().as_millis() as u64);
                    for (index, _, _, _) in group_items {
                        group_decisions.insert(index, approved);
                    }
                }
            }

            // Parallélisme par segments : chaque suite contiguë de lectures
            // sûres est exécutée en parallèle, y compris après une écriture,
            // sans jamais déplacer une écriture ou une approbation.
            let mut run_lengths: HashMap<usize, usize> = HashMap::new();
            for (start, length) in parallel_safe_segments(&state, &registry, &calls) {
                if length > 1 {
                    run_lengths.insert(start, length);
                }
            }
            let mut parallel_outcomes: HashMap<usize, ParallelToolOutcome> = HashMap::new();

            for index in 0..calls.len() {
                if let Some(&run_length) = run_lengths.get(&index) {
                    let outcomes = execute_parallel_tools(
                        &state,
                        &registry,
                        &calls[index..index + run_length],
                    )
                    .await;
                    for (offset, outcome) in outcomes.into_iter().enumerate() {
                        parallel_outcomes.insert(index + offset, outcome);
                    }
                }
                let call = calls[index].clone();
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
                let prefetched_outcome = parallel_outcomes.remove(&index).flatten();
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
                                if let Some(decided) = group_decisions.get(&index).copied() {
                                    decided
                                } else if strict_injection {
                                    injection_pending = false;
                                    let started = Instant::now();
                                    let approved = request_approval(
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
                                    .await;
                                    approval_ms = approval_ms
                                        .saturating_add(started.elapsed().as_millis() as u64);
                                    approved
                                } else {
                                    let scope = if destructive || escalated {
                                        None
                                    } else {
                                        auto_approval_scope(
                                            &state,
                                            &session_id,
                                            &call,
                                            spec,
                                            verdict.as_ref(),
                                        )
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
                                            let started = Instant::now();
                                            let approved = request_approval(
                                                &app,
                                                &state,
                                                &session_id,
                                                &assistant_id,
                                                &call,
                                                spec,
                                                warning,
                                            )
                                            .await;
                                            approval_ms = approval_ms.saturating_add(
                                                started.elapsed().as_millis() as u64,
                                            );
                                            approved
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
                context_tokens_est = context_tokens_est.saturating_add(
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
                        Arc::make_mut(&mut conversation),
                    )
                    .await,
                );
            }
            let discovered = match discovery_task {
                Some(task) => task.await.unwrap_or_default(),
                None => Vec::new(),
            };
            tools_ms = tools_ms.saturating_add(tools_started.elapsed().as_millis() as u64);
            let saved_tokens = compact_observations(
                Arc::make_mut(&mut conversation).as_mut_slice(),
                COMPACTION_KEEP_TOOL_RESULTS,
            );
            context_tokens_est = context_tokens_est.saturating_sub(saved_tokens);

            if !discovered.is_empty() {
                let added = discovered.len();
                let previous_definition_count = tool_definitions.len();
                for name in discovered {
                    selected_names.insert(name);
                }
                tool_definitions = Arc::new(
                    registry
                        .iter()
                        .filter(|spec| selected_names.contains(&spec.definition.name))
                        .map(|spec| spec.definition.clone())
                        .collect(),
                );
                prepared_tools = PreparedToolPayload::default();
                context_tokens_est = context_tokens_est
                    .saturating_sub(previous_definition_count * 160)
                    .saturating_add(tool_definitions.len() * 160);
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

        let protocol = provider.protocol();
        let cacheable_input = if matches!(protocol, glm_llm::provider::Protocol::Anthropic) {
            total_usage
                .prompt_tokens
                .saturating_add(total_usage.cached_tokens)
                .saturating_add(total_usage.cache_creation_tokens)
        } else {
            total_usage.prompt_tokens.max(total_usage.cached_tokens)
        };
        let cache_rate = if cacheable_input > 0 {
            total_usage.cached_tokens as f64 / cacheable_input as f64
        } else {
            0.0
        };
        let perf = serde_json::json!({
            "at": glm_memory::now_ms(),
            "protocol": format!("{protocol:?}").to_lowercase(),
            "cacheRate": cache_rate,
            "sessionId": session_id.clone(),
            "providerId": provider_id.clone(),
            "model": model.clone(),
            "totalMs": spawn_started.elapsed().as_millis() as u64,
            "prepMs": prep_ms,
            "keyringMs": keyring_ms,
            "approvalMs": approval_ms,
            "firstTokenMs": first_token_ms,
            "llmMs": llm_ms,
            "toolsMs": tools_ms,
            "llmCalls": llm_calls,
            "contextTokens": max_context_tokens,
            "promptTokens": total_usage.prompt_tokens,
            "evalTokens": total_usage.eval_tokens,
            "cachedTokens": total_usage.cached_tokens,
            "cacheCreationTokens": total_usage.cache_creation_tokens,
            "iterations": budget_used,
        });
        let perf_text = perf.to_string();
        eprintln!("GLM_PERF {perf_text}");
        {
            let perf_db = db.clone();
            let perf_for_blocking = perf.clone();
            let _ = tokio::task::spawn_blocking(move || {
                crate::commands_perf::record_turn(&perf_db, perf_for_blocking)
            })
            .await;
        }
        persist_async(
            db.clone(),
            assistant_id.clone(),
            content.clone(),
            reasoning.clone(),
            Some(total_usage),
        )
        .await;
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

/// Seuil de déclenchement du résumé d'arrière-plan : 75 % de la fenêtre
/// d'historique. En dessous, aucun appel de résumé n'est planifié.
const SUMMARY_TRIGGER_PERCENT: usize = 75;
/// Résumé court et sans raisonnement pour limiter son coût.
const SUMMARY_MAX_TOKENS: u32 = 320;

/// Estimation du nombre de tokens d'une conversation (même heuristique que le
/// budget de contexte et la télémétrie).
fn conversation_tokens(conversation: &[Message]) -> usize {
    conversation
        .iter()
        .map(|message| estimate_tokens(&message.content))
        .sum()
}

/// Compaction déterministe et synchrone : tronque d'abord les anciens résultats
/// d'outils, puis retire les échanges les plus anciens par blocs complets
/// (frontière sur un message utilisateur) jusqu'à repasser sous le budget.
/// Aucun appel réseau n'est effectué : le premier token n'attend jamais un
/// résumé LLM. Retourne `true` si la conversation a été modifiée.
fn compact_history_deterministically(conversation: &mut Vec<Message>, max_tokens: usize) -> bool {
    const OLD_TOOL_RESULT_CHARS: usize = 400;
    const KEEP_RECENT_TOOL_RESULTS: usize = 4;
    let budget = max_tokens.max(64);
    if conversation_tokens(conversation) <= budget {
        return false;
    }
    let mut changed = false;
    let tool_indices: Vec<usize> = conversation
        .iter()
        .enumerate()
        .filter(|(_, message)| message.role == Role::Tool)
        .map(|(index, _)| index)
        .collect();
    if tool_indices.len() > KEEP_RECENT_TOOL_RESULTS {
        for index in tool_indices
            .iter()
            .take(tool_indices.len() - KEEP_RECENT_TOOL_RESULTS)
        {
            let length = conversation[*index].content.chars().count();
            if length > OLD_TOOL_RESULT_CHARS {
                let kept: String = conversation[*index]
                    .content
                    .chars()
                    .take(OLD_TOOL_RESULT_CHARS)
                    .collect();
                conversation[*index].content =
                    format!("{kept}\n[… observation ancienne compactée · {length} caractères ]");
                changed = true;
            }
        }
    }
    let mut removed = 0usize;
    // Réserve la place du marqueur de compaction inséré en fin de boucle.
    let target = if conversation_tokens(conversation) > budget {
        budget.saturating_sub(64)
    } else {
        budget
    };
    loop {
        if conversation_tokens(conversation) <= target {
            break;
        }
        let leading_system = conversation
            .iter()
            .take_while(|message| message.role == Role::System)
            .count();
        if conversation.len().saturating_sub(leading_system) <= 6 {
            break;
        }
        let cut = (leading_system..conversation.len()).find(|&index| {
            conversation[index].role == Role::User && conversation.len() - index > 4
        });
        let Some(cut) = cut else {
            break;
        };
        if cut == leading_system {
            let next_cut = (leading_system + 1..conversation.len()).find(|&index| {
                conversation[index].role == Role::User && conversation.len() - index > 4
            });
            let Some(next_cut) = next_cut else {
                break;
            };
            removed += next_cut - leading_system;
            conversation.drain(leading_system..next_cut);
        } else {
            removed += cut - leading_system;
            conversation.drain(leading_system..cut);
        }
        changed = true;
    }
    if removed > 0 {
        let insert_at = conversation
            .iter()
            .take_while(|message| message.role == Role::System)
            .count();
        conversation.insert(
            insert_at,
            Message::system(format!(
                "Contexte ancien compacté automatiquement : {removed} message(s) retiré(s) pour tenir dans la fenêtre de contexte."
            )),
        );
    }
    changed
}

/// Nombre de messages non-système anciens à résumer, si le seuil réel (75 %
/// du budget) est atteint. Ne clone rien.
fn summary_old_count(conversation: &[Message], total_tokens: usize, max_tokens: usize) -> usize {
    let threshold = max_tokens.saturating_mul(SUMMARY_TRIGGER_PERCENT) / 100;
    if total_tokens <= threshold {
        return 0;
    }
    let non_system_len = conversation
        .iter()
        .filter(|message| message.role != Role::System)
        .count();
    if non_system_len <= 4 {
        return 0;
    }
    let keep = (non_system_len / 3).max(4).min(non_system_len - 1);
    non_system_len - keep
}

/// Messages anciens à résumer en arrière-plan lorsque la conversation dépasse
/// le seuil réel (75 % du budget). Retourne vide sinon.
fn older_messages_to_summarize(
    conversation: &[Message],
    total_tokens: usize,
    max_tokens: usize,
) -> Vec<Message> {
    let split = summary_old_count(conversation, total_tokens, max_tokens);
    if split == 0 {
        return Vec::new();
    }
    conversation
        .iter()
        .filter(|message| message.role != Role::System)
        .take(split)
        .cloned()
        .collect()
}

fn hash_summary_messages<'a>(messages: impl Iterator<Item = &'a Message>) -> u64 {
    let mut hasher = DefaultHasher::new();
    for message in messages {
        let role = match message.role {
            Role::System => "system",
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::Tool => "tool",
        };
        role.hash(&mut hasher);
        message.content.hash(&mut hasher);
    }
    hasher.finish()
}

/// Empreinte des échanges anciens : le résumé n'est recalculé que lorsqu'ils
/// changent réellement.
fn history_summary_fingerprint(messages: &[Message]) -> u64 {
    hash_summary_messages(messages.iter())
}

/// Empreinte calculée sans cloner les messages anciens, pour consulter le
/// cache avant d'allouer l'instantané de résumé.
fn older_summary_fingerprint(
    conversation: &[Message],
    total_tokens: usize,
    max_tokens: usize,
) -> Option<String> {
    let split = summary_old_count(conversation, total_tokens, max_tokens);
    if split == 0 {
        return None;
    }
    let hash = hash_summary_messages(
        conversation
            .iter()
            .filter(|message| message.role != Role::System)
            .take(split),
    );
    Some(format!("{hash:016x}"))
}

fn summary_fingerprint_key(session_id: &str) -> String {
    format!("session.summaryFingerprint.{session_id}")
}

fn spawn_background_summary(
    db: Arc<Db>,
    provider: Arc<dyn Provider>,
    model: String,
    session_id: String,
    oldest: Vec<Message>,
) {
    tauri::async_runtime::spawn(async move {
        let _ = summarize_old_history(&db, &provider, &model, &session_id, &oldest).await;
    });
}

/// Résume les échanges anciens en arrière-plan puis persiste le résumé pour
/// les tours suivants (jamais injecté dans la conversation en cours). Le
/// résultat est mis en cache par empreinte des messages anciens : un appel
/// répété sans nouveaux échanges ne relance pas le modèle.
async fn summarize_old_history(
    db: &Db,
    provider: &Arc<dyn Provider>,
    model: &str,
    session_id: &str,
    oldest: &[Message],
) -> bool {
    if oldest.is_empty() {
        return false;
    }
    let fingerprint = format!("{:016x}", history_summary_fingerprint(oldest));
    let key = summary_fingerprint_key(session_id);
    if db
        .get_setting(&key)
        .ok()
        .flatten()
        .as_deref()
        .is_some_and(|cached| cached == fingerprint)
    {
        return false;
    }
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
            message.content.chars().take(2_000).collect::<String>()
        ));
    }
    let messages = Arc::new(vec![
        Message::system("Tu résumes des conversations de manière fidèle et compacte."),
        Message::user(prompt),
    ]);
    let sampling = SamplingOptions {
        max_tokens: Some(SUMMARY_MAX_TOKENS),
        think: Some(false),
        ..SamplingOptions::default()
    };
    let Ok(mut receiver) = crate::resilience::retry_llm_chat_shared(
        provider.as_ref(),
        model,
        messages,
        Arc::new(Vec::new()),
        sampling,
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
    let _ = db.set_setting(&key, &fingerprint);
    eprintln!(
        "GLM_SUMMARY session={session_id} chars={}",
        summary.chars().count()
    );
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
    if !tools::parallel_safe_spec(spec) || crate::approvals::is_blacklisted(state, spec) {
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
#[cfg(test)]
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

/// Découpe un lot en suites contiguës de lectures sûres. Chaque suite peut
/// être exécutée en parallèle sans dépasser une écriture ou une approbation ;
/// les segments sont rendus dans l'ordre du lot.
fn parallel_safe_segments(
    state: &AppState,
    registry: &[tools::ToolSpec],
    calls: &[ToolCall],
) -> Vec<(usize, usize)> {
    let mut segments = Vec::new();
    let mut index = 0usize;
    while index < calls.len() {
        if is_parallel_safe_call(state, registry, &calls[index]) {
            let start = index;
            while index < calls.len() && is_parallel_safe_call(state, registry, &calls[index]) {
                index += 1;
            }
            segments.push((start, index - start));
        } else {
            index += 1;
        }
    }
    segments
}

/// Portée automatique effective pour un outil : d'abord les approbations
/// existantes (session, persistante, confiance), puis l'approbation
/// « modifications du dossier pour cette session ». Jamais pour une action
/// destructive ou escaladée.
fn auto_approval_scope(
    state: &AppState,
    session_id: &str,
    call: &ToolCall,
    spec: &tools::ToolSpec,
    verdict: Option<&glm_tools::security::SecurityVerdict>,
) -> Option<&'static str> {
    if verdict.is_some_and(|value| value.escalated)
        || verdict.is_some_and(|value| {
            matches!(
                value.class,
                SecurityClass::Destructive | SecurityClass::Blocked | SecurityClass::Privileged
            )
        })
    {
        return None;
    }
    crate::approvals::auto_scope(state, spec)
        .or_else(|| crate::approvals::workspace_scope(state, session_id, call, spec, verdict))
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
async fn record_tool_call<R: Runtime>(
    app: &AppHandle<R>,
    db: &Arc<Db>,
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
) -> usize {
    let arguments = serde_json::to_string(&call.arguments).unwrap_or_default();
    let db_write = db.clone();
    let assistant_id_owned = assistant_id.to_string();
    let name = call.name.clone();
    let result_owned = result.to_string();
    let status_owned = status.to_string();
    let security_owned = security.map(str::to_string);
    let error_class_owned = error_class.map(str::to_string);
    let injection_excerpt_owned = injection_excerpt.map(str::to_string);
    let record = tokio::task::spawn_blocking(move || {
        db_write.add_tool_call(
            &assistant_id_owned,
            &name,
            &arguments,
            &result_owned,
            &status_owned,
            duration,
            auto_approved,
            security_owned.as_deref(),
            error_class_owned.as_deref(),
            injection_severity,
            injection_excerpt_owned.as_deref(),
        )
    })
    .await
    .ok()
    .and_then(|result| result.ok());
    if let Some(record) = record {
        let _ = app.emit(EVENT_TOOL, record);
    }
    let added = estimate_tokens(result);
    conversation.push(Message::tool_result(call, result.to_string()));
    added
}

/// Injecte les rapports finaux de sous-agents comme observation outillée
/// (paire appel d'outil synthétique + résultat, comme wait_subagent).
fn inject_subagent_reports(
    conversation: &mut Vec<Message>,
    reports: Vec<crate::state::SubagentReport>,
) -> usize {
    let mut added_tokens = 0usize;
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
        let wrapped = glm_tools::injection::wrap_untrusted(
            &format!("rapport du sous-agent {} — {}", report.id, report.task),
            &raw,
        );
        added_tokens = added_tokens.saturating_add(estimate_tokens(&wrapped));
        conversation.push(Message::tool_result(&call, wrapped));
    }
    added_tokens
}

fn tool_failure(name: &str, error: &str) -> String {
    format!(
        "L'outil {name} a échoué. Erreur : {error}\n\
         Utilise un plan B (autre outil ou autre approche) et ne répète pas la même commande à l'identique."
    )
}

/// Tronque les anciennes observations pour préserver la fenêtre de contexte.
fn compact_observations(conversation: &mut [Message], keep_recent: usize) -> usize {
    let indices: Vec<usize> = conversation
        .iter()
        .enumerate()
        .filter(|(_, message)| message.role == Role::Tool)
        .map(|(index, _)| index)
        .collect();
    if indices.len() <= keep_recent {
        return 0;
    }
    let mut saved_tokens = 0usize;
    let cutoff = indices.len() - keep_recent;
    for index in indices.into_iter().take(cutoff) {
        let length = conversation[index].content.chars().count();
        if length > COMPACTION_CHARS {
            let before = estimate_tokens(&conversation[index].content);
            let kept: String = conversation[index]
                .content
                .chars()
                .take(COMPACTION_CHARS)
                .collect();
            conversation[index].content =
                format!("{kept}\n[… observation ancienne compressée · {length} caractères ]");
            let after = estimate_tokens(&conversation[index].content);
            saved_tokens = saved_tokens.saturating_add(before.saturating_sub(after));
        }
    }
    saved_tokens
}

#[allow(clippy::too_many_arguments)]
async fn build_checkpoint<R: Runtime>(
    app: &AppHandle<R>,
    session_id: &str,
    assistant_id: &str,
    provider: &Arc<dyn Provider>,
    model: &str,
    conversation: &Arc<Vec<Message>>,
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
    let mut checkpoint_conversation = (**conversation).clone();
    checkpoint_conversation.push(Message::user(prompt));
    let mut summary = String::new();
    if let Ok(mut receiver) = provider
        .chat_shared(
            model,
            Arc::new(checkpoint_conversation),
            Arc::new(Vec::new()),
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
                    total_usage.cached_tokens = total_usage
                        .cached_tokens
                        .saturating_add(usage.cached_tokens);
                    total_usage.cache_creation_tokens = total_usage
                        .cache_creation_tokens
                        .saturating_add(usage.cache_creation_tokens);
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
    let verdict = tools::classify(state, spec, &call.arguments);
    let workspace_root =
        crate::approvals::workspace_write_root(state, call, spec, verdict.as_ref());
    let connection_write = crate::approvals::is_connection_write(state, &call.name);
    let auto_approvable = !crate::approvals::is_blacklisted(state, spec) && !connection_write;
    let (sender, receiver) = oneshot::channel();
    {
        let Ok(mut approvals) = state.approvals.lock() else {
            return false;
        };
        approvals.insert(
            call.id.clone(),
            crate::state::PendingApproval {
                tool_name: call.name.clone(),
                tool_names: vec![call.name.clone()],
                sender,
                session_id: session_id.to_string(),
                workspace_root: workspace_root.clone(),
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
            auto_approvable,
            always_allow_enabled: crate::approvals::always_allow_enabled(state)
                && !connection_write,
            security: security.as_ref().map(|(class, _)| class.clone()),
            security_reason: security.map(|(_, reason)| reason),
            calls: vec![ApprovalCallPayload {
                call_id: call.id.clone(),
                name: call.name.clone(),
                arguments: call.arguments.clone(),
                security: None,
                security_reason: None,
            }],
            workspace_approvable: workspace_root.is_some(),
            workspace_root,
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

/// Demande groupée : une seule confirmation pour tous les appels explicites
/// d'un même lot d'outils. Le bouton « modifications du dossier » n'est
/// proposé que si tous les appels sont des écritures sûres dans le même
/// dossier de travail ; les autres portées restent filtrées outil par outil.
pub(crate) async fn request_group_approval<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    session_id: &str,
    message_id: &str,
    items: &[GroupApprovalEntry<'_>],
) -> bool {
    if items.is_empty() {
        return true;
    }
    if crate::benchmark_support::auto_approve(&state.db) {
        crate::benchmark_support::record_approval();
        return true;
    }
    let group_id = format!("group-{}", uuid::Uuid::new_v4());
    let mut tool_names: Vec<String> = Vec::new();
    let mut calls_payload: Vec<ApprovalCallPayload> = Vec::new();
    let mut all_auto_approvable = true;
    let mut all_always_allow = true;
    let mut all_workspace = true;
    let mut workspace_roots: Vec<String> = Vec::new();
    let first_security = items
        .first()
        .and_then(|(_, _, warning)| warning.as_ref().map(|(class, _)| class.clone()));
    let first_reason = items
        .first()
        .and_then(|(_, _, warning)| warning.as_ref().map(|(_, reason)| reason.clone()));
    for (call, spec, warning) in items {
        if !tool_names.contains(&call.name) {
            tool_names.push(call.name.clone());
        }
        let connection_write = crate::approvals::is_connection_write(state, &call.name);
        let auto_approvable = !crate::approvals::is_blacklisted(state, spec) && !connection_write;
        all_auto_approvable &= auto_approvable;
        all_always_allow &= !connection_write;
        let verdict = tools::classify(state, spec, &call.arguments);
        match crate::approvals::workspace_write_root(state, call, spec, verdict.as_ref()) {
            Some(root) => {
                if !workspace_roots.contains(&root) {
                    workspace_roots.push(root);
                }
            }
            None => all_workspace = false,
        }
        calls_payload.push(ApprovalCallPayload {
            call_id: call.id.clone(),
            name: call.name.clone(),
            arguments: call.arguments.clone(),
            security: warning.as_ref().map(|(class, _)| class.clone()),
            security_reason: warning.as_ref().map(|(_, reason)| reason.clone()),
        });
    }
    let workspace_root = if all_workspace && workspace_roots.len() == 1 {
        workspace_roots.into_iter().next()
    } else {
        None
    };
    let (sender, receiver) = oneshot::channel();
    {
        let Ok(mut approvals) = state.approvals.lock() else {
            return false;
        };
        approvals.insert(
            group_id.clone(),
            crate::state::PendingApproval {
                tool_name: tool_names.first().cloned().unwrap_or_default(),
                tool_names,
                sender,
                session_id: session_id.to_string(),
                workspace_root: workspace_root.clone(),
            },
        );
    }
    let _ = app.emit(
        EVENT_APPROVAL,
        ApprovalPayload {
            session_id: session_id.to_string(),
            message_id: message_id.to_string(),
            call_id: group_id.clone(),
            name: format!("{} outils", items.len()),
            arguments: Value::Array(
                items
                    .iter()
                    .map(|(call, _, _)| call.arguments.clone())
                    .collect(),
            ),
            requires_approval: true,
            auto_approvable: all_auto_approvable,
            always_allow_enabled: all_always_allow && crate::approvals::always_allow_enabled(state),
            security: first_security,
            security_reason: first_reason,
            calls: calls_payload,
            workspace_approvable: workspace_root.is_some(),
            workspace_root,
        },
    );
    match tokio::time::timeout(APPROVAL_TIMEOUT, receiver).await {
        Ok(Ok(approved)) => approved,
        _ => {
            if let Ok(mut approvals) = state.approvals.lock() {
                approvals.remove(&group_id);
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

async fn persist_async(
    db: Arc<Db>,
    message_id: String,
    content: String,
    reasoning: String,
    usage: Option<Usage>,
) {
    let _ = tokio::task::spawn_blocking(move || {
        persist(&db, &message_id, &content, &reasoning, usage);
    })
    .await;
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

    static SUMMARY_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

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
            SUMMARY_CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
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

    fn long_conversation() -> Vec<Message> {
        let mut conversation = vec![Message::system("persona stable")];
        for index in 0..12 {
            conversation.push(Message::user(format!(
                "message ancien {index} avec beaucoup de contenu pour dépasser le seuil"
            )));
            conversation.push(Message::assistant(format!("réponse ancienne {index}")));
        }
        conversation.push(Message::user("dernière question"));
        conversation
    }

    #[test]
    fn deterministic_compaction_runs_without_llm_and_preserves_recent_turn() {
        let mut conversation = long_conversation();
        let before = conversation.clone();
        assert!(!compact_history_deterministically(
            &mut conversation,
            100_000
        ));
        assert_eq!(before, conversation);

        assert!(compact_history_deterministically(&mut conversation, 120));
        assert_eq!(conversation[0].content, "persona stable");
        assert!(conversation
            .iter()
            .any(|message| message.content.contains("compacté automatiquement")));
        assert_eq!(
            conversation.last().expect("dernier").content,
            "dernière question"
        );
        assert!(conversation.len() < before.len());
        assert!(
            conversation_tokens(&conversation) <= 120,
            "tokens={} messages={}",
            conversation_tokens(&conversation),
            conversation.len()
        );
    }

    #[tokio::test]
    async fn background_summary_is_cached_and_only_runs_above_real_threshold() {
        SUMMARY_CALLS.store(0, std::sync::atomic::Ordering::SeqCst);
        let db = Db::open_in_memory().expect("db");
        let conversation = long_conversation();
        let total = conversation_tokens(&conversation);
        // Sous le seuil de 75 % : rien à résumer.
        assert!(older_messages_to_summarize(&conversation, total, total * 2).is_empty());
        let oldest = older_messages_to_summarize(&conversation, total, total);
        assert!(!oldest.is_empty());

        let provider: Arc<dyn Provider> = Arc::new(SummaryProvider);
        assert!(
            summarize_old_history(&db, &provider, "fake-model", "session-summary", &oldest).await
        );
        assert_eq!(
            db.get_session_summary("session-summary")
                .expect("summary")
                .as_deref(),
            Some("RÉSUMÉ-GLISSANT-TEST")
        );
        // Même empreinte : le résumé en cache n'est pas recalculé.
        assert!(
            !summarize_old_history(&db, &provider, "fake-model", "session-summary", &oldest).await
        );
        assert_eq!(SUMMARY_CALLS.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(db
            .get_setting(&summary_fingerprint_key("session-summary"))
            .expect("setting")
            .is_some());
    }

    #[test]
    fn summary_fingerprint_is_computed_before_cloning_old_messages() {
        let conversation = long_conversation();
        let total = conversation_tokens(&conversation);
        let oldest = older_messages_to_summarize(&conversation, total, total);
        let expected = format!("{:016x}", history_summary_fingerprint(&oldest));
        assert_eq!(
            older_summary_fingerprint(&conversation, total, total).as_deref(),
            Some(expected.as_str())
        );
        // Sous le seuil réel : aucun clone, aucune empreinte.
        assert!(older_summary_fingerprint(&conversation, total, total * 2).is_none());
        assert!(older_messages_to_summarize(&conversation, total, total * 2).is_empty());
    }

    #[test]
    fn parallel_safe_segments_continue_after_a_write() {
        let state = AppState::new(Db::open_in_memory().expect("db"));
        let registry = crate::tools::cached_definitions(&state);
        let call = |name: &str, arguments: Value| ToolCall {
            id: format!("{name}-{}", uuid::Uuid::new_v4()),
            name: name.into(),
            arguments,
        };
        let mixed = vec![
            call("read_file", serde_json::json!({ "path": "a.txt" })),
            call("list_directory", serde_json::json!({ "path": "." })),
            call(
                "write_file",
                serde_json::json!({ "path": "a.txt", "content": "x" }),
            ),
            call("read_file", serde_json::json!({ "path": "b.txt" })),
            call("grep_search", serde_json::json!({ "pattern": "x" })),
        ];
        let segments = parallel_safe_segments(&state, &registry, &mixed);
        assert_eq!(segments, vec![(0, 2), (3, 2)]);
        assert_eq!(parallel_safe_prefix_len(&state, &registry, &mixed), 2);
        // Un segment isolé n'est pas lancé en tâche parallèle.
        let single = vec![
            call(
                "write_file",
                serde_json::json!({ "path": "a.txt", "content": "x" }),
            ),
            call("read_file", serde_json::json!({ "path": "a.txt" })),
        ];
        assert_eq!(
            parallel_safe_segments(&state, &registry, &single),
            vec![(1, 1)]
        );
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
