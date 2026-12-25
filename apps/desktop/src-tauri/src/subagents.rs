//! Sous-agents isolés (orchestration multi-agents).

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glm_llm::provider::Provider;
use glm_llm::{ChatEvent, Message, SamplingOptions, ToolCall, Usage};
use glm_memory::{Db, SubagentProfile, SubagentRun, SubagentTemplate};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use crate::state::AppState;

pub const EVENT_SUBAGENT: &str = "subagent://update";
/// Parallélisme maximal absolu (réglable de 1 à 8, défaut 4).
pub const MAX_SUBAGENTS: usize = glm_memory::SUBAGENT_PARALLEL_MAX as usize;
/// Préfixe de `template_id` identifiant un bot compagnon (Dot) délégué.
pub const BOT_TEMPLATE_PREFIX: &str = glm_memory::SUBAGENT_BOT_PREFIX;
const SUBAGENT_BUDGET: usize = 20;
const MAX_OUTPUT: usize = 60_000;
/// Taille maximale d'un résultat d'outil réinjecté dans la conversation d'un
/// sous-agent (les logs complets restent stockés séparément).
const SUBAGENT_TOOL_RESULT_CHARS: usize = 6_000;
/// Nombre de résultats d'outils récents conservés intégralement dans le
/// contexte ; les plus anciens sont compactés pour éviter l'explosion des
/// tokens d'entrée (1,4 M observés sur les bots Researcher).
const SUBAGENT_KEEP_RECENT_RESULTS: usize = 5;
const SUBAGENT_OLD_RESULT_CHARS: usize = 600;

/// Identifiant de rôle synthétique pour un bot compagnon délégué.
pub fn bot_template_id(bot_id: &str) -> String {
    format!("{BOT_TEMPLATE_PREFIX}{bot_id}")
}

/// Vrai si l'identifiant de rôle désigne un bot compagnon.
pub fn is_bot_template_id(id: &str) -> bool {
    id.starts_with(BOT_TEMPLATE_PREFIX)
}

/// Extrait l'identifiant du bot depuis un `template_id` synthétique.
pub fn bot_id_from_template_id(id: &str) -> Option<&str> {
    id.strip_prefix(BOT_TEMPLATE_PREFIX)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// Résout un bot compagnon par identifiant ou par nom (insensible à la casse).
pub fn resolve_bot(db: &Db, reference: &str) -> Result<glm_memory::Bot, String> {
    let reference = reference.trim();
    if reference.is_empty() {
        return Err("Bot compagnon manquant.".into());
    }
    let normalized = reference.to_lowercase();
    let bots = db.list_bots().map_err(|error| error.to_string())?;
    let found = bots.iter().find(|bot| {
        bot.id.eq_ignore_ascii_case(&normalized)
            || bot.name.eq_ignore_ascii_case(reference)
            || bot.name.to_lowercase().replace(' ', "-") == normalized
    });
    let Some(bot) = found.cloned() else {
        let available: Vec<String> = bots
            .iter()
            .filter(|bot| bot.status == "active")
            .map(|bot| format!("{} ({})", bot.id, bot.name))
            .collect();
        return Err(format!(
            "Bot compagnon introuvable : « {reference} ». Bots disponibles : {}",
            if available.is_empty() {
                "aucun".to_string()
            } else {
                available.join(", ")
            }
        ));
    };
    if bot.status != "active" {
        return Err(format!("Le bot compagnon « {} » est désactivé.", bot.name));
    }
    Ok(bot)
}

/// Dossier de travail effectif (réglage utilisateur, sinon HOME).
fn working_directory(state: &AppState) -> Option<String> {
    state
        .db
        .get_setting(crate::commands_settings::WORKING_DIR_KEY)
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| std::env::var("HOME").ok())
}

/// Parallélisme effectif des sous-agents, borné 1–8.
pub fn max_parallel(db: &Db) -> usize {
    db.get_setting(glm_memory::SUBAGENT_PARALLEL_KEY)
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .unwrap_or(glm_memory::SUBAGENT_PARALLEL_DEFAULT)
        .clamp(glm_memory::SUBAGENT_PARALLEL_MIN, MAX_SUBAGENTS as u32) as usize
}

/// Réglage de créneaux réservés hors missions (chat, outils) pour éviter
/// qu'une mission parallèle n'affame le reste de l'application.
pub const MISSION_RESERVE_KEY: &str = "subagents.missionReserve";

/// Plafond automatique de parallélisme selon la VRAM totale détectée :
/// 1 tâche sous 6 Go, 2 jusqu'à 12 Go, 3 jusqu'à 24 Go, aucun plafond
/// supplémentaire au-delà ou sans GPU détecté.
pub fn mission_vram_cap(vram_mib: Option<u64>) -> Option<usize> {
    let vram_mib = vram_mib?;
    if vram_mib == 0 {
        return None;
    }
    if vram_mib < 6_144 {
        Some(1)
    } else if vram_mib < 12_288 {
        Some(2)
    } else if vram_mib < 24_576 {
        Some(3)
    } else {
        None
    }
}

fn mission_parallel_with_vram(db: &Db, vram_mib: Option<u64>) -> usize {
    let total = max_parallel(db);
    let explicit = db
        .get_setting("missions.maxParallel")
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|value| (1..=MAX_SUBAGENTS as u32).contains(value))
        .map(|value| (value as usize).min(total));
    if let Some(limit) = explicit {
        return limit.max(1);
    }
    let reserve = db
        .get_setting(MISSION_RESERVE_KEY)
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .unwrap_or(1)
        .min(MAX_SUBAGENTS as u32) as usize;
    let base = total.saturating_sub(reserve).max(1);
    match mission_vram_cap(vram_mib) {
        Some(cap) => base.min(cap).max(1),
        None => base,
    }
}

/// Parallélisme effectif d'une mission : plafond global moins les créneaux
/// réservés (1 par défaut), avec au moins un créneau pour la mission, et
/// plafonné automatiquement selon la VRAM détectée sauf surcharge explicite
/// `missions.maxParallel`.
pub fn mission_parallel(db: &Db) -> usize {
    mission_parallel_with_vram(db, crate::commands::detected_gpu_total_mib())
}

/// Enregistre le parallélisme maximal (1–8) et retourne la valeur validée.
pub fn set_max_parallel(db: &Db, value: u32) -> Result<u32, String> {
    if !(glm_memory::SUBAGENT_PARALLEL_MIN..=glm_memory::SUBAGENT_PARALLEL_MAX).contains(&value) {
        return Err(format!(
            "Parallélisme borné entre {} et {} sous-agents.",
            glm_memory::SUBAGENT_PARALLEL_MIN,
            glm_memory::SUBAGENT_PARALLEL_MAX
        ));
    }
    db.set_setting(glm_memory::SUBAGENT_PARALLEL_KEY, &value.to_string())
        .map_err(|error| error.to_string())?;
    Ok(value)
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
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
    pub template_id: Option<String>,
    pub template_name: Option<String>,
    pub template_icon: Option<String>,
    pub status: String,
    pub reasoning: String,
    pub output: String,
    pub logs: Vec<SubagentLog>,
    pub report: String,
    pub diff: String,
    pub files_changed: u32,
    pub insertions: u32,
    pub deletions: u32,
    pub budget_used: u32,
    pub budget_total: u32,
    pub budget_exhausted: bool,
    pub tokens_in: u32,
    pub tokens_out: u32,
    pub cost_usd: f64,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub active_tool: Option<String>,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Default)]
struct RoleConfig {
    template_id: Option<String>,
    template_name: Option<String>,
    template_icon: Option<String>,
    profile_id: Option<String>,
    profile_name: Option<String>,
    prompt: Option<String>,
    tools: Option<Vec<String>>,
    provider_id: Option<String>,
    model: Option<String>,
    max_iterations: Option<u32>,
    temperature: Option<f64>,
    max_tokens: Option<u32>,
    top_p: Option<f64>,
    /// Bot compagnon ciblé : allowlist d'outils et invitations par bot.
    bot: Option<glm_memory::Bot>,
}

impl RoleConfig {
    fn from_template(template: SubagentTemplate) -> Self {
        Self {
            template_id: Some(template.id),
            template_name: Some(template.name),
            template_icon: Some(template.icon),
            prompt: Some(template.system_prompt),
            tools: Some(template.tools),
            model: template.default_model,
            max_iterations: Some(template.max_iterations),
            ..Self::default()
        }
    }

    fn from_profile(profile: SubagentProfile) -> Self {
        Self {
            profile_id: Some(profile.id),
            profile_name: Some(profile.name),
            prompt: Some(profile.system_prompt),
            tools: Some(profile.tools),
            provider_id: profile.provider_id,
            model: profile.model,
            max_iterations: Some(profile.max_iterations),
            temperature: profile.temperature,
            ..Self::default()
        }
    }

    /// Rôle issu d'un bot compagnon : persona, modèle, outils et paramètres du
    /// bot, avec ses mémoires pertinentes pour la mission.
    fn from_bot(bot: glm_memory::Bot, memories: &[glm_memory::MemoryItem]) -> Self {
        let mut prompt = bot.persona.trim().to_string();
        if bot.memory_enabled && !memories.is_empty() {
            prompt.push_str(
                "\n\nMémoires de ce bot pertinentes pour la mission (utilise-les si elles sont utiles) :\n",
            );
            for memory in memories {
                prompt.push_str(&format!("- {}\n", memory.content.trim()));
            }
        }
        Self {
            template_id: Some(bot_template_id(&bot.id)),
            template_name: Some(bot.name.clone()),
            template_icon: Some(bot.avatar_seed.clone()),
            prompt: Some(prompt),
            tools: Some(bot.tools.clone()),
            provider_id: bot.provider_id.clone(),
            model: bot.model.clone(),
            temperature: bot.temperature,
            max_tokens: bot.max_tokens,
            top_p: bot.top_p,
            bot: Some(bot),
            ..Self::default()
        }
    }

