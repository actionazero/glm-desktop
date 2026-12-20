//! Automatisations : déclencheurs (cron, intervalle, connecteur, fichier),
//! file d'attente persistée et exécution réelle via le pipeline LLM + outils.
//!
//! Garde-fous : une automatisation ne peut pas exécuter un outil bloqué ou
//! privilégié, les outils destructifs et les écritures demandent une
//! approbation (même mécanisme que le chat), et l'exécution est annulable.
//! Le démon de planification tourne dans une tâche tokio démarrée avec
//! l'application ; une automatisation en échec n'interrompt jamais la boucle.

use std::collections::{BTreeMap, HashMap};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use glm_llm::provider::Provider;
use glm_llm::{ChatEvent, Message, ToolCall};
use serde_json::Value;
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

use crate::state::AppState;

pub const EVENT_RUN: &str = "automation://run";
pub const EVENT_UPDATE: &str = "automation://update";
pub const MAX_CONCURRENT_RUNS: usize = 2;
pub const DEFAULT_RUN_BUDGET: usize = 8;
pub const MAX_SUMMARY_CHARS: usize = 8_000;
pub const MAX_OUTPUT_CHARS: usize = 40_000;
pub const TICK_SECONDS: u64 = 15;
const FILE_SCAN_LIMIT: usize = 4_000;
const FILE_DEBOUNCE_SECONDS: i64 = 2;
const EXCLUDED_DIRS: [&str; 9] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    ".venv",
    "__pycache__",
    ".next",
    ".turbo",
    "secrets",
];

/// Déclencheur validé et typé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TriggerSpec {
    Cron {
        expression: String,
    },
    Interval {
        minutes: u32,
    },
    Connector {
        connection_id: String,
        event_kind: Option<String>,
    },
    File {
        path: String,
        events: Vec<String>,
    },
}

#[derive(Default)]
pub struct AutomationManager {
    runs: Mutex<HashMap<String, CancellationToken>>,
    started: AtomicBool,
    ticking: AtomicBool,
}

