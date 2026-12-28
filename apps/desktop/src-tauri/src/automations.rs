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
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path as AxumPath, State as AxumState};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::post;
use axum::{Json, Router};
use glm_llm::provider::Provider;
use glm_llm::{ChatEvent, Message, ToolCall};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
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
    /// Déclenchement HTTP local (`POST /webhook/<id>` avec jeton Secret Service).
    Webhook,
    /// Fin de mission interne (`done`, `failed` ou `any`).
    Mission {
        status: String,
    },
}

#[derive(Default)]
struct WebhookRuntime {
    port: Option<u16>,
    cancel: Option<CancellationToken>,
    error: Option<String>,
}

#[derive(Default)]
pub struct AutomationManager {
    runs: Mutex<HashMap<String, CancellationToken>>,
    started: AtomicBool,
    ticking: AtomicBool,
    webhook: Mutex<WebhookRuntime>,
}

/// État du serveur webhook local (exposé à l'UI et aux tests).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WebhookStatus {
    pub configured_port: u16,
    pub active_port: Option<u16>,
    pub running: bool,
    pub error: Option<String>,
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
        "webhook" => Ok(TriggerSpec::Webhook),
        "mission" => {
            let status = field_string(config, "status").unwrap_or_else(|| "any".to_string());
            if !matches!(status.as_str(), "done" | "failed" | "canceled" | "any") {
                return Err("Statut de mission attendu : done, failed, canceled ou any.".into());
            }
            Ok(TriggerSpec::Mission { status })
        }
        other => Err(format!(
            "Déclencheur inconnu : « {other} » (cron, interval, connector, file, mission ou webhook)."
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
        let tick_state = state.clone();
        let tick_app = app.clone();
        tauri::async_runtime::spawn(async move {
            match tick_state.db.recover_automation_runs() {
                Ok(0) => {}
                Ok(count) => eprintln!("AUTOMATIONS_RECOVERED={count}"),
                Err(error) => eprintln!("AUTOMATIONS_RECOVER_ERROR={error}"),
            }
            manager.schedule_tick(&tick_state, &tick_app).await;
            loop {
                tokio::time::sleep(Duration::from_secs(TICK_SECONDS)).await;
                manager.schedule_tick(&tick_state, &tick_app).await;
            }
        });
        let webhook_manager = self.clone();
        let webhook_state = state;
        let webhook_app = app;
        tauri::async_runtime::spawn(async move {
            let port = webhook_port(&webhook_state.db);
            webhook_manager
                .start_webhook(&webhook_state, &webhook_app, port)
                .await;
        });
    }

    /// Démarre (ou redémarre) le serveur webhook local sur `port`. En cas de
    /// conflit de port, l'erreur est conservée dans le statut sans faire
    /// échouer l'application.
    pub async fn start_webhook(
        self: &Arc<Self>,
        state: &AppState,
        app: &AppHandle,
        port: u16,
    ) -> WebhookStatus {
        if let Ok(mut runtime) = self.webhook.lock() {
            if let Some(cancel) = runtime.cancel.take() {
                cancel.cancel();
            }
            runtime.port = None;
            runtime.error = None;
        }
        // Laisse le temps à l'ancien listener de se libérer avant de rebinder.
        tokio::time::sleep(Duration::from_millis(60)).await;
        let listener = match tokio::net::TcpListener::bind((glm_server::BIND_ADDR, port)).await {
            Ok(listener) => listener,
            Err(error) => {
                let message = format!("Impossible d'écouter sur 127.0.0.1:{port} : {error}");
                eprintln!("WEBHOOK_BIND_ERROR={port} {error}");
                if let Ok(mut runtime) = self.webhook.lock() {
                    runtime.error = Some(message);
                }
                return self.webhook_status(&state.db);
            }
        };
        let cancel = CancellationToken::new();
        if let Ok(mut runtime) = self.webhook.lock() {
            runtime.port = Some(port);
            runtime.cancel = Some(cancel.clone());
            runtime.error = None;
        }
        let router = Router::new()
            .route("/webhook/{id}", post(webhook_handler))
            .layer(DefaultBodyLimit::max(WEBHOOK_MAX_BODY_BYTES))
            .with_state(WebhookState {
                manager: self.clone(),
                state: state.clone(),
                app: app.clone(),
                rate: Arc::new(WebhookRateLimiter::new(
                    WEBHOOK_RATE_LIMIT,
                    WEBHOOK_RATE_WINDOW,
                )),
            });
        let manager = self.clone();
        tauri::async_runtime::spawn(async move {
            let shutdown = cancel.cancelled_owned();
            if let Err(error) = axum::serve(listener, router)
                .with_graceful_shutdown(shutdown)
                .await
            {
                eprintln!("WEBHOOK_SERVE_ERROR={error}");
                if let Ok(mut runtime) = manager.webhook.lock() {
                    if runtime.port == Some(port) {
                        runtime.port = None;
                        runtime.error = Some(format!("Serveur webhook arrêté : {error}"));
                    }
                }
            }
        });
        self.webhook_status(&state.db)
    }

    /// Statut courant du serveur webhook, comparé au port configuré.
    pub fn webhook_status(&self, db: &glm_memory::Db) -> WebhookStatus {
        let configured_port = webhook_port(db);
        let runtime = self.webhook.lock().unwrap_or_else(|p| p.into_inner());
        WebhookStatus {
            configured_port,
            active_port: runtime.port,
            running: runtime.port.is_some(),
            error: runtime.error.clone(),
        }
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
        state
            .missions
            .process_queued_requests(app.clone(), state)
            .await;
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
                TriggerSpec::Webhook | TriggerSpec::Mission { .. } => {}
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
            self.spawn_run(app.clone(), state.clone(), automation.clone(), run.id, None);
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
        self.run_now_with_trigger(state, app, automation_id, "manual", None)
    }

    /// Lance une exécution avec une origine (`manual`, `webhook`, `mission`…)
    /// et un contexte optionnel injecté dans le prompt (déclencheur mission).
    pub fn run_now_with_trigger(
        self: &Arc<Self>,
        state: &AppState,
        app: &AppHandle,
        automation_id: &str,
        trigger: &str,
        context: Option<String>,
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
                .enqueue_automation(&automation.id, trigger, now_ms())
                .map_err(|error| error.to_string())?;
            return Ok(None);
        }
        let run = state
            .db
            .create_automation_run(&automation.id, trigger)
            .map_err(|error| error.to_string())?;
        emit_run(app, &run);
        self.spawn_run(
            app.clone(),
            state.clone(),
            automation,
            run.id.clone(),
            context,
        );
        Ok(Some(run))
    }

    fn spawn_run(
        self: &Arc<Self>,
        app: AppHandle,
        state: AppState,
        automation: glm_memory::Automation,
        run_id: String,
        context: Option<String>,
    ) {
        let token = CancellationToken::new();
        if let Ok(mut runs) = self.runs.lock() {
            runs.insert(run_id.clone(), token.clone());
        }
        let manager = self.clone();
        tauri::async_runtime::spawn(async move {
            manager
                .execute(app, state, automation, run_id.clone(), token, context)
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
        context: Option<String>,
    ) {
        let started = now_ms();
        let _ = state.db.start_automation_run(&run_id, started);
        if let Ok(Some(run)) = state.db.get_automation_run(&run_id) {
            emit_run(&app, &run);
        }
        if automation.action_kind == "mission" {
            self.execute_mission_action(&app, &state, &automation, &run_id, context.as_deref())
                .await;
            return;
        }
        if automation.action_kind == "webhook" {
            self.execute_webhook_action(&app, &state, &automation, &run_id, context.as_deref())
                .await;
            return;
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
        let definitions: Vec<_> = crate::tools::cached_definitions(&state)
            .iter()
            .filter(|spec| match profile.as_ref() {
                Some(profile) => {
                    crate::tools::tool_allowed_for_profile(&profile.tools, &spec.definition.name)
                }
                None => true,
            })
            .cloned()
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
            Message::user(match context.as_deref() {
                Some(context) if !context.trim().is_empty() => {
                    format!(
                        "{}\n\nContexte du déclencheur :\n{context}",
                        automation.prompt
                    )
                }
                _ => automation.prompt.clone(),
            }),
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

impl AutomationManager {
    async fn execute_webhook_action(
        &self,
        app: &AppHandle,
        state: &AppState,
        automation: &glm_memory::Automation,
        run_id: &str,
        context: Option<&str>,
    ) {
        let config = &automation.action_config;
        let url = match config
            .get("url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(url) => match validate_outgoing_url(url) {
                Ok(url) => url,
                Err(error) => {
                    finish(
                        state,
                        app,
                        run_id,
                        &automation.id,
                        "failed",
                        "",
                        Some(&error),
                    );
                    return;
                }
            },
            None => {
                finish(
                    state,
                    app,
                    run_id,
                    &automation.id,
                    "failed",
                    "",
                    Some("Webhook sortant : URL manquante (actionConfig.url)."),
                );
                return;
            }
        };
        let timeout = outgoing_timeout(config);
        let token = crate::secrets::load(&outgoing_token_account(&automation.id))
            .ok()
            .flatten()
            .filter(|value| !value.trim().is_empty());
        let payload = serde_json::json!({
            "event": "automation.run",
            "source": "glm-desktop",
            "automationId": automation.id,
            "runId": run_id,
            "automationName": automation.name,
            "description": automation.description,
            "prompt": automation.prompt,
            "trigger": automation.trigger_kind,
            "context": context.map(|value| value.chars().take(8_000).collect::<String>()),
            "startedAt": now_ms(),
        });
        let payload_text = payload.to_string();
        let result =
            send_outgoing_webhook(&url, token.as_deref(), timeout, &payload_text, None).await;
        let audit_url = sanitized_url_for_audit(&url).unwrap_or_else(|| "URL invalide".to_string());
        match result {
            Ok(outcome) if outcome.ok => {
                let summary = format!(
                    "Webhook sortant envoyé ({audit_url}) : HTTP {} en {} ms",
                    outcome.status_code, outcome.duration_ms
                );
                let _ = state.db.record_audit_event(
                    "automation",
                    "outgoing_webhook",
                    &format!(
                        "{} → {} HTTP {}",
                        automation.id, audit_url, outcome.status_code
                    ),
                );
                finish(state, app, run_id, &automation.id, "done", &summary, None);
            }
            Ok(outcome) => {
                let error = format!(
                    "Webhook sortant ({audit_url}) : HTTP {} — {}",
                    outcome.status_code,
                    truncate_output(outcome.body.trim())
                );
                let _ = state.db.record_audit_event(
                    "automation",
                    "outgoing_webhook_failed",
                    &format!(
                        "{} → {} HTTP {}",
                        automation.id, audit_url, outcome.status_code
                    ),
                );
                finish(
                    state,
                    app,
                    run_id,
                    &automation.id,
                    "failed",
                    "",
                    Some(&error),
                );
            }
            Err(error) => {
                let _ = state.db.record_audit_event(
                    "automation",
                    "outgoing_webhook_failed",
                    &format!("{} → {} : {}", automation.id, audit_url, error),
                );
                finish(
                    state,
                    app,
                    run_id,
                    &automation.id,
                    "failed",
                    "",
                    Some(&error),
                );
            }
        }
    }

    async fn execute_mission_action(
        &self,
        app: &AppHandle,
        state: &AppState,
        automation: &glm_memory::Automation,
        run_id: &str,
        context: Option<&str>,
    ) {
        let config = &automation.action_config;
        let Some(repo) = config
            .get("repo")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            finish(
                state,
                app,
                run_id,
                &automation.id,
                "failed",
                "",
                Some("Action mission : champ actionConfig.repo manquant."),
            );
            return;
        };
        let goal = config
            .get("goal")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| automation.prompt.clone());
        if goal.trim().is_empty() {
            finish(
                state,
                app,
                run_id,
                &automation.id,
                "failed",
                "",
                Some("Action mission : objectif (goal ou prompt) manquant."),
            );
            return;
        }
        let mut acceptance = config
            .get("acceptance")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if let Some(context) = context.map(str::trim).filter(|value| !value.is_empty()) {
            if !acceptance.is_empty() {
                acceptance.push_str("\n\n");
            }
            acceptance.push_str("Contexte du déclencheur :\n");
            acceptance.push_str(context);
            acceptance = acceptance.chars().take(6_000).collect();
        }
        let verify_command = config
            .get("verifyCommand")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let budget = config
            .get("budgetUsd")
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite() && *value > 0.0);
        match state
            .missions
            .start(
                app.clone(),
                state.clone(),
                goal.clone(),
                acceptance,
                verify_command,
                repo.to_string(),
                budget,
            )
            .await
        {
            Ok(mission) => finish(
                state,
                app,
                run_id,
                &automation.id,
                "done",
                &format!("Mission {} lancée : {}", mission.id, truncate_output(&goal)),
                None,
            ),
            Err(error) => finish(
                state,
                app,
                run_id,
                &automation.id,
                "failed",
                "",
                Some(&error),
            ),
        }
    }
}

