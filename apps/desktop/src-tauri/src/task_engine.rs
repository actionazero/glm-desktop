//! Task Engine unifié : moteur unique des tâches autonomes (sous-agents de
//! code, missions) et des consultations de rôles (Dots).
//!
//! Les rôles ne sont plus des agents complets : `consult_role` exécute un seul
//! appel au modèle actif, sans outils, avec un délai maximal court. Les tâches
//! de code utilisent le même moteur avec un budget d'itérations, une échéance
//! stricte, l'annulation propagée et l'exécution parallèle des lectures sûres.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glm_llm::provider::{ChatStream, PreparedToolPayload, Provider};
use glm_llm::{ChatEvent, Message, SamplingOptions, ToolCall, ToolDefinition};
use glm_memory::{Bot, Db, MemoryItem};
use tokio_util::sync::CancellationToken;

use crate::resilience::{retry_llm_chat_prepared, RetryFailure, TokioClock, MAX_ATTEMPTS};
use crate::state::AppState;

/// Budget d'itérations par défaut d'une tâche de code (réglable par rôle).
pub const DEFAULT_TASK_ITERATIONS: usize = 10;
/// Échéance par défaut d'une tâche de code (secondes).
pub const DEFAULT_TASK_TIMEOUT_SECS: u64 = 120;
/// Échéance fixe d'une consultation de rôle : un seul appel, sans outils.
pub const CONSULT_TIMEOUT_SECS: u64 = 30;

/// Lit le délai maximal des tâches de fond (`tasks.timeoutSecs`, 15–600 s).
pub fn task_timeout_secs(db: &Db) -> u64 {
    db.get_setting("tasks.timeoutSecs")
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .unwrap_or(DEFAULT_TASK_TIMEOUT_SECS)
        .clamp(15, 600)
}

/// Moteur d'exécution borné : un seul provider/modèle, une échéance et une
/// annulation partagées par tous les appels de la tâche.
pub struct TaskEngine {
    provider: Arc<dyn Provider>,
    model: String,
    sampling: SamplingOptions,
    cancel: CancellationToken,
    deadline: Instant,
    max_iterations: usize,
    iterations_used: usize,
}

impl TaskEngine {
    pub fn new(
        provider: Arc<dyn Provider>,
        model: impl Into<String>,
        sampling: SamplingOptions,
        cancel: CancellationToken,
        max_iterations: usize,
        timeout: Duration,
    ) -> Self {
        Self {
            provider,
            model: model.into(),
            sampling,
            cancel,
            deadline: Instant::now() + timeout,
            max_iterations: max_iterations.max(1),
            iterations_used: 0,
        }
    }

    pub fn expired(&self) -> bool {
        Instant::now() >= self.deadline
    }

    pub fn iterations_used(&self) -> usize {
        self.iterations_used
    }

    /// Réserve la prochaine itération ; `false` si le budget est atteint.
    pub fn begin_iteration(&mut self) -> bool {
        if self.iterations_used >= self.max_iterations || self.expired() {
            return false;
        }
        self.iterations_used += 1;
        true
    }

    /// Appel LLM borné par l'échéance restante et le jeton d'annulation.
    /// L'historique et les définitions d'outils sont partagés par `Arc` :
    /// aucune copie complète n'est faite par tour ni par tentative.
    pub async fn chat(
        &self,
        conversation: &Arc<Vec<Message>>,
        tools: Arc<Vec<ToolDefinition>>,
        prepared: Option<&PreparedToolPayload>,
    ) -> Result<ChatStream, RetryFailure> {
        if self.cancel.is_cancelled() {
            return Err(RetryFailure {
                last_error: "génération annulée".into(),
                class: crate::resilience::ErrorClass::Client,
                attempts: 1,
            });
        }
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(RetryFailure {
                last_error: "Délai maximal de tâche dépassé.".into(),
                class: crate::resilience::ErrorClass::Timeout,
                attempts: 1,
            });
        }
        match tokio::time::timeout(
            remaining,
            retry_llm_chat_prepared(
                self.provider.as_ref(),
                &self.model,
                conversation.clone(),
                tools,
                prepared,
                self.sampling.clone(),
                self.cancel.clone(),
                &TokioClock,
            ),
        )
        .await
        {
            Ok(result) => result,
            Err(_) => Err(RetryFailure {
                last_error: "Délai maximal de tâche dépassé.".into(),
                class: crate::resilience::ErrorClass::Timeout,
                attempts: 1,
            }),
        }
    }
}

