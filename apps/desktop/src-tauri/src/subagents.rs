//! Sous-agents isolés (orchestration multi-agents).

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glm_llm::provider::Provider;
use glm_llm::{ChatEvent, Message, ToolCall};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use crate::state::AppState;

pub const EVENT_SUBAGENT: &str = "subagent://update";
const MAX_SUBAGENTS: usize = 3;
const SUBAGENT_BUDGET: usize = 20;
const MAX_OUTPUT: usize = 60_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentLog {
    pub name: String,
    pub status: String,
    pub security: Option<String>,
    pub result: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentView {
    pub id: String,
    pub parent_session: String,
    pub task: String,
    pub worktree: String,
    pub branch: String,
    pub profile_id: Option<String>,
    pub profile_name: Option<String>,
    pub status: String,
    pub reasoning: String,
    pub output: String,
    pub logs: Vec<SubagentLog>,
    pub report: String,
    pub diff: String,
    pub files_changed: u32,
    pub insertions: u32,
    pub deletions: u32,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Default)]
pub struct SubagentManager {
    entries: Mutex<HashMap<String, SubagentView>>,
    cancels: std::sync::Mutex<HashMap<String, CancellationToken>>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis() as i64)
        .unwrap_or(0)
}

fn emit(app: &AppHandle, view: &SubagentView) {
    let _ = app.emit(EVENT_SUBAGENT, view.clone());
}

async fn update<F: FnOnce(&mut SubagentView)>(
    manager: &SubagentManager,
    app: &AppHandle,
    id: &str,
    apply: F,
) {
    let view = {
        let mut entries = manager.entries.lock().await;
        let Some(view) = entries.get_mut(id) else {
            return;
        };
        apply(view);
        view.updated_at = now_ms();
        view.clone()
    };
    emit(app, &view);
}

impl SubagentManager {
    pub async fn list(&self) -> Vec<SubagentView> {
        let entries = self.entries.lock().await;
        let mut views: Vec<SubagentView> = entries.values().cloned().collect();
        views.sort_by_key(|view| view.created_at);
        views
    }

    pub async fn get(&self, id: &str) -> Option<SubagentView> {
        self.entries.lock().await.get(id).cloned()
    }

    pub fn cancel(&self, id: &str) -> bool {
        self.cancels
            .lock()
            .ok()
            .and_then(|cancels| cancels.get(id).cloned())
            .map(|token| {
                token.cancel();
                true
            })
            .unwrap_or(false)
    }