pub const WEBHOOK_MAX_BODY_BYTES: usize = 64 * 1024;
pub const WEBHOOK_RATE_LIMIT: usize = 30;
pub const WEBHOOK_RATE_WINDOW: Duration = Duration::from_secs(60);

/// Limiteur de débit fenêtré par identifiant d'automatisation (protège contre
/// les rafales locales et les boucles de webhook mal configurées).
struct WebhookRateLimiter {
    max: usize,
    window: Duration,
    buckets: Mutex<HashMap<String, (Instant, u32)>>,
}

impl WebhookRateLimiter {
    fn new(max: usize, window: Duration) -> Self {
        Self {
            max: max.max(1),
            window,
            buckets: Mutex::new(HashMap::new()),
        }
    }

    fn allow_at(&self, key: &str, now: Instant) -> bool {
        let mut buckets = self.buckets.lock().unwrap_or_else(|p| p.into_inner());
        if buckets.len() > 1024 {
            buckets.retain(|_, (start, _)| now.duration_since(*start) < self.window);
        }
        let entry = buckets.entry(key.to_string()).or_insert_with(|| (now, 0));
        if now.duration_since(entry.0) >= self.window {
            *entry = (now, 0);
        }
        if entry.1 as usize >= self.max {
            return false;
        }
        entry.1 = entry.1.saturating_add(1);
        true
    }

