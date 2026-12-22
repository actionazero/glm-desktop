//! Exécution de la flotte : worktrees isolés, processus d'agents, diffs.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glm_agents::{
    builtins, compute_diff, display_line, normalize_provider_base, prepare_worktree,
    resolve_fleet_target, AgentSpec, EndpointMode, EndpointPlan, EndpointProtocol, EndpointTarget,
    FleetMode, OutputFormat, DEFAULT_TIMEOUT_SECS,
};
use glm_memory::{AgentRun, FleetTask, FleetTaskInput};
use glm_meter::{estimate_prices, upstream_origin, MeteringProxy, ProxyRoute};
use tauri::{AppHandle, Emitter, Runtime};

use crate::fleet_planner::{
    broadcast_tasks, planned_from_stored, retry_prompt_from_stored, DagState, FleetPlan,
    PlannedTask, TaskOutcome,
};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::state::AppState;

pub const EVENT_UPDATE: &str = "fleet://update";
pub const EVENT_TASK: &str = "fleet://task";
pub const EVENT_REPLAN: &str = "fleet://replan";
const MAX_OUTPUT_CHARS: usize = 150_000;
const FLUSH_INTERVAL: Duration = Duration::from_millis(800);

/// Notification de fin d'une tâche planifiée vers l'ordonnanceur DAG.
struct TaskCompletion {
    task_id: String,
    status: String,
    summary: String,
    diff: String,
}

/// Lien entre une exécution d'agent et sa tâche `fleet_tasks`.
struct TaskLink {
    mission_id: String,
    task_id: String,
    sender: mpsc::UnboundedSender<TaskCompletion>,
}

/// Suivi des exécutions en cours (jetons d'annulation).
#[derive(Default)]
pub struct FleetManager {
    cancels: Mutex<HashMap<String, CancellationToken>>,
    /// Verrous par dossier : en mode direct, un seul agent écrit à la fois.
    direct_locks: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

impl FleetManager {
    pub fn insert(&self, run_id: String, token: CancellationToken) {
        if let Ok(mut cancels) = self.cancels.lock() {
            cancels.insert(run_id, token);
        }
    }

    pub fn cancel(&self, run_id: &str) -> bool {
        self.cancels
            .lock()
            .ok()
            .and_then(|cancels| cancels.get(run_id).cloned())
            .map(|token| {
                token.cancel();
                true
            })
            .unwrap_or(false)
    }

    pub fn cancel_all(&self) {
        if let Ok(cancels) = self.cancels.lock() {
            for token in cancels.values() {
                token.cancel();
            }
        }
    }

    pub fn remove(&self, run_id: &str) {
        if let Ok(mut cancels) = self.cancels.lock() {
            cancels.remove(run_id);
        }
    }

    /// Verrou FIFO partagé par dossier (mode direct sans git).
    pub fn direct_lock(&self, repo: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut locks = self
            .direct_locks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        locks
            .entry(repo.to_string())
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }
}

/// Clé de réglage : identifiants des agents désactivés dans la flotte.
pub const DISABLED_AGENTS_KEY: &str = "fleet.disabledAgents";

/// Réglage du replan adaptatif après échec d'une tâche (ON par défaut).
pub fn auto_replan_enabled(db: &glm_memory::Db) -> bool {
    db.get_setting("fleet.autoReplan")
        .ok()
        .flatten()
        .map(|value| value.trim() != "false")
        .unwrap_or(true)
}

/// Endpoint choisi pour un agent (fournisseur + modèle optionnel).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentEndpointConfig {
    pub provider_id: String,
    #[serde(default)]
    pub model: Option<String>,
}

/// Clé de réglage de l'endpoint d'un agent.
pub fn endpoint_config_key(agent_id: &str) -> String {
    format!("fleet.agentEndpoint.{agent_id}")
}

/// Statut persistant de la sonde réelle d'un agent (`glm doctor agents --deep`).
pub fn agent_probe_status(
    state: &AppState,
    agent_id: &str,
) -> Option<glm_agents::AgentProbeStatus> {
    let key = format!("{}{agent_id}", glm_agents::AGENT_PROBE_KEY_PREFIX);
    let raw = state.db.get_setting(&key).ok().flatten()?;
    serde_json::from_str::<glm_agents::AgentProbeStatus>(&raw).ok()
}

/// Agents désactivés dans la flotte (persistés en réglage).
pub fn disabled_agents(state: &AppState) -> Vec<String> {
    state
        .db
        .get_setting(DISABLED_AGENTS_KEY)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
        .unwrap_or_default()
}

/// Enregistre la liste des agents désactivés.
pub fn set_disabled_agents(state: &AppState, ids: &[String]) -> Result<(), String> {
    let mut unique: Vec<String> = Vec::new();
    for id in ids {
        if !unique.contains(id) {
            unique.push(id.clone());
        }
    }
    let payload = serde_json::to_string(&unique).map_err(|error| error.to_string())?;
    state
        .db
        .set_setting(DISABLED_AGENTS_KEY, &payload)
        .map_err(|error| error.to_string())
}

/// Endpoint configuré pour un agent, s'il existe.
pub fn agent_endpoint(state: &AppState, agent_id: &str) -> Option<AgentEndpointConfig> {
    let raw = state
        .db
        .get_setting(&endpoint_config_key(agent_id))
        .ok()
        .flatten()?;
    serde_json::from_str::<AgentEndpointConfig>(&raw)
        .ok()
        .filter(|config| !config.provider_id.trim().is_empty())
}

/// Enregistre (ou efface) l'endpoint d'un agent.
pub fn set_agent_endpoint(
    state: &AppState,
    agent_id: &str,
    provider_id: Option<&str>,
    model: Option<&str>,
) -> Result<(), String> {
    let key = endpoint_config_key(agent_id);
    let provider = provider_id.map(str::trim).filter(|value| !value.is_empty());
    let Some(provider) = provider else {
        // Effacement : valeur vide, ignorée par `agent_endpoint`.
        return state
            .db
            .set_setting(&key, "")
            .map_err(|error| error.to_string());
    };
    let model = model
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let payload = serde_json::to_string(&AgentEndpointConfig {
        provider_id: provider.to_string(),
        model,
    })
    .map_err(|error| error.to_string())?;
    state
        .db
        .set_setting(&key, &payload)
        .map_err(|error| error.to_string())
}

/// Construit la cible d'endpoint (URL normalisée, clé Secret Service, modèle
/// et protocole du provider) pour un agent routable.
fn endpoint_target(state: &AppState, config: &AgentEndpointConfig) -> Option<EndpointTarget> {
    let provider = state
        .db
        .get_provider(&config.provider_id)
        .ok()
        .flatten()
        .filter(|provider| !provider.base_url.trim().is_empty())?;
    let protocol =
        EndpointProtocol::from_str(&provider.protocol).unwrap_or(EndpointProtocol::Openai);
    let base_url = normalize_provider_base(&provider.protocol, &provider.base_url);
    let api_key = crate::secrets::load(&provider.id).ok().flatten();
    Some(EndpointTarget {
        base_url,
        api_key,
        model: config.model.clone(),
        protocol,
        provider_id: Some(provider.id),
    })
}

/// Construit le plan d'injection d'endpoint d'un agent à partir du fournisseur
/// configuré. La clé API est lue dans le Secret Service, jamais persistée ici.
#[cfg(test)]
pub fn endpoint_plan(
    state: &AppState,
    spec: &AgentSpec,
    existing: Option<&str>,
) -> Option<EndpointPlan> {
    let binding = spec.endpoint.as_ref()?;
    let config = agent_endpoint(state, &spec.id)?;
    let target = endpoint_target(state, &config)?;
    if !binding.protocols.contains(&target.protocol) {
        return None;
    }
    let plan = binding.apply(&target, existing);
    if plan.is_empty() {
        None
    } else {
        Some(plan)
    }
}

struct ProxiedEndpointPlan {
    plan: EndpointPlan,
    proxy: Option<MeteringProxy>,
}