    /// Lance un sous-agent en arrière-plan (maximum 3 en parallèle).
    ///
    /// `profile_id` sélectionne un profil configurable : son prompt système,
    /// son modèle/provider et sa liste d'outils sont appliqués réellement. Un
    /// profil inactif ou introuvable est refusé.
    pub fn spawn(
        self: &Arc<Self>,
        app: AppHandle,
        state: AppState,
        parent_session: String,
        task: String,
        worktree: String,
        profile_id: Option<String>,
    ) -> Result<SubagentView, String> {
        let task = task.trim();
        if task.is_empty() {
            return Err("La mission du sous-agent est vide.".into());
        }
        if !Path::new(&worktree).is_dir() {
            return Err(format!("Worktree introuvable : {worktree}"));
        }
        let profile = match profile_id {
            Some(id) => {
                let profile = state
                    .db
                    .get_subagent_profile(&id)
                    .map_err(|error| error.to_string())?
                    .ok_or_else(|| format!("Profil de sous-agent introuvable : {id}"))?;
                if !profile.active {
                    return Err(format!("Le profil « {} » est désactivé.", profile.name));
                }
                Some(profile)
            }
            None => None,
        };
        let running = self
            .entries
            .try_lock()
            .map(|entries| {
                entries
                    .values()
                    .filter(|view| view.status == "running" || view.status == "queued")
                    .count()
            })
            .unwrap_or(0);
        if running >= MAX_SUBAGENTS {
            return Err(format!(
                "Limite de {MAX_SUBAGENTS} sous-agents simultanés atteinte."
            ));
        }

        let inherited = state
            .active_model
            .lock()
            .ok()
            .and_then(|value| value.clone());
        let inherited_model = inherited.as_ref().map(|(_, model)| model.clone());
        let inherited_provider = inherited.as_ref().map(|(provider, _)| provider.clone());
        let (provider_id, model) = match profile.as_ref() {
            Some(profile) => match (profile.provider_id.clone(), profile.model.clone()) {
                (Some(provider_id), Some(model)) => (provider_id, model),
                (Some(provider_id), None) => (
                    provider_id,
                    inherited_model
                        .clone()
                        .ok_or("Modèle actif introuvable pour le sous-agent.")?,
                ),
                (None, Some(model)) => (
                    inherited_provider
                        .clone()
                        .ok_or("Provider actif introuvable pour le sous-agent.")?,
                    model,
                ),
                (None, None) => inherited
                    .clone()
                    .ok_or("Modèle actif introuvable pour le sous-agent.")?,
            },
            None => inherited
                .clone()
                .ok_or("Modèle actif introuvable pour le sous-agent.")?,
        };
        let provider = crate::commands::resolve_provider(&state.db, &provider_id)?;
        let budget = profile
            .as_ref()
            .map(|profile| profile.max_iterations as usize)
            .unwrap_or(SUBAGENT_BUDGET)
            .clamp(1, glm_memory::SUBAGENT_ITERATIONS_MAX as usize);
        let definitions: Vec<crate::tools::ToolSpec> = crate::tools::definitions(&state)
            .into_iter()
            .filter(|spec| match profile.as_ref() {
                Some(profile) => profile
                    .tools
                    .iter()
                    .any(|tool| tool == &spec.definition.name),
                None => true,
            })
            .collect();
        let system_prompt = profile
            .as_ref()
            .map(|profile| profile.system_prompt.trim().to_string())
            .filter(|prompt| !prompt.is_empty());
        let branch = std::process::Command::new("git")
            .arg("-C")
            .arg(&worktree)
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
            .unwrap_or_else(|| "inconnue".into());

        let id = uuid::Uuid::new_v4().to_string();
        let view = SubagentView {
            id: id.clone(),
            parent_session,
            task: task.to_string(),
            worktree,
            branch,
            profile_id: profile.as_ref().map(|profile| profile.id.clone()),
            profile_name: profile.as_ref().map(|profile| profile.name.clone()),
            status: "queued".into(),
            reasoning: String::new(),
            output: String::new(),
            logs: Vec::new(),
            report: String::new(),
            diff: String::new(),
            files_changed: 0,
            insertions: 0,
            deletions: 0,
            error: None,
            created_at: now_ms(),
            updated_at: now_ms(),
        };
        let token = CancellationToken::new();
        if let Ok(mut cancels) = self.cancels.lock() {
            cancels.insert(id.clone(), token.clone());
        }
        let manager = self.clone();
        if let Ok(mut entries) = manager.entries.try_lock() {
            entries.insert(id.clone(), view.clone());
        } else {
            return Err("Sous-agents occupés, réessayez.".into());
        }
        emit(&app, &view);

        let manager_task = manager.clone();
        let app_task = app.clone();
        let state_task = state.clone();
        let id_task = id.clone();
        let task_text = task.to_string();
        let worktree_path = view.worktree.clone();
        tauri::async_runtime::spawn(async move {
            run(
                manager_task,
                app_task,
                state_task,
                id_task,
                task_text,
                worktree_path,
                provider,
                model,
                budget,
                system_prompt,
                definitions,
                token,
            )
            .await;
        });
        Ok(view)
    }