    fn allow(&self, key: &str) -> bool {
        self.allow_at(key, Instant::now())
    }
}

#[derive(Clone)]
struct WebhookState {
    manager: Arc<AutomationManager>,
    state: AppState,
    app: AppHandle,
    rate: Arc<WebhookRateLimiter>,
}

pub const WEBHOOK_PAYLOAD_CONTEXT_CHARS: usize = 4_000;

fn parse_webhook_payload(body: &Bytes) -> Result<Option<String>, String> {
    if body.is_empty() {
        return Ok(None);
    }
    let value: Value =
        serde_json::from_slice(body).map_err(|error| format!("Corps JSON invalide : {error}"))?;
    let compact = serde_json::to_string(&value)
        .map_err(|error| format!("Payload non sérialisable : {error}"))?;
    let redacted = glm_core::secrets::redact_sensitive(&compact);
    let sanitized: String = redacted
        .chars()
        .filter(|character| !character.is_control() || matches!(character, '\n' | '\t'))
        .collect();
    let bounded: String = sanitized
        .chars()
        .take(WEBHOOK_PAYLOAD_CONTEXT_CHARS)
        .collect();
    if bounded.trim().is_empty() {
        Ok(None)
    } else {
        Ok(Some(bounded))
    }
}

type WebhookResponse = (StatusCode, Json<Value>);