/// Contexte compact de la conversation courante pour une consultation de rôle.
pub fn shared_session_context(db: &Db, session_id: &str, max_chars: usize) -> Option<String> {
    let session_id = session_id.trim();
    if session_id.is_empty() {
        return None;
    }
    let messages = db.list_messages(session_id).ok()?;
    let mut lines: Vec<String> = Vec::new();
    for message in messages.iter().rev() {
        if message.role != "user" && message.role != "assistant" {
            continue;
        }
        let content = message.content.trim();
        if content.is_empty() {
            continue;
        }
        let label = if message.role == "user" {
            "Utilisateur"
        } else {
            "Assistant"
        };
        let snippet: String = content.chars().take(1_200).collect();
        lines.push(format!("{label}: {snippet}"));
        if lines.len() >= 4 {
            break;
        }
    }
    lines.reverse();
    let joined = lines.join("\n\n");
    if joined.trim().is_empty() {
        return None;
    }
    let truncated: String = joined.chars().rev().take(max_chars).collect::<String>();
    Some(truncated.chars().rev().collect())
}

pub struct ConsultRequest<'a> {
    pub bot: &'a Bot,
    pub memories: &'a [MemoryItem],
    pub task: &'a str,
    pub context: Option<&'a str>,
    pub sampling: SamplingOptions,
}

pub struct ConsultResult {
    pub text: String,
}

/// Consultation d'un rôle (Dot) : un seul appel au modèle actif, sans outils,
/// sans boucle et sans rapport intermédiaire.
pub async fn consult_role(
    provider: Arc<dyn Provider>,
    model: &str,
    request: ConsultRequest<'_>,
) -> Result<ConsultResult, String> {
    let task = request.task.trim();
    if task.is_empty() {
        return Err("Question de consultation vide.".into());
    }
    let name = request.bot.name.trim();
    let persona = request.bot.persona.trim();
    let mut system = format!(
        "Tu es le rôle expert « {name} » de GLM Desktop, consulté ponctuellement par l'agent \
principal. Réponds directement à la question, de façon concise, concrète et exploitable. \
Tu n'as pas d'outils et tu ne dois ni déléguer ni lancer de tâche : donne seulement ton \
expertise, les points clés, les risques et une recommandation actionnable si utile."
    );
    if !persona.is_empty() {
        system.push_str("\n\n");
        system.push_str(persona);
    }
    if request.bot.memory_enabled && !request.memories.is_empty() {
        system.push_str("\n\nMémoires pertinentes de ce rôle :\n");
        for memory in request.memories.iter().take(5) {
            system.push_str("- ");
            system.push_str(memory.content.trim());
            system.push('\n');
        }
    }
    let user = match request.context.filter(|value| !value.trim().is_empty()) {
        Some(context) => format!(
            "Contexte récent de la conversation (résumé) :\n{}\n\nConsultation adressée au rôle « {name} » :\n{task}",
            context.trim()
        ),
        None => task.to_string(),
    };
    let cancel = CancellationToken::new();
    let engine = TaskEngine::new(
        provider,
        model,
        request.sampling,
        cancel.clone(),
        1,
        Duration::from_secs(CONSULT_TIMEOUT_SECS),
    );
    let messages = Arc::new(vec![Message::system(system), Message::user(user)]);
    let mut receiver = engine
        .chat(&messages, Arc::new(Vec::new()), None)
        .await
        .map_err(|failure| format!("Consultation échouée : {}", failure.last_error))?;
    let mut text = String::new();
    while let Some(event) = receiver.recv().await {
        match event {
            ChatEvent::Token { delta } => text.push_str(&delta),
            ChatEvent::Thinking { .. } => {}
            ChatEvent::Done { .. } => break,
            ChatEvent::Error { message } => {
                return Err(format!("Consultation échouée : {message}"));
            }
            ChatEvent::ToolCall { .. } => {}
        }
    }
    if cancel.is_cancelled() {
        return Err("Consultation annulée.".into());
    }
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("Le rôle n'a renvoyé aucune réponse.".into());
    }
    Ok(ConsultResult { text })
}

