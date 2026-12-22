//! Commandes Tauri : flotte d'agents et worktrees.

use std::path::Path;
use std::time::{Duration, Instant};

use glm_agents::{builtins, AgentInfo, AgentSpec, MergeInput, MergeProposal, MergeResult};
use glm_memory::{AgentRun, CustomAgent};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::fleet;
use crate::state::AppState;

// La détection lance un sous-processus `--version` par agent : on l'exécute
// sur le pool bloquant pour ne jamais geler l'interface ni un worker tokio.
#[tauri::command]
pub async fn detect_agents(app: AppHandle) -> Vec<AgentInfo> {
    tauri::async_runtime::spawn_blocking(move || detect_agents_blocking(&app))
        .await
        .unwrap_or_default()
}

fn detect_agents_blocking(app: &AppHandle) -> Vec<AgentInfo> {
    use tauri::Manager;

    let state = app.state::<AppState>();
    let mut agents = builtins().iter().map(AgentSpec::detect).collect::<Vec<_>>();
    if let Ok(customs) = state.db.list_custom_agents() {
        for custom in customs {
            agents.push(fleet::custom_spec(&custom).detect());
        }
    }
    let disabled = fleet::disabled_agents(&state);
    for agent in &mut agents {
        agent.enabled = !disabled.contains(&agent.id);
        if let Some(config) = fleet::agent_endpoint(&state, &agent.id) {
            agent.endpoint_provider = Some(config.provider_id);
            agent.endpoint_model = config.model;
        }
        if let Some(probe) = fleet::agent_probe_status(&state, &agent.id) {
            if probe.validated {
                agent.validated = true;
            }
            agent.probe = Some(probe);
        }
    }
    agents
}

/// Active ou désactive un agent dans la flotte (état persisté en réglage).
#[tauri::command(async)]
pub fn set_agent_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    let mut disabled = fleet::disabled_agents(&state);
    disabled.retain(|candidate| candidate != &id);
    if !enabled {
        disabled.push(id);
    }
    fleet::set_disabled_agents(&state, &disabled)
}

/// Associe un fournisseur (et un modèle optionnel) à un agent compatible
/// avec les endpoints arbitraires. `provider_id = None` efface la liaison.
#[tauri::command(async)]
pub fn set_agent_endpoint(
    state: State<'_, AppState>,
    id: String,
    provider_id: Option<String>,
    model: Option<String>,
) -> Result<(), String> {
    if let Some(provider_id) = provider_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let spec = fleet::resolve_agent(&state, &id).ok();
        let Some(binding) = spec.as_ref().and_then(|spec| spec.endpoint.as_ref()) else {
            return Err(format!(
                "L'agent {id} n'accepte pas de fournisseur personnalisé."
            ));
        };
        let provider = state
            .db
            .get_provider(provider_id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("Fournisseur introuvable : {provider_id}"))?;
        let protocol = glm_agents::EndpointProtocol::from_str(&provider.protocol)
            .unwrap_or(glm_agents::EndpointProtocol::Openai);
        if !binding.protocols.contains(&protocol) {
            let expected = binding
                .protocols
                .iter()
                .map(|value| value.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            return Err(format!(
                "Fournisseur « {} » incompatible avec l'agent {id} : protocole {} non pris en charge (attendu : {}).",
                provider.name,
                protocol.as_str(),
                expected
            ));
        }
    }
    fleet::set_agent_endpoint(&state, &id, provider_id.as_deref(), model.as_deref())
}