/// Condition de déclenchement évaluée sur le payload JSON d'un webhook.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WebhookCondition {
    pub path: String,
    /// `equals`, `contains`, `startsWith` ou `exists`.
    pub op: String,
    #[serde(default)]
    pub value: Option<String>,
}

/// Analyse et valide les conditions déclarées dans `trigger_config.conditions`.
pub fn parse_webhook_conditions(config: &Value) -> Result<Vec<WebhookCondition>, String> {
    let Some(raw) = config.get("conditions") else {
        return Ok(Vec::new());
    };
    if raw.is_null() {
        return Ok(Vec::new());
    }
    let Some(entries) = raw.as_array() else {
        return Err("Conditions webhook invalides : liste attendue.".into());
    };
    if entries.len() > 20 {
        return Err("Conditions webhook limitées à 20 règles.".into());
    }
    let mut conditions = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some(object) = entry.as_object() else {
            return Err("Condition webhook invalide : objet attendu.".into());
        };
        let path = object
            .get("path")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty() && value.chars().count() <= 160)
            .ok_or_else(|| "Condition webhook invalide : chemin requis.".to_string())?
            .to_string();
        let op = object
            .get("op")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| matches!(*value, "equals" | "contains" | "startsWith" | "exists"))
            .ok_or_else(|| format!("Condition webhook invalide : opérateur inconnu pour {path}."))?
            .to_string();
        let value = object
            .get("value")
            .and_then(Value::as_str)
            .map(str::to_string);
        if op != "exists" && value.as_deref().unwrap_or("").is_empty() {
            return Err(format!(
                "Condition webhook invalide : valeur requise pour {path} ({op})."
            ));
        }
        conditions.push(WebhookCondition { path, op, value });
    }
    Ok(conditions)
}

fn json_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = value;
    for segment in path.split('.') {
        if let Some(object) = current.as_object() {
            current = object.get(segment)?;
        } else {
            let array = current.as_array()?;
            let index = segment.parse::<usize>().ok()?;
            current = array.get(index)?;
        }
    }
    Some(current)
}

fn scalar_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(boolean) => Some(boolean.to_string()),
        _ => None,
    }
}