/// Variante de `endpoint_plan` pour l'exécution réelle : l'endpoint de l'agent
/// passe par un proxy local de comptage (jetons/coût), sans modifier le
/// provider configuré ni journaliser la clé API.
fn endpoint_plan_proxied(
    state: &AppState,
    spec: &AgentSpec,
    existing: Option<&str>,
) -> Result<Option<ProxiedEndpointPlan>, String> {
    let Some(binding) = spec.endpoint.as_ref() else {
        return Ok(None);
    };
    let Some(config) = agent_endpoint(state, &spec.id) else {
        return Ok(None);
    };
    let Some(target) = endpoint_target(state, &config) else {
        return Ok(None);
    };
    if !binding.protocols.contains(&target.protocol) {
        return Ok(None);
    }
    // Hermes est le seul agent à plan persistant (gateway partagé) : un proxy
    // éphémère par run casserait les runs suivants, on le laisse en direct.
    let proxy = if binding.mode == EndpointMode::Hermes {
        None
    } else {
        Some(MeteringProxy::start()?)
    };
    let target_base = if let Some(proxy) = &proxy {
        let origin = upstream_origin(&target.base_url);
        let (price_in, price_out) = match estimate_prices(target.model.as_deref()) {
            Some((input, output)) => (Some(input), Some(output)),
            None => (None, None),
        };
        proxy.set_route(ProxyRoute {
            openrouter: origin.contains("openrouter.ai"),
            upstream_origin: origin,
            protocol: target.protocol,
            price_in,
            price_out,
        });
        proxy.base_url_for(&target.base_url)
    } else {
        target.base_url.clone()
    };
    let proxied_target = EndpointTarget {
        base_url: target_base,
        api_key: target.api_key,
        model: target.model,
        protocol: target.protocol,
        provider_id: target.provider_id,
    };
    let plan = binding.apply(&proxied_target, existing);
    if plan.is_empty() {
        return Ok(None);
    }
    Ok(Some(ProxiedEndpointPlan { plan, proxy }))
}

/// Résumé du fournisseur/modèle effectivement routés pour un agent (badge de
/// run). `None` si l'agent n'est pas routable ou n'a pas de fournisseur valide.
pub fn effective_endpoint(
    state: &AppState,
    spec: &AgentSpec,
) -> Option<(String, String, Option<String>)> {
    let binding = spec.endpoint.as_ref()?;
    let config = agent_endpoint(state, &spec.id)?;
    let provider = state
        .db
        .get_provider(&config.provider_id)
        .ok()
        .flatten()
        .filter(|provider| !provider.base_url.trim().is_empty())?;
    let protocol =
        EndpointProtocol::from_str(&provider.protocol).unwrap_or(EndpointProtocol::Openai);
    if !binding.protocols.contains(&protocol) {
        return None;
    }
    Some((provider.id, provider.name, config.model))
}

/// Crée le dossier temporaire du run et matérialise les fichiers de
/// configuration générés (mode 0600), en remplaçant `{GLM_FLEET_DIR}`.
fn materialize_endpoint_plan(
    plan: &mut EndpointPlan,
    run_id: &str,
) -> Result<Option<PathBuf>, String> {
    if plan.files.is_empty() {
        return Ok(None);
    }
    let directory = if plan.persistent {
        persistent_hermes_home()
    } else {
        std::env::temp_dir().join(format!("glm-fleet-{run_id}"))
    };
    let cleanup = |directory: &Path| {
        if !plan.persistent {
            let _ = std::fs::remove_dir_all(directory);
        }
    };
    if let Err(error) = std::fs::create_dir_all(&directory) {
        return Err(format!("dossier de configuration : {error}"));
    }
    let _ = std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700));
    let text_dir = directory.to_string_lossy().into_owned();
    for file in &plan.files {
        let relative = Path::new(&file.name);
        let valid = !file.name.is_empty()
            && !relative.is_absolute()
            && relative
                .components()
                .all(|component| matches!(component, std::path::Component::Normal(_)));
        if !valid {
            cleanup(&directory);
            return Err(format!("nom de fichier invalide : {}", file.name));
        }
        let path = directory.join(relative);
        if let Some(parent) = path.parent() {
            if parent != directory {
                if let Err(error) = std::fs::create_dir_all(parent) {
                    cleanup(&directory);
                    return Err(format!("dossier de configuration : {error}"));
                }
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
        }
        let content = file.content.replace(glm_agents::FLEET_DIR_TOKEN, &text_dir);
        let mut handle = match OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(file.mode)
            .open(&path)
        {
            Ok(handle) => handle,
            Err(error) => {
                cleanup(&directory);
                return Err(format!("écriture de {} : {error}", file.name));
            }
        };
        if let Err(error) = handle.write_all(content.as_bytes()) {
            cleanup(&directory);
            return Err(format!("écriture de {} : {error}", file.name));
        }
        drop(handle);
        if let Err(error) =
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(file.mode))
        {
            cleanup(&directory);
            return Err(format!("permissions de {} : {error}", file.name));
        }
    }
    for (_, value) in &mut plan.env {
        *value = value.replace(glm_agents::FLEET_DIR_TOKEN, &text_dir);
    }
    for value in &mut plan.pre_args {
        *value = value.replace(glm_agents::FLEET_DIR_TOKEN, &text_dir);
    }
    for value in &mut plan.args {
        *value = value.replace(glm_agents::FLEET_DIR_TOKEN, &text_dir);
    }
    if plan.persistent {
        Ok(None)
    } else {
        Ok(Some(directory))
    }
}

/// Dossier persistant (cache applicatif) du profil Hermes isolé.
fn persistent_hermes_home() -> PathBuf {
    if let Some(custom) = std::env::var_os("GLM_FLEET_HOME") {
        let path = PathBuf::from(custom);
        if path.is_absolute() {
            return path;
        }
    }
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("glm-desktop").join("fleet").join("hermes")
}

/// Prépare un worktree par agent puis lance les processus en parallèle.
/// Tente d'abord un plan DAG via le provider courant ; en cas d'échec du
/// planificateur (absence de provider, JSON invalide ×2), retombe sur le
/// broadcast historique vers les agents sélectionnés.
pub async fn start_fleet<R: Runtime>(
    app: AppHandle<R>,
    state: &AppState,
    repo: &str,
    task: &str,
    agents: &[String],
    planner_provider_id: Option<&str>,
    planner_model: Option<&str>,
) -> Result<Vec<AgentRun>, String> {
    let task = task.trim();
    if task.is_empty() {
        return Err("La mission est vide.".into());
    }
    crate::commands::ensure_budget(&state.db, false)?;

    let mut specs = Vec::new();
    for agent in agents {
        let spec = resolve_agent(state, agent)?;
        if disabled_agents(state).contains(&spec.id) {
            return Err(format!(
                "L'agent {} est désactivé dans la flotte : réactivez-le dans « Gérer les agents ».",
                spec.name
            ));
        }
        specs.push(spec);
    }
    if specs.is_empty() {
        return Err("Sélectionnez au moins un agent.".into());
    }

    let (root, mode) = resolve_fleet_target(Path::new(repo)).map_err(|error| error.to_string())?;
    let root_text = root.to_string_lossy().into_owned();
    let agent_ids: Vec<String> = specs.iter().map(|spec| spec.id.clone()).collect();
    let mission_id = uuid::Uuid::new_v4().to_string();
    let session_id = state
        .active_session
        .lock()
        .ok()
        .and_then(|session| session.clone());

    // Planificateur LLM : provider courant de la session (ou paramètres UI).
    let plan = match crate::fleet_planner::resolve_planner_target(
        state,
        planner_provider_id,
        planner_model,
    )
    .await
    {
        Some((provider, provider_id, model)) => {
            let provider = crate::llm_meter::metered_provider(
                provider,
                state.db.clone(),
                "planner",
                Some(mission_id.clone()),
                session_id.clone(),
                provider_id,
            );
            let options =
                crate::fleet_planner::planner_sampling_options(provider.as_ref(), &state.db);
            crate::fleet_planner::plan_mission_with_provider_options(
                provider.as_ref(),
                &model,
                task,
                &root_text,
                &agent_ids,
                options,
            )
            .await
            .ok()
        }
        None => None,
    };

    if let Some(plan) = plan {
        for (position, planned) in plan.tasks.iter().enumerate() {
            state
                .db
                .insert_fleet_task(&FleetTaskInput {
                    run_id: mission_id.clone(),
                    task_id: planned.id.clone(),
                    agent_id: planned.agent_id.clone(),
                    prompt: planned.prompt.clone(),
                    depends_on: planned.depends_on.clone(),
                    files_scope: planned.files_scope.clone(),
                    acceptance: planned.acceptance.clone(),
                    repo: root_text.clone(),
                    mode: mode.as_str().to_string(),
                    position: position as i64,
                })
                .map_err(|error| error.to_string())?;
        }
        spawn_mission_scheduler(
            app,
            state.clone(),
            mission_id,
            task.to_string(),
            plan,
            root,
            root_text.clone(),
            mode,
            agent_ids.clone(),
            planner_provider_id.map(str::to_string),
            planner_model.map(str::to_string),
        );
        return Ok(Vec::new());
    }

    // Fallback broadcast historique : une mission identique par agent.
    let mut runs = Vec::new();
    for (spec, planned) in specs.into_iter().zip(broadcast_tasks(task, &agent_ids)) {
        let run = state
            .db
            .create_agent_run(&root_text, &spec.id, &planned.prompt, "", "", mode.as_str())
            .map_err(|error| error.to_string())?;

        if mode == FleetMode::Worktree {
            let worktree = match prepare_worktree(&root, &run.id) {
                Ok(worktree) => worktree,
                Err(error) => {
                    let _ = state.db.delete_agent_run(&run.id);
                    return Err(format!(
                        "Impossible de créer le worktree pour {} : {error}",
                        spec.name
                    ));
                }
            };
            state
                .db
                .set_agent_run_worktree(&run.id, &worktree.path.to_string_lossy(), &worktree.branch)
                .map_err(|error| error.to_string())?;
        }
        if let Some((provider_id, provider_name, model)) = effective_endpoint(state, &spec) {
            state
                .db
                .set_agent_run_endpoint(
                    &run.id,
                    Some(&provider_id),
                    Some(&provider_name),
                    model.as_deref(),
                )
                .map_err(|error| error.to_string())?;
        }

        let run = state
            .db
            .get_agent_run(&run.id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "Exécution introuvable.".to_string())?;

        spawn_run(app.clone(), state.clone(), run.clone(), spec, mode, None);
        runs.push(run);
    }

    Ok(runs)
}