    fn is_bot(&self) -> bool {
        self.bot.is_some()
    }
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

fn emit<R: Runtime>(app: &AppHandle<R>, view: &SubagentView) {
    let _ = app.emit(EVENT_SUBAGENT, view.clone());
}

fn view_from_run(run: SubagentRun) -> SubagentView {
    SubagentView {
        id: run.id,
        parent_session: run.parent_session_id,
        task: run.task,
        worktree: run.worktree,
        branch: run.branch,
        profile_id: run.profile_id,
        profile_name: run.profile_name,
        template_id: run.template_id,
        template_name: run.template_name,
        template_icon: run.template_icon,
        status: run.status,
        reasoning: run.reasoning,
        output: run.output,
        logs: serde_json::from_str(&run.logs).unwrap_or_default(),
        report: run.report,
        diff: run.diff,
        files_changed: run.files_changed,
        insertions: run.insertions,
        deletions: run.deletions,
        budget_used: run.budget_used,
        budget_total: run.budget_total,
        budget_exhausted: run.budget_exhausted,
        tokens_in: run.tokens_in,
        tokens_out: run.tokens_out,
        cost_usd: run.cost_usd,
        provider_id: run.provider_id,
        model: run.model,
        active_tool: None,
        error: run.error,
        created_at: run.created_at,
        updated_at: run.updated_at,
    }
}

fn run_from_view(view: &SubagentView) -> SubagentRun {
    let terminal = matches!(
        view.status.as_str(),
        "done" | "failed" | "stopped" | "interrupted"
    );
    SubagentRun {
        id: view.id.clone(),
        parent_session_id: view.parent_session.clone(),
        task: view.task.clone(),
        worktree: view.worktree.clone(),
        branch: view.branch.clone(),
        template_id: view.template_id.clone(),
        template_name: view.template_name.clone(),
        template_icon: view.template_icon.clone(),
        profile_id: view.profile_id.clone(),
        profile_name: view.profile_name.clone(),
        status: view.status.clone(),
        output: view.output.clone(),
        reasoning: view.reasoning.clone(),
        logs: serde_json::to_string(&view.logs).unwrap_or_else(|_| "[]".into()),
        report: view.report.clone(),
        diff: view.diff.clone(),
        files_changed: view.files_changed,
        insertions: view.insertions,
        deletions: view.deletions,
        budget_used: view.budget_used,
        budget_total: view.budget_total,
        budget_exhausted: view.budget_exhausted,
        tokens_in: view.tokens_in,
        tokens_out: view.tokens_out,
        cost_usd: view.cost_usd,
        provider_id: view.provider_id.clone(),
        model: view.model.clone(),
        error: view.error.clone(),
        created_at: view.created_at,
        updated_at: view.updated_at,
        started_at: (view.status != "queued").then_some(view.created_at),
        finished_at: terminal.then_some(view.updated_at),
    }
}

fn persist_view(db: &Db, view: &SubagentView) {
    let _ = db.save_subagent_run(&run_from_view(view));
}

async fn update<R: Runtime, F: FnOnce(&mut SubagentView)>(
    manager: &SubagentManager,
    app: &AppHandle<R>,
    db: &Db,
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
    persist_view(db, &view);
    emit(app, &view);
}

/// Un sous-agent ne peut pas relancer d'autres sous-agents ni ouvrir une
/// nouvelle mission (pas de récursion).
fn nested_delegation_tool(name: &str) -> bool {
    matches!(
        name,
        "spawn_subagent"
            | "delegate_to_bot"
            | "plan_mission"
            | "verify_mission"
            | "run_mission"
            | "mission_status"
            | "wait_mission"
            | "list_missions"
            | "search_tools"
    )
}

/// Définitions réellement exposées au modèle selon l'allowlist du rôle.
/// `None` = aucun rôle (tous les outils) ; `Some([])` ou `__none__` = aucun.
pub(crate) fn allowed_definitions(
    state: &AppState,
    tools: Option<&[String]>,
) -> Vec<crate::tools::ToolSpec> {
    crate::tools::definitions(state)
        .into_iter()
        .filter(|spec| !nested_delegation_tool(&spec.definition.name))
        .filter(|spec| match tools {
            Some(list) => crate::tools::tool_allowed_for_profile(list, &spec.definition.name),
            None => true,
        })
        .collect()
}

/// Définitions exposées à un bot compagnon délégué : allowlist du bot
/// (outils + compétences) et interdiction de relancer un autre sous-agent.
pub(crate) fn allowed_definitions_for_bot(
    state: &AppState,
    bot: &glm_memory::Bot,
) -> Vec<crate::tools::ToolSpec> {
    crate::tools::definitions(state)
        .into_iter()
        .filter(|spec| !nested_delegation_tool(&spec.definition.name))
        .filter(|spec| crate::tools::tool_allowed_for_bot(bot, &spec.definition.name))
        .collect()
}

fn resolve_target(
    state: &AppState,
    role: &RoleConfig,
    fallback: Option<&(String, String)>,
) -> Result<(String, String), String> {
    let inherited = fallback.cloned().or_else(|| {
        state
            .active_model
            .lock()
            .ok()
            .and_then(|value| value.clone())
    });
    let inherited_model = inherited.as_ref().map(|(_, model)| model.clone());
    let inherited_provider = inherited.as_ref().map(|(provider, _)| provider.clone());
    match (role.provider_id.clone(), role.model.clone()) {
        (Some(provider_id), Some(model)) => Ok((provider_id, model)),
        (Some(provider_id), None) => Ok((
            provider_id,
            inherited_model.ok_or("Modèle actif introuvable pour le sous-agent.")?,
        )),
        (None, Some(model)) => Ok((
            inherited_provider.ok_or("Provider actif introuvable pour le sous-agent.")?,
            model,
        )),
        (None, None) => {
            inherited.ok_or_else(|| "Modèle actif introuvable pour le sous-agent.".into())
        }
    }
}

impl SubagentManager {
    /// Restaure les sous-agents persistés au démarrage. Les exécutions encore
    /// `queued`/`running` sont marquées `interrupted` (reprise manuelle).
    pub fn restore(db: &Db) -> Self {
        let _ = db.mark_interrupted_subagent_runs();
        let mut entries = HashMap::new();
        if let Ok(runs) = db.list_subagent_runs() {
            for run in runs {
                let view = view_from_run(run);
                entries.insert(view.id.clone(), view);
            }
        }
        Self {
            entries: Mutex::new(entries),
            cancels: std::sync::Mutex::new(HashMap::new()),
        }
    }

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

    /// Lance un sous-agent en arrière-plan (parallélisme réglable 1 à 8).
    ///
    /// `template_id` sélectionne un rôle spécialisé (`subagent_templates`) :
    /// son prompt, son allowlist d'outils, son budget et son modèle par défaut
    /// sont appliqués strictement. `profile_id` reste accepté pour les profils
    /// historiques et les automatisations.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn<R: Runtime>(
        self: &Arc<Self>,
        app: AppHandle<R>,
        state: AppState,
        parent_session: String,
        task: String,
        worktree: String,
        template_id: Option<String>,
        profile_id: Option<String>,
    ) -> Result<SubagentView, String> {
        self.spawn_with_target(
            app,
            state,
            parent_session,
            task,
            worktree,
            template_id,
            profile_id,
            None,
        )
    }