/// Retourne `Ok(None)` si le payload satisfait les conditions, sinon
/// `Ok(Some(motif))` avec le motif d'ignorance.
pub fn evaluate_webhook_conditions(
    config: &Value,
    payload: Option<&Value>,
) -> Result<Option<String>, String> {
    let conditions = parse_webhook_conditions(config)?;
    if conditions.is_empty() {
        return Ok(None);
    }
    let Some(payload) = payload else {
        return Ok(Some(
            "ignoré par condition : payload JSON absent".to_string(),
        ));
    };
    for condition in &conditions {
        let actual = json_path(payload, &condition.path);
        let satisfied = match condition.op.as_str() {
            "exists" => actual.is_some_and(|value| !value.is_null()),
            "equals" => {
                actual.and_then(scalar_string).as_deref()
                    == Some(condition.value.as_deref().unwrap_or(""))
            }
            "contains" => actual
                .and_then(scalar_string)
                .is_some_and(|value| value.contains(condition.value.as_deref().unwrap_or(""))),
            "startsWith" => actual
                .and_then(scalar_string)
                .is_some_and(|value| value.starts_with(condition.value.as_deref().unwrap_or(""))),
            _ => false,
        };
        if !satisfied {
            return Ok(Some(
                format!(
                    "ignoré par condition : {} {} {}",
                    condition.path,
                    condition.op,
                    condition.value.as_deref().unwrap_or("")
                )
                .trim()
                .to_string(),
            ));
        }
    }
    Ok(None)
}

async fn webhook_handler(
    AxumState(ctx): AxumState<WebhookState>,
    AxumPath(id): AxumPath<String>,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let started = Instant::now();
    let payload_bytes = body.len() as i64;
    let ((status, payload), run_id, explicit_error, stored_payload, skipped_reason) =
        handle_webhook(&ctx, &id, &headers, &body).await;
    let ok = status.is_success();
    let error_text = explicit_error.or_else(|| {
        payload
            .0
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    let _ = ctx.state.db.record_webhook_delivery(
        &id,
        status.as_u16(),
        ok,
        run_id.as_deref(),
        error_text.as_deref(),
        started.elapsed().as_millis() as i64,
        payload_bytes,
        stored_payload.as_deref(),
        skipped_reason.as_deref(),
    );
    let audit_detail = match (&run_id, &error_text, &skipped_reason) {
        (Some(run_id), _, _) => format!(
            "automatisation {id} · HTTP {} · run {run_id}",
            status.as_u16()
        ),
        (None, Some(error), _) => {
            format!("automatisation {id} · HTTP {} · {error}", status.as_u16())
        }
        (None, None, Some(reason)) => {
            format!("automatisation {id} · HTTP {} · {reason}", status.as_u16())
        }
        (None, None, None) => format!("automatisation {id} · HTTP {}", status.as_u16()),
    };
    let _ = ctx.state.db.record_audit_event(
        "webhook",
        if skipped_reason.is_some() {
            "ignored"
        } else if ok {
            "delivered"
        } else {
            "rejected"
        },
        &audit_detail,
    );
    (status, payload)
}

#[allow(clippy::type_complexity)]
async fn handle_webhook(
    ctx: &WebhookState,
    id: &str,
    headers: &HeaderMap,
    body: &Bytes,
) -> (
    WebhookResponse,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    if !ctx.rate.allow(id) {
        return (
            (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({
                    "error": "trop de requêtes webhook : réessayez dans une minute",
                    "limit": WEBHOOK_RATE_LIMIT,
                    "windowSeconds": WEBHOOK_RATE_WINDOW.as_secs(),
                })),
            ),
            None,
            Some("trop de requêtes webhook".into()),
            None,
            None,
        );
    }
    let Ok(Some(automation)) = ctx.state.db.get_automation(id) else {
        return (
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "automatisation introuvable" })),
            ),
            None,
            Some("automatisation introuvable".into()),
            None,
            None,
        );
    };
    if !automation.enabled || automation.trigger_kind != "webhook" {
        return (
            (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "cette automatisation n'est pas un webhook actif" })),
            ),
            None,
            Some("automatisation non webhook ou désactivée".into()),
            None,
            None,
        );
    }
    let expected = match crate::secrets::load(&webhook_token_account(id)) {
        Ok(Some(token)) if !token.trim().is_empty() => token,
        _ => {
            return (
                (
                    StatusCode::FORBIDDEN,
                    Json(json!({ "error": "jeton webhook non configuré" })),
                ),
                None,
                Some("jeton webhook non configuré".into()),
                None,
                None,
            )
        }
    };
    let Some(provided) = header_token(headers) else {
        return (
            (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "en-tête X-GLM-Token ou Authorization requis" })),
            ),
            None,
            Some("en-tête de jeton absent".into()),
            None,
            None,
        );
    };
    if !verify_webhook_token(&expected, &provided) {
        return (
            (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "jeton webhook invalide" })),
            ),
            None,
            Some("jeton webhook invalide".into()),
            None,
            None,
        );
    }
    let parsed_payload = serde_json::from_slice::<Value>(body).ok();
    let (context, stored_payload) = match parse_webhook_payload(body) {
        Ok(Some(payload)) => (
            Some(format!(
                "Déclencheur webhook « {id} ».
Payload JSON (borné) :
{payload}"
            )),
            Some(payload),
        ),
        Ok(None) => (None, None),
        Err(error) => {
            return (
                (StatusCode::BAD_REQUEST, Json(json!({ "error": error }))),
                None,
                Some(error),
                None,
                None,
            )
        }
    };
    match evaluate_webhook_conditions(&automation.trigger_config, parsed_payload.as_ref()) {
        Ok(Some(reason)) => {
            return (
                (
                    StatusCode::ACCEPTED,
                    Json(json!({
                        "ignored": true,
                        "reason": reason,
                        "automationId": id,
                    })),
                ),
                None,
                None,
                stored_payload,
                Some(reason),
            );
        }
        Ok(None) => {}
        Err(error) => {
            return (
                (StatusCode::BAD_REQUEST, Json(json!({ "error": error }))),
                None,
                Some(error),
                stored_payload,
                None,
            );
        }
    }
    match ctx
        .manager
        .run_now_with_trigger(&ctx.state, &ctx.app, id, "webhook", context)
    {
        Ok(run) => {
            let queued = run.is_none();
            let run_id = run.map(|run| run.id);
            (
                (
                    StatusCode::ACCEPTED,
                    Json(json!({
                        "queued": queued,
                        "runId": run_id,
                        "automationId": id,
                        "payloadBytes": body.len(),
                    })),
                ),
                run_id,
                None,
                stored_payload,
                None,
            )
        }
        Err(error) => (
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": error })),
            ),
            None,
            Some(error),
            stored_payload,
            None,
        ),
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
pub const WEBHOOK_PORT_KEY: &str = "automations.webhookPort";
pub const DEFAULT_WEBHOOK_PORT: u16 = 38761;