/// Résultat d'un outil exécuté dans un lot parallèle de lectures sûres.
#[derive(Debug, Clone, Default)]
pub struct ParallelCallOutcome {
    pub text: Option<String>,
    pub error: Option<String>,
    pub injection_severity: Option<u8>,
    pub injection_excerpt: Option<String>,
}

/// Vrai si un appel individuel est une lecture sûre, autorisée, sans
/// approbation ni liste noire.
fn is_parallel_safe_call(
    state: &AppState,
    definitions: &[crate::tools::ToolSpec],
    allowed_tools: Option<&[String]>,
    call: &ToolCall,
) -> bool {
    let allowed = allowed_tools
        .map(|list| crate::tools::tool_allowed_for_profile(list, &call.name))
        .unwrap_or(true);
    if !allowed {
        return false;
    }
    let Some(spec) = definitions
        .iter()
        .find(|spec| spec.definition.name == call.name)
    else {
        return false;
    };
    if !crate::tools::parallel_safe_spec(spec) || crate::approvals::is_blacklisted(state, spec) {
        return false;
    }
    let verdict = crate::tools::classify(state, spec, &call.arguments);
    let safe_class = matches!(
        verdict.as_ref().map(|value| value.class),
        None | Some(glm_tools::security::SecurityClass::Safe)
    );
    safe_class && !crate::tools::approval_required(state, spec, &call.arguments, verdict.as_ref())
}

/// Découpe un lot en suites contiguës de lectures sûres (segments). Chaque
/// suite peut être exécutée en parallèle sans dépasser une écriture ni une
/// approbation ; les segments sont rendus dans l'ordre du lot.
pub fn parallel_safe_segments(
    state: &AppState,
    definitions: &[crate::tools::ToolSpec],
    allowed_tools: Option<&[String]>,
    calls: &[ToolCall],
) -> Vec<(usize, usize)> {
    let mut segments = Vec::new();
    let mut index = 0usize;
    while index < calls.len() {
        if is_parallel_safe_call(state, definitions, allowed_tools, &calls[index]) {
            let start = index;
            while index < calls.len()
                && is_parallel_safe_call(state, definitions, allowed_tools, &calls[index])
            {
                index += 1;
            }
            segments.push((start, index - start));
        } else {
            index += 1;
        }
    }
    segments
}

/// Longueur du préfixe contigu de lectures sûres au début d'un lot.
#[cfg(test)]
pub fn parallel_safe_prefix_len(
    state: &AppState,
    definitions: &[crate::tools::ToolSpec],
    allowed_tools: Option<&[String]>,
    calls: &[ToolCall],
) -> usize {
    calls
        .iter()
        .take_while(|call| is_parallel_safe_call(state, definitions, allowed_tools, call))
        .count()
}

/// Vrai si tous les appels du tour sont des lectures sûres, autorisées par le
/// rôle, sans approbation ni liste noire : elles peuvent partir en parallèle.
#[cfg(test)]
pub fn can_parallelize_tool_calls(
    state: &AppState,
    definitions: &[crate::tools::ToolSpec],
    allowed_tools: Option<&[String]>,
    calls: &[ToolCall],
) -> bool {
    calls.len() > 1
        && parallel_safe_prefix_len(state, definitions, allowed_tools, calls) == calls.len()
}