fn emit_fleet_task<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    mission_id: &str,
    task_id: &str,
) {
    if let Ok(Some(task)) = state.db.get_fleet_task(mission_id, task_id) {
        let _ = app.emit(EVENT_TASK, task);
    }
}

fn summarize_output(output: &str) -> String {
    let trimmed = output.trim();
    if trimmed.chars().count() <= 2000 {
        trimmed.to_string()
    } else {
        let tail: String = trimmed
            .chars()
            .rev()
            .take(2000)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("[…]\n{tail}")
    }
}

fn complete_linked_task<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    link: Option<&TaskLink>,
    status: &str,
    output: &str,
    diff: &str,
) {
    let Some(link) = link else {
        return;
    };
    let task_status = if status == "done" { "done" } else { "failed" };
    let summary = summarize_output(output);
    let _ =
        state
            .db
            .finish_fleet_task(&link.mission_id, &link.task_id, task_status, &summary, diff);
    emit_fleet_task(app, state, &link.mission_id, &link.task_id);
    let _ = link.sender.send(TaskCompletion {
        task_id: link.task_id.clone(),
        status: task_status.to_string(),
        summary,
        diff: diff.to_string(),
    });
}

#[allow(clippy::too_many_arguments)]
fn launch_planned_task<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    mission_id: &str,
    planned: &PlannedTask,
    effective_prompt: &str,
    root: &Path,
    mode: FleetMode,
    sender: mpsc::UnboundedSender<TaskCompletion>,
) -> Result<AgentRun, String> {
    let spec = resolve_agent(state, &planned.agent_id)?;
    if disabled_agents(state).contains(&spec.id) {
        return Err(format!(
            "L'agent {} est désactivé dans la flotte.",
            spec.name
        ));
    }
    let root_text = root.to_string_lossy().into_owned();
    let run = state
        .db
        .create_agent_run(
            &root_text,
            &spec.id,
            effective_prompt,
            "",
            "",
            mode.as_str(),
        )
        .map_err(|error| error.to_string())?;
    if mode == FleetMode::Worktree {
        let worktree = match prepare_worktree(root, &run.id) {
            Ok(worktree) => worktree,
            Err(error) => {
                let _ = state.db.delete_agent_run(&run.id);
                return Err(format!(
                    "Impossible de créer le worktree pour {} : {error}",
                    spec.name
                ));
            }
        };
        state
            .db
            .set_agent_run_worktree(&run.id, &worktree.path.to_string_lossy(), &worktree.branch)
            .map_err(|error| error.to_string())?;
    }
    if let Some((provider_id, provider_name, model)) = effective_endpoint(state, &spec) {
        state
            .db
            .set_agent_run_endpoint(
                &run.id,
                Some(&provider_id),
                Some(&provider_name),
                model.as_deref(),
            )
            .map_err(|error| error.to_string())?;
    }
    let run = state
        .db
        .get_agent_run(&run.id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Exécution introuvable.".to_string())?;
    state
        .db
        .set_fleet_task_running(mission_id, &planned.id, Some(&run.id))
        .map_err(|error| error.to_string())?;
    emit_fleet_task(app, state, mission_id, &planned.id);
    let link = Some(TaskLink {
        mission_id: mission_id.to_string(),
        task_id: planned.id.clone(),
        sender,
    });
    spawn_run(app.clone(), state.clone(), run.clone(), spec, mode, link);
    Ok(run)
}

#[allow(clippy::too_many_arguments)]
fn spawn_mission_scheduler<R: Runtime>(
    app: AppHandle<R>,
    state: AppState,
    mission_id: String,
    mission: String,
    plan: FleetPlan,
    root: PathBuf,
    root_text: String,
    mode: FleetMode,
    agent_ids: Vec<String>,
    planner_provider_id: Option<String>,
    planner_model: Option<String>,
) {
    tauri::async_runtime::spawn(async move {
        let mut replanned = false;
        let mut dag = match DagState::new(plan) {
            Ok(dag) => dag,
            Err(error) => {
                if let Ok(tasks) = state.db.list_fleet_tasks(Some(&mission_id)) {
                    for task in tasks {
                        let _ = state.db.finish_fleet_task(
                            &mission_id,
                            &task.task_id,
                            "failed",
                            &error,
                            "",
                        );
                        emit_fleet_task(&app, &state, &mission_id, &task.task_id);
                    }
                }
                return;
            }
        };
        let (sender, mut receiver) = mpsc::unbounded_channel::<TaskCompletion>();
        loop {
            for blocked in dag.fail_blocked_tasks() {
                let _ = state.db.finish_fleet_task(
                    &mission_id,
                    &blocked,
                    "failed",
                    "Dépendance en échec : tâche non exécutée.",
                    "",
                );
                emit_fleet_task(&app, &state, &mission_id, &blocked);
            }
            let ready = dag.next_for_mode(mode);
            for planned in ready {
                let prompt = dag
                    .prompt_for(&planned.id)
                    .unwrap_or_else(|| planned.prompt.clone());
                if let Err(error) = launch_planned_task(
                    &app,
                    &state,
                    &mission_id,
                    &planned,
                    &prompt,
                    &root,
                    mode,
                    sender.clone(),
                ) {
                    dag.mark_failed(&planned.id);
                    let _ =
                        state
                            .db
                            .finish_fleet_task(&mission_id, &planned.id, "failed", &error, "");
                    emit_fleet_task(&app, &state, &mission_id, &planned.id);
                }
            }
            if dag.has_running() {
                match receiver.recv().await {
                    Some(completion) => {
                        if completion.status == "done" {
                            dag.mark_done(
                                &completion.task_id,
                                TaskOutcome {
                                    summary: completion.summary,
                                    diff: completion.diff,
                                },
                            );
                        } else {
                            dag.mark_failed(&completion.task_id);
                            let has_dependents = dag.has_pending_dependents(&completion.task_id);
                            let auto_replan = auto_replan_enabled(&state.db);
                            if auto_replan && !replanned && has_dependents {
                                // Un seul replan par mission, même si l'appel échoue.
                                replanned = true;
                                let request = dag.replan_request(
                                    &mission,
                                    &root_text,
                                    &agent_ids,
                                    &completion.task_id,
                                    &completion.summary,
                                );
                                if let Some((_provider, provider_id, model)) =
                                    crate::fleet_planner::resolve_planner_target(
                                        &state,
                                        planner_provider_id.as_deref(),
                                        planner_model.as_deref(),
                                    )
                                    .await
                                {
                                    if let Ok(new_plan) = crate::missions::replan_for_mission(
                                        &state,
                                        &request,
                                        Some((provider_id.as_str(), model.as_str())),
                                        Some(&mission_id),
                                    )
                                    .await
                                    {
                                        let replan_tasks: Vec<glm_memory::FleetReplanTask> =
                                            new_plan
                                                .tasks
                                                .iter()
                                                .map(|task| glm_memory::FleetReplanTask {
                                                    task_id: task.id.clone(),
                                                    agent_id: task.agent_id.clone(),
                                                    prompt: task.prompt.clone(),
                                                    depends_on: task.depends_on.clone(),
                                                })
                                                .collect();
                                        let new_tasks = new_plan.tasks.clone();
                                        match dag.apply_replan(new_plan) {
                                            Ok(replaced) => {
                                                for task_id in replaced {
                                                    let _ = state.db.finish_fleet_task(
                                                        &mission_id,
                                                        &task_id,
                                                        "failed",
                                                        "Remplacée par le replan adaptatif.",
                                                        "",
                                                    );
                                                    emit_fleet_task(
                                                        &app,
                                                        &state,
                                                        &mission_id,
                                                        &task_id,
                                                    );
                                                }
                                                let existing = state
                                                    .db
                                                    .list_fleet_tasks(Some(&mission_id))
                                                    .unwrap_or_default();
                                                let start_position = existing
                                                    .iter()
                                                    .map(|task| task.position)
                                                    .max()
                                                    .unwrap_or(-1)
                                                    + 1;
                                                if let Ok(replan) = state.db.add_fleet_replan(
                                                    &mission_id,
                                                    &completion.task_id,
                                                    &completion.summary,
                                                    &replan_tasks,
                                                ) {
                                                    let _ = app.emit(EVENT_REPLAN, replan);
                                                } else {
                                                    eprintln!(
                                                        "Replan non persisté pour la mission {mission_id}"
                                                    );
                                                }
                                                for (planned, position) in
                                                    new_tasks.into_iter().zip(start_position..)
                                                {
                                                    match state.db.insert_fleet_task(
                                                        &FleetTaskInput {
                                                            run_id: mission_id.clone(),
                                                            task_id: planned.id.clone(),
                                                            agent_id: planned.agent_id.clone(),
                                                            prompt: planned.prompt.clone(),
                                                            depends_on: planned.depends_on.clone(),
                                                            files_scope: planned.files_scope.clone(),
                                                            acceptance: planned.acceptance.clone(),
                                                            repo: root_text.clone(),
                                                            mode: mode.as_str().to_string(),
                                                            position,
                                                        },
                                                    ) {
                                                        Ok(_) => emit_fleet_task(
                                                            &app, &state, &mission_id,
                                                            &planned.id,
                                                        ),
                                                        Err(error) => eprintln!(
                                                            "Tâche replanifiée non persistée : {error}"
                                                        ),
                                                    }
                                                }
                                            }
                                            Err(error) => {
                                                eprintln!("Replan rejeté : {error}");
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    None => break,
                }
            } else if dag.is_finished() {
                break;
            } else {
                let remaining: Vec<String> = dag
                    .plan
                    .tasks
                    .iter()
                    .filter(|task| dag.status(&task.id) == Some("pending"))
                    .map(|task| task.id.clone())
                    .collect();
                if remaining.is_empty() {
                    break;
                }
                for task_id in remaining {
                    dag.mark_failed(&task_id);
                    let _ = state.db.finish_fleet_task(
                        &mission_id,
                        &task_id,
                        "failed",
                        "Dépendances non satisfaites.",
                        "",
                    );
                    emit_fleet_task(&app, &state, &mission_id, &task_id);
                }
                break;
            }
        }
    });
}

/// Relance isolée d'une tâche : réutilise les résumés/diffs stockés des
/// dépendances en lecture seule, sans réexécuter ces dernières.
pub fn retry_fleet_task<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    mission_id: &str,
    task_id: &str,
) -> Result<FleetTask, String> {
    let stored = state
        .db
        .list_fleet_tasks(Some(mission_id))
        .map_err(|error| error.to_string())?;
    let target = stored
        .iter()
        .find(|task| task.task_id == task_id)
        .ok_or_else(|| format!("Tâche introuvable : {task_id}"))?;
    if target.status == "running" || target.status == "pending" {
        return Err("Cette tâche est déjà en cours ou en attente.".into());
    }
    let prompt = retry_prompt_from_stored(&stored, task_id)?;
    let planned = planned_from_stored(target);
    let mode = if target.mode == "direct" {
        FleetMode::Direct
    } else {
        FleetMode::Worktree
    };
    let (sender, _receiver) = mpsc::unbounded_channel::<TaskCompletion>();
    launch_planned_task(
        app,
        state,
        mission_id,
        &planned,
        &prompt,
        Path::new(&target.repo),
        mode,
        sender,
    )?;
    state
        .db
        .get_fleet_task(mission_id, task_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Tâche introuvable après relance.".into())
}

/// Convertit un profil SQLite en spécification d'agent.
pub fn custom_spec(custom: &glm_memory::CustomAgent) -> AgentSpec {
    let env: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&custom.env).unwrap_or_default();
    AgentSpec::custom(
        custom.id.clone(),
        custom.name.clone(),
        custom.detection_command.clone(),
        custom.command_template.clone(),
        OutputFormat::from_str(&custom.output_format),
        env.into_iter().collect(),
        custom.avatar_seed.clone(),
        custom.doc_url.clone(),
    )
}

/// Résout un identifiant vers un adaptateur intégré ou personnalisé.
pub fn resolve_agent(state: &AppState, id: &str) -> Result<AgentSpec, String> {
    if let Some(custom) = state
        .db
        .get_custom_agent(id)
        .map_err(|error| error.to_string())?
    {
        return Ok(custom_spec(&custom));
    }
    builtins()
        .into_iter()
        .find(|spec| spec.id == id)
        .ok_or_else(|| format!("Agent inconnu : {id}"))
}

fn spawn_run<R: Runtime>(
    app: AppHandle<R>,
    state: AppState,
    run: AgentRun,
    spec: AgentSpec,
    mode: FleetMode,
    link: Option<TaskLink>,
) {
    let cancel = CancellationToken::new();
    state.fleet.insert(run.id.clone(), cancel.clone());

    tauri::async_runtime::spawn(async move {
        // Mode direct : files d'attente séquentielles par dossier non-git.
        let _direct_lock;
        let _direct_guard;
        if mode == FleetMode::Direct {
            _direct_lock = Some(state.fleet.direct_lock(&run.repo));
            _direct_guard = Some(tokio::select! {
                _ = cancel.cancelled() => {
                    let _ = state.db.set_agent_run_status(&run.id, "stopped");
                    emit_run(&app, &state, &run.id);
                    state.fleet.remove(&run.id);
                    complete_linked_task(&app, &state, link.as_ref(), "stopped", "Tâche arrêtée avant exécution.", "");
                    return;
                }
                guard = _direct_lock.as_ref().expect("verrou direct").lock() => guard,
            });
        } else {
            _direct_lock = None;
            _direct_guard = None;
        }

        let _ = state.db.set_agent_run_status(&run.id, "running");
        emit_run(&app, &state, &run.id);

        let working_directory = if mode == FleetMode::Direct {
            run.repo.clone()
        } else {
            run.worktree.clone()
        };
        let (binary, template_args) =
            match spec.build_command(&run.task, &working_directory, DEFAULT_TIMEOUT_SECS) {
                Ok(command) => command,
                Err(error) => {
                    finish(
                        &state,
                        &app,
                        &run,
                        "failed",
                        None,
                        &error.to_string(),
                        link.as_ref(),
                    );
                    return;
                }
            };
        let mut env = spec.env.clone();
        let mut pre_args: Vec<String> = Vec::new();
        let mut post_args: Vec<String> = Vec::new();
        let mut temp_dir: Option<PathBuf> = None;
        let mut run_proxy: Option<MeteringProxy> = None;
        // Endpoint API choisi par l'utilisateur : URL, clé (Secret Service) et
        // modèle injectés dans l'environnement, les arguments ou des fichiers
        // générés en mode 0600 (sans secret en clair), via le proxy local de
        // comptage pour mesurer jetons et coût.
        match endpoint_plan_proxied(&state, &spec, opencode_config(&env).as_deref()) {
            Ok(Some(proxied)) => {
                let ProxiedEndpointPlan { mut plan, proxy } = proxied;
                match materialize_endpoint_plan(&mut plan, &run.id) {
                    Ok(directory) => {
                        temp_dir = directory;
                        run_proxy = proxy;
                    }
                    Err(error) => {
                        finish(
                            &state,
                            &app,
                            &run,
                            "failed",
                            None,
                            &format!("Configuration endpoint impossible : {error}"),
                            link.as_ref(),
                        );
                        return;
                    }
                }
                for (key, value) in plan.env {
                    env.retain(|(candidate, _)| candidate != &key);
                    env.push((key, value));
                }
                pre_args = plan.pre_args;
                post_args = plan.args;
            }
            Ok(None) => {}
            Err(error) => {
                finish(
                    &state,
                    &app,
                    &run,
                    "failed",
                    None,
                    &format!("Proxy de comptage impossible : {error}"),
                    link.as_ref(),
                );
                return;
            }
        }
        if spec.id == "opencode" && opencode_bridge_enabled(&state) {
            if let Ok(executable) = std::env::current_exe() {
                let existing = opencode_config(&env);
                let (key, value) =
                    glm_agents::opencode_bridge_env(&executable, existing.as_deref());
                env.retain(|(candidate, _)| candidate != &key);
                env.push((key, value));
            }
        }
        let mut args = pre_args;
        args.extend(template_args);
        args.extend(post_args);
        let mut command = Command::new(&binary);
        command
            .args(&args)
            .envs(env.iter().map(|(key, value)| (key, value)))
            .current_dir(&working_directory)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                if let Some(directory) = &temp_dir {
                    let _ = std::fs::remove_dir_all(directory);
                }
                let message = format!("Lancement impossible ({binary}) : {error}");
                finish(&state, &app, &run, "failed", None, &message, link.as_ref());
                return;
            }
        };

        let (sender, mut receiver) = mpsc::unbounded_channel::<String>();
        if let Some(stdout) = child.stdout.take() {
            let sender = sender.clone();
            tokio::spawn(read_lines(stdout, sender));
        }
        if let Some(stderr) = child.stderr.take() {
            let sender = sender.clone();
            tokio::spawn(read_lines(stderr, sender));
        }
        drop(sender);

        let mut output = String::new();
        let mut run_cost = 0.0f64;
        let mut stopped = false;
        let mut last_flush = Instant::now();

        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    stopped = true;
                    let _ = child.start_kill();
                    break;
                }
                line = receiver.recv() => {
                    match line {
                        Some(line) => {
                            run_cost += extract_cost(&line);
                            let text = display_line(&line, spec.output_format);
                            if let Some(text) = text {
                                output.push_str(&text);
                                output.push('\n');
                                truncate_output(&mut output);
                            }
                            if last_flush.elapsed() >= FLUSH_INTERVAL {
                                // Écriture SQLite sur le pool bloquant : le verrou
                                // global de la base peut être tenu longtemps quand
                                // l'agent sature le processeur.
                                let db = state.db.clone();
                                let run_id = run.id.clone();
                                let snapshot = output.clone();
                                let _ = tokio::task::spawn_blocking(move || {
                                    db.update_agent_run_output(&run_id, &snapshot)
                                })
                                .await;
                                last_flush = Instant::now();
                            }
                        }
                        None => break,
                    }
                }
            }
        }

        let exit_code = child.wait().await.ok().and_then(|status| status.code());
        let proxied_cost = run_proxy
            .as_ref()
            .map(|proxy| {
                let usage = proxy.usage();
                if usage.requests > 0 && usage.cost_usd > 0.0 {
                    usage.cost_usd
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0);
        if proxied_cost > 0.0 {
            run_cost = proxied_cost;
        }
        drop(run_proxy);
        if let Some(directory) = &temp_dir {
            let _ = std::fs::remove_dir_all(directory);
        }
        let status = if stopped {
            "stopped"
        } else if exit_code == Some(0) {
            "done"
        } else {
            "failed"
        };

        // Clôture bloquante (diff git, écriture SQLite de la sortie complète,
        // notification) : hors du worker tokio, comme le flush de sortie.
        let db = state.db.clone();
        let run_id = run.id.clone();
        let worktree = run.worktree.clone();
        let agent_id = run.agent.clone();
        let output_for_db = output.clone();
        let diff_text = tokio::task::spawn_blocking(move || {
            let diff = if mode == FleetMode::Direct {
                glm_agents::Diff::default()
            } else {
                compute_diff(Path::new(&worktree)).unwrap_or_default()
            };
            let _ = db.finish_agent_run(
                &run_id,
                status,
                exit_code,
                &output_for_db,
                &diff.text,
                diff.files_changed,
                diff.insertions,
                diff.deletions,
                run_cost,
            );
            crate::notifications::notify_if_enabled(
                &db,
                "Agent terminé",
                &format!("{} · {}", agent_label(status), agent_id),
            );
            diff.text
        })
        .await
        .unwrap_or_default();

        complete_linked_task(&app, &state, link.as_ref(), status, &output, &diff_text);
        state.fleet.remove(&run.id);
        emit_run(&app, &state, &run.id);
        let _ = app.emit(crate::commands_costs::EVENT_COST_UPDATE, ());
    });
}

/// Extrait un coût éventuel d'une ligne NDJSON d'agent (`part.cost`,
/// `cost_usd`, `costUsd`, `total_cost_usd`).
fn extract_cost(line: &str) -> f64 {
    fn walk(value: &serde_json::Value, total: &mut f64) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, item) in map {
                    if matches!(
                        key.as_str(),
                        "cost" | "cost_usd" | "costUsd" | "total_cost_usd" | "totalCostUsd"
                    ) {
                        if let Some(value) = item.as_f64() {
                            if value.is_finite() && value > 0.0 {
                                *total += value;
                            }
                        }
                    } else {
                        walk(item, total);
                    }
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    walk(item, total);
                }
            }
            _ => {}
        }
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
        return 0.0;
    };
    let mut total = 0.0;
    walk(&value, &mut total);
    total
}