pub fn webhook_port(db: &glm_memory::Db) -> u16 {
    db.get_setting(WEBHOOK_PORT_KEY)
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<u16>().ok())
        .filter(|port| *port >= 1024)
        .unwrap_or(DEFAULT_WEBHOOK_PORT)
}

pub fn webhook_url(port: u16, automation_id: &str) -> String {
    format!(
        "http://{}:{port}/webhook/{automation_id}",
        glm_server::BIND_ADDR
    )
}

pub fn outgoing_token_account(automation_id: &str) -> String {
    format!("automation-outgoing/{automation_id}")
}

pub fn set_outgoing_token(automation_id: &str, token: &str) -> Result<(), String> {
    let token = token.trim();
    if token.is_empty() {
        return clear_outgoing_token(automation_id);
    }
    crate::secrets::store(
        &outgoing_token_account(automation_id),
        &format!("GLM Desktop — webhook sortant ({automation_id})"),
        token,
    )
}

pub fn clear_outgoing_token(automation_id: &str) -> Result<(), String> {
    crate::secrets::delete(&outgoing_token_account(automation_id))
}

pub fn outgoing_token_configured(automation_id: &str) -> bool {
    crate::secrets::load(&outgoing_token_account(automation_id))
        .ok()
        .flatten()
        .is_some_and(|value| !value.trim().is_empty())
}

/// Valide une URL de webhook sortant (http/https uniquement, 2048 caractères max).
pub fn validate_outgoing_url(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("URL du webhook sortant manquante.".into());
    }
    if raw.len() > 2048 {
        return Err("URL du webhook sortant trop longue (2048 caractères max).".into());
    }
    let parsed = url::Url::parse(raw).map_err(|error| format!("URL invalide : {error}"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Le webhook sortant doit utiliser http ou https.".into());
    }
    if parsed.host_str().unwrap_or("").is_empty() {
        return Err("URL du webhook sortant sans hôte.".into());
    }
    Ok(parsed.to_string())
}

pub fn sanitized_url_for_audit(raw: &str) -> Option<String> {
    let parsed = url::Url::parse(raw).ok()?;
    let host = parsed.host_str()?;
    let mut value = format!("{}://{host}", parsed.scheme());
    if let Some(port) = parsed.port() {
        value.push_str(&format!(":{port}"));
    }
    value.push_str(parsed.path());
    Some(value)
}