/// Exécute en parallèle un lot de lectures sûres et renvoie les résultats par
/// identifiant d'appel (l'ordre de journalisation reste celui du modèle).
pub async fn execute_parallel_tool_calls(
    state: &AppState,
    definitions: &[crate::tools::ToolSpec],
    calls: &[ToolCall],
) -> HashMap<String, ParallelCallOutcome> {
    let mut set = tokio::task::JoinSet::new();
    for call in calls {
        let Some(spec) = definitions
            .iter()
            .find(|spec| spec.definition.name == call.name)
            .cloned()
        else {
            continue;
        };
        let state = state.clone();
        let arguments = call.arguments.clone();
        let call_id = call.id.clone();
        set.spawn(async move {
            let outcome =
                crate::resilience::retry_tool_with_clock(MAX_ATTEMPTS, &TokioClock, |_| {
                    crate::tools::execute_detailed(&state, &spec, &arguments)
                })
                .await;
            let result = match outcome {
                Ok(execution) => ParallelCallOutcome {
                    text: Some(execution.text),
                    error: None,
                    injection_severity: execution.injection.as_ref().map(|value| value.severity),
                    injection_excerpt: execution.injection.and_then(|value| value.excerpt),
                },
                Err(failure) => ParallelCallOutcome {
                    text: None,
                    error: Some(failure.last_error),
                    injection_severity: None,
                    injection_excerpt: None,
                },
            };
            (call_id, result)
        });
    }
    let mut results = HashMap::new();
    while let Some(joined) = set.join_next().await {
        if let Ok((call_id, outcome)) = joined {
            results.insert(call_id, outcome);
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_llm::provider::{ModelInfo, Protocol, ProviderHealth};
    use glm_llm::{LlmError, Usage};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct StaticProvider {
        calls: Arc<AtomicUsize>,
        seen_tools: Arc<std::sync::Mutex<Vec<usize>>>,
    }

    #[async_trait::async_trait]
    impl Provider for StaticProvider {
        fn protocol(&self) -> Protocol {
            Protocol::OpenAiCompat
        }
        fn base_url(&self) -> String {
            "http://127.0.0.1:1/v1".into()
        }
        async fn list_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
            Ok(Vec::new())
        }
        async fn chat_with_options(
            &self,
            _model: &str,
            _messages: Vec<Message>,
            tools: Vec<ToolDefinition>,
            _options: SamplingOptions,
            _cancel: CancellationToken,
        ) -> Result<ChatStream, LlmError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.seen_tools.lock().expect("tools").push(tools.len());
            let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
            let _ = sender.send(ChatEvent::Token {
                delta: "Réponse experte courte.".into(),
            });
            let _ = sender.send(ChatEvent::Done {
                usage: Usage {
                    prompt_tokens: 12,
                    eval_tokens: 4,
                    cached_tokens: 0,
                    cache_creation_tokens: 0,
                },
                stopped: false,
            });
            Ok(receiver)
        }
        async fn test_connection(&self) -> Result<ProviderHealth, LlmError> {
            Ok(ProviderHealth {
                latency_ms: 0,
                version: None,
                models: 0,
            })
        }
    }

    #[tokio::test]
    async fn consult_role_is_a_single_tool_free_call() {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen_tools = Arc::new(std::sync::Mutex::new(Vec::new()));
        let provider = Arc::new(StaticProvider {
            calls: calls.clone(),
            seen_tools: seen_tools.clone(),
        });
        let db = Db::open_in_memory().expect("db");
        let bot = db.require_bot("sql").expect("sql");
        let result = consult_role(
            provider,
            "cloud-model",
            ConsultRequest {
                bot: &bot,
                memories: &[],
                task: "Comment accélérer cette requête ?",
                context: Some("Utilisateur: la requête prend 40 s."),
                sampling: SamplingOptions::default(),
            },
        )
        .await
        .expect("consultation");
        assert!(result.text.contains("Réponse experte"));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(seen_tools.lock().expect("tools").as_slice(), &[0]);
    }

    #[test]
    fn parallel_segments_resume_after_writes() {
        let state = AppState::new(Db::open_in_memory().expect("db"));
        let definitions = crate::tools::definitions(&state);
        let call = |name: &str, args: serde_json::Value| glm_llm::ToolCall {
            id: format!("{name}-{}", uuid::Uuid::new_v4()),
            name: name.into(),
            arguments: args,
        };
        let calls = vec![
            call("read_file", serde_json::json!({ "path": "a.txt" })),
            call("list_directory", serde_json::json!({ "path": "." })),
            call(
                "write_file",
                serde_json::json!({ "path": "a.txt", "content": "x" }),
            ),
            call("read_file", serde_json::json!({ "path": "b.txt" })),
            call("grep_search", serde_json::json!({ "pattern": "x" })),
        ];
        let segments = parallel_safe_segments(&state, &definitions, None, &calls);
        assert_eq!(segments, vec![(0, 2), (3, 2)]);
        let restricted = vec!["read_file".to_string()];
        let only_read = vec![
            call("read_file", serde_json::json!({ "path": "a.txt" })),
            call("list_directory", serde_json::json!({ "path": "." })),
        ];
        assert_eq!(
            parallel_safe_segments(&state, &definitions, Some(&restricted), &only_read),
            vec![(0, 1)]
        );
    }

    #[test]
    fn parallel_batch_is_limited_to_safe_reads() {
        let state = AppState::new(Db::open_in_memory().expect("db"));
        let definitions = crate::tools::definitions(&state);
        let call = |name: &str, args: serde_json::Value| glm_llm::ToolCall {
            id: format!("{name}-1"),
            name: name.into(),
            arguments: args,
        };
        let reads = vec![
            call("read_file", serde_json::json!({ "path": "a.txt" })),
            call("list_directory", serde_json::json!({ "path": "." })),
        ];
        assert!(can_parallelize_tool_calls(
            &state,
            &definitions,
            None,
            &reads
        ));
        let mixed = vec![
            call("read_file", serde_json::json!({ "path": "a.txt" })),
            call("list_directory", serde_json::json!({ "path": "." })),
            call(
                "write_file",
                serde_json::json!({ "path": "a.txt", "content": "x" }),
            ),
        ];
        assert_eq!(
            parallel_safe_prefix_len(&state, &definitions, None, &mixed),
            2
        );
        assert!(!can_parallelize_tool_calls(
            &state,
            &definitions,
            None,
            &mixed
        ));
        let writes = vec![
            call("read_file", serde_json::json!({ "path": "a.txt" })),
            call(
                "write_file",
                serde_json::json!({ "path": "a.txt", "content": "x" }),
            ),
        ];
        assert!(!can_parallelize_tool_calls(
            &state,
            &definitions,
            None,
            &writes
        ));
        let restricted = vec!["read_file".to_string()];
        let denied = vec![
            call("read_file", serde_json::json!({ "path": "a.txt" })),
            call("list_directory", serde_json::json!({ "path": "." })),
        ];
        assert!(!can_parallelize_tool_calls(
            &state,
            &definitions,
            Some(&restricted),
            &denied
        ));
    }

    #[test]
    fn context_is_compact_and_bounded() {
        let db = Db::open_in_memory().expect("db");
        let session = db.create_session("Test", None, "glm").expect("session");
        db.append_message(glm_memory::NewMessage {
            session_id: &session.id,
            role: "user",
            content: "Question importante",
            reasoning: None,
            model: None,
        })
        .expect("message");
        let context = shared_session_context(&db, &session.id, 2_000).expect("contexte");
        assert!(context.contains("Question importante"));
        assert!(context.chars().count() <= 2_000);
    }
}