    pub async fn wait(&self, id: &str, timeout_secs: u64) -> Option<SubagentView> {
        let deadline = Instant::now() + Duration::from_secs(timeout_secs.clamp(1, 600));
        loop {
            let view = self.get(id).await?;
            if view.status != "queued" && view.status != "running" {
                return Some(view);
            }
            if Instant::now() >= deadline {
                return self.get(id).await;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run(
    manager: Arc<SubagentManager>,
    app: AppHandle,
    state: AppState,
    id: String,
    task: String,
    worktree: String,
    provider: Arc<dyn Provider>,
    model: String,
    budget: usize,
    profile_prompt: Option<String>,
    definitions: Vec<crate::tools::ToolSpec>,
    cancel: CancellationToken,
) {
    update(&manager, &app, &id, |view| view.status = "running".into()).await;
    let base_prompt = format!(
        "Tu es un sous-agent de code isolé. Tu travailles uniquement dans le worktree {worktree}. \
         Accomplis la mission demandée, utilise les outils disponibles, et termine par un rapport \
         concis : ce que tu as fait, les résultats, les fichiers modifiés. Ne touche pas au dépôt principal."
    );
    let system_prompt = match profile_prompt.as_deref() {
        Some(profile) => format!("{profile}\n\n{base_prompt}"),
        None => base_prompt,
    };
    let mut conversation = vec![Message::system(system_prompt), Message::user(task.clone())];
    let mut output = String::new();
    let mut reasoning = String::new();
    let mut logs: Vec<SubagentLog> = Vec::new();
    let mut stopped = false;
    let mut failed = false;

    for _ in 0..budget {
        if cancel.is_cancelled() {
            stopped = true;
            break;
        }
        let mut receiver = match provider
            .chat(
                &model,
                conversation.clone(),
                definitions
                    .iter()
                    .map(|spec| spec.definition.clone())
                    .collect(),
                cancel.clone(),
            )
            .await
        {
            Ok(receiver) => receiver,
            Err(error) => {
                failed = true;
                let message = error.to_string();
                update(&manager, &app, &id, |view| view.error = Some(message)).await;
                break;
            }
        };
        let mut calls: Vec<ToolCall> = Vec::new();
        let mut iteration_text = String::new();
        let mut last_emit = Instant::now();
        while let Some(event) = receiver.recv().await {
            match event {
                ChatEvent::Token { delta } => {
                    output.push_str(&delta);
                    iteration_text.push_str(&delta);
                    if output.chars().count() > MAX_OUTPUT {
                        let keep: String = output
                            .chars()
                            .skip(output.chars().count() - MAX_OUTPUT / 2)
                            .collect();
                        output = keep;
                    }
                    if last_emit.elapsed() >= Duration::from_millis(400) {
                        let snapshot = output.clone();
                        update(&manager, &app, &id, |view| view.output = snapshot).await;
                        last_emit = Instant::now();
                    }
                }
                ChatEvent::Thinking { delta } => {
                    reasoning.push_str(&delta);
                    if last_emit.elapsed() >= Duration::from_millis(400) {
                        let snapshot = reasoning.clone();
                        update(&manager, &app, &id, |view| view.reasoning = snapshot).await;
                        last_emit = Instant::now();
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
                ChatEvent::Done { stopped: was, .. } => {
                    if was {
                        stopped = true;
                    }
                    break;
                }
                ChatEvent::Error { message } => {
                    failed = true;
                    update(&manager, &app, &id, |view| view.error = Some(message)).await;
                    break;
                }
            }
        }
        {
            let output_snapshot = output.clone();
            let reasoning_snapshot = reasoning.clone();
            update(&manager, &app, &id, |view| {
                view.output = output_snapshot;
                view.reasoning = reasoning_snapshot;
            })
            .await;
        }
        if calls.is_empty() || stopped || failed || cancel.is_cancelled() {
            break;
        }
        for call in &mut calls {
            if call.id.is_empty() {
                call.id = format!("{}-{}", call.name, uuid::Uuid::new_v4());
            }
        }
        conversation.push(Message::assistant_tool_calls(iteration_text, calls.clone()));
        for call in calls {
            let spec = definitions
                .iter()
                .find(|spec| spec.definition.name == call.name);
            let verdict = spec
                .as_ref()
                .and_then(|spec| crate::tools::classify(&state, spec, &call.arguments));
            let security = verdict
                .as_ref()
                .map(|value| value.class.as_str().to_string());
            let mut status = "failed";
            let result;
            if let Some(spec) = &spec {
                let class = verdict.as_ref().map(|value| value.class);
                if matches!(
                    class,
                    Some(glm_tools::security::SecurityClass::Blocked)
                        | Some(glm_tools::security::SecurityClass::Privileged)
                ) {
                    status = "blocked";
                    result = verdict
                        .as_ref()
                        .map(|value| format!("Commande bloquée : {}", value.reason))
                        .unwrap_or_else(|| "Commande bloquée.".into());
                } else {
                    let destructive =
                        class == Some(glm_tools::security::SecurityClass::Destructive);
                    let needs_approval = match class {
                        Some(glm_tools::security::SecurityClass::Destructive) => true,
                        Some(glm_tools::security::SecurityClass::Safe)
                        | Some(glm_tools::security::SecurityClass::Write) => false,
                        _ => crate::tools::requires_approval(&state, spec, &call.arguments),
                    };
                    let approved = if needs_approval {
                        let scope = if destructive {
                            None
                        } else {
                            crate::approvals::auto_scope(&state, spec)
                        };
                        match scope {
                            Some(_) => true,
                            None => {
                                crate::chat::request_approval(
                                    &app,
                                    &state,
                                    &view_parent(&manager, &id).await,
                                    &id,
                                    &call,
                                    spec,
                                    destructive.then(|| {
                                        (
                                            "destructive".to_string(),
                                            verdict
                                                .as_ref()
                                                .map(|value| value.reason.clone())
                                                .unwrap_or_default(),
                                        )
                                    }),
                                )
                                .await
                            }
                        }
                    } else {
                        true
                    };
                    if approved {
                        match crate::tools::execute(&state, spec, &call.arguments).await {
                            Ok(text) => {
                                status = "done";
                                result = text;
                            }
                            Err(error) => result = error,
                        }
                    } else {
                        status = "denied";
                        result = "Appel refusé par l'utilisateur.".into();
                    }
                }
            } else {
                result = format!("Outil inconnu : {}", call.name);
            }
            let log = SubagentLog {
                name: call.name.clone(),
                status: status.into(),
                security: security.clone(),
                result: result.chars().take(2000).collect(),
            };
            logs.push(log.clone());
            let _ = state.db.add_tool_call(
                &id,
                &call.name,
                &serde_json::to_string(&call.arguments).unwrap_or_default(),
                &result,
                status,
                None,
                false,
                security.as_deref(),
            );
            let logs_snapshot = logs.clone();
            update(&manager, &app, &id, |view| view.logs = logs_snapshot).await;
            conversation.push(Message::tool_result(&call, result));
        }
    }

    let diff = glm_agents::compute_diff(Path::new(&worktree)).unwrap_or_default();
    let status = if stopped || cancel.is_cancelled() {
        "stopped"
    } else if failed {
        "failed"
    } else {
        "done"
    };
    let report = output.trim().to_string();
    update(&manager, &app, &id, |view| {
        view.status = status.into();
        view.report = report;
        view.diff = diff.text;
        view.files_changed = diff.files_changed;
        view.insertions = diff.insertions;
        view.deletions = diff.deletions;
        view.output = view.report.clone();
        view.logs = logs.clone();
    })
    .await;
    if let Ok(mut cancels) = manager.cancels.lock() {
        cancels.remove(&id);
    }
}

async fn view_parent(manager: &SubagentManager, id: &str) -> String {
    manager
        .get(id)
        .await
        .map(|view| view.parent_session)
        .unwrap_or_default()
}