pub fn outgoing_timeout(config: &Value) -> u64 {
    config
        .get("timeoutSec")
        .and_then(Value::as_u64)
        .unwrap_or(10)
        .clamp(1, 30)
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OutgoingWebhookResult {
    pub status_code: u16,
    pub ok: bool,
    pub duration_ms: i64,
    pub body: String,
}

/// Envoie un POST JSON vers un webhook sortant (jeton Bearer optionnel).
pub async fn send_outgoing_webhook(
    url: &str,
    token: Option<&str>,
    timeout_secs: u64,
    payload_body: &str,
    cancel: Option<&CancellationToken>,
) -> Result<OutgoingWebhookResult, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs.clamp(1, 30)))
        .build()
        .map_err(|error| format!("Client HTTP : {error}"))?;
    let mut request = client
        .post(url)
        .header("Content-Type", "application/json")
        .header("User-Agent", "GLM-Desktop-Webhook/1.0")
        .body(payload_body.to_string());
    if let Some(token) = token.map(str::trim).filter(|value| !value.is_empty()) {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    let started = Instant::now();
    let response = match cancel {
        Some(cancel) => {
            tokio::select! {
                _ = cancel.cancelled() => return Err("Envoi du webhook sortant annulé.".into()),
                result = request.send() => result,
            }
        }
        None => request.send().await,
    }
    .map_err(|error| format!("Webhook sortant injoignable ({url}) : {error}"))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .unwrap_or_default()
        .chars()
        .take(500)
        .collect::<String>();
    Ok(OutgoingWebhookResult {
        status_code: status.as_u16(),
        ok: status.is_success(),
        duration_ms: started.elapsed().as_millis() as i64,
        body,
    })
}

pub fn webhook_token_account(automation_id: &str) -> String {
    format!("webhook/{automation_id}")
}

pub fn generate_webhook_token(automation_id: &str) -> Result<String, String> {
    let token = glm_server::generate_token();
    crate::secrets::store(
        &webhook_token_account(automation_id),
        &format!("GLM Desktop — jeton webhook ({automation_id})"),
        &token,
    )?;
    Ok(token)
}

pub fn clear_webhook_token(automation_id: &str) -> Result<(), String> {
    crate::secrets::delete(&webhook_token_account(automation_id))
}

pub fn webhook_token_configured(automation_id: &str) -> bool {
    crate::secrets::load(&webhook_token_account(automation_id))
        .ok()
        .flatten()
        .is_some_and(|value| !value.trim().is_empty())
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right.iter())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

fn header_token(headers: &HeaderMap) -> Option<String> {
    let raw = headers
        .get("x-glm-token")
        .or_else(|| headers.get("authorization"))?
        .to_str()
        .ok()?
        .trim();
    if raw.is_empty() {
        return None;
    }
    Some(
        raw.strip_prefix("Bearer ")
            .or_else(|| raw.strip_prefix("bearer "))
            .unwrap_or(raw)
            .trim()
            .to_string(),
    )
}

/// Vérifie un jeton webhook en temps constant (exposé pour les tests).
pub fn verify_webhook_token(expected: &str, provided: &str) -> bool {
    !expected.trim().is_empty() && constant_time_eq(expected.as_bytes(), provided.as_bytes())
}