    /// Variante de `spawn` avec une cible provider/modèle explicite. Utilisée
    /// par le scheduler de missions pour que la reprise après redémarrage ne
    /// dépende pas du modèle actif du chat.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_with_target<R: Runtime>(
        self: &Arc<Self>,
        app: AppHandle<R>,
        state: AppState,
        parent_session: String,
        task: String,
        worktree: String,
        template_id: Option<String>,
        profile_id: Option<String>,
        target: Option<(String, String)>,
    ) -> Result<SubagentView, String> {
        let task = task.trim();
        if task.is_empty() {
            return Err("La mission du sous-agent est vide.".into());
        }
        if !Path::new(&worktree).is_dir() {
            return Err(format!("Worktree introuvable : {worktree}"));
        }
        crate::commands::ensure_budget(&state.db, false)?;
        let template_id = template_id.filter(|value| !value.trim().is_empty());
        let mut delegated_bot: Option<glm_memory::Bot> = None;
        let template = match template_id.as_deref() {
            Some(id) if is_bot_template_id(id) => {
                let bot_id = bot_id_from_template_id(id)
                    .ok_or_else(|| "Identifiant de bot compagnon invalide.".to_string())?;
                let bot = state
                    .db
                    .get_bot(bot_id)
                    .map_err(|error| error.to_string())?
                    .ok_or_else(|| format!("Bot compagnon introuvable : {bot_id}"))?;
                delegated_bot = Some(bot);
                None
            }
            Some(id) => {
                let template = state
                    .db
                    .get_subagent_template(id)
                    .map_err(|error| error.to_string())?
                    .ok_or_else(|| format!("Rôle de sous-agent introuvable : {id}"))?;
                Some(template)
            }
            None => None,
        };
        let profile = if template.is_none() && delegated_bot.is_none() {
            match profile_id.filter(|value| !value.trim().is_empty()) {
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
            }
        } else {
            None
        };
        let role = match (template, profile, delegated_bot) {
            (Some(template), _, _) => RoleConfig::from_template(template),
            (_, Some(profile), _) => RoleConfig::from_profile(profile),
            (_, _, Some(bot)) => {
                let memories = if bot.memory_enabled {
                    state
                        .db
                        .search_memories(task, Some(&bot.id), 5)
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                RoleConfig::from_bot(bot, &memories)
            }
            _ => RoleConfig::default(),
        };
        let limit = max_parallel(&state.db);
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
        if running >= limit {
            return Err(format!(
                "Limite de {limit} sous-agents simultanés atteinte (réglage 1–8)."
            ));
        }

        let (provider_id, model) = resolve_target(&state, &role, target.as_ref())?;
        let provider = crate::commands::resolve_provider(&state.db, &provider_id)?;
        let budget = role
            .max_iterations
            .map(|value| value as usize)
            .unwrap_or(SUBAGENT_BUDGET)
            .clamp(
                glm_memory::SUBAGENT_ITERATIONS_MIN as usize,
                glm_memory::SUBAGENT_ITERATIONS_MAX as usize,
            );
        let definitions = match &role.bot {
            Some(bot) => allowed_definitions_for_bot(&state, bot),
            None => allowed_definitions(&state, role.tools.as_deref()),
        };
        let system_prompt = role
            .prompt
            .as_deref()
            .map(str::trim)
            .filter(|prompt| !prompt.is_empty())
            .map(str::to_string);
        let sampling = SamplingOptions {
            temperature: role.temperature,
            max_tokens: role.max_tokens,
            top_p: role.top_p,
            ..SamplingOptions::default()
        };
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
            profile_id: role.profile_id.clone(),
            profile_name: role.profile_name.clone(),
            template_id: role.template_id.clone(),
            template_name: role.template_name.clone(),
            template_icon: role.template_icon.clone(),
            status: "queued".into(),
            reasoning: String::new(),
            output: String::new(),
            logs: Vec::new(),
            report: String::new(),
            diff: String::new(),
            files_changed: 0,
            insertions: 0,
            deletions: 0,
            budget_used: 0,
            budget_total: budget as u32,
            budget_exhausted: false,
            tokens_in: 0,
            tokens_out: 0,
            cost_usd: 0.0,
            provider_id: Some(provider_id.clone()),
            model: Some(model.clone()),
            active_tool: None,
            error: None,
            created_at: now_ms(),
            updated_at: now_ms(),
        };
        let manager = self.clone();
        // Comptage et réservation atomiques : plusieurs tâches de mission
        // peuvent démarrer en parallèle sans dépasser le plafond réglé.
        let mut entries = manager
            .entries
            .try_lock()
            .map_err(|_| "Sous-agents occupés, réessayez.".to_string())?;
        let limit = max_parallel(&state.db);
        let running = entries
            .values()
            .filter(|view| view.status == "running" || view.status == "queued")
            .count();
        if running >= limit {
            return Err(format!(
                "Limite de {limit} sous-agents simultanés atteinte (réglage 1–8)."
            ));
        }
        let token = CancellationToken::new();
        if let Ok(mut cancels) = self.cancels.lock() {
            cancels.insert(id.clone(), token.clone());
        }
        entries.insert(id.clone(), view.clone());
        drop(entries);
        persist_view(&state.db, &view);
        emit(&app, &view);

        let manager_task = manager.clone();
        let app_task = app.clone();
        let state_task = state.clone();
        let id_task = id.clone();
        let task_text = task.to_string();
        let worktree_path = view.worktree.clone();
        // Pour un bot compagnon, les définitions sont déjà filtrées par son
        // allowlist ; `None` évite d'appliquer en plus la sémantique des profils.
        let allowed_tools = if role.is_bot() {
            None
        } else {
            role.tools.clone()
        };
        let bot_name = role.bot.as_ref().map(|bot| bot.name.clone());
        let scope_worktree = worktree_path.clone();
        tauri::async_runtime::spawn(async move {
            crate::tools::with_subagent_worktree(
                scope_worktree,
                run(
                    manager_task,
                    app_task,
                    state_task,
                    id_task,
                    task_text,
                    worktree_path,
                    provider,
                    provider_id,
                    model,
                    budget,
                    system_prompt,
                    bot_name,
                    sampling,
                    allowed_tools,
                    definitions,
                    token,
                ),
            )
            .await;
        });
        Ok(view)
    }

    /// Lance un bot compagnon (Dot) comme sous-agent dans le dossier de
    /// travail courant, avec sa persona, son modèle, ses outils et son budget.
    pub fn spawn_bot<R: Runtime>(
        self: &Arc<Self>,
        app: AppHandle<R>,
        state: AppState,
        parent_session: String,
        bot: glm_memory::Bot,
        task: String,
    ) -> Result<SubagentView, String> {
        let workspace = working_directory(&state)
            .ok_or_else(|| "Dossier de travail introuvable pour le bot.".to_string())?;
        if !Path::new(&workspace).is_dir() {
            return Err(format!("Dossier de travail introuvable : {workspace}"));
        }
        self.spawn(
            app,
            state,
            parent_session,
            task,
            workspace,
            Some(bot_template_id(&bot.id)),
            None,
        )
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
async fn run<R: Runtime>(
    manager: Arc<SubagentManager>,
    app: AppHandle<R>,
    state: AppState,
    id: String,
    task: String,
    worktree: String,
    provider: Arc<dyn Provider>,
    provider_id: String,
    model: String,
    budget: usize,
    role_prompt: Option<String>,
    bot_name: Option<String>,
    sampling: SamplingOptions,
    allowed_tools: Option<Vec<String>>,
    definitions: Vec<crate::tools::ToolSpec>,
    cancel: CancellationToken,
) {
    update(&manager, &app, &state.db, &id, |view| {
        view.status = "running".into()
    })
    .await;
    let base_prompt = match bot_name.as_deref() {
        Some(name) => format!(
            "Tu es le bot compagnon « {name} » de GLM Desktop. Tu collabores avec GLM comme \
             sous-agent sur la mission demandée, dans le dossier de travail {worktree}. \
             Utilise tes outils avec parcimonie : quelques appels ciblés suffisent, et si un \
             outil échoue ou ne donne rien, change d'approche ou signale la limite. Ne consomme \
             pas tout ton budget en recherches ou essais successifs. Tu dois TOUJOURS terminer \
             par un rapport final complet rédigé directement dans ton message (réponse explicite \
             à la mission, faits, chiffres, sources, limites et points restants), directement \
             exploitable par GLM. Ne t'arrête jamais sans rapport final et ne prétends jamais \
             avoir fait une action que tu n'as pas réellement exécutée."
        ),
        None => format!(
            "Tu es un sous-agent de code isolé. Tu travailles uniquement dans le worktree {worktree}. \
             Accomplis la mission demandée avec les outils disponibles, sans multiplier les essais \
             inutiles, et termine TOUJOURS par un rapport final concis : ce que tu as fait, les \
             résultats vérifiés, les fichiers modifiés et les points restants. Ne touche pas au \
             dépôt principal et ne t'arrête jamais sans rapport final."
        ),
    };
    let system_prompt = match role_prompt.as_deref() {
        Some(profile) => format!("{profile}\n\n{base_prompt}"),
        None => base_prompt,
    };
    let mut conversation = vec![Message::system(system_prompt), Message::user(task.clone())];
    let mut output = String::new();
    let mut reasoning = String::new();
    let mut logs: Vec<SubagentLog> = Vec::new();
    let mut stopped = false;
    let mut failed = false;
    let mut budget_used = 0u32;
    let mut budget_exhausted = false;
    let mut usage = Usage::default();
    let mut cost_usd = 0f64;
    let budget_total = budget as u32;
    let mut last_error: Option<String> = None;
    let mut pass = 0u32;
    let mut injection_pending = false;

    'passes: loop {
        pass += 1;
        for iteration in 0..budget {
            if cancel.is_cancelled() {
                stopped = true;
                break;
            }
            budget_used = (iteration + 1) as u32;
            update(&manager, &app, &state.db, &id, |view| {
                view.budget_used = budget_used;
                view.budget_total = budget_total;
                view.active_tool = None;
            })
            .await;
            let mut receiver = match crate::resilience::retry_llm_chat(
                provider.as_ref(),
                &model,
                conversation.clone(),
                definitions
                    .iter()
                    .map(|spec| spec.definition.clone())
                    .collect(),
                sampling.clone(),
                cancel.clone(),
                &crate::resilience::TokioClock,
            )
            .await
            {
                Ok(receiver) => receiver,
                Err(failure) => {
                    failed = true;
                    let message = format!(
                        "{} [classe : {} · {} essai(s)]",
                        failure.last_error,
                        failure.class.as_str(),
                        failure.attempts
                    );
                    last_error = Some(message.clone());
                    update(&manager, &app, &state.db, &id, |view| {
                        view.error = Some(message)
                    })
                    .await;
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
                        crate::output::trim_tail(&mut output, MAX_OUTPUT);
                        if last_emit.elapsed() >= Duration::from_millis(400) {
                            let snapshot = output.clone();
                            update(&manager, &app, &state.db, &id, |view| {
                                view.output = snapshot
                            })
                            .await;
                            last_emit = Instant::now();
                        }
                    }
                    ChatEvent::Thinking { delta } => {
                        reasoning.push_str(&delta);
                        if last_emit.elapsed() >= Duration::from_millis(400) {
                            let snapshot = reasoning.clone();
                            update(&manager, &app, &state.db, &id, |view| {
                                view.reasoning = snapshot
                            })
                            .await;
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
                    ChatEvent::Done {
                        usage: step_usage,
                        stopped: was,
                    } => {
                        usage.prompt_tokens =
                            usage.prompt_tokens.saturating_add(step_usage.prompt_tokens);
                        usage.eval_tokens =
                            usage.eval_tokens.saturating_add(step_usage.eval_tokens);
                        cost_usd = crate::commands_providers::estimate_cost(
                            &model,
                            usage.prompt_tokens,
                            usage.eval_tokens,
                        );
                        if was {
                            stopped = true;
                        }
                        break;
                    }
                    ChatEvent::Error { message } => {
                        failed = true;
                        last_error = Some(message.clone());
                        update(&manager, &app, &state.db, &id, |view| {
                            view.error = Some(message)
                        })
                        .await;
                        break;
                    }
                }
            }
            {
                let output_snapshot = output.clone();
                let reasoning_snapshot = reasoning.clone();
                update(&manager, &app, &state.db, &id, |view| {
                    view.output = output_snapshot;
                    view.reasoning = reasoning_snapshot;
                    view.budget_used = budget_used;
                    view.budget_total = budget_total;
                    view.tokens_in = usage.prompt_tokens;
                    view.tokens_out = usage.eval_tokens;
                    view.cost_usd = cost_usd;
                    view.active_tool = None;
                })
                .await;
            }
            if calls.is_empty() || stopped || failed || cancel.is_cancelled() {
                break;
            }
            if iteration + 1 == budget {
                budget_exhausted = true;
                update(&manager, &app, &state.db, &id, |view| {
                    view.budget_exhausted = true
                })
                .await;
            }
            for call in &mut calls {
                if call.id.is_empty() {
                    call.id = format!("{}-{}", call.name, uuid::Uuid::new_v4());
                }
            }
            conversation.push(Message::assistant_tool_calls(iteration_text, calls.clone()));
            for call in calls {
                let allowed = allowed_tools
                    .as_deref()
                    .map(|list| crate::tools::tool_allowed_for_profile(list, &call.name))
                    .unwrap_or(true);
                let spec = if allowed {
                    definitions
                        .iter()
                        .find(|spec| spec.definition.name == call.name)
                } else {
                    None
                };
                update(&manager, &app, &state.db, &id, |view| {
                    view.active_tool = Some(call.name.clone())
                })
                .await;
                let verdict = spec
                    .as_ref()
                    .and_then(|spec| crate::tools::classify(&state, spec, &call.arguments));
                let security = verdict
                    .as_ref()
                    .map(|value| value.class.as_str().to_string());
                let mut status = "failed";
                let mut injection_severity: Option<u8> = None;
                let mut injection_excerpt: Option<String> = None;
                let result;
                if !allowed {
                    status = "blocked";
                    result = format!("Outil non autorisé par le rôle : {}.", call.name);
                } else if let Some(spec) = &spec {
                    let class = verdict.as_ref().map(|value| value.class);
                    let privileged_allowed = class
                        == Some(glm_tools::security::SecurityClass::Privileged)
                        && crate::tools::privileged_allowed(&state, spec, &call.arguments);
                    if matches!(class, Some(glm_tools::security::SecurityClass::Blocked))
                        || (class == Some(glm_tools::security::SecurityClass::Privileged)
                            && !privileged_allowed)
                    {
                        status = "blocked";
                        result = verdict
                            .as_ref()
                            .map(|value| format!("Commande bloquée : {}", value.reason))
                            .unwrap_or_else(|| "Commande bloquée.".into());
                    } else {
                        let destructive =
                            class == Some(glm_tools::security::SecurityClass::Destructive);
                        let escalated = verdict.as_ref().is_some_and(|value| value.escalated);
                        let strict_injection = crate::approvals::injection_forces_approval(
                            &state,
                            injection_pending,
                            &call.name,
                            security.as_deref(),
                        );
                        let needs_approval = strict_injection
                            || crate::tools::approval_required(
                                &state,
                                spec,
                                &call.arguments,
                                verdict.as_ref(),
                            );
                        let approved = if needs_approval {
                            if strict_injection {
                                injection_pending = false;
                                crate::chat::request_approval(
                                    &app,
                                    &state,
                                    &view_parent(&manager, &id).await,
                                    &id,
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
                                        crate::chat::request_approval(
                                            &app,
                                            &state,
                                            &view_parent(&manager, &id).await,
                                            &id,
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
                            match crate::tools::execute_detailed(&state, spec, &call.arguments)
                                .await
                            {
                                Ok(execution) => {
                                    if let Some(verdict) = execution.injection {
                                        injection_severity = Some(verdict.severity);
                                        injection_excerpt = verdict.excerpt;
                                        if crate::approvals::injection_strict(&state) {
                                            injection_pending = true;
                                        }
                                    }
                                    status = "done";
                                    result = execution.text;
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
                    None,
                    injection_severity,
                    injection_excerpt.as_deref(),
                );
                let logs_snapshot = logs.clone();
                update(&manager, &app, &state.db, &id, |view| {
                    view.logs = logs_snapshot;
                    view.active_tool = None;
                })
                .await;
                let context_result: String =
                    result.chars().take(SUBAGENT_TOOL_RESULT_CHARS).collect();
                conversation.push(Message::tool_result(&call, context_result));
                compact_subagent_observations(
                    &mut conversation,
                    SUBAGENT_KEEP_RECENT_RESULTS,
                    SUBAGENT_OLD_RESULT_CHARS,
                );
            }
        }

        // Un sous-agent en échec bénéficie d'un unique re-prompt correctif
        // avec le message d'erreur avant d'être marqué failed.
        if failed && pass == 1 && !stopped && !cancel.is_cancelled() {
            let message = last_error
                .clone()
                .unwrap_or_else(|| "échec inconnu".to_string());
            failed = false;
            last_error = None;
            update(&manager, &app, &state.db, &id, |view| {
                view.error = None;
                view.active_tool = None;
            })
            .await;
            conversation.push(Message::user(format!(
                "La tentative précédente a échoué avec l'erreur suivante : {message}. \
                 Analyse l'erreur, corrige ta démarche et termine la mission."
            )));
            continue 'passes;
        }
        break;
    }

    // Garantit un rapport final exploitable : si le budget d'outils est épuisé
    // ou si le modèle n'a produit aucun texte (uniquement raisonnement/appels),
    // on effectue un dernier appel SANS outils pour forcer la synthèse.
    let mut synthesized: Option<String> = None;
    if !stopped
        && !cancel.is_cancelled()
        && !failed
        && (budget_exhausted || output.trim().is_empty())
    {
        let reason = if budget_exhausted {
            "Le budget d'itérations d'outils est épuisé."
        } else {
            "Tu n'as pas encore produit de réponse finale."
        };
        let prompt = format!(
            "{reason} Tu ne dois plus appeler d'outils. Rédige MAINTENANT dans ta réponse \
             finale un rapport complet, structuré et directement exploitable par GLM à partir \
             des informations déjà obtenues : réponds explicitement à la mission, donne les \
             faits, chiffres et sources disponibles, signale les limites ou informations \
             manquantes et ne raconte pas seulement ta démarche. Ne renvoie pas de réponse vide."
        );
        if let Some((text, thinking, final_usage)) = synthesize_subagent_report(
            provider.as_ref(),
            &model,
            &conversation,
            &prompt,
            &sampling,
            &cancel,
        )
        .await
        {
            usage.prompt_tokens = usage
                .prompt_tokens
                .saturating_add(final_usage.prompt_tokens);
            usage.eval_tokens = usage.eval_tokens.saturating_add(final_usage.eval_tokens);
            cost_usd = crate::commands_providers::estimate_cost(
                &model,
                usage.prompt_tokens,
                usage.eval_tokens,
            );
            if !thinking.trim().is_empty() {
                if !reasoning.is_empty() {
                    reasoning.push_str("\n\n");
                }
                reasoning.push_str(&thinking);
            }
            if !text.trim().is_empty() {
                synthesized = Some(text.trim().to_string());
            }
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
    let report = match synthesized {
        Some(text) => text,
        None if budget_exhausted => fallback_subagent_report(&logs, ""),
        None if output.trim().is_empty() => fallback_subagent_report(&logs, &output),
        None => output.trim().to_string(),
    };
    let final_provider_id = provider_id;
    let final_model = model;
    update(&manager, &app, &state.db, &id, |view| {
        view.status = status.into();
        view.provider_id = Some(final_provider_id);
        view.model = Some(final_model);
        view.report = report;
        view.reasoning = reasoning.clone();
        view.diff = diff.text;
        view.files_changed = diff.files_changed;
        view.insertions = diff.insertions;
        view.deletions = diff.deletions;
        view.output = view.report.clone();
        view.logs = logs.clone();
        view.budget_used = budget_used;
        view.budget_total = budget_total;
        view.budget_exhausted = budget_exhausted;
        view.tokens_in = usage.prompt_tokens;
        view.tokens_out = usage.eval_tokens;
        view.cost_usd = cost_usd;
        view.active_tool = None;
    })
    .await;
    let _ = app.emit(crate::commands_costs::EVENT_COST_UPDATE, ());
    if status == "done" {
        if let Some(view) = manager.get(&id).await {
            if !view.report.trim().is_empty() {
                state.queue_subagent_report(
                    &view.parent_session,
                    crate::state::SubagentReport {
                        id: view.id.clone(),
                        task: view.task.clone(),
                        report: view.report.clone(),
                    },
                );
            }
        }
    }
    if let Ok(mut cancels) = manager.cancels.lock() {
        cancels.remove(&id);
    }
}

/// Compacte les anciens résultats d'outils dans la conversation d'un
/// sous-agent pour contenir la fenêtre de contexte et le coût en tokens.
fn compact_subagent_observations(
    conversation: &mut [Message],
    keep_recent: usize,
    max_chars: usize,
) {
    let indices: Vec<usize> = conversation
        .iter()
        .enumerate()
        .filter(|(_, message)| message.role == glm_llm::Role::Tool)
        .map(|(index, _)| index)
        .collect();
    if indices.len() <= keep_recent {
        return;
    }
    let cutoff = indices.len() - keep_recent;
    for index in indices.into_iter().take(cutoff) {
        let length = conversation[index].content.chars().count();
        if length > max_chars {
            let kept: String = conversation[index]
                .content
                .chars()
                .take(max_chars)
                .collect();
            conversation[index].content =
                format!("{kept}\n[… résultat d'outil antérieur tronqué · {length} caractères ]");
        }
    }
}

/// Dernier appel au modèle sans outils pour obtenir un rapport final lorsque
/// le budget d'itérations est épuisé ou que la sortie texte est vide.
async fn synthesize_subagent_report(
    provider: &dyn Provider,
    model: &str,
    conversation: &[Message],
    instruction: &str,
    sampling: &SamplingOptions,
    cancel: &CancellationToken,
) -> Option<(String, String, Usage)> {
    let mut final_conversation = conversation.to_vec();
    final_conversation.push(Message::user(instruction.to_string()));
    let mut receiver = crate::resilience::retry_llm_chat(
        provider,
        model,
        final_conversation,
        Vec::new(),
        sampling.clone(),
        cancel.clone(),
        &crate::resilience::TokioClock,
    )
    .await
    .ok()?;
    let mut text = String::new();
    let mut thinking = String::new();
    let mut usage = Usage::default();
    while let Some(event) = receiver.recv().await {
        match event {
            ChatEvent::Token { delta } => text.push_str(&delta),
            ChatEvent::Thinking { delta } => thinking.push_str(&delta),
            ChatEvent::Done { usage: step, .. } => {
                usage.prompt_tokens = usage.prompt_tokens.saturating_add(step.prompt_tokens);
                usage.eval_tokens = usage.eval_tokens.saturating_add(step.eval_tokens);
                break;
            }
            ChatEvent::Error { .. } => return None,
            ChatEvent::ToolCall { .. } => {}
        }
    }
    Some((text, thinking, usage))
}

/// Rapport de secours déterministe si la synthèse finale du modèle échoue :
/// reprend les derniers résultats d'outils utiles pour ne jamais livrer vide.
fn fallback_subagent_report(logs: &[SubagentLog], output: &str) -> String {
    let output = output.trim();
    if !output.is_empty() {
        return output.to_string();
    }
    let mut lines = vec![
        "Rapport automatique (synthèse du modèle indisponible). Derniers résultats d'outils :"
            .to_string(),
    ];
    let mut recent: Vec<&SubagentLog> = logs
        .iter()
        .rev()
        .filter(|log| log.status == "done" && !log.result.trim().is_empty())
        .take(4)
        .collect();
    recent.reverse();
    for log in recent {
        lines.push(format!(
            "- {} : {}",
            log.name,
            log.result.chars().take(1_200).collect::<String>()
        ));
    }
    if lines.len() == 1 {
        "Aucun résultat exploitable n'a pu être produit dans le budget imparti.".to_string()
    } else {
        lines.join("\n")
    }
}

/// Contexte de reprise : mission d'origine + journal de la tentative précédente.
pub fn resume_task_text(view: &SubagentView) -> String {
    let mut text = view.task.trim().to_string();
    text.push_str(
        "\n\nReprise après interruption : voici le journal de la tentative précédente.\n",
    );
    if !view.logs.is_empty() {
        text.push_str("Outils déjà utilisés :\n");
        for log in &view.logs {
            text.push_str(&format!(
                "- {} [{}] : {}\n",
                log.name,
                log.status,
                log.result.chars().take(300).collect::<String>()
            ));
        }
    }
    if !view.output.trim().is_empty() {
        text.push_str("Dernière sortie connue :\n");
        text.push_str(&view.output.chars().take(2000).collect::<String>());
        text.push('\n');
    }
    if !view.report.trim().is_empty() {
        text.push_str("Dernier rapport :\n");
        text.push_str(&view.report.chars().take(2000).collect::<String>());
        text.push('\n');
    }
    text
}

async fn view_parent(manager: &SubagentManager, id: &str) -> String {
    manager
        .get(id)
        .await
        .map(|view| view.parent_session)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> AppState {
        AppState::new(Db::open_in_memory().expect("base"))
    }

    #[test]
    fn mission_tools_are_not_exposed_to_subagents() {
        for tool in [
            "spawn_subagent",
            "delegate_to_bot",
            "plan_mission",
            "verify_mission",
            "run_mission",
            "mission_status",
            "wait_mission",
            "list_missions",
            "search_tools",
        ] {
            assert!(nested_delegation_tool(tool), "{tool}");
        }
        assert!(!nested_delegation_tool("read_file"));
        assert!(!nested_delegation_tool("run_command"));
    }

    #[test]
    fn resolve_target_uses_explicit_fallback_and_role_override() {
        let state = state();
        let fallback = ("provider-mission".to_string(), "modele-mission".to_string());
        let target = resolve_target(&state, &RoleConfig::default(), Some(&fallback))
            .expect("fallback explicite");
        assert_eq!(target, fallback);

        let role = RoleConfig {
            provider_id: Some("provider-role".to_string()),
            model: Some("modele-role".to_string()),
            ..RoleConfig::default()
        };
        let target = resolve_target(&state, &role, Some(&fallback)).expect("rôle prioritaire");
        assert_eq!(
            target,
            ("provider-role".to_string(), "modele-role".to_string())
        );

        *state.active_model.lock().expect("verrou") =
            Some(("provider-actif".to_string(), "modele-actif".to_string()));
        let target = resolve_target(&state, &RoleConfig::default(), None).expect("modèle actif");
        assert_eq!(
            target,
            ("provider-actif".to_string(), "modele-actif".to_string())
        );
    }

    #[test]
    fn mission_parallel_reserves_a_slot_for_the_rest_of_the_app() {
        let db = Db::open_in_memory().expect("db");
        // Défaut : 4 sous-agents au total, 1 réservé → 3 pour une mission.
        assert_eq!(max_parallel(&db), 4);
        assert_eq!(mission_parallel_with_vram(&db, None), 3);
        db.set_setting(MISSION_RESERVE_KEY, "2").expect("réserve");
        assert_eq!(mission_parallel_with_vram(&db, None), 2);
        db.set_setting(MISSION_RESERVE_KEY, "99").expect("réserve");
        assert_eq!(
            mission_parallel_with_vram(&db, None),
            1,
            "au moins un créneau pour la mission"
        );
        set_max_parallel(&db, 1).expect("max 1");
        assert_eq!(mission_parallel_with_vram(&db, None), 1);
        // Surcharge explicite (adaptation VRAM) prioritaire, bornée par le plafond global.
        db.set_setting(MISSION_RESERVE_KEY, "1").expect("réserve");
        set_max_parallel(&db, 8).expect("max 8");
        db.set_setting("missions.maxParallel", "2")
            .expect("override");
        assert_eq!(mission_parallel_with_vram(&db, Some(4_096)), 2);
        db.set_setting("missions.maxParallel", "99")
            .expect("override");
        assert_eq!(
            mission_parallel_with_vram(&db, None),
            7,
            "valeur invalide ignorée → réserve"
        );
    }

    #[test]
    fn mission_parallel_caps_automatically_according_to_vram() {
        assert_eq!(mission_vram_cap(None), None);
        assert_eq!(mission_vram_cap(Some(0)), None);
        assert_eq!(mission_vram_cap(Some(4_096)), Some(1));
        assert_eq!(mission_vram_cap(Some(6_144)), Some(2));
        assert_eq!(mission_vram_cap(Some(12_288)), Some(3));
        assert_eq!(mission_vram_cap(Some(24_576)), None);

        let db = Db::open_in_memory().expect("db");
        // 4 sous-agents - 1 réservé = 3, plafonné par la VRAM.
        assert_eq!(mission_parallel_with_vram(&db, Some(4_096)), 1);
        assert_eq!(mission_parallel_with_vram(&db, Some(6_144)), 2);
        assert_eq!(mission_parallel_with_vram(&db, Some(8_192)), 2);
        assert_eq!(mission_parallel_with_vram(&db, Some(16_384)), 3);
        assert_eq!(mission_parallel_with_vram(&db, Some(32_768)), 3);
        // Le plafond explicite reste prioritaire même sur petite VRAM.
        db.set_setting("missions.maxParallel", "4")
            .expect("override");
        assert_eq!(mission_parallel_with_vram(&db, Some(4_096)), 4);
    }

    #[test]
    fn parallelisme_borne_1_a_8_et_reglable() {
        let state = state();
        assert_eq!(max_parallel(&state.db), 4);
        assert_eq!(set_max_parallel(&state.db, 8).expect("8"), 8);
        assert_eq!(max_parallel(&state.db), 8);
        assert_eq!(set_max_parallel(&state.db, 1).expect("1"), 1);
        assert_eq!(max_parallel(&state.db), 1);
        assert!(set_max_parallel(&state.db, 0).is_err());
        assert!(set_max_parallel(&state.db, 9).is_err());
        state
            .db
            .set_setting(glm_memory::SUBAGENT_PARALLEL_KEY, "99")
            .expect("setting");
        assert_eq!(max_parallel(&state.db), 8, "borne haute appliquée");
        state
            .db
            .set_setting(glm_memory::SUBAGENT_PARALLEL_KEY, "0")
            .expect("setting");
        assert_eq!(max_parallel(&state.db), 1, "borne basse appliquée");
    }

    #[test]
    fn allowlist_modele_et_roles_presents_en_base() {
        let state = state();
        let templates = state.db.list_subagent_templates().expect("templates");
        assert_eq!(templates.len(), 10);
        let dev = state
            .db
            .get_subagent_template("dev-senior")
            .expect("lecture")
            .expect("dev-senior");
        let definitions = allowed_definitions(&state, Some(&dev.tools));
        let names: Vec<&str> = definitions
            .iter()
            .map(|spec| spec.definition.name.as_str())
            .collect();
        assert!(names.contains(&"read_file"));
        assert!(names.contains(&"edit_file"));
        assert!(!names.contains(&"web_search"));
        let reader = state
            .db
            .get_subagent_template("relecteur-code")
            .expect("lecture")
            .expect("relecteur");
        let names: Vec<String> = allowed_definitions(&state, Some(&reader.tools))
            .into_iter()
            .map(|spec| spec.definition.name)
            .collect();
        assert!(!names.iter().any(|name| name == "write_file"));
        assert!(!names.iter().any(|name| name == "run_command"));
        assert!(allowed_definitions(&state, Some(&[])).is_empty());
        assert!(
            allowed_definitions(&state, Some(&[glm_core::NONE_ALLOWLIST.to_string()])).is_empty()
        );
        assert!(!allowed_definitions(&state, None).is_empty());
    }

    struct LoopProvider {
        calls: Arc<std::sync::atomic::AtomicUsize>,
        tool: String,
        arguments: serde_json::Value,
    }

    #[async_trait::async_trait]
    impl Provider for LoopProvider {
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
            let iteration = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
            let _ = sender.send(ChatEvent::ToolCall {
                id: format!("call-{iteration}"),
                name: self.tool.clone(),
                arguments: self.arguments.clone(),
            });
            let _ = sender.send(ChatEvent::Done {
                usage: Usage {
                    prompt_tokens: 10,
                    eval_tokens: 5,
                },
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

    fn pending_view(id: &str, worktree: &str, budget: u32) -> SubagentView {
        SubagentView {
            id: id.into(),
            parent_session: "parent".into(),
            task: "mission".into(),
            worktree: worktree.into(),
            branch: "test".into(),
            profile_id: None,
            profile_name: None,
            template_id: Some("dev-senior".into()),
            template_name: Some("Développeur senior".into()),
            template_icon: Some("code".into()),
            status: "queued".into(),
            reasoning: String::new(),
            output: String::new(),
            logs: Vec::new(),
            report: String::new(),
            diff: String::new(),
            files_changed: 0,
            insertions: 0,
            deletions: 0,
            budget_used: 0,
            budget_total: budget,
            budget_exhausted: false,
            tokens_in: 0,
            tokens_out: 0,
            cost_usd: 0.0,
            provider_id: None,
            model: None,
            active_tool: None,
            error: None,
            created_at: 1,
            updated_at: 1,
        }
    }

    #[tokio::test]
    async fn budget_strict_et_cout_comptabilise() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let state = state();
        let dir = tempfile::tempdir().expect("tempdir");
        let file = dir.path().join("README.md");
        std::fs::write(&file, "contenu").expect("fichier");
        state
            .db
            .set_setting(
                crate::commands_settings::WORKING_DIR_KEY,
                dir.path().to_string_lossy().as_ref(),
            )
            .expect("working dir");
        let manager = Arc::new(SubagentManager::default());
        let id = "sub-budget";
        manager.entries.lock().await.insert(
            id.into(),
            pending_view(id, dir.path().to_string_lossy().as_ref(), 3),
        );
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let provider = Arc::new(LoopProvider {
            calls: calls.clone(),
            tool: "read_file".into(),
            arguments: serde_json::json!({ "path": file.to_string_lossy() }),
        });
        let allowed = vec!["read_file".to_string()];
        let definitions = allowed_definitions(&state, Some(&allowed));
        run(
            manager.clone(),
            handle,
            state,
            id.into(),
            "lis le fichier".into(),
            dir.path().to_string_lossy().into_owned(),
            provider,
            "prov-test".into(),
            "deepseek-chat".into(),
            3,
            Some("Rôle de test".into()),
            None,
            SamplingOptions::default(),
            Some(allowed),
            definitions,
            CancellationToken::new(),
        )
        .await;
        let view = manager.get(id).await.expect("vue");
        assert_eq!(
            calls.load(std::sync::atomic::Ordering::SeqCst),
            4,
            "budget strict : 3 itérations + 1 appel de synthèse finale sans outil"
        );
        assert_eq!(view.budget_used, 3);
        assert_eq!(view.budget_total, 3);
        assert!(view.budget_exhausted);
        assert_eq!(view.logs.len(), 3);
        assert_eq!(view.tokens_in, 40);
        assert_eq!(view.tokens_out, 20);
        assert!(view.cost_usd > 0.0, "coût estimé non nul");
        assert_eq!(view.status, "done");
        assert!(
            view.report.contains("Rapport automatique") && view.report.contains("read_file"),
            "rapport de secours non vide attendu : {}",
            view.report
        );
        assert!(view.active_tool.is_none());
    }

    struct FinalReportProvider {
        calls: Arc<std::sync::atomic::AtomicUsize>,
        path: String,
    }

    #[async_trait::async_trait]
    impl Provider for FinalReportProvider {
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
            tools: Vec<glm_llm::ToolDefinition>,
            _options: SamplingOptions,
            _cancel: CancellationToken,
        ) -> Result<glm_llm::provider::ChatStream, glm_llm::LlmError> {
            let iteration = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
            if tools.is_empty() {
                let _ = sender.send(ChatEvent::Token {
                    delta: "Rapport final : Casablanca-Settat domine le PIB national.".into(),
                });
                let _ = sender.send(ChatEvent::Done {
                    usage: Usage {
                        prompt_tokens: 7,
                        eval_tokens: 3,
                    },
                    stopped: false,
                });
            } else {
                let _ = sender.send(ChatEvent::ToolCall {
                    id: format!("call-{iteration}"),
                    name: "read_file".into(),
                    arguments: serde_json::json!({ "path": self.path }),
                });
                let _ = sender.send(ChatEvent::Done {
                    usage: Usage {
                        prompt_tokens: 10,
                        eval_tokens: 5,
                    },
                    stopped: false,
                });
            }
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
    async fn budget_epuise_force_une_synthese_finale_sans_outils() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let state = state();
        let dir = tempfile::tempdir().expect("tempdir");
        let file = dir.path().join("donnees.txt");
        std::fs::write(&file, "Casablanca-Settat 32,2 % du PIB").expect("fichier");
        state
            .db
            .set_setting(
                crate::commands_settings::WORKING_DIR_KEY,
                dir.path().to_string_lossy().as_ref(),
            )
            .expect("working dir");
        let manager = Arc::new(SubagentManager::default());
        let id = "sub-final";
        manager.entries.lock().await.insert(
            id.into(),
            pending_view(id, dir.path().to_string_lossy().as_ref(), 2),
        );
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let provider = Arc::new(FinalReportProvider {
            calls: calls.clone(),
            path: file.to_string_lossy().into_owned(),
        });
        let allowed = vec!["read_file".to_string()];
        let definitions = allowed_definitions(&state, Some(&allowed));
        run(
            manager.clone(),
            handle,
            state,
            id.into(),
            "Quelle région est la plus riche ?".into(),
            dir.path().to_string_lossy().into_owned(),
            provider,
            "prov-test".into(),
            "deepseek-chat".into(),
            2,
            Some("Rôle de test".into()),
            Some("Researcher".into()),
            SamplingOptions::default(),
            Some(allowed),
            definitions,
            CancellationToken::new(),
        )
        .await;
        let view = manager.get(id).await.expect("vue");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3);
        assert_eq!(view.budget_used, 2);
        assert!(view.budget_exhausted);
        assert_eq!(view.status, "done");
        assert_eq!(
            view.report,
            "Rapport final : Casablanca-Settat domine le PIB national."
        );
        assert_eq!(view.tokens_in, 27);
        assert_eq!(view.tokens_out, 13);
        assert!(view.cost_usd > 0.0);
    }

    #[test]
    fn compacte_les_anciens_resultats_outils_sans_toucher_aux_recents() {
        let mut conversation = vec![Message::system("s"), Message::user("u")];
        for index in 0..8 {
            let call = ToolCall {
                id: format!("call-{index}"),
                name: "read_file".into(),
                arguments: serde_json::json!({}),
            };
            conversation.push(Message::tool_result(
                &call,
                format!("résultat-{index}-{}", "x".repeat(900)),
            ));
        }
        compact_subagent_observations(&mut conversation, 3, 100);
        let results: Vec<&Message> = conversation
            .iter()
            .filter(|message| message.role == glm_llm::Role::Tool)
            .collect();
        assert_eq!(results.len(), 8);
        for (index, message) in results.iter().enumerate() {
            if index < 5 {
                assert!(message.content.contains("tronqué"), "ancien résultat");
                assert!(message.content.chars().count() < 250);
            } else {
                assert!(!message.content.contains("tronqué"), "résultat récent");
                assert!(message.content.chars().count() > 900);
            }
        }
    }

    #[tokio::test]
    async fn allowlist_bloque_appel_hors_role_avant_execution() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let state = state();
        let dir = tempfile::tempdir().expect("tempdir");
        state
            .db
            .set_setting(
                crate::commands_settings::WORKING_DIR_KEY,
                dir.path().to_string_lossy().as_ref(),
            )
            .expect("working dir");
        let target = dir.path().join("interdit.txt");
        let manager = Arc::new(SubagentManager::default());
        let id = "sub-allow";
        manager.entries.lock().await.insert(
            id.into(),
            pending_view(id, dir.path().to_string_lossy().as_ref(), 1),
        );
        let provider = Arc::new(LoopProvider {
            calls: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            tool: "write_file".into(),
            arguments: serde_json::json!({ "path": target.to_string_lossy(), "content": "x" }),
        });
        let allowed = vec!["read_file".to_string()];
        let definitions = allowed_definitions(&state, Some(&allowed));
        run(
            manager.clone(),
            handle,
            state,
            id.into(),
            "écris".into(),
            dir.path().to_string_lossy().into_owned(),
            provider,
            "prov-test".into(),
            "deepseek-chat".into(),
            1,
            None,
            None,
            SamplingOptions::default(),
            Some(allowed),
            definitions,
            CancellationToken::new(),
        )
        .await;
        let view = manager.get(id).await.expect("vue");
        assert_eq!(view.logs.len(), 1);
        assert_eq!(view.logs[0].status, "blocked");
        assert!(view.logs[0].result.contains("non autorisé"));
        assert!(
            !target.exists(),
            "l'outil hors allowlist ne doit jamais s'exécuter"
        );
    }

    #[tokio::test]
    async fn approbation_et_liste_noire_bloquent_write_file_sans_accord() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let state = state();
        let dir = tempfile::tempdir().expect("tempdir");
        state
            .db
            .set_setting(
                crate::commands_settings::WORKING_DIR_KEY,
                dir.path().to_string_lossy().as_ref(),
            )
            .expect("working dir");
        // Même une approbation persistante ne contourne pas la liste noire par défaut.
        state
            .db
            .upsert_tool_approval("write_file", "persistent")
            .expect("approbation");
        let target = dir.path().join("jamais-ecrit.txt");
        let manager = Arc::new(SubagentManager::default());
        let id = "sub-approval";
        manager.entries.lock().await.insert(
            id.into(),
            pending_view(id, dir.path().to_string_lossy().as_ref(), 1),
        );
        let provider = Arc::new(LoopProvider {
            calls: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            tool: "write_file".into(),
            arguments: serde_json::json!({ "path": target.to_string_lossy(), "content": "x" }),
        });
        let allowed = vec!["write_file".to_string()];
        let definitions = allowed_definitions(&state, Some(&allowed));
        let manager_run = manager.clone();
        let state_run = state.clone();
        let handle_run = handle.clone();
        let dir_path = dir.path().to_string_lossy().into_owned();
        let task = tokio::spawn(async move {
            run(
                manager_run,
                handle_run,
                state_run,
                id.into(),
                "écris".into(),
                dir_path,
                provider,
                "prov-test".into(),
                "deepseek-chat".into(),
                1,
                None,
                None,
                SamplingOptions::default(),
                Some(allowed),
                definitions,
                CancellationToken::new(),
            )
            .await;
        });
        // La demande d'approbation doit être en attente malgré l'approbation persistante.
        let mut found = false;
        for _ in 0..300 {
            if let Ok(mut approvals) = state.approvals.lock() {
                if let Some(pending) = approvals.remove("call-1") {
                    assert_eq!(pending.tool_name, "write_file");
                    let _ = pending.sender.send(false);
                    found = true;
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(
            found,
            "approbation demandée pour write_file malgré la liste noire"
        );
        task.await.expect("tâche");
        let view = manager.get(id).await.expect("vue");
        assert_eq!(view.logs[0].status, "denied");
        assert!(view.logs[0].result.contains("refusé"));
        assert!(
            !target.exists(),
            "un refus d'approbation ne doit rien exécuter"
        );
    }

    #[tokio::test]
    async fn limite_parallele_refuse_au_dela_du_reglage() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let state = state();
        let dir = tempfile::tempdir().expect("tempdir");
        let manager = Arc::new(SubagentManager::default());
        {
            let mut entries = manager.entries.lock().await;
            for index in 0..8 {
                let id = format!("slot-{index}");
                entries.insert(
                    id.clone(),
                    pending_view(&id, dir.path().to_string_lossy().as_ref(), 5),
                );
            }
        }
        set_max_parallel(&state.db, 8).expect("max 8");
        for (count, expected) in [(8, "Limite de 8"), (1, "Limite de 1")] {
            let mut entries = manager.entries.lock().await;
            let keys: Vec<String> = entries
                .keys()
                .filter(|key| key.starts_with("slot-"))
                .cloned()
                .collect();
            for key in keys.into_iter().skip(count) {
                entries.remove(&key);
            }
            drop(entries);
            set_max_parallel(
                &state.db,
                expected.trim_start_matches("Limite de ").parse().unwrap(),
            )
            .expect("réglage");
            let error = manager
                .spawn(
                    handle.clone(),
                    state.clone(),
                    "parent".into(),
                    "mission".into(),
                    dir.path().to_string_lossy().into_owned(),
                    Some("dev-senior".into()),
                    None,
                )
                .expect_err("limite atteinte");
            assert!(error.contains(expected), "message inattendu : {error}");
        }
    }

    #[tokio::test]
    #[ignore = "preuve réelle : fournir GLM_PROOF_DB, proxy local et clé proof-bot-provider au trousseau"]
    async fn manual_specialized_subagent_real_proof() {
        let Ok(db_path) = std::env::var("GLM_PROOF_DB") else {
            eprintln!("GLM_PROOF_DB absent : preuve ignorée.");
            return;
        };
        let model = std::env::var("GLM_PROOF_MODEL")
            .unwrap_or_else(|_| "deepseek/deepseek-chat".to_string());
        let provider_id = std::env::var("GLM_PROOF_PROVIDER")
            .unwrap_or_else(|_| "proof-bot-provider".to_string());
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let state = AppState::new(Db::open(&db_path).expect("copie base"));
        let templates = state.db.list_subagent_templates().expect("templates");
        assert_eq!(templates.len(), 10, "10 rôles prédéfinis attendus");
        state
            .db
            .save_provider(
                Some(&provider_id),
                "Preuve locale",
                "openai",
                "http://127.0.0.1:8897/v1",
                true,
            )
            .expect("provider preuve");
        *state.active_model.lock().expect("verrou") = Some((provider_id.clone(), model.clone()));
        let dir = tempfile::tempdir().expect("dépôt");
        let repo = dir.path();
        for args in [
            vec!["init", "-q"],
            vec!["config", "user.email", "preuve@example.test"],
            vec!["config", "user.name", "Preuve"],
        ] {
            assert!(std::process::Command::new("git")
                .arg("-C")
                .arg(repo)
                .args(&args)
                .status()
                .expect("git")
                .success());
        }
        let note = repo.join("README.txt");
        let secret = "PREUVE-SOUS-AGENT-V260";
        std::fs::write(&note, format!("{secret}\n")).expect("fichier");
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["add", "README.txt"])
            .status()
            .expect("git add")
            .success());
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["commit", "-q", "-m", "initial"])
            .status()
            .expect("git commit")
            .success());
        state
            .db
            .set_setting(
                crate::commands_settings::WORKING_DIR_KEY,
                repo.to_string_lossy().as_ref(),
            )
            .expect("working dir");
        set_max_parallel(&state.db, 8).expect("parallélisme 8");
        let manager = Arc::new(SubagentManager::default());
        let view = manager
            .spawn(
                handle,
                state.clone(),
                "session-preuve".into(),
                format!(
                    "Utilise l'outil read_file sur le chemin absolu {} puis réponds uniquement par le contenu exact du fichier.",
                    note.to_string_lossy()
                ),
                repo.to_string_lossy().into_owned(),
                Some("relecteur-code".into()),
                None,
            )
            .expect("lancement sous-agent");
        assert_eq!(view.template_name.as_deref(), Some("Relecteur de code"));
        assert_eq!(view.template_icon.as_deref(), Some("eye"));
        assert_eq!(view.budget_total, 12);
        let done = manager.wait(&view.id, 120).await.expect("attente");
        eprintln!(
            "PREUVE sous-agent: role={:?} icon={:?} statut={} budget={}/{} cout_usd={:.6} tokens={}/{} outils={:?} budget_atteint={}",
            done.template_name,
            done.template_icon,
            done.status,
            done.budget_used,
            done.budget_total,
            done.cost_usd,
            done.tokens_in,
            done.tokens_out,
            done.logs.iter().map(|log| format!("{}:{}", log.name, log.status)).collect::<Vec<_>>(),
            done.budget_exhausted
        );
        assert_eq!(done.status, "done", "erreur: {:?}", done.error);
        assert!(done.budget_used >= 1 && done.budget_used <= done.budget_total);
        assert!(done.cost_usd > 0.0, "coût réel non comptabilisé");
        assert!(done
            .logs
            .iter()
            .any(|log| log.name == "read_file" && log.status == "done"));
        assert!(done.output.contains(secret), "sortie: {}", done.output);
        // Parallélisme réellement réglable à 8.
        let limit = max_parallel(&state.db);
        assert_eq!(limit, 8);
        eprintln!("PREUVE parallélisme: limite={limit} (bornes 1–8)");
    }

    #[tokio::test]
    async fn persists_subagent_across_restart_as_interrupted_and_builds_resume_prompt() {
        let directory = tempfile::tempdir().expect("tempdir");
        let db_path = directory.path().join("glm.db");
        let id;
        {
            let db = Db::open(&db_path).expect("db");
            let app = tauri::test::mock_app();
            let handle = app.handle().clone();
            let state = AppState::new(db);
            let dir = tempfile::tempdir().expect("dossier");
            state
                .db
                .set_setting(
                    crate::commands_settings::WORKING_DIR_KEY,
                    dir.path().to_string_lossy().as_ref(),
                )
                .expect("working dir");
            let manager = Arc::new(SubagentManager::default());
            let view = pending_view("sub-persist", dir.path().to_string_lossy().as_ref(), 2);
            let mut view = view;
            view.status = "running".into();
            view.parent_session = "parent-session".into();
            manager
                .entries
                .lock()
                .await
                .insert(view.id.clone(), view.clone());
            persist_view(&state.db, &view);
            id = view.id.clone();
            let _ = handle;
        }
        // Redémarrage : nouvel AppState sur la même base.
        let db = Db::open(&db_path).expect("reopen");
        let state = AppState::new(db);
        let restored = state.subagents.list().await;
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].id, id);
        assert_eq!(restored[0].status, "interrupted");
        let resumed = resume_task_text(&restored[0]);
        assert!(resumed.contains("mission"));
        assert!(resumed.contains("Reprise après interruption"));
        let report = crate::state::SubagentReport {
            id: id.clone(),
            task: restored[0].task.clone(),
            report: "rapport final".into(),
        };
        state.queue_subagent_report("parent-session", report);
        let taken = state.take_subagent_reports("parent-session");
        assert_eq!(taken.len(), 1);
        assert_eq!(taken[0].report, "rapport final");
        assert!(state.take_subagent_reports("parent-session").is_empty());
    }

    struct FailThenSucceedProvider {
        calls: Arc<std::sync::atomic::AtomicUsize>,
        succeed_at: usize,
    }

    #[async_trait::async_trait]
    impl Provider for FailThenSucceedProvider {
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
            let call = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            if call < self.succeed_at {
                return Err(glm_llm::LlmError::Provider(
                    "HTTP 400 — model invalid".into(),
                ));
            }
            let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
            let _ = sender.send(ChatEvent::Token {
                delta: "mission reprise et terminée".into(),
            });
            let _ = sender.send(ChatEvent::Done {
                usage: Usage {
                    prompt_tokens: 10,
                    eval_tokens: 5,
                },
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
    async fn failed_subagent_gets_one_corrective_reprompt_then_recovers() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let state = state();
        let dir = tempfile::tempdir().expect("tempdir");
        let manager = Arc::new(SubagentManager::default());
        manager.entries.lock().await.insert(
            "sub-retry".into(),
            pending_view("sub-retry", dir.path().to_string_lossy().as_ref(), 2),
        );
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let provider = Arc::new(FailThenSucceedProvider {
            calls: calls.clone(),
            succeed_at: 2,
        });
        run(
            manager.clone(),
            handle,
            state,
            "sub-retry".into(),
            "mission".into(),
            dir.path().to_string_lossy().into_owned(),
            provider,
            "prov-test".into(),
            "model-x".into(),
            2,
            None,
            None,
            SamplingOptions::default(),
            None,
            Vec::new(),
            CancellationToken::new(),
        )
        .await;
        let view = manager.get("sub-retry").await.expect("vue");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert_eq!(view.status, "done");
        assert!(view.error.is_none());
        assert!(view.output.contains("mission reprise"));
    }

    #[tokio::test]
    async fn failed_subagent_is_marked_failed_after_the_single_reprompt() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let state = state();
        let dir = tempfile::tempdir().expect("tempdir");
        let manager = Arc::new(SubagentManager::default());
        manager.entries.lock().await.insert(
            "sub-fail".into(),
            pending_view("sub-fail", dir.path().to_string_lossy().as_ref(), 2),
        );
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let provider = Arc::new(FailThenSucceedProvider {
            calls: calls.clone(),
            succeed_at: 99,
        });
        run(
            manager.clone(),
            handle,
            state,
            "sub-fail".into(),
            "mission".into(),
            dir.path().to_string_lossy().into_owned(),
            provider,
            "prov-test".into(),
            "model-x".into(),
            2,
            None,
            None,
            SamplingOptions::default(),
            None,
            Vec::new(),
            CancellationToken::new(),
        )
        .await;
        let view = manager.get("sub-fail").await.expect("vue");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert_eq!(view.status, "failed");
        assert!(view.error.is_some());
    }

    #[test]
    fn role_depuis_template_et_budget_borne() {
        let state = state();
        let template = state
            .db
            .get_subagent_template("qa-tests")
            .expect("lecture")
            .expect("qa");
        let role = RoleConfig::from_template(template);
        assert_eq!(role.template_id.as_deref(), Some("qa-tests"));
        assert_eq!(role.template_icon.as_deref(), Some("flask"));
        assert_eq!(role.max_iterations, Some(18));
        assert!(role.provider_id.is_none());
        assert_eq!(role.model, None);
        assert!(role
            .tools
            .as_ref()
            .expect("outils")
            .contains(&"run_command".to_string()));
    }

    #[test]
    fn bots_compagnons_resolus_par_id_ou_nom_et_filtres_en_sous_agent() {
        let state = state();
        let sql = resolve_bot(&state.db, "sql").expect("id");
        assert_eq!(sql.id, "sql");
        let named = resolve_bot(&state.db, "Analyste de données").expect("nom");
        assert_eq!(named.id, "analyste-donnees");
        let slug = resolve_bot(&state.db, "analyste-donnees").expect("slug");
        assert_eq!(slug.id, "analyste-donnees");
        let error = resolve_bot(&state.db, "inexistant").expect_err("inconnu");
        assert!(error.contains("Bot compagnon introuvable"));
        assert!(error.contains("sql"));

        let role = RoleConfig::from_bot(sql.clone(), &[]);
        assert!(role.is_bot());
        assert_eq!(role.template_id.as_deref(), Some("bot:sql"));
        assert_eq!(role.template_name.as_deref(), Some("SQL"));
        assert_eq!(role.template_icon.as_deref(), Some("sql"));
        assert!(role.prompt.as_deref().unwrap_or_default().contains("SQL"));

        let definitions = allowed_definitions_for_bot(&state, &sql);
        let names: Vec<&str> = definitions
            .iter()
            .map(|spec| spec.definition.name.as_str())
            .collect();
        assert!(names.contains(&"read_file"));
        assert!(!names.contains(&"delegate_to_bot"));
        assert!(!names.contains(&"spawn_subagent"));

        let mut limited = sql.clone();
        limited.id = "limite".into();
        limited.tools = vec!["web_search".into()];
        limited.skills = vec![glm_core::NONE_ALLOWLIST.into()];
        let definitions = allowed_definitions_for_bot(&state, &limited);
        let names: Vec<&str> = definitions
            .iter()
            .map(|spec| spec.definition.name.as_str())
            .collect();
        assert_eq!(names, vec!["web_search"]);
    }

    /// Petit serveur Ollama factice : répond un texte NDJSON à une requête.
    fn fake_ollama_server(reply: &'static str) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("port libre");
        let address = listener.local_addr().expect("adresse");
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("connexion");
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 4096];
            let mut parsed: Option<(usize, usize)> = None;
            loop {
                let read = stream.read(&mut chunk).expect("lecture");
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if parsed.is_none() {
                    if let Some(position) =
                        buffer.windows(4).position(|window| window == b"\r\n\r\n")
                    {
                        let headers = String::from_utf8_lossy(&buffer[..position]);
                        let length = headers
                            .lines()
                            .find_map(|line| {
                                let (name, value) = line.split_once(':')?;
                                name.eq_ignore_ascii_case("content-length")
                                    .then(|| value.trim().parse::<usize>().ok())
                                    .flatten()
                            })
                            .unwrap_or(0);
                        parsed = Some((position + 4, length));
                    }
                }
                if let Some((start, length)) = parsed {
                    if buffer.len() >= start + length {
                        break;
                    }
                }
            }
            let body = parsed
                .map(|(start, _)| String::from_utf8_lossy(&buffer[start..]).to_string())
                .unwrap_or_default();
            let payload = format!(
                "{{\"message\":{{\"role\":\"assistant\",\"content\":\"{reply}\"}},\"done\":false}}\n{{\"done\":true,\"prompt_eval_count\":12,\"eval_count\":4}}\n"
            );
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                payload.len(),
                payload
            );
            stream.write_all(response.as_bytes()).expect("réponse");
            body
        });
        (format!("http://{address}"), handle)
    }

    #[tokio::test]
    async fn bot_delegue_devient_sous_agent_et_remonte_son_rapport() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let state = state();
        let dir = tempfile::tempdir().expect("tempdir");
        state
            .db
            .set_setting(
                crate::commands_settings::WORKING_DIR_KEY,
                dir.path().to_string_lossy().as_ref(),
            )
            .expect("working dir");
        let (base_url, server) = fake_ollama_server("Slogan prêt.");
        let provider = state
            .db
            .create_provider(
                Some("mock-ollama"),
                "Mock Ollama",
                "ollama",
                &base_url,
                true,
            )
            .expect("provider");
        let preset = state.db.require_bot("redacteur").expect("redacteur");
        let bot = state
            .db
            .save_bot(&glm_memory::BotInput {
                id: Some(preset.id.clone()),
                name: preset.name.clone(),
                persona: preset.persona.clone(),
                avatar_seed: Some(preset.avatar_seed.clone()),
                model: Some("mock-model".into()),
                provider_id: Some(provider.id.clone()),
                tools: preset.tools.clone(),
                skills: preset.skills.clone(),
                memory_enabled: preset.memory_enabled,
                temperature: None,
                max_tokens: None,
                top_p: None,
                voice_id: None,
            })
            .expect("bot");
        let view = state
            .subagents
            .spawn_bot(
                handle,
                state.clone(),
                "parent-session".into(),
                bot,
                "Rédige un slogan pour GLM Desktop.".into(),
            )
            .expect("lancement bot");
        assert_eq!(view.template_id.as_deref(), Some("bot:redacteur"));
        assert_eq!(view.template_name.as_deref(), Some("Rédacteur"));
        assert_eq!(view.template_icon.as_deref(), Some("redacteur"));
        let done = state.subagents.wait(&view.id, 10).await.expect("wait");
        assert_eq!(done.status, "done", "erreur : {:?}", done.error);
        assert!(done.report.contains("Slogan prêt."), "{}", done.report);
        assert!(done.tokens_in >= 12 && done.tokens_out >= 4);
        let reports = state.take_subagent_reports("parent-session");
        assert_eq!(reports.len(), 1);
        assert!(reports[0].report.contains("Slogan prêt."));
        let body = server.join().expect("serveur");
        assert!(
            body.contains("Rédacteur"),
            "prompt persona attendu : {body}"
        );
        assert!(
            body.contains("Rédige un slogan pour GLM Desktop."),
            "mission attendue : {body}"
        );
    }

    #[test]
    fn role_bot_injecte_les_memoires_pertinentes() {
        let state = state();
        let bot = state.db.require_bot("sql").expect("sql");
        state
            .db
            .add_memory("Privilégier SQLite pour ce projet.", "global", None, None)
            .expect("mémoire");
        let memories = state
            .db
            .search_memories("SQLite", Some(&bot.id), 5)
            .expect("recherche");
        let role = RoleConfig::from_bot(bot, &memories);
        let prompt = role.prompt.unwrap_or_default();
        assert!(prompt.contains("SQLite"));
        assert!(prompt.contains("Mémoires de ce bot"));
    }
}