fn field_string(config: &Value, key: &str) -> Option<String> {
    config
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// Valide la configuration d'un déclencheur et renvoie sa forme typée.
pub fn parse_trigger(kind: &str, config: &Value) -> Result<TriggerSpec, String> {
    match kind {
        "cron" => {
            let expression = field_string(config, "expression")
                .ok_or_else(|| "Expression cron manquante.".to_string())?;
            crate::cron::validate(&expression)?;
            Ok(TriggerSpec::Cron { expression })
        }
        "interval" => {
            let minutes = config
                .get("minutes")
                .and_then(Value::as_u64)
                .ok_or_else(|| "Intervalle en minutes manquant.".to_string())?;
            if !(1..=10_080).contains(&minutes) {
                return Err("Intervalle borné entre 1 et 10080 minutes.".into());
            }
            Ok(TriggerSpec::Interval {
                minutes: minutes as u32,
            })
        }
        "connector" => {
            let connection_id = field_string(config, "connectionId")
                .ok_or_else(|| "Connecteur manquant.".to_string())?;
            let event_kind = field_string(config, "eventKind");
            Ok(TriggerSpec::Connector {
                connection_id,
                event_kind,
            })
        }
        "file" => {
            let raw = field_string(config, "path").unwrap_or_else(|| ".".into());
            let path = validate_relative_path(&raw)?;
            let mut events: Vec<String> = config
                .get("events")
                .and_then(Value::as_array)
                .map(|values| {
                    values
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_else(|| vec!["create".into(), "modify".into(), "delete".into()]);
            events.retain(|event| matches!(event.as_str(), "create" | "modify" | "delete"));
            events.sort();
            events.dedup();
            if events.is_empty() {
                return Err("Aucun événement de fichier sélectionné.".into());
            }
            Ok(TriggerSpec::File { path, events })
        }
        other => Err(format!(
            "Déclencheur inconnu : « {other} » (cron, interval, connector ou file)."
        )),
    }
}

/// Refuse chemins absolus, `..` et fichiers de secrets.
pub fn validate_relative_path(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(".".into());
    }
    let path = Path::new(trimmed);
    if path.is_absolute() {
        return Err(
            "Le chemin du déclencheur fichier doit être relatif au dossier de travail.".into(),
        );
    }
    for component in path.components() {
        match component {
            Component::ParentDir => {
                return Err("Le chemin du déclencheur ne peut pas remonter (..).".into())
            }
            Component::RootDir | Component::Prefix(_) => return Err("Chemin absolu refusé.".into()),
            _ => {}
        }
    }
    if is_secret_path(path) {
        return Err("Les fichiers de secrets sont exclus des déclencheurs.".into());
    }
    Ok(trimmed.trim_start_matches("./").to_string())
}

fn is_secret_path(path: &Path) -> bool {
    path.components().any(|component| {
        let name = component.as_os_str().to_string_lossy();
        name == ".env"
            || name.starts_with(".env.")
            || name == ".ssh"
            || name == ".gnupg"
            || name.ends_with(".pem")
            || name.ends_with(".key")
            || name.ends_with(".p12")
            || name.ends_with(".pfx")
            || name == "id_rsa"
            || name == "id_ed25519"
    })
}

fn is_excluded_component(name: &str) -> bool {
    EXCLUDED_DIRS.contains(&name)
}

/// Photo d'un sous-dossier : `chemin relatif -> mtime:taille`.
pub fn scan_files(root: &Path, relative: &str) -> Result<BTreeMap<String, String>, String> {
    let relative = validate_relative_path(relative)?;
    let directory = if relative == "." || relative.is_empty() {
        root.to_path_buf()
    } else {
        root.join(&relative)
    };
    let canonical_root = root.canonicalize().map_err(|error| error.to_string())?;
    let canonical_dir = directory
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if !canonical_dir.starts_with(&canonical_root) {
        return Err("Dossier hors du dossier de travail.".into());
    }
    let mut snapshot = BTreeMap::new();
    let mut stack = vec![(canonical_dir, String::new())];
    while let Some((directory, prefix)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            if snapshot.len() >= FILE_SCAN_LIMIT {
                return Ok(snapshot);
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_excluded_component(&name) {
                continue;
            }
            let path = entry.path();
            let relative_path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            if is_secret_path(Path::new(&relative_path)) {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if metadata.is_dir() {
                stack.push((path, relative_path));
            } else if metadata.is_file() {
                let modified = metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_millis() as i64)
                    .unwrap_or(0);
                snapshot.insert(relative_path, format!("{modified}:{}", metadata.len()));
            }
        }
    }
    Ok(snapshot)
}

fn encode_file_cursor(at: i64, snapshot: &BTreeMap<String, String>) -> String {
    serde_json::json!({ "at": at, "files": snapshot }).to_string()
}

fn decode_file_cursor(raw: &str) -> (i64, BTreeMap<String, String>) {
    let value: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    let at = value.get("at").and_then(Value::as_i64).unwrap_or(0);
    let files = value
        .get("files")
        .and_then(|files| serde_json::from_value(files.clone()).ok())
        .unwrap_or_default();
    (at, files)
}

/// Changements observés entre deux photos.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FileChanges {
    pub created: Vec<String>,
    pub modified: Vec<String>,
    pub deleted: Vec<String>,
}

impl FileChanges {
    pub fn is_empty(&self) -> bool {
        self.created.is_empty() && self.modified.is_empty() && self.deleted.is_empty()
    }

    pub fn matches<E: AsRef<str>>(&self, events: &[E]) -> bool {
        let has = |name: &str| events.iter().any(|event| event.as_ref() == name);
        (has("create") && !self.created.is_empty())
            || (has("modify") && !self.modified.is_empty())
            || (has("delete") && !self.deleted.is_empty())
    }
}

pub fn diff_snapshots(
    previous: &BTreeMap<String, String>,
    current: &BTreeMap<String, String>,
) -> FileChanges {
    let mut changes = FileChanges::default();
    for (path, signature) in current {
        match previous.get(path) {
            None => changes.created.push(path.clone()),
            Some(old) if old != signature => changes.modified.push(path.clone()),
            _ => {}
        }
    }
    for path in previous.keys() {
        if !current.contains_key(path) {
            changes.deleted.push(path.clone());
        }
    }
    changes
}

/// Un événement de connecteur correspond-il au déclencheur ?
pub fn connector_matches(spec: &TriggerSpec, connection_id: &str, event_kind: &str) -> bool {
    match spec {
        TriggerSpec::Connector {
            connection_id: expected,
            event_kind: expected_kind,
        } => {
            expected == connection_id
                && expected_kind
                    .as_deref()
                    .map(|kind| kind == event_kind)
                    .unwrap_or(true)
        }
        _ => false,
    }
}

/// Prochaine exécution d'un déclencheur horaire (cron ou intervalle).
pub fn next_scheduled_run(spec: &TriggerSpec, after_ms: i64) -> Result<Option<i64>, String> {
    match spec {
        TriggerSpec::Cron { expression } => crate::cron::next_run_ms(expression, after_ms),
        TriggerSpec::Interval { minutes } => {
            let step = i64::from(*minutes) * 60_000;
            Ok(Some(after_ms + step))
        }
        _ => Ok(None),
    }
}

fn now_ms() -> i64 {
    glm_memory::now_ms()
}

fn working_root(state: &AppState) -> Option<PathBuf> {
    state
        .db
        .get_setting(crate::commands_settings::WORKING_DIR_KEY)
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
}

fn emit_run(app: &AppHandle, run: &glm_memory::AutomationRun) {
    let _ = app.emit(EVENT_RUN, run.clone());
}

fn emit_automation(app: &AppHandle, automation: &glm_memory::Automation) {
    let _ = app.emit(EVENT_UPDATE, automation.clone());
}

fn truncate_output(text: &str) -> String {
    crate::output::keep_last(text, MAX_SUMMARY_CHARS)
}

impl AutomationManager {
    pub fn cancel(&self, run_id: &str) -> bool {
        self.runs
            .lock()
            .ok()
            .and_then(|runs| runs.get(run_id).cloned())
            .map(|token| {
                token.cancel();
                true
            })
            .unwrap_or(false)
    }

    /// Démarre le démon de planification (une seule fois).
    pub fn spawn_daemon(self: &Arc<Self>, state: AppState, app: AppHandle) {
        if self.started.swap(true, Ordering::SeqCst) {
            return;
        }
        let manager = self.clone();
        tauri::async_runtime::spawn(async move {
            match state.db.recover_automation_runs() {
                Ok(0) => {}
                Ok(count) => eprintln!("AUTOMATIONS_RECOVERED={count}"),
                Err(error) => eprintln!("AUTOMATIONS_RECOVER_ERROR={error}"),
            }
            manager.schedule_tick(&state, &app).await;
            loop {
                tokio::time::sleep(Duration::from_secs(TICK_SECONDS)).await;
                manager.schedule_tick(&state, &app).await;
            }
        });
    }

    /// Un tour de planification : calcule les échéances, remplit la file puis
    /// démarre les exécutions autorisées par la limite de concurrence.
    pub async fn schedule_tick(self: &Arc<Self>, state: &AppState, app: &AppHandle) {
        if self
            .ticking
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        if let Err(error) = self.plan_triggers(state, app).await {
            eprintln!("AUTOMATIONS_PLAN_ERROR={error}");
        }
        self.drain_queue(state, app).await;
        self.ticking.store(false, Ordering::SeqCst);
    }

    async fn plan_triggers(&self, state: &AppState, app: &AppHandle) -> Result<(), String> {
        let now = now_ms();
        let automations = state
            .db
            .list_automations()
            .map_err(|error| error.to_string())?;
        for automation in automations
            .into_iter()
            .filter(|automation| automation.enabled)
        {
            let Ok(spec) = parse_trigger(&automation.trigger_kind, &automation.trigger_config)
            else {
                continue;
            };
            match &spec {
                TriggerSpec::Cron { .. } | TriggerSpec::Interval { .. } => {
                    let due = match automation.next_run_at {
                        Some(next) => next,
                        None => {
                            let next = next_scheduled_run(&spec, now)?;
                            state
                                .db
                                .update_automation_schedule(
                                    &automation.id,
                                    automation.cursor.as_deref(),
                                    next,
                                    automation.last_run_at,
                                )
                                .map_err(|error| error.to_string())?;
                            if let Some(next) = next {
                                let mut updated = automation.clone();
                                updated.next_run_at = Some(next);
                                emit_automation(app, &updated);
                            }
                            continue;
                        }
                    };
                    if due <= now {
                        state
                            .db
                            .enqueue_automation(&automation.id, "schedule", due)
                            .map_err(|error| error.to_string())?;
                        // On repart de maintenant pour éviter une rafale de
                        // rattrapage après une longue veille.
                        let next = next_scheduled_run(&spec, now)?;
                        state
                            .db
                            .update_automation_schedule(
                                &automation.id,
                                automation.cursor.as_deref(),
                                next,
                                automation.last_run_at,
                            )
                            .map_err(|error| error.to_string())?;
                        let mut updated = automation.clone();
                        updated.next_run_at = next;
                        emit_automation(app, &updated);
                    }
                }
                TriggerSpec::Connector { connection_id, .. } => {
                    let cursor = automation.cursor.as_deref().unwrap_or("");
                    let since = parse_connector_cursor(cursor).unwrap_or(now);
                    if cursor.is_empty() {
                        state
                            .db
                            .update_automation_cursor(
                                &automation.id,
                                Some(&encode_connector_cursor(now)),
                            )
                            .map_err(|error| error.to_string())?;
                        continue;
                    }
                    let events = state
                        .db
                        .connection_events_since(connection_id, since, 50)
                        .map_err(|error| error.to_string())?;
                    let mut last = since;
                    let mut matched = false;
                    for event in &events {
                        last = last.max(event.created_at);
                        if connector_matches(&spec, &event.connection_id, &event.kind) {
                            matched = true;
                        }
                    }
                    if !events.is_empty() {
                        state
                            .db
                            .update_automation_cursor(
                                &automation.id,
                                Some(&encode_connector_cursor(last)),
                            )
                            .map_err(|error| error.to_string())?;
                    }
                    if matched {
                        state
                            .db
                            .enqueue_automation(&automation.id, "connector", now)
                            .map_err(|error| error.to_string())?;
                    }
                }
                TriggerSpec::File { path, events } => {
                    let Some(root) = working_root(state) else {
                        continue;
                    };
                    let snapshot = scan_files(&root, path)?;
                    let Some(cursor) = automation.cursor.as_deref() else {
                        state
                            .db
                            .update_automation_cursor(
                                &automation.id,
                                Some(&encode_file_cursor(now, &snapshot)),
                            )
                            .map_err(|error| error.to_string())?;
                        continue;
                    };
                    let (last_scan, previous) = decode_file_cursor(cursor);
                    let changes = diff_snapshots(&previous, &snapshot);
                    let debounced = now - last_scan >= FILE_DEBOUNCE_SECONDS * 1_000;
                    state
                        .db
                        .update_automation_cursor(
                            &automation.id,
                            Some(&encode_file_cursor(now, &snapshot)),
                        )
                        .map_err(|error| error.to_string())?;
                    if !changes.is_empty() && changes.matches(events) && debounced {
                        state
                            .db
                            .enqueue_automation(&automation.id, "file", now)
                            .map_err(|error| error.to_string())?;
                    }
                }
            }
        }
        Ok(())
    }

    async fn drain_queue(self: &Arc<Self>, state: &AppState, app: &AppHandle) {
        let running = state
            .db
            .count_running_automation_runs()
            .unwrap_or(MAX_CONCURRENT_RUNS);
        if running >= MAX_CONCURRENT_RUNS {
            return;
        }
        let slots = MAX_CONCURRENT_RUNS - running;
        let Ok(items) = state.db.due_automation_queue(now_ms(), slots) else {
            return;
        };
        for item in items {
            let _ = state.db.remove_automation_queue_item(&item.id);
            let Ok(Some(automation)) = state.db.get_automation(&item.automation_id) else {
                continue;
            };
            let Ok(run) = state
                .db
                .create_automation_run(&automation.id, &item.trigger)
            else {
                continue;
            };
            emit_run(app, &run);
            self.spawn_run(app.clone(), state.clone(), automation.clone(), run.id);
        }
    }

    /// Lance une exécution immédiate (bouton « Exécuter maintenant »).
    /// Si la limite de concurrence est atteinte, l'exécution est mise en file
    /// et `None` est renvoyé (l'UI rafraîchit alors l'historique).
    pub fn run_now(
        self: &Arc<Self>,
        state: &AppState,
        app: &AppHandle,
        automation_id: &str,
    ) -> Result<Option<glm_memory::AutomationRun>, String> {
        let automation = state
            .db
            .get_automation(automation_id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "Automatisation introuvable.".to_string())?;
        let active = state
            .db
            .count_running_automation_runs()
            .map_err(|error| error.to_string())?;
        if active >= MAX_CONCURRENT_RUNS {
            state
                .db
                .enqueue_automation(&automation.id, "manual", now_ms())
                .map_err(|error| error.to_string())?;
            return Ok(None);
        }
        let run = state
            .db
            .create_automation_run(&automation.id, "manual")
            .map_err(|error| error.to_string())?;
        emit_run(app, &run);
        self.spawn_run(app.clone(), state.clone(), automation, run.id.clone());
        Ok(Some(run))
    }

    fn spawn_run(
        self: &Arc<Self>,
        app: AppHandle,
        state: AppState,
        automation: glm_memory::Automation,
        run_id: String,
    ) {
        let token = CancellationToken::new();
        if let Ok(mut runs) = self.runs.lock() {
            runs.insert(run_id.clone(), token.clone());
        }
        let manager = self.clone();
        tauri::async_runtime::spawn(async move {
            manager
                .execute(app, state, automation, run_id.clone(), token)
                .await;
            if let Ok(mut runs) = manager.runs.lock() {
                runs.remove(&run_id);
            }
        });
    }

    async fn execute(
        &self,
        app: AppHandle,
        state: AppState,
        automation: glm_memory::Automation,
        run_id: String,
        cancel: CancellationToken,
    ) {
        let started = now_ms();
        let _ = state.db.start_automation_run(&run_id, started);
        if let Ok(Some(run)) = state.db.get_automation_run(&run_id) {
            emit_run(&app, &run);
        }
        let profile = match automation.profile_id.as_deref() {
            Some(id) => match state.db.get_subagent_profile(id) {
                Ok(Some(profile)) if profile.active => Some(profile),
                Ok(Some(profile)) => {
                    let message = format!("Le profil « {} » est désactivé.", profile.name);
                    finish(
                        &state,
                        &app,
                        &run_id,
                        &automation.id,
                        "failed",
                        "",
                        Some(&message),
                    );
                    return;
                }
                _ => {
                    let message = format!("Profil de sous-agent introuvable : {id}");
                    finish(
                        &state,
                        &app,
                        &run_id,
                        &automation.id,
                        "failed",
                        "",
                        Some(&message),
                    );
                    return;
                }
            },
            None => None,
        };
        let resolved = resolve_model(&state, profile.as_ref());
        let Some((provider, provider_id, model)) = resolved else {
            let message = "Aucun provider/modèle disponible pour l'automatisation.".to_string();
            finish(
                &state,
                &app,
                &run_id,
                &automation.id,
                "failed",
                "",
                Some(&message),
            );
            return;
        };
        let provider = crate::llm_meter::metered_provider(
            provider,
            state.db.clone(),
            "automation",
            None,
            None,
            provider_id,
        );
        let definitions: Vec<_> = crate::tools::definitions(&state)
            .into_iter()
            .filter(|spec| match profile.as_ref() {
                Some(profile) => {
                    crate::tools::tool_allowed_for_profile(&profile.tools, &spec.definition.name)
                }
                None => true,
            })
            .collect();
        let allowed_names: Vec<&str> = definitions
            .iter()
            .map(|spec| spec.definition.name.as_str())
            .collect();
        let budget = profile
            .as_ref()
            .map(|profile| profile.max_iterations as usize)
            .unwrap_or(DEFAULT_RUN_BUDGET)
            .clamp(1, 50);
        let system_prompt = profile
            .as_ref()
            .map(|profile| profile.system_prompt.trim())
            .filter(|prompt| !prompt.is_empty())
            .unwrap_or(
                "Tu exécutes une automatisation planifiée. Sois concis, respecte le périmètre demandé \
                 et termine par un résumé de ce que tu as fait.",
            );
        let tools_json: Vec<String> = allowed_names
            .iter()
            .map(|name| (*name).to_string())
            .collect();
        let mut conversation = vec![
            Message::system(format!(
                "{system_prompt}\n\nAutomatisation « {} ». Outils autorisés : {}.\n\
                 Tu ne dois jamais exécuter de commande non approuvée.",
                automation.name,
                if tools_json.is_empty() {
                    "aucun".to_string()
                } else {
                    tools_json.join(", ")
                }
            )),
            Message::user(automation.prompt.clone()),
        ];
        let tool_definitions: Vec<_> = definitions
            .iter()
            .map(|spec| spec.definition.clone())
            .collect();
        let mut output = String::new();
        let mut failed: Option<String> = None;
        let mut stopped = false;

        for _ in 0..budget {
            if cancel.is_cancelled() {
                stopped = true;
                break;
            }
            let mut receiver = match provider
                .chat(
                    &model,
                    conversation.clone(),
                    tool_definitions.clone(),
                    cancel.clone(),
                )
                .await
            {
                Ok(receiver) => receiver,
                Err(error) => {
                    failed = Some(error.to_string());
                    break;
                }
            };
            let mut calls: Vec<ToolCall> = Vec::new();
            let mut iteration_text = String::new();
            while let Some(event) = receiver.recv().await {
                match event {
                    ChatEvent::Token { delta } => {
                        output.push_str(&delta);
                        iteration_text.push_str(&delta);
                        crate::output::trim_tail(&mut output, MAX_OUTPUT_CHARS);
                    }
                    ChatEvent::Thinking { delta } => {
                        let _ = delta;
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
                        failed = Some(message);
                        break;
                    }
                }
            }
            if calls.is_empty() || stopped || failed.is_some() || cancel.is_cancelled() {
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
                let Some(spec) = spec else {
                    conversation.push(Message::tool_result(
                        &call,
                        format!(
                            "Outil non autorisé pour cette automatisation : {}",
                            call.name
                        ),
                    ));
                    continue;
                };
                let verdict = crate::tools::classify(&state, spec, &call.arguments);
                let class = verdict.as_ref().map(|value| value.class);
                let privileged_allowed = class
                    == Some(glm_tools::security::SecurityClass::Privileged)
                    && crate::tools::privileged_allowed(&state, spec, &call.arguments);
                if matches!(class, Some(glm_tools::security::SecurityClass::Blocked))
                    || (class == Some(glm_tools::security::SecurityClass::Privileged)
                        && !privileged_allowed)
                {
                    let reason = verdict
                        .as_ref()
                        .map(|value| value.reason.clone())
                        .unwrap_or_else(|| "outil bloqué".into());
                    conversation.push(Message::tool_result(
                        &call,
                        format!("Outil bloqué : {reason}"),
                    ));
                    continue;
                }
                let destructive = class == Some(glm_tools::security::SecurityClass::Destructive);
                let write = class == Some(glm_tools::security::SecurityClass::Write);
                let escalated = verdict.as_ref().is_some_and(|value| value.escalated);
                // Les écritures et les outils destructifs passent toujours par
                // une approbation explicite (sauf portée déjà approuvée).
                let needs_approval = spec.requires_approval || destructive || write || escalated;
                let approved = if needs_approval {
                    let scope = if destructive {
                        None
                    } else {
                        // Une approbation « cette session » obtenue dans le
                        // chat ne s'applique pas à une automatisation : seules
                        // les portées persistantes ou le mode confiance
                        // auto-approuvent.
                        crate::approvals::auto_scope(&state, spec)
                            .filter(|scope| *scope != "session")
                    };
                    match scope {
                        Some(_) => true,
                        None => {
                            let warning = if destructive || escalated {
                                verdict.as_ref().map(|value| {
                                    (value.class.as_str().to_string(), value.reason.clone())
                                })
                            } else {
                                None
                            };
                            crate::chat::request_approval(
                                &app,
                                &state,
                                &format!("automation:{}", automation.id),
                                &run_id,
                                &call,
                                spec,
                                warning,
                            )
                            .await
                        }
                    }
                } else {
                    true
                };
                let result = if approved {
                    crate::tools::execute(&state, spec, &call.arguments)
                        .await
                        .unwrap_or_else(|error| format!("Erreur d'outil : {error}"))
                } else {
                    "Appel refusé par l'utilisateur.".into()
                };
                conversation.push(Message::tool_result(&call, result));
            }
        }

        let status = if stopped || cancel.is_cancelled() {
            "stopped"
        } else if failed.is_some() {
            "failed"
        } else {
            "done"
        };
        let summary = truncate_output(output.trim());
        finish(
            &state,
            &app,
            &run_id,
            &automation.id,
            status,
            &summary,
            failed.as_deref(),
        );
    }
}

fn parse_connector_cursor(raw: &str) -> Option<i64> {
    serde_json::from_str::<serde_json::Value>(raw)
        .ok()
        .and_then(|value| value.get("at").and_then(Value::as_i64))
}

fn encode_connector_cursor(at: i64) -> String {
    serde_json::json!({ "at": at }).to_string()
}

/// Curseur initial d'un déclencheur : un connecteur démarre « maintenant »
/// (pas de rattrapage de l'historique), un fichier sera photographié au
/// premier tour du démon.
pub fn initial_cursor(kind: &str, now: i64) -> Option<String> {
    match kind {
        "connector" => Some(encode_connector_cursor(now)),
        _ => None,
    }
}

fn finish(
    state: &AppState,
    app: &AppHandle,
    run_id: &str,
    automation_id: &str,
    status: &str,
    summary: &str,
    error: Option<&str>,
) {
    let ended = now_ms();
    let _ = state
        .db
        .finish_automation_run(run_id, status, summary, error, ended);
    let _ = state.db.set_automation_last_run(automation_id, ended);
    if let Ok(Some(updated)) = state.db.get_automation(automation_id) {
        emit_automation(app, &updated);
    }
    if let Ok(Some(run)) = state.db.get_automation_run(run_id) {
        emit_run(app, &run);
    }
}

fn resolve_model(
    state: &AppState,
    profile: Option<&glm_memory::SubagentProfile>,
) -> Option<(Arc<dyn Provider>, String, String)> {
    let inherited = state
        .active_model
        .lock()
        .ok()
        .and_then(|value| value.clone());
    let (provider_id, model) = match profile {
        Some(profile) => match (profile.provider_id.clone(), profile.model.clone()) {
            (Some(provider_id), Some(model)) => (provider_id, model),
            (Some(provider_id), None) => (provider_id, inherited?.1),
            (None, Some(model)) => {
                let provider = inherited.map(|(provider, _)| provider)?;
                (provider, model)
            }
            (None, None) => inherited?,
        },
        None => inherited?,
    };
    let provider = crate::commands::resolve_provider(&state.db, &provider_id).ok()?;
    Some((provider, provider_id, model))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_and_validates_cron_and_interval_triggers() {
        assert_eq!(
            parse_trigger("cron", &json!({ "expression": "*/15 * * * *" })).expect("cron"),
            TriggerSpec::Cron {
                expression: "*/15 * * * *".into()
            }
        );
        assert!(parse_trigger("cron", &json!({ "expression": "bad" })).is_err());
        assert_eq!(
            parse_trigger("interval", &json!({ "minutes": 30 })).expect("interval"),
            TriggerSpec::Interval { minutes: 30 }
        );
        assert!(parse_trigger("interval", &json!({ "minutes": 0 })).is_err());
        assert!(parse_trigger("interval", &json!({ "minutes": 20_000 })).is_err());
        assert!(parse_trigger("autre", &json!({})).is_err());
    }

    #[test]
    fn parses_connector_and_file_triggers() {
        assert_eq!(
            parse_trigger(
                "connector",
                &json!({ "connectionId": "whatsapp", "eventKind": "message" })
            )
            .expect("connecteur"),
            TriggerSpec::Connector {
                connection_id: "whatsapp".into(),
                event_kind: Some("message".into())
            }
        );
        assert!(parse_trigger("connector", &json!({})).is_err());
        assert_eq!(
            parse_trigger(
                "file",
                &json!({ "path": "src", "events": ["modify", "create", "create"] })
            )
            .expect("fichier"),
            TriggerSpec::File {
                path: "src".into(),
                events: vec!["create".into(), "modify".into()]
            }
        );
        assert!(parse_trigger("file", &json!({ "path": "../etc" })).is_err());
        assert!(parse_trigger("file", &json!({ "path": "/etc" })).is_err());
        assert!(parse_trigger("file", &json!({ "path": ".env" })).is_err());
        assert!(parse_trigger("file", &json!({ "events": [] })).is_err());
    }

    #[test]
    fn connector_matching_is_scoped_by_connection_and_kind() {
        let spec = parse_trigger(
            "connector",
            &json!({ "connectionId": "whatsapp", "eventKind": "mention" }),
        )
        .expect("connecteur");
        assert!(connector_matches(&spec, "whatsapp", "mention"));
        assert!(!connector_matches(&spec, "whatsapp", "message"));
        assert!(!connector_matches(&spec, "email", "mention"));
        let any_kind =
            parse_trigger("connector", &json!({ "connectionId": "email" })).expect("connecteur");
        assert!(connector_matches(&any_kind, "email", "message"));
    }

    #[test]
    fn next_scheduled_run_uses_the_cron_and_interval() {
        let after = 1_800_000_000_000;
        let interval = TriggerSpec::Interval { minutes: 5 };
        assert_eq!(
            next_scheduled_run(&interval, after).expect("calcul"),
            Some(after + 300_000)
        );
        let cron = TriggerSpec::Cron {
            expression: "*/15 * * * *".into(),
        };
        let next = next_scheduled_run(&cron, after)
            .expect("calcul")
            .expect("date");
        assert_eq!(next % 60_000, 0);
    }

    #[test]
    fn snapshots_detect_create_modify_delete_and_skip_exclusions() {
        let directory = tempfile::tempdir().expect("répertoire");
        let root = directory.path();
        std::fs::write(root.join("garde.txt"), "un").expect("écriture");
        std::fs::create_dir_all(root.join("node_modules/pkg")).expect("dossier");
        std::fs::write(root.join("node_modules/pkg/index.js"), "x").expect("écriture");
        std::fs::create_dir_all(root.join(".git")).expect("dossier");
        std::fs::write(root.join(".git/config"), "x").expect("écriture");
        std::fs::write(root.join(".env"), "SECRET=1").expect("écriture");
        let first = scan_files(root, ".").expect("photo");
        assert!(first.contains_key("garde.txt"));
        assert!(!first.keys().any(|path| path.contains("node_modules")));
        assert!(!first.keys().any(|path| path.starts_with(".git")));
        assert!(!first.contains_key(".env"));

        std::fs::write(root.join("garde.txt"), "un peu plus long").expect("modification");
        std::fs::write(root.join("nouveau.txt"), "nouveau").expect("création");
        let second = scan_files(root, ".").expect("photo");
        let changes = diff_snapshots(&first, &second);
        assert_eq!(changes.created, vec!["nouveau.txt"]);
        assert_eq!(changes.modified, vec!["garde.txt"]);
        assert!(changes.deleted.is_empty());
        assert!(changes.matches(&["modify"]));
        assert!(changes.matches(&["create"]));
        assert!(!changes.matches(&["delete"]));

        std::fs::remove_file(root.join("nouveau.txt")).expect("suppression");
        let third = scan_files(root, ".").expect("photo");
        let deleted = diff_snapshots(&second, &third);
        assert_eq!(deleted.deleted, vec!["nouveau.txt"]);
        assert!(deleted.matches(&["delete"]));
    }

    #[test]
    fn file_cursor_roundtrips() {
        let mut snapshot = BTreeMap::new();
        snapshot.insert("src/main.rs".to_string(), "1:2".to_string());
        let encoded = encode_file_cursor(42, &snapshot);
        assert_eq!(decode_file_cursor(&encoded), (42, snapshot));
        assert_eq!(decode_file_cursor("{}"), (0, BTreeMap::new()));
    }

    #[test]
    fn connector_cursor_roundtrips() {
        let encoded = encode_connector_cursor(1_234_567);
        assert_eq!(parse_connector_cursor(&encoded), Some(1_234_567));
        assert_eq!(parse_connector_cursor("{}"), None);
    }

    #[test]
    fn summaries_are_truncated_to_the_tail() {
        let long = "a".repeat(MAX_SUMMARY_CHARS + 20);
        assert_eq!(truncate_output(&long).chars().count(), MAX_SUMMARY_CHARS);
        assert_eq!(truncate_output("court"), "court");
    }
}