/// Configuration OpenCode inline déjà présente dans l'environnement, s'il y en a.
fn opencode_config(env: &[(String, String)]) -> Option<String> {
    env.iter()
        .find(|(key, _)| key == glm_agents::OPENCODE_CONFIG_ENV)
        .map(|(_, value)| value.clone())
}

/// Pont MCP web OpenCode activé par défaut ; `integrations.opencodeWebBridge=false`
/// le désactive sans toucher à la configuration globale d'OpenCode.
fn opencode_bridge_enabled(state: &AppState) -> bool {
    state
        .db
        .get_setting("integrations.opencodeWebBridge")
        .ok()
        .flatten()
        .map(|value| value.trim() != "false")
        .unwrap_or(true)
}

fn agent_label(status: &str) -> &str {
    match status {
        "done" => "Mission réussie",
        "stopped" => "Mission arrêtée",
        _ => "Mission en échec",
    }
}

#[allow(clippy::too_many_arguments)]
fn finish<R: Runtime>(
    state: &AppState,
    app: &AppHandle<R>,
    run: &AgentRun,
    status: &str,
    exit_code: Option<i32>,
    output: &str,
    link: Option<&TaskLink>,
) {
    let _ = state
        .db
        .finish_agent_run(&run.id, status, exit_code, output, "", 0, 0, 0, 0.0);
    state.fleet.remove(&run.id);
    emit_run(app, state, &run.id);
    complete_linked_task(app, state, link, status, output, "");
}