/// Notifie les automatisations déclenchées par la fin d'une mission.
pub fn notify_mission_finished(
    app: &AppHandle,
    state: &AppState,
    mission: &crate::mission_runtime::MissionState,
) {
    let Ok(automations) = state.db.list_automations() else {
        return;
    };
    let mut context = format!(
        "Mission « {} » terminée avec le statut {} (dépôt {}).\nObjectif : {}\nRapport :\n{}",
        mission.id,
        mission.status,
        mission.repo,
        mission.goal,
        mission
            .report
            .as_deref()
            .unwrap_or("(aucun rapport)")
            .chars()
            .take(2500)
            .collect::<String>()
    );
    if context.chars().count() > 3200 {
        context = context.chars().take(3200).collect();
    }
    for automation in automations
        .into_iter()
        .filter(|automation| automation.enabled && automation.trigger_kind == "mission")
    {
        let matches = match parse_trigger(&automation.trigger_kind, &automation.trigger_config) {
            Ok(TriggerSpec::Mission { status }) => status == "any" || status == mission.status,
            _ => false,
        };
        if !matches {
            continue;
        }
        if let Err(error) = state.automation.run_now_with_trigger(
            state,
            app,
            &automation.id,
            "mission",
            Some(context.clone()),
        ) {
            eprintln!("AUTOMATION_MISSION_TRIGGER_ERROR={error}");
        }
    }
}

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
    let provider = crate::commands_providers::resolve_provider_cached(state, &provider_id).ok()?;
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

    #[test]
    fn webhook_and_mission_triggers_validate_and_tokens_compare_safely() {
        assert_eq!(
            parse_trigger("webhook", &serde_json::json!({})).expect("webhook"),
            TriggerSpec::Webhook
        );
        assert_eq!(
            parse_trigger("mission", &serde_json::json!({"status": "done"})).expect("mission"),
            TriggerSpec::Mission {
                status: "done".into()
            }
        );
        assert_eq!(
            parse_trigger("mission", &serde_json::json!({})).expect("mission any"),
            TriggerSpec::Mission {
                status: "any".into()
            }
        );
        assert!(parse_trigger("mission", &serde_json::json!({"status": "bizarre"})).is_err());
        assert!(verify_webhook_token("secret", "secret"));
        assert!(!verify_webhook_token("secret", "autre"));
        assert!(!verify_webhook_token("", ""));
        assert_eq!(
            webhook_url(38761, "auto-1"),
            "http://127.0.0.1:38761/webhook/auto-1"
        );
    }

    #[test]
    fn webhook_rate_limiter_enforces_window_and_resets_after_expiry() {
        let limiter = WebhookRateLimiter::new(2, Duration::from_secs(60));
        let now = Instant::now();
        assert!(limiter.allow_at("auto-1", now));
        assert!(limiter.allow_at("auto-1", now));
        assert!(!limiter.allow_at("auto-1", now));
        assert!(limiter.allow_at("auto-2", now));
        assert!(limiter.allow_at("auto-1", now + Duration::from_secs(61)));
    }

    #[test]
    fn webhook_payload_is_parsed_bounded_sanitized_and_redacted() {
        assert_eq!(parse_webhook_payload(&Bytes::new()).expect("vide"), None);
        let payload = parse_webhook_payload(&Bytes::from_static(
            br#"{"event":"push","token":"sk-secret-1234567890","nested":{"a":1}}"#,
        ))
        .expect("payload")
        .expect("contexte");
        assert!(payload.contains("\"event\":\"push\""));
        assert!(!payload.contains("sk-secret-1234567890"), "{payload}");
        assert!(parse_webhook_payload(&Bytes::from_static(b"{pas un json")).is_err());
        let huge = format!("{{\"data\":\"{}\"}}", "x".repeat(10_000));
        let bounded = parse_webhook_payload(&Bytes::from(huge))
            .expect("borné")
            .expect("contexte");
        assert!(bounded.chars().count() <= WEBHOOK_PAYLOAD_CONTEXT_CHARS);
    }

    #[test]
    fn webhook_conditions_are_evaluated_on_json_payload() {
        let config = serde_json::json!({
            "conditions": [
                { "path": "event", "op": "equals", "value": "push" },
                { "path": "repository.full_name", "op": "startsWith", "value": "actionazero/" },
                { "path": "ref", "op": "contains", "value": "main" },
                { "path": "pusher", "op": "exists" }
            ]
        });
        let matching = serde_json::json!({
            "event": "push",
            "repository": { "full_name": "actionazero/glm-desktop" },
            "ref": "refs/heads/main",
            "pusher": "azero"
        });
        assert_eq!(
            evaluate_webhook_conditions(&config, Some(&matching)).expect("eval"),
            None
        );
        let mismatch = serde_json::json!({
            "event": "pull_request",
            "repository": { "full_name": "actionazero/glm-desktop" },
            "ref": "refs/heads/main",
            "pusher": "azero"
        });
        let reason = evaluate_webhook_conditions(&config, Some(&mismatch))
            .expect("eval")
            .expect("ignored");
        assert!(reason.contains("event equals push"));
        assert!(evaluate_webhook_conditions(&config, None)
            .expect("eval")
            .expect("ignored")
            .contains("payload"));
        assert!(parse_webhook_conditions(&serde_json::json!({
            "conditions": [{ "path": "event", "op": "inconnu", "value": "x" }]
        }))
        .is_err());
    }
    #[test]
    fn validates_outgoing_webhook_urls_and_timeouts() {
        assert_eq!(
            validate_outgoing_url(" https://example.test/hook?x=1 ").expect("url"),
            "https://example.test/hook?x=1"
        );
        assert!(validate_outgoing_url("http://127.0.0.1:9000/hook").is_ok());
        assert!(validate_outgoing_url("ftp://example.test/hook").is_err());
        assert!(validate_outgoing_url("javascript:alert(1)").is_err());
        assert!(validate_outgoing_url("").is_err());
        assert!(
            validate_outgoing_url(&format!("https://example.test/{}", "a".repeat(2048))).is_err()
        );
        assert_eq!(outgoing_timeout(&json!({})), 10);
        assert_eq!(outgoing_timeout(&json!({ "timeoutSec": 120 })), 30);
        assert_eq!(outgoing_timeout(&json!({ "timeoutSec": 0 })), 1);
        assert_eq!(
            sanitized_url_for_audit("https://user:pass@example.test:8443/hook?token=secret#frag")
                .as_deref(),
            Some("https://example.test:8443/hook")
        );
        assert_eq!(outgoing_token_account("abc"), "automation-outgoing/abc");
    }
}
