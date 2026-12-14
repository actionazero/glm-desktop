//! Exécution de la flotte : worktrees isolés, processus d'agents, diffs.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glm_agents::{
    builtins, compute_diff, display_line, prepare_worktree, resolve_fleet_target, AgentSpec,
    EndpointPlan, EndpointTarget, FleetMode, OutputFormat, DEFAULT_TIMEOUT_SECS,
};
use glm_memory::AgentRun;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::state::AppState;

pub const EVENT_UPDATE: &str = "fleet://update";
const MAX_OUTPUT_CHARS: usize = 150_000;
const FLUSH_INTERVAL: Duration = Duration::from_millis(800);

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

/// Construit le plan d'injection d'endpoint d'un agent à partir du fournisseur
/// configuré. La clé API est lue dans le Secret Service, jamais persistée ici.
pub fn endpoint_plan(
    state: &AppState,
    spec: &AgentSpec,
    existing: Option<&str>,
) -> Option<EndpointPlan> {
    let binding = spec.endpoint.as_ref()?;
    let config = agent_endpoint(state, &spec.id)?;
    let provider = state
        .db
        .get_provider(&config.provider_id)
        .ok()
        .flatten()
        .filter(|provider| !provider.base_url.trim().is_empty())?;
    let api_key = crate::secrets::load(&provider.id).ok().flatten();
    let target = EndpointTarget {
        base_url: provider.base_url,
        api_key,
        model: config.model,
    };
    let plan = binding.apply(&target, existing);
    if plan.env.is_empty() && plan.args.is_empty() {
        None
    } else {
        Some(plan)
    }
}

/// Prépare un worktree par agent puis lance les processus en parallèle.
pub fn start_fleet(
    app: AppHandle,
    state: &AppState,
    repo: &str,
    task: &str,
    agents: &[String],
) -> Result<Vec<AgentRun>, String> {
    let task = task.trim();
    if task.is_empty() {
        return Err("La mission est vide.".into());
    }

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

    let mut runs = Vec::new();
    for spec in specs {
        let run = state
            .db
            .create_agent_run(&root_text, &spec.id, task, "", "", mode.as_str())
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

        let run = state
            .db
            .get_agent_run(&run.id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "Exécution introuvable.".to_string())?;

        spawn_run(app.clone(), state.clone(), run.clone(), spec, mode);
        runs.push(run);
    }

    Ok(runs)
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

fn spawn_run(app: AppHandle, state: AppState, run: AgentRun, spec: AgentSpec, mode: FleetMode) {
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
        let (binary, mut args) =
            match spec.build_command(&run.task, &working_directory, DEFAULT_TIMEOUT_SECS) {
                Ok(command) => command,
                Err(error) => {
                    finish(&state, &app, &run, "failed", None, &error.to_string());
                    return;
                }
            };
        let mut env = spec.env.clone();
        // Endpoint API choisi par l'utilisateur : URL, clé (Secret Service) et
        // modèle injectés dans l'environnement ou la configuration du CLI.
        if let Some(plan) = endpoint_plan(&state, &spec, opencode_config(&env).as_deref()) {
            for (key, value) in plan.env {
                env.retain(|(candidate, _)| candidate != &key);
                env.push((key, value));
            }
            args.extend(plan.args);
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
                let message = format!("Lancement impossible ({binary}) : {error}");
                finish(&state, &app, &run, "failed", None, &message);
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
        tokio::task::spawn_blocking(move || {
            let diff = if mode == FleetMode::Direct {
                glm_agents::Diff::default()
            } else {
                compute_diff(Path::new(&worktree)).unwrap_or_default()
            };
            let _ = db.finish_agent_run(
                &run_id,
                status,
                exit_code,
                &output,
                &diff.text,
                diff.files_changed,
                diff.insertions,
                diff.deletions,
            );
            crate::notifications::notify_if_enabled(
                &db,
                "Agent terminé",
                &format!("{} · {}", agent_label(status), agent_id),
            );
        })
        .await
        .ok();

        state.fleet.remove(&run.id);
        emit_run(&app, &state, &run.id);
    });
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

fn finish(
    state: &AppState,
    app: &AppHandle,
    run: &AgentRun,
    status: &str,
    exit_code: Option<i32>,
    output: &str,
) {
    let _ = state
        .db
        .finish_agent_run(&run.id, status, exit_code, output, "", 0, 0, 0);
    state.fleet.remove(&run.id);
    emit_run(app, state, &run.id);
}

async fn read_lines<R: AsyncRead + Unpin>(reader: R, sender: mpsc::UnboundedSender<String>) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if sender.send(line).is_err() {
            break;
        }
    }
}

fn emit_run(app: &AppHandle, state: &AppState, run_id: &str) {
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
        db.finish_agent_run(&run.id, "done", output.status.code(), &stdout, "", 0, 0, 0)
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
}