async fn read_lines<R: AsyncRead + Unpin>(reader: R, sender: mpsc::UnboundedSender<String>) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if sender.send(line).is_err() {
            break;
        }
    }
}

fn emit_run<R: Runtime>(app: &AppHandle<R>, state: &AppState, run_id: &str) {
    if let Ok(Some(run)) = state.db.get_agent_run(run_id) {
        let _ = app.emit(EVENT_UPDATE, run);
    }
}

fn truncate_output(output: &mut String) {
    crate::output::trim_tail(output, MAX_OUTPUT_CHARS);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_opencode_events() {
        let text = display_line(
            r#"{"type":"text","part":{"text":"Bonjour"}}"#,
            OutputFormat::Ndjson,
        )
        .expect("texte");
        assert_eq!(text, "Bonjour");

        let tool = display_line(
            r#"{"type":"tool_use","part":{"tool":"write"}}"#,
            OutputFormat::Ndjson,
        )
        .expect("outil");
        assert!(tool.contains("write"));

        let usage = display_line(
            r#"{"type":"step_finish","part":{"cost":0.0042,"tokens":{"input":120,"output":40}}}"#,
            OutputFormat::Ndjson,
        )
        .expect("usage");
        assert!(usage.contains("120"));
        assert!(usage.contains("0.0042"));
    }

    #[test]
    fn records_a_complete_direct_mission_on_a_non_git_folder() {
        let directory = tempfile::tempdir().expect("dossier non-git");
        let db = glm_memory::Db::open_in_memory().expect("base");
        let repo = directory.path().to_string_lossy().into_owned();
        let run = db
            .create_agent_run(&repo, "test", "écris un fichier", "", "", "direct")
            .expect("création");
        assert_eq!(run.mode, "direct");
        assert!(run.worktree.is_empty());

        let output = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg("printf bonjour > resultat.txt && echo mission-terminee")
            .current_dir(directory.path())
            .output()
            .expect("exécution directe");
        assert!(output.status.success());
        assert!(directory.path().join("resultat.txt").exists());

        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        db.finish_agent_run(
            &run.id,
            "done",
            output.status.code(),
            &stdout,
            "",
            0,
            0,
            0,
            0.0,
        )
        .expect("rapport");

        let stored = db
            .get_agent_run(&run.id)
            .expect("lecture")
            .expect("présent");
        assert_eq!(stored.status, "done");
        assert_eq!(stored.mode, "direct");
        assert!(stored.output.contains("mission-terminee"));
        assert!(stored.diff.is_empty());
        assert!(stored.worktree.is_empty());
    }

    #[test]
    fn keeps_plain_output() {
        assert_eq!(
            display_line("hello", OutputFormat::Plain),
            Some("hello".into())
        );
        assert_eq!(display_line("   ", OutputFormat::Plain), None);
    }

    #[test]
    fn materializes_endpoint_files_private_and_without_secret() {
        use glm_agents::EndpointFile;
        let mut plan = EndpointPlan {
            env: vec![("HERMES_HOME".into(), glm_agents::FLEET_DIR_TOKEN.into())],
            pre_args: vec![glm_agents::FLEET_DIR_TOKEN.into()],
            args: Vec::new(),
            files: vec![EndpointFile {
                name: "config.yaml".into(),
                content: "model:\n  key_env: GLM_FLEET_API_KEY\n".into(),
                mode: 0o600,
            }],
            persistent: false,
        };
        let directory = materialize_endpoint_plan(&mut plan, "test-permissions")
            .expect("matérialisation")
            .expect("dossier");
        let path = directory.join("config.yaml");
        let content = std::fs::read_to_string(&path).expect("contenu");
        assert!(!content.contains("sk-"));
        let mode = std::fs::metadata(&path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        let dir_mode = std::fs::metadata(&directory)
            .expect("metadata dossier")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700);
        assert_eq!(plan.env[0].1, directory.to_string_lossy().into_owned());
        assert_eq!(plan.pre_args[0], directory.to_string_lossy().into_owned());
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn no_endpoint_configuration_is_a_noop_control() {
        let db = glm_memory::Db::open_in_memory().expect("base");
        let state = AppState::new(db);
        let codex = builtins()
            .into_iter()
            .find(|spec| spec.id == "codex")
            .expect("codex");
        assert!(endpoint_plan(&state, &codex, None).is_none());
        assert!(effective_endpoint(&state, &codex).is_none());
        // Un agent sans liaison reste sans plan même si un ancien réglage traîne.
        let mut non_routable = builtins()
            .into_iter()
            .find(|spec| spec.id == "droid")
            .expect("droid");
        non_routable.endpoint = None;
        let provider = state
            .db
            .create_provider(
                None,
                "Passerelle contrôle",
                "openai",
                "http://127.0.0.1:8799/v1",
                true,
            )
            .expect("provider");
        set_agent_endpoint(&state, "droid", Some(&provider.id), Some("modele")).expect("réglage");
        assert!(endpoint_plan(&state, &non_routable, None).is_none());
        assert!(effective_endpoint(&state, &non_routable).is_none());
        // Un agent personnalisé expose bien une liaison routable.
        let custom = state
            .db
            .save_custom_agent(
                None,
                "Custom",
                "custom",
                "custom --version",
                "custom \"{{mission}}\"",
                "plain",
                "{}",
                "",
            )
            .expect("custom");
        let spec = custom_spec(&custom);
        assert!(spec.endpoint.is_some());
        set_agent_endpoint(&state, &custom.id, Some(&provider.id), Some("modele"))
            .expect("endpoint custom");
        assert!(endpoint_plan(&state, &spec, None).is_some());
        assert!(effective_endpoint(&state, &spec).is_some());
    }

    #[test]
    fn proxied_endpoint_targets_local_meter_without_changing_effective_provider() {
        let db = glm_memory::Db::open_in_memory().expect("base");
        let state = AppState::new(db);
        let provider = state
            .db
            .create_provider(
                None,
                "Deploy Portal",
                "openai",
                "https://api.deploy.com/api/v1",
                true,
            )
            .expect("provider");
        set_agent_endpoint(
            &state,
            "qwen",
            Some(&provider.id),
            Some("deepseek-ai/deepseek-v4.1-flash-1214"),
        )
        .expect("endpoint qwen");
        let spec = builtins()
            .into_iter()
            .find(|spec| spec.id == "qwen")
            .expect("qwen");
        let proxied = endpoint_plan_proxied(&state, &spec, None)
            .expect("plan proxifié")
            .expect("plan présent");
        let base_url = proxied
            .plan
            .env
            .iter()
            .find(|(key, _)| key == "OPENAI_BASE_URL")
            .map(|(_, value)| value.clone())
            .expect("OPENAI_BASE_URL");
        assert!(
            base_url.starts_with("http://127.0.0.1:"),
            "URL proxifiée attendue : {base_url}"
        );
        assert!(
            base_url.ends_with("/v1"),
            "préfixe API conservé : {base_url}"
        );
        assert!(!base_url.contains("api.deploy.com"));
        assert!(proxied.plan.env.iter().any(|(key, value)| {
            key == "OPENAI_MODEL" && value == "deepseek-ai/deepseek-v4.1-flash-1214"
        }));
        let effective = effective_endpoint(&state, &spec).expect("endpoint effectif");
        assert_eq!(effective.0, provider.id);
        assert_eq!(effective.1, "Deploy Portal");
        assert_eq!(
            effective.2.as_deref(),
            Some("deepseek-ai/deepseek-v4.1-flash-1214")
        );
    }

    #[test]
    fn agent_endpoint_persists_across_restart_and_records_effective_name() {
        use glm_agents::builtins;
        let directory = tempfile::tempdir().expect("dossier");
        let path = directory.path().join("glm-test.db");
        let (provider_id, model) = {
            let db = glm_memory::Db::open(&path).expect("base");
            let provider = db
                .create_provider(
                    None,
                    "Passerelle test",
                    "openai",
                    "http://127.0.0.1:8799/v1",
                    true,
                )
                .expect("provider");
            let state = AppState::new(db);
            set_agent_endpoint(&state, "codex", Some(&provider.id), Some("mock-model"))
                .expect("endpoint");
            let spec = builtins()
                .into_iter()
                .find(|spec| spec.id == "codex")
                .expect("codex");
            let effective = effective_endpoint(&state, &spec).expect("effectif");
            assert_eq!(effective.0, provider.id);
            assert_eq!(effective.1, "Passerelle test");
            assert_eq!(effective.2.as_deref(), Some("mock-model"));
            (provider.id, "mock-model".to_string())
        };
        let db = glm_memory::Db::open(&path).expect("réouverture");
        let state = AppState::new(db);
        let config = agent_endpoint(&state, "codex").expect("persisté");
        assert_eq!(config.provider_id, provider_id);
        assert_eq!(config.model.as_deref(), Some(model.as_str()));
        let spec = builtins()
            .into_iter()
            .find(|spec| spec.id == "codex")
            .expect("codex");
        assert!(effective_endpoint(&state, &spec).is_some());
        set_agent_endpoint(&state, "codex", None, None).expect("effacement");
        let db = glm_memory::Db::open(&path).expect("réouverture 2");
        let state = AppState::new(db);
        assert!(agent_endpoint(&state, "codex").is_none());
    }
    #[test]
    #[ignore]
    fn manual_fleet_routing_e2e() {
        use glm_memory::Db;
        use sha2::{Digest, Sha256};
        use std::collections::HashSet;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        use std::time::{Duration, Instant};

        let mock_log = std::path::Path::new("/tmp/opencode/routing/mock.log");
        let root_pid = std::process::id();
        let stop = Arc::new(AtomicBool::new(false));
        let observations: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let file_proofs: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let seen_temp_dirs: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

        fn collect_env(pid: &str) -> Vec<(String, String)> {
            let Ok(raw) = std::fs::read(format!("/proc/{pid}/environ")) else {
                return Vec::new();
            };
            let mut result = Vec::new();
            for entry in raw.split(|byte| *byte == 0) {
                let text = String::from_utf8_lossy(entry).into_owned();
                let Some((key, value)) = text.split_once('=') else {
                    continue;
                };
                if key.contains("API_KEY")
                    || key.contains("AUTH_TOKEN")
                    || key.ends_with("_BASE_URL")
                    || key == "OPENAI_API_BASE"
                    || key == "HERMES_HOME"
                    || key == "DSH_HOME"
                    || key == "OPENCODE_CONFIG_CONTENT"
                    || key == "GLM_FLEET_API_KEY"
                {
                    let shown = if key == "HERMES_HOME"
                        || key == "DSH_HOME"
                        || key == "OPENCODE_CONFIG_CONTENT"
                    {
                        value.chars().take(180).collect::<String>()
                    } else if value.len() > 10 {
                        let head: String = value.chars().take(6).collect();
                        let tail: String = value
                            .chars()
                            .rev()
                            .take(2)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect();
                        format!("{head}…{tail}#len{}", value.len())
                    } else {
                        format!("len{}", value.len())
                    };
                    result.push((key.to_string(), shown));
                }
            }
            result
        }

        let collector = {
            let stop = stop.clone();
            let observations = observations.clone();
            let file_proofs = file_proofs.clone();
            let seen_temp_dirs = seen_temp_dirs.clone();
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let mut procs: Vec<(u32, u32, String)> = Vec::new();
                    let Ok(entries) = std::fs::read_dir("/proc") else {
                        continue;
                    };
                    for entry in entries.flatten() {
                        let name = entry.file_name().to_string_lossy().into_owned();
                        let Ok(pid) = name.parse::<u32>() else {
                            continue;
                        };
                        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
                            continue;
                        };
                        let Some(close) = stat.rfind(')') else {
                            continue;
                        };
                        let rest: Vec<&str> = stat[close + 1..].split_whitespace().collect();
                        let Some(ppid) = rest.get(1).and_then(|v| v.parse::<u32>().ok()) else {
                            continue;
                        };
                        let Ok(cmd_raw) = std::fs::read(format!("/proc/{pid}/cmdline")) else {
                            continue;
                        };
                        if cmd_raw.is_empty() {
                            continue;
                        }
                        let cmdline = String::from_utf8_lossy(&cmd_raw)
                            .replace('\0', " ")
                            .trim()
                            .chars()
                            .take(220)
                            .collect::<String>();
                        procs.push((pid, ppid, cmdline));
                    }
                    let mut descendants = HashSet::new();
                    let mut changed = true;
                    while changed {
                        changed = false;
                        for (pid, ppid, _) in &procs {
                            if (*ppid == root_pid || descendants.contains(ppid))
                                && *pid != root_pid
                                && descendants.insert(*pid)
                            {
                                changed = true;
                            }
                        }
                    }
                    for (pid, _, cmdline) in procs {
                        if !descendants.contains(&pid) {
                            continue;
                        }
                        let env = collect_env(&pid.to_string());
                        if env.is_empty() {
                            continue;
                        }
                        for (key, value) in &env {
                            if key == "HERMES_HOME" || key == "DSH_HOME" {
                                let path = std::path::PathBuf::from(value);
                                seen_temp_dirs.lock().unwrap().push(value.clone());
                                if let Ok(meta) = std::fs::metadata(&path) {
                                    use std::os::unix::fs::PermissionsExt;
                                    let dir_mode = meta.permissions().mode() & 0o777;
                                    let child = path.join(if key == "HERMES_HOME" {
                                        "config.yaml"
                                    } else {
                                        "patch.yml"
                                    });
                                    if let Ok(file_meta) = std::fs::metadata(&child) {
                                        let mode = file_meta.permissions().mode() & 0o777;
                                        let content =
                                            std::fs::read_to_string(&child).unwrap_or_default();
                                        let line = format!("{key}={value} dir_mode={dir_mode:o} file={} mode={mode:o} has_secret={}", child.file_name().unwrap().to_string_lossy(), content.contains("sk-"));
                                        let mut guard = file_proofs.lock().unwrap();
                                        if !guard.contains(&line) {
                                            guard.push(line);
                                        }
                                    }
                                }
                            }
                        }
                        for (key, value) in env {
                            let line = format!("pid={pid} cmd={cmdline} {key}={value}");
                            let mut guard = observations.lock().unwrap();
                            if !guard.contains(&line) {
                                guard.push(line);
                            }
                        }
                    }
                    std::thread::sleep(Duration::from_millis(4));
                }
            })
        };

        let mask = |token: &str| -> String {
            let digest = format!("{:x}", Sha256::digest(token.as_bytes()));
            let head: String = token.chars().take(6).collect();
            let tail: String = if token.chars().count() > 10 {
                token
                    .chars()
                    .rev()
                    .take(2)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect()
            } else {
                String::new()
            };
            format!("{head}…{tail}#{}", &digest[..10])
        };

        let directory = tempfile::tempdir().expect("dossier e2e");
        let hermes_cache = directory.path().join("hermes-cache");
        std::env::set_var("GLM_FLEET_HOME", &hermes_cache);
        let db_path = directory.path().join("glm-e2e.db");
        let db = Db::open(&db_path).expect("base e2e");
        let state = AppState::new(db);
        let prov_a = state
            .db
            .create_provider(
                None,
                "Passerelle A",
                "openai",
                "http://127.0.0.1:8799/v1",
                true,
            )
            .expect("prov a");
        let prov_b = state
            .db
            .create_provider(
                None,
                "Passerelle B",
                "anthropic",
                "http://127.0.0.1:8799",
                true,
            )
            .expect("prov b");
        let prov_c = state
            .db
            .create_provider(
                None,
                "Passerelle C",
                "google",
                "http://127.0.0.1:8799",
                true,
            )
            .expect("prov c");
        let prov_d = state
            .db
            .create_provider(
                None,
                "Passerelle D",
                "openai",
                "http://127.0.0.1:8799/v1",
                true,
            )
            .expect("prov d");
        let key_a = "sk-alpha-1111111111";
        let key_b = "sk-bravo-2222222222";
        let key_c = "sk-charlie-333333";
        let key_d = "sk-delta-4444444444";
        crate::secrets::store(&prov_a.id, "e2e A", key_a).expect("key a");
        crate::secrets::store(&prov_b.id, "e2e B", key_b).expect("key b");
        crate::secrets::store(&prov_c.id, "e2e C", key_c).expect("key c");
        crate::secrets::store(&prov_d.id, "e2e D", key_d).expect("key d");

        set_agent_endpoint(&state, "codex", Some(&prov_a.id), Some("mock-codex")).unwrap();
        set_agent_endpoint(&state, "claude-code", Some(&prov_b.id), Some("mock-claude")).unwrap();
        set_agent_endpoint(&state, "gemini", Some(&prov_c.id), Some("mock-gemini")).unwrap();
        set_agent_endpoint(&state, "hermes", Some(&prov_d.id), Some("mock-hermes")).unwrap();
        set_agent_endpoint(&state, "dsh", Some(&prov_d.id), Some("mock-dsh")).unwrap();
        set_agent_endpoint(&state, "opencode", Some(&prov_a.id), Some("mock-opencode")).unwrap();

        let app = tauri::test::mock_app();
        let handle = app.handle().clone();

        let wait_run = |state: &AppState, run_id: &str| -> AgentRun {
            let deadline = Instant::now() + Duration::from_secs(120);
            loop {
                let run = state.db.get_agent_run(run_id).unwrap().expect("run");
                if run.status != "queued" && run.status != "running" {
                    return run;
                }
                assert!(Instant::now() < deadline, "timeout run {run_id}");
                std::thread::sleep(Duration::from_millis(50));
            }
        };

        let read_mock = || -> Vec<serde_json::Value> {
            std::fs::read_to_string(mock_log)
                .unwrap_or_default()
                .lines()
                .filter_map(|line| serde_json::from_str(line).ok())
                .collect()
        };

        let assert_mock = |records: &[serde_json::Value], model: &str, key: &str| -> bool {
            let expected_bearer = format!("Bearer {}", mask(key));
            let expected_plain = mask(key);
            records.iter().any(|record| {
                let body_model = record.get("body_model").and_then(|v| v.as_str());
                let path = record.get("path").and_then(|v| v.as_str()).unwrap_or("");
                if body_model != Some(model) && !path.contains(model) {
                    return false;
                }
                record
                    .get("headers")
                    .and_then(|v| v.as_object())
                    .map(|headers| {
                        headers.values().any(|value| {
                            let value = value.as_str().unwrap_or("");
                            value == expected_bearer || value == expected_plain
                        })
                    })
                    .unwrap_or(false)
            })
        };

        let working = directory.path().join("direct");
        std::fs::create_dir_all(&working).unwrap();

        let agents = [
            (
                "codex",
                "mock-codex",
                prov_a.id.as_str(),
                key_a,
                "GLM_FLEET_API_KEY",
            ),
            (
                "claude-code",
                "mock-claude",
                prov_b.id.as_str(),
                key_b,
                "ANTHROPIC_AUTH_TOKEN",
            ),
            (
                "gemini",
                "mock-gemini",
                prov_c.id.as_str(),
                key_c,
                "GEMINI_API_KEY",
            ),
            (
                "hermes",
                "mock-hermes",
                prov_d.id.as_str(),
                key_d,
                "GLM_FLEET_API_KEY",
            ),
            (
                "dsh",
                "mock-dsh",
                prov_d.id.as_str(),
                key_d,
                "GLM_FLEET_API_KEY",
            ),
            (
                "opencode",
                "mock-opencode",
                prov_a.id.as_str(),
                key_a,
                "GLM_FLEET_API_KEY",
            ),
        ];

        for (agent_id, model, _provider, key, env_key) in agents {
            let _ = std::fs::remove_file(mock_log);
            let agent_work = working.join(agent_id);
            std::fs::create_dir_all(&agent_work).unwrap();
            let agent_work_text = agent_work.to_string_lossy().into_owned();
            let runs = tauri::async_runtime::block_on(start_fleet(
                handle.clone(),
                &state,
                &agent_work_text,
                "Reponds uniquement OK",
                &[agent_id.to_string()],
                Some("planner-disabled"),
                None,
            ))
            .expect("start direct");
            let run = wait_run(&state, &runs[0].id);
            println!(
                "E2E {agent_id}: status={} exit={:?} output={:?}",
                run.status,
                run.exit_code,
                run.output.chars().take(120).collect::<String>()
            );
            assert_eq!(run.status, "done", "{agent_id} doit réussir");
            assert_eq!(
                run.provider_name.as_deref(),
                Some(if agent_id == "codex" || agent_id == "opencode" {
                    "Passerelle A"
                } else if agent_id == "claude-code" {
                    "Passerelle B"
                } else if agent_id == "gemini" {
                    "Passerelle C"
                } else {
                    "Passerelle D"
                })
            );
            assert_eq!(run.model.as_deref(), Some(model));
            let records = read_mock();
            assert!(
                assert_mock(&records, model, key),
                "{agent_id}: requête mock avec modèle {model} et clé sélectionnée attendue; log={:?}",
                records.last()
            );
            let lines = observations.lock().unwrap().clone();
            let expected_mask = format!("#len{}", key.len());
            let proc_line = lines.iter().find(|line| {
                line.contains(env_key)
                    && line.contains(&format!("{env_key}="))
                    && line.contains(&mask(key).chars().take(6).collect::<String>())
                    && line.contains(&expected_mask)
                    && line.contains(agent_id)
            });
            if let Some(line) = proc_line {
                println!(
                    "PROC {agent_id}: {}",
                    line.chars().take(220).collect::<String>()
                );
            } else {
                // Fallback match sans nom d'agent dans la même ligne (process intermédiaire).
                let any = lines.iter().any(|line| {
                    line.contains(&format!("{env_key}="))
                        && line.contains(&mask(key).chars().take(6).collect::<String>())
                        && line.contains(&expected_mask)
                });
                assert!(
                    any,
                    "{agent_id}: environnement /proc avec {env_key} introuvable; obs={:?}",
                    lines
                        .iter()
                        .filter(|line| line.contains(env_key))
                        .collect::<Vec<_>>()
                );
            }
            let all_cmdlines = lines.join("\n");
            for secret in [key_a, key_b, key_c, key_d] {
                assert!(
                    !all_cmdlines.contains(secret),
                    "secret en clair dans cmdline/environ observe"
                );
            }
        }

        // Agent personnalisé + mission 3 agents en worktree git + non-régression.
        let script = directory.path().join("custom-agent.py");
        std::fs::write(
            &script,
            r#"#!/usr/bin/env python3
import json, os, sys, urllib.request
base = os.environ["OPENAI_BASE_URL"].rstrip("/")
key = os.environ["OPENAI_API_KEY"]
model = os.environ["OPENAI_MODEL"]
req = urllib.request.Request(
    base + "/chat/completions",
    data=json.dumps({"model": model, "messages": [{"role": "user", "content": sys.argv[1] if len(sys.argv) > 1 else "OK"}]}).encode(),
    headers={"Authorization": "Bearer " + key, "Content-Type": "application/json"},
)
with urllib.request.urlopen(req, timeout=15) as response:
    payload = json.loads(response.read().decode())
print(payload["choices"][0]["message"]["content"])
open("resultat.txt", "w").write("ok\n")
"#,
        )
        .unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let custom = state
            .db
            .save_custom_agent(
                None,
                "Agent custom E2E",
                "custom-e2e",
                "python3 --version",
                &format!("{} \"{{{{mission}}}}\"", script.display()),
                "plain",
                "{}",
                "",
            )
            .expect("custom");
        set_agent_endpoint(&state, &custom.id, Some(&prov_d.id), Some("mock-custom")).unwrap();
        let _ = std::fs::remove_file(mock_log);
        let custom_work = working.join("custom");
        std::fs::create_dir_all(&custom_work).unwrap();
        let custom_work_text = custom_work.to_string_lossy().into_owned();
        let runs = tauri::async_runtime::block_on(start_fleet(
            handle.clone(),
            &state,
            &custom_work_text,
            "Reponds uniquement OK",
            std::slice::from_ref(&custom.id),
            Some("planner-disabled"),
            None,
        ))
        .expect("start custom");
        let run = wait_run(&state, &runs[0].id);
        println!("E2E custom: status={} output={:?}", run.status, run.output);
        assert_eq!(run.status, "done");
        assert_eq!(run.provider_name.as_deref(), Some("Passerelle D"));
        assert_eq!(run.model.as_deref(), Some("mock-custom"));
        assert!(custom_work.join("resultat.txt").exists());
        let records = read_mock();
        assert!(
            assert_mock(&records, "mock-custom", key_d),
            "custom mock log"
        );
        // L'agent personnalisé n'a pas d'endpoint par défaut dans AgentSpec::custom ? il expose bien la liaison.
        let lines = observations.lock().unwrap().clone();
        assert!(lines.iter().any(|line| line.contains("OPENAI_API_KEY=")
            && line.contains(&mask(key_d).chars().take(6).collect::<String>())));

        // Mission 3 agents en worktree git.
        let repo = directory.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let git = |args: &[&str]| {
            let status = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(args)
                .status()
                .unwrap();
            assert!(status.success());
        };
        git(&["init", "-q"]);
        git(&["config", "user.email", "e2e@example.test"]);
        git(&["config", "user.name", "E2E"]);
        std::fs::write(repo.join("README.md"), "initial\n").unwrap();
        git(&["add", "README.md"]);
        git(&["commit", "-q", "-m", "init"]);
        let repo_text = repo.to_string_lossy().into_owned();
        let _ = std::fs::remove_file(mock_log);
        let journey = tauri::async_runtime::block_on(start_fleet(
            handle.clone(),
            &state,
            &repo_text,
            "Mission 3 agents",
            &[
                "codex".to_string(),
                "opencode".to_string(),
                custom.id.clone(),
            ],
            Some("planner-disabled"),
            None,
        ))
        .expect("start journey");
        let mut done = Vec::new();
        for started in &journey {
            let run = wait_run(&state, &started.id);
            assert_eq!(run.status, "done", "run worktree {}", run.agent);
            assert_eq!(run.mode, "worktree");
            assert!(!run.worktree.is_empty());
            done.push(run);
        }
        let custom_done = done
            .iter()
            .find(|run| run.agent == custom.id)
            .expect("custom done");
        assert!(
            custom_done.diff.contains("resultat.txt"),
            "diff worktree custom: {}",
            custom_done.diff
        );
        println!(
            "E2E journey: {:?}",
            done.iter()
                .map(|r| (
                    &r.agent,
                    r.status.as_str(),
                    r.files_changed,
                    r.provider_name.as_deref(),
                    r.model.as_deref()
                ))
                .collect::<Vec<_>>()
        );

        // Redémarrage : nouvelle instance de base sur le même fichier, endpoint persisté.
        drop(state);
        let db_reopened = Db::open(&db_path).expect("db reopen");
        let state_reopened = AppState::new(db_reopened);
        assert_eq!(
            agent_endpoint(&state_reopened, "codex")
                .unwrap()
                .provider_id,
            prov_a.id
        );
        let _ = std::fs::remove_file(mock_log);
        let restart_work = working.join("restart");
        std::fs::create_dir_all(&restart_work).unwrap();
        let restart_work_text = restart_work.to_string_lossy().into_owned();
        let runs_restart = tauri::async_runtime::block_on(start_fleet(
            handle.clone(),
            &state_reopened,
            &restart_work_text,
            "Reponds uniquement OK",
            &["codex".to_string()],
            Some("planner-disabled"),
            None,
        ))
        .expect("start restart");
        let run_restart = wait_run(&state_reopened, &runs_restart[0].id);
        assert_eq!(run_restart.status, "done");
        assert!(assert_mock(&read_mock(), "mock-codex", key_a));
        println!(
            "E2E restart ok: provider={:?} model={:?}",
            run_restart.provider_name, run_restart.model
        );

        stop.store(true, Ordering::Relaxed);
        let _ = collector.join();
        for proof in file_proofs.lock().unwrap().iter() {
            println!("FILE {proof}");
            assert!(
                proof.contains("mode=600"),
                "fichier généré non 600: {proof}"
            );
            assert!(
                proof.contains("has_secret=false"),
                "secret dans fichier généré: {proof}"
            );
        }
        assert!(
            !file_proofs.lock().unwrap().is_empty(),
            "preuve de fichiers 600 attendue"
        );
        // Nettoyage des secrets de test.
        for id in [&prov_a.id, &prov_b.id, &prov_c.id, &prov_d.id] {
            let _ = crate::secrets::delete(id);
        }
        // Les dossiers temporaires de run doivent être nettoyés après exécution.
        // Arrêt des processus Hermes du cache de test puis nettoyage du dossier persistant.
        for pid in std::fs::read_dir("/proc")
            .unwrap()
            .flatten()
            .filter_map(|entry| entry.file_name().to_string_lossy().parse::<u32>().ok())
        {
            let Ok(raw_env) = std::fs::read(format!("/proc/{pid}/environ")) else {
                continue;
            };
            let text = String::from_utf8_lossy(&raw_env);
            if text
                .split('\0')
                .any(|entry| entry == format!("HERMES_HOME={}", hermes_cache.display()))
            {
                let _ = std::process::Command::new("kill")
                    .args(["-TERM", &pid.to_string()])
                    .status();
            }
        }
        std::thread::sleep(Duration::from_millis(500));
        let dirs: Vec<String> = seen_temp_dirs.lock().unwrap().clone();
        for dir in &dirs {
            if dir.contains("hermes-cache") {
                continue;
            }
            assert!(
                !std::path::Path::new(dir).exists(),
                "dossier temp non nettoyé: {dir}"
            );
        }
        let _ = std::fs::remove_dir_all(&hermes_cache);
        std::env::remove_var("GLM_FLEET_HOME");
        println!("E2E OK: 7 builtins + custom + 3-agent journey + restart");
    }
}