/// Vrai si `path` est (ou est à l'intérieur d')un dépôt git.
#[tauri::command(async)]
pub fn is_git_repo(path: String) -> bool {
    let candidate = Path::new(&path);
    if !candidate.is_dir() {
        return false;
    }
    std::process::Command::new("git")
        .arg("-C")
        .arg(candidate)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[tauri::command]
pub async fn start_fleet(
    app: AppHandle,
    repo: String,
    task: String,
    agents: Vec<String>,
    provider_id: Option<String>,
    model: Option<String>,
) -> Result<Vec<AgentRun>, String> {
    use tauri::Manager;
    let state = app.state::<AppState>().inner().clone();
    fleet::start_fleet(
        app,
        &state,
        &repo,
        &task,
        &agents,
        provider_id.as_deref(),
        model.as_deref(),
    )
    .await
}

#[tauri::command(async)]
pub fn list_fleet_tasks(
    state: State<'_, AppState>,
    run_id: Option<String>,
) -> Result<Vec<glm_memory::FleetTask>, String> {
    state
        .db
        .list_fleet_tasks(run_id.as_deref())
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn list_fleet_replans(
    state: State<'_, AppState>,
    run_id: Option<String>,
) -> Result<Vec<glm_memory::FleetReplan>, String> {
    state
        .db
        .list_fleet_replans(run_id.as_deref())
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn retry_fleet_task(
    app: AppHandle,
    state: State<'_, AppState>,
    run_id: String,
    task_id: String,
) -> Result<glm_memory::FleetTask, String> {
    fleet::retry_fleet_task(&app, &state, &run_id, &task_id)
}

#[tauri::command(async)]
pub fn list_agent_runs(state: State<'_, AppState>) -> Result<Vec<AgentRun>, String> {
    state
        .db
        .list_agent_runs()
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn get_agent_run(
    state: State<'_, AppState>,
    run_id: String,
) -> Result<Option<AgentRun>, String> {
    state
        .db
        .get_agent_run(&run_id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn stop_agent_run(state: State<'_, AppState>, run_id: String) -> Result<(), String> {
    if !state.fleet.cancel(&run_id) {
        return Err("Cette exécution n'est pas en cours.".into());
    }
    Ok(())
}

#[tauri::command(async)]
pub fn delete_agent_run(state: State<'_, AppState>, run_id: String) -> Result<(), String> {
    if state.fleet.cancel(&run_id) {
        return Err("Arrêtez l'agent avant de supprimer son exécution.".into());
    }
    let run = state
        .db
        .get_agent_run(&run_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Exécution introuvable.".to_string())?;
    if !run.worktree.is_empty() {
        glm_agents::remove_worktree(
            std::path::Path::new(&run.repo),
            std::path::Path::new(&run.worktree),
            &run.branch,
        );
    }
    state
        .db
        .delete_agent_run(&run_id)
        .map_err(|error| error.to_string())
}

fn merge_inputs(state: &AppState, run_ids: &[String]) -> Result<(String, Vec<MergeInput>), String> {
    if run_ids.is_empty() {
        return Err("Sélectionnez au moins une exécution terminée.".into());
    }
    let mut repo: Option<String> = None;
    let mut inputs = Vec::new();
    for run_id in run_ids {
        let run = state
            .db
            .get_agent_run(run_id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("Exécution introuvable : {run_id}"))?;
        if run.status != "done" {
            return Err(format!(
                "L'exécution {} n'est pas terminée avec succès.",
                run.agent
            ));
        }
        if run.mode == "direct" {
            return Err("Le merge n'est pas disponible en mode direct (dossier non-git).".into());
        }
        if run.worktree.is_empty() || !Path::new(&run.worktree).is_dir() {
            return Err(format!("Le worktree de {} est introuvable.", run.agent));
        }
        match &repo {
            Some(existing) if existing != &run.repo => {
                return Err("Toutes les exécutions doivent viser le même dépôt.".into())
            }
            Some(_) => {}
            None => repo = Some(run.repo.clone()),
        }
        inputs.push(MergeInput {
            run_id: run.id.clone(),
            task: run.task.clone(),
            worktree: Path::new(&run.worktree).to_path_buf(),
        });
    }
    Ok((repo.unwrap_or_default(), inputs))
}

fn test_command(state: &AppState) -> Option<String> {
    state
        .db
        .get_setting("fleet.testCommand")
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
}

#[tauri::command]
pub async fn propose_fleet_merge(
    state: State<'_, AppState>,
    run_ids: Vec<String>,
) -> Result<MergeProposal, String> {
    let (repo, inputs) = merge_inputs(&state, &run_ids)?;
    let command = test_command(&state);
    let repo_path = repo.clone();
    let mut proposal = tauri::async_runtime::spawn_blocking(move || {
        glm_agents::propose_merge(Path::new(&repo_path), &inputs, command.as_deref())
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())?;
    let target = crate::fleet_planner::resolve_active_target(&state)
        .await
        .map(|(provider, provider_id, model)| {
            let session_id = state
                .active_session
                .lock()
                .ok()
                .and_then(|session| session.clone());
            let provider = crate::llm_meter::metered_provider(
                provider,
                state.db.clone(),
                "merge_review",
                None,
                session_id,
                provider_id,
            );
            (provider, model)
        });
    proposal.review = Some(
        crate::merge_review::review_merge_fail_open(
            target,
            &proposal.diff,
            &proposal.files,
            proposal.tests.as_ref(),
        )
        .await,
    );
    if let Ok(mut merges) = state.merges.lock() {
        merges.insert(proposal.branch.clone(), proposal.clone());
    }
    Ok(proposal)
}

#[tauri::command]
pub async fn apply_fleet_merge(
    state: State<'_, AppState>,
    branch: String,
    run_ids: Vec<String>,
) -> Result<MergeResult, String> {
    let proposal = state
        .merges
        .lock()
        .ok()
        .and_then(|merges| merges.get(&branch).cloned())
        .ok_or_else(|| "Proposition de merge introuvable : relancez l'analyse.".to_string())?;
    let (repo, inputs) = merge_inputs(&state, &run_ids)?;
    let command = test_command(&state);
    let repo_path = repo.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        glm_agents::apply_merge(
            Path::new(&repo_path),
            &proposal,
            &inputs,
            command.as_deref(),
        )
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())?;
    if let Ok(mut merges) = state.merges.lock() {
        merges.remove(&branch);
    }
    Ok(result)
}

/// Valide le planificateur configuré sur les cinq objectifs du benchmark et
/// enregistre sa capacité. Le résultat débloque un modèle local sous 2B.
#[tauri::command]
pub async fn validate_planner_capability(
    state: State<'_, AppState>,
) -> Result<crate::planner_capability::PlannerCapabilityReport, String> {
    crate::planner_capability::validate_planner_capability(&state, None, None).await
}

#[tauri::command(async)]
pub fn cleanup_fleet_merge(repo: String, worktree: String) -> Result<(), String> {
    glm_agents::cleanup_merge_worktree(Path::new(&repo), Path::new(&worktree));
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomAgentInput {
    pub id: Option<String>,
    pub name: String,
    pub avatar_seed: Option<String>,
    pub detection_command: String,
    pub command_template: String,
    pub output_format: String,
    pub env: String,
    pub doc_url: String,
    #[serde(default)]
    pub endpoint_provider: Option<String>,
    #[serde(default)]
    pub endpoint_model: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTestResult {
    pub success: bool,
    pub output: String,
    pub exit_code: Option<i32>,
    pub duration_ms: u64,
    pub file_created: bool,
    pub directory: String,
}

fn validated_env(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok("{}".into());
    }
    let parsed: std::collections::BTreeMap<String, String> = serde_json::from_str(trimmed)
        .map_err(|error| format!("Variables d'environnement invalides (JSON attendu) : {error}"))?;
    serde_json::to_string(&parsed).map_err(|error| error.to_string())
}

fn validated_format(raw: &str) -> String {
    match raw {
        "ndjson" | "json" => raw.to_string(),
        _ => "plain".into(),
    }
}

#[tauri::command(async)]
pub fn custom_agents_list(state: State<'_, AppState>) -> Result<Vec<CustomAgent>, String> {
    state
        .db
        .list_custom_agents()
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn custom_agent_save(
    state: State<'_, AppState>,
    input: CustomAgentInput,
) -> Result<CustomAgent, String> {
    let env = validated_env(&input.env)?;
    let avatar = input
        .avatar_seed
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| input.name.trim().to_lowercase().replace(' ', "-"));
    state
        .db
        .save_custom_agent(
            input.id.as_deref(),
            &input.name,
            &avatar,
            &input.detection_command,
            &input.command_template,
            &validated_format(&input.output_format),
            &env,
            &input.doc_url,
        )
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn custom_agent_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = fleet::set_agent_endpoint(&state, &id, None, None);
    state
        .db
        .delete_custom_agent(&id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn test_custom_agent(
    state: State<'_, AppState>,
    input: CustomAgentInput,
) -> Result<AgentTestResult, String> {
    let env = validated_env(&input.env)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    let directory = std::env::temp_dir().join(format!("glm-agent-test-{stamp}"));
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let directory_text = directory.to_string_lossy().into_owned();

    let mut env_map: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&env).unwrap_or_default();
    if let Some(provider_id) = input
        .endpoint_provider
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        if let Some(provider) = state
            .db
            .get_provider(provider_id)
            .ok()
            .flatten()
            .filter(|provider| !provider.base_url.trim().is_empty())
        {
            let protocol = glm_agents::EndpointProtocol::from_str(&provider.protocol)
                .unwrap_or(glm_agents::EndpointProtocol::Openai);
            let target = glm_agents::EndpointTarget {
                base_url: glm_agents::normalize_provider_base(
                    &provider.protocol,
                    &provider.base_url,
                ),
                api_key: crate::secrets::load(&provider.id).ok().flatten(),
                model: input
                    .endpoint_model
                    .clone()
                    .filter(|value| !value.trim().is_empty()),
                protocol,
                provider_id: Some(provider.id.clone()),
            };
            let binding = glm_agents::EndpointBinding::custom();
            for (key, value) in binding.apply(&target, None).env {
                env_map.insert(key, value);
            }
        }
    }
    let spec = AgentSpec::custom(
        "test-agent".into(),
        input.name.clone(),
        input.detection_command.clone(),
        input.command_template.clone(),
        glm_agents::OutputFormat::from_str(&validated_format(&input.output_format)),
        env_map.into_iter().collect(),
        input
            .avatar_seed
            .clone()
            .unwrap_or_else(|| "test-agent".into()),
        input.doc_url.clone(),
    );
    let mission = "Cree un fichier test.txt contenant le texte ok.";
    let started = Instant::now();
    let (binary, args) = match spec.build_command(mission, &directory_text, 60) {
        Ok(command) => command,
        Err(error) => {
            let _ = std::fs::remove_dir_all(&directory);
            return Ok(AgentTestResult {
                success: false,
                output: error.to_string(),
                exit_code: None,
                duration_ms: started.elapsed().as_millis() as u64,
                file_created: false,
                directory: directory_text,
            });
        }
    };

    let mut command = tokio::process::Command::new(&binary);
    command
        .args(&args)
        .envs(spec.env.iter().map(|(key, value)| (key, value)))
        .current_dir(&directory)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);

    let outcome = tokio::time::timeout(Duration::from_secs(60), command.output()).await;
    let (success, output, exit_code) = match outcome {
        Ok(Ok(result)) => {
            let stdout = String::from_utf8_lossy(&result.stdout).into_owned();
            let stderr = String::from_utf8_lossy(&result.stderr).into_owned();
            let text = if stderr.trim().is_empty() {
                stdout
            } else if stdout.trim().is_empty() {
                stderr
            } else {
                format!("{stdout}\n{stderr}")
            };
            (result.status.success(), text, result.status.code())
        }
        Ok(Err(error)) => (
            false,
            format!("Lancement impossible ({binary}) : {error}"),
            None,
        ),
        Err(_) => (
            false,
            "Délai de 60 secondes dépassé pendant le test.".into(),
            None,
        ),
    };
    let file_created = directory.join("test.txt").is_file();
    let output: String = output.chars().take(20_000).collect();
    let _ = std::fs::remove_dir_all(&directory);
    Ok(AgentTestResult {
        success,
        output,
        exit_code,
        duration_ms: started.elapsed().as_millis() as u64,
        file_created,
        directory: directory_text,
    })
}
