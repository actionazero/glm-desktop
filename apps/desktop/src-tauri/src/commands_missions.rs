//! Commandes Tauri : lecture des missions internes pour la vue Missions.

use std::process::Command;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::mission_runtime::{MissionDetail, MissionState, MissionSummary};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionPlanTaskPreview {
    pub id: String,
    pub agent_id: String,
    pub prompt: String,
    pub depends_on: Vec<String>,
    pub files_scope: Vec<String>,
    pub acceptance: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionPlanPreview {
    pub goal: String,
    pub repo: String,
    pub acceptance: String,
    pub integration_strategy: String,
    pub tasks: Vec<MissionPlanTaskPreview>,
    pub critique: Option<crate::fleet_planner::PlanCritique>,
    pub requires_verification: bool,
}

pub(crate) fn validate_git_repo(repo: &str) -> Result<(), String> {
    let path = std::path::Path::new(repo);
    if !path.is_dir() {
        return Err("Dossier de dépôt introuvable.".into());
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .map_err(|error| format!("Dépôt invalide : {error}"))?;
    if !output.status.success() || String::from_utf8_lossy(&output.stdout).trim() != "true" {
        return Err("Le dépôt cible doit être un dossier Git valide.".into());
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionPlanTaskInput {
    pub id: String,
    pub agent_id: String,
    pub prompt: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub files_scope: Vec<String>,
    #[serde(default)]
    pub acceptance: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionPlanInput {
    pub tasks: Vec<MissionPlanTaskInput>,
    #[serde(default)]
    pub integration_strategy: String,
}

impl MissionPlanInput {
    pub(crate) fn into_plan(self) -> crate::fleet_planner::FleetPlan {
        crate::fleet_planner::FleetPlan {
            tasks: self
                .tasks
                .into_iter()
                .map(|task| crate::fleet_planner::PlannedTask {
                    id: task.id,
                    agent_id: task.agent_id,
                    prompt: task.prompt,
                    depends_on: task.depends_on,
                    files_scope: task.files_scope,
                    acceptance: task.acceptance,
                })
                .collect(),
            integration_strategy: self.integration_strategy,
        }
    }
}

fn planning_goal(goal: &str, acceptance: &str) -> String {
    let goal = goal.trim();
    let acceptance = acceptance.trim();
    if acceptance.is_empty() {
        goal.to_string()
    } else {
        format!("{goal}\n\nCritères d'acceptation : {acceptance}")
    }
}

/// Relance uniquement la critique LLM d'un plan prévisualisé.
#[tauri::command(async)]
pub async fn mission_preview_critique(
    state: State<'_, AppState>,
    goal: String,
    repo: String,
    acceptance: Option<String>,
    plan: MissionPlanInput,
) -> Result<crate::fleet_planner::PlanCritique, String> {
    let goal = goal.trim();
    let repo = repo.trim();
    if goal.is_empty() {
        return Err("Objectif requis pour critiquer le plan.".into());
    }
    validate_git_repo(repo)?;
    let plan = plan.into_plan();
    let roles = crate::missions::available_roles(&state);
    crate::fleet_planner::validate_plan(&plan, &roles)?;
    let acceptance = acceptance.unwrap_or_default();
    let planning_goal = planning_goal(goal, &acceptance);
    crate::missions::critique_plan_preview(&state, &planning_goal, repo, &plan).await
}

/// Planifie puis critique une mission sans créer de worktree ni lancer d'agents.
#[tauri::command(async)]
pub async fn mission_plan_preview(
    state: State<'_, AppState>,
    goal: String,
    repo: String,
    acceptance: Option<String>,
) -> Result<MissionPlanPreview, String> {
    let goal = goal.trim();
    let repo = repo.trim();
    if goal.is_empty() {
        return Err("Objectif requis pour prévisualiser le plan.".into());
    }
    if repo.is_empty() {
        return Err("Dépôt requis pour prévisualiser le plan.".into());
    }
    validate_git_repo(repo)?;
    let acceptance = acceptance.unwrap_or_default().trim().to_string();
    let planning_goal = planning_goal(goal, &acceptance);
    let (plan, critique) =
        crate::missions::plan_for_mission_with_critique(&state, &planning_goal, repo, None).await?;
    let requires_verification = crate::mission_runtime::plan_changes_code(&state, &plan);
    Ok(MissionPlanPreview {
        goal: goal.to_string(),
        repo: repo.to_string(),
        acceptance,
        integration_strategy: plan.integration_strategy,
        tasks: plan
            .tasks
            .into_iter()
            .map(|task| MissionPlanTaskPreview {
                id: task.id,
                agent_id: task.agent_id,
                prompt: task.prompt,
                depends_on: task.depends_on,
                files_scope: task.files_scope,
                acceptance: task.acceptance,
            })
            .collect(),
        critique,
        requires_verification,
    })
}

/// Plan sérialisé dans un modèle de mission (format camelCase partagé UI).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionTemplatePlan {
    pub tasks: Vec<MissionPlanTaskPreview>,
    #[serde(default)]
    pub integration_strategy: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionTemplateView {
    pub id: String,
    pub name: String,
    pub goal: String,
    pub acceptance: String,
    pub requires_verification: bool,
    pub plan: MissionTemplatePlan,
    pub critique: Option<crate::fleet_planner::PlanCritique>,
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub usage_count: i64,
    pub last_used_at: Option<i64>,
}

fn template_plan_from_fleet(plan: crate::fleet_planner::FleetPlan) -> MissionTemplatePlan {
    MissionTemplatePlan {
        tasks: plan
            .tasks
            .into_iter()
            .map(|task| MissionPlanTaskPreview {
                id: task.id,
                agent_id: task.agent_id,
                prompt: task.prompt,
                depends_on: task.depends_on,
                files_scope: task.files_scope,
                acceptance: task.acceptance,
            })
            .collect(),
        integration_strategy: plan.integration_strategy,
    }
}

fn mission_template_view(
    record: glm_memory::MissionTemplateRecord,
) -> Result<MissionTemplateView, String> {
    let plan: MissionTemplatePlan = serde_json::from_str(&record.plan_json)
        .map_err(|error| format!("Modèle de plan invalide : {error}"))?;
    let critique = match record.critique_json.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(
            serde_json::from_str::<crate::fleet_planner::PlanCritique>(raw)
                .map_err(|error| format!("Critique du modèle invalide : {error}"))?,
        ),
        _ => None,
    };
    Ok(MissionTemplateView {
        id: record.id,
        name: record.name,
        goal: record.goal,
        acceptance: record.acceptance,
        requires_verification: record.requires_verification,
        plan,
        critique,
        tags: record.tags,
        created_at: record.created_at,
        updated_at: record.updated_at,
        usage_count: record.usage_count,
        last_used_at: record.last_used_at,
    })
}

fn normalize_template_tags(tags: Option<Vec<String>>) -> Vec<String> {
    let mut result = Vec::new();
    for raw in tags.unwrap_or_default() {
        let tag = raw.trim().chars().take(32).collect::<String>();
        if tag.is_empty() {
            continue;
        }
        let lower = tag.to_lowercase();
        if !result
            .iter()
            .any(|existing: &String| existing.to_lowercase() == lower)
        {
            result.push(tag);
        }
        if result.len() >= 8 {
            break;
        }
    }
    result
}

fn validate_template_fields(
    state: &State<'_, AppState>,
    name: &str,
    goal: &str,
    requires_verification: Option<bool>,
    plan: MissionPlanInput,
    critique: Option<crate::fleet_planner::PlanCritique>,
) -> Result<(String, String, bool, String, Option<String>), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Nom du modèle requis.".into());
    }
    if name.chars().count() > 120 {
        return Err("Le nom du modèle dépasse 120 caractères.".into());
    }
    let goal = goal.trim();
    if goal.is_empty() {
        return Err("Objectif requis pour enregistrer le modèle.".into());
    }
    let plan = plan.into_plan();
    let roles = crate::missions::available_roles(state);
    crate::fleet_planner::validate_plan(&plan, &roles)?;
    let computed_requires = crate::mission_runtime::plan_changes_code(state, &plan);
    let requires_verification = computed_requires || requires_verification.unwrap_or(false);
    let plan_json = serde_json::to_string(&template_plan_from_fleet(plan))
        .map_err(|error| error.to_string())?;
    let critique_json = critique
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|error| error.to_string())?;
    Ok((
        name.to_string(),
        goal.to_string(),
        requires_verification,
        plan_json,
        critique_json,
    ))
}

/// Enregistre le plan édité de l'aperçu comme modèle réutilisable.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn mission_template_save(
    state: State<'_, AppState>,
    name: String,
    goal: String,
    acceptance: Option<String>,
    requires_verification: Option<bool>,
    tags: Option<Vec<String>>,
    plan: MissionPlanInput,
    critique: Option<crate::fleet_planner::PlanCritique>,
) -> Result<MissionTemplateView, String> {
    let acceptance = acceptance.unwrap_or_default().trim().to_string();
    let (name, goal, requires_verification, plan_json, critique_json) =
        validate_template_fields(&state, &name, &goal, requires_verification, plan, critique)?;
    let tags = normalize_template_tags(tags);
    let record = state
        .db
        .save_mission_template(
            &name,
            &goal,
            &acceptance,
            requires_verification,
            &plan_json,
            critique_json.as_deref(),
            &tags,
        )
        .map_err(|error| error.to_string())?;
    mission_template_view(record)
}

/// Liste les modèles de plans de mission enregistrés.
#[tauri::command(async)]
pub fn mission_template_list(
    state: State<'_, AppState>,
) -> Result<Vec<MissionTemplateView>, String> {
    let records = state
        .db
        .list_mission_templates()
        .map_err(|error| error.to_string())?;
    records.into_iter().map(mission_template_view).collect()
}

/// Met à jour (renomme et/ou remplace le contenu) un modèle existant.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn mission_template_update(
    state: State<'_, AppState>,
    id: String,
    name: String,
    goal: String,
    acceptance: Option<String>,
    requires_verification: Option<bool>,
    tags: Option<Vec<String>>,
    plan: MissionPlanInput,
    critique: Option<crate::fleet_planner::PlanCritique>,
) -> Result<MissionTemplateView, String> {
    let acceptance = acceptance.unwrap_or_default().trim().to_string();
    let (name, goal, requires_verification, plan_json, critique_json) =
        validate_template_fields(&state, &name, &goal, requires_verification, plan, critique)?;
    let tags = normalize_template_tags(tags);
    let record = state
        .db
        .update_mission_template(
            &id,
            &name,
            &goal,
            &acceptance,
            requires_verification,
            &plan_json,
            critique_json.as_deref(),
            &tags,
        )
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Modèle de plan introuvable.".to_string())?;
    mission_template_view(record)
}

/// Duplique un modèle existant sous un nouveau nom.
#[tauri::command(async)]
pub fn mission_template_duplicate(
    state: State<'_, AppState>,
    id: String,
) -> Result<MissionTemplateView, String> {
    let source = state
        .db
        .get_mission_template(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Modèle de plan introuvable.".to_string())?;
    let copy_name = format!("{} (copie)", source.name);
    let record = state
        .db
        .save_mission_template(
            &copy_name,
            &source.goal,
            &source.acceptance,
            source.requires_verification,
            &source.plan_json,
            source.critique_json.as_deref(),
            &source.tags,
        )
        .map_err(|error| error.to_string())?;
    mission_template_view(record)
}

/// Marque un modèle comme utilisé (compteur et dernière utilisation).
#[tauri::command(async)]
pub fn mission_template_mark_used(
    state: State<'_, AppState>,
    id: String,
) -> Result<MissionTemplateView, String> {
    let record = state
        .db
        .mark_mission_template_used(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Modèle de plan introuvable.".to_string())?;
    mission_template_view(record)
}

/// Supprime un modèle de plan de mission.
#[tauri::command(async)]
pub fn mission_template_delete(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    state
        .db
        .delete_mission_template(&id)
        .map_err(|error| error.to_string())
}

/// Liste les demandes de mission de la file headless (plus récentes d'abord).
#[tauri::command(async)]
pub fn mission_requests_list(
    state: State<'_, AppState>,
    status: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<glm_memory::MissionRequest>, String> {
    state
        .db
        .list_mission_requests(status.as_deref(), limit.unwrap_or(50).clamp(1, 200))
        .map_err(|error| error.to_string())
}

/// Annule une demande encore en file (`queued` → `canceled`).
#[tauri::command(async)]
pub fn mission_request_cancel(
    state: State<'_, AppState>,
    id: String,
) -> Result<glm_memory::MissionRequest, String> {
    let request = state
        .db
        .get_mission_request(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Demande de mission introuvable.".to_string())?;
    if request.status != "queued" {
        return Err(format!(
            "Demande déjà traitée ({}) : annulation impossible.",
            request.status
        ));
    }
    state
        .db
        .finish_mission_request(&id, "canceled", None, None)
        .map_err(|error| error.to_string())?;
    state
        .db
        .get_mission_request(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Demande de mission introuvable.".to_string())
}

/// Remet en file une demande `failed` ou `canceled`.
#[tauri::command(async)]
pub fn mission_request_retry(
    state: State<'_, AppState>,
    id: String,
) -> Result<glm_memory::MissionRequest, String> {
    let request = state
        .db
        .get_mission_request(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Demande de mission introuvable.".to_string())?;
    if request.status != "failed" && request.status != "canceled" {
        return Err(format!(
            "Demande non relançable ({}) : seules les demandes échouées ou annulées peuvent être relancées.",
            request.status
        ));
    }
    if !state
        .db
        .requeue_mission_request(&id)
        .map_err(|error| error.to_string())?
    {
        return Err("Demande non relançable.".into());
    }
    state
        .db
        .get_mission_request(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Demande de mission introuvable.".to_string())
}

/// Lance directement une mission interne depuis l'interface (aperçu de plan).
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub async fn mission_start(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    goal: String,
    repo: String,
    acceptance: Option<String>,
    verify_command: Option<String>,
    budget_usd: Option<f64>,
) -> Result<MissionDetail, String> {
    let goal = goal.trim();
    let repo = repo.trim();
    if goal.is_empty() {
        return Err("Objectif requis.".into());
    }
    if repo.is_empty() {
        return Err("Dépôt requis.".into());
    }
    validate_git_repo(repo)?;
    let mission = state
        .missions
        .start(
            app,
            state.inner().clone(),
            goal.to_string(),
            acceptance.unwrap_or_default().trim().to_string(),
            verify_command.filter(|value| !value.trim().is_empty()),
            repo.to_string(),
            budget_usd,
        )
        .await?;
    Ok(mission.detail(&state.db))
}

#[tauri::command(async)]
pub fn missions_list(state: State<'_, AppState>) -> Result<Vec<MissionSummary>, String> {
    Ok(state
        .missions
        .list()
        .iter()
        .map(|mission| mission.summary(&state.db))
        .collect())
}

/// Lance une mission en réutilisant exactement le plan (et la critique) de
/// l'aperçu, sans second appel au planificateur.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub async fn mission_start_with_plan(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    goal: String,
    repo: String,
    acceptance: Option<String>,
    verify_command: Option<String>,
    budget_usd: Option<f64>,
    plan: MissionPlanInput,
    critique: Option<crate::fleet_planner::PlanCritique>,
) -> Result<MissionDetail, String> {
    let goal = goal.trim();
    let repo = repo.trim();
    if goal.is_empty() {
        return Err("Objectif requis.".into());
    }
    if repo.is_empty() {
        return Err("Dépôt requis.".into());
    }
    validate_git_repo(repo)?;
    let mission = state
        .missions
        .start_with_plan(
            app,
            state.inner().clone(),
            goal.to_string(),
            acceptance.unwrap_or_default().trim().to_string(),
            verify_command.filter(|value| !value.trim().is_empty()),
            repo.to_string(),
            budget_usd,
            plan.into_plan(),
            critique,
        )
        .await?;
    Ok(mission.detail(&state.db))
}

#[tauri::command(async)]
pub fn mission_detail(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<MissionDetail>, String> {
    Ok(state
        .missions
        .get(&id)
        .map(|mission| mission.detail(&state.db)))
}

#[tauri::command(async)]
pub fn mission_cancel(state: State<'_, AppState>, id: String) -> Result<MissionDetail, String> {
    let mission = state.missions.cancel(&state, &id)?;
    Ok(mission.detail(&state.db))
}

#[tauri::command(async)]
pub async fn mission_resume(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    task_id: Option<String>,
) -> Result<MissionDetail, String> {
    let mission = state
        .missions
        .resume_failed(&app, &state, &id, task_id.as_deref())
        .await?;
    Ok(mission.detail(&state.db))
}

#[tauri::command(async)]
pub async fn mission_review_diff(
    state: State<'_, AppState>,
    id: String,
) -> Result<glm_agents::MergeReview, String> {
    state.missions.review_mission_diff(&state, &id).await
}

#[tauri::command(async)]
pub fn mission_lessons_list(
    state: State<'_, AppState>,
    repo: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<glm_memory::MissionLesson>, String> {
    state
        .db
        .mission_lessons_for_repo(
            repo.as_deref().unwrap_or(""),
            limit.unwrap_or(50).clamp(1, 100),
        )
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn mission_lesson_update(
    state: State<'_, AppState>,
    id: i64,
    lesson: String,
) -> Result<bool, String> {
    let lesson = lesson.trim();
    let chars = lesson.chars().count();
    if chars == 0 || chars > 500 {
        return Err("La leçon doit contenir entre 1 et 500 caractères.".into());
    }
    state
        .db
        .update_mission_lesson(id, lesson)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn mission_lesson_delete(state: State<'_, AppState>, id: i64) -> Result<bool, String> {
    state
        .db
        .delete_mission_lesson(id)
        .map_err(|error| error.to_string())
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Construit un rapport HTML autonome (rapport, timeline, tâches, preuves,
/// diff) partageable pour une mission.
pub fn build_mission_html(detail: &crate::mission_runtime::MissionDetail) -> String {
    let mut html = String::from(
        "<!doctype html><html lang=\"fr\"><head><meta charset=\"utf-8\"><title>GLM Desktop — Mission</title><style>body{font-family:system-ui,sans-serif;max-width:960px;margin:2rem auto;padding:0 1rem;line-height:1.5;color:#111}h1,h2{line-height:1.25}pre{background:#f4f5f7;padding:1rem;overflow:auto;white-space:pre-wrap}code{font-family:ui-monospace,monospace}.meta{color:#555}.event{padding:.35rem 0;border-bottom:1px solid #eee}.badge{display:inline-block;padding:.1rem .5rem;border-radius:999px;background:#eef;margin-right:.5rem}</style></head><body>",
    );
    html.push_str(&format!("<h1>Mission — {}</h1>", html_escape(&detail.goal)));
    html.push_str(&format!(
        "<p class=\"meta\">Statut : <strong>{}</strong> · dépôt : <code>{}</code> · branche : <code>{}</code> · commit : <code>{}</code></p>",
        html_escape(&detail.status),
        html_escape(&detail.repo),
        html_escape(&detail.integration_branch),
        html_escape(detail.integration_commit.as_deref().unwrap_or("—"))
    ));
    if !detail.acceptance.trim().is_empty() {
        html.push_str(&format!(
            "<h2>Critères d'acceptation</h2><p>{}</p>",
            html_escape(&detail.acceptance)
        ));
    }
    if let Some(report) = &detail.report {
        html.push_str(&format!(
            "<h2>Rapport</h2><pre>{}</pre>",
            html_escape(report)
        ));
    }
    if let Some(error) = &detail.error {
        html.push_str(&format!("<h2>Erreur</h2><pre>{}</pre>", html_escape(error)));
    }
    if !detail.events.is_empty() {
        html.push_str("<h2>Timeline</h2>");
        for event in &detail.events {
            html.push_str(&format!(
                "<div class=\"event\"><span class=\"badge\">{}</span><code>{} ms</code> — {}</div>",
                html_escape(&event.kind),
                event.at,
                html_escape(&event.message)
            ));
        }
    }
    html.push_str("<h2>Tâches</h2>");
    for task in &detail.tasks {
        html.push_str(&format!(
            "<h3>{} · {} <small>({})</small></h3>",
            html_escape(&task.id),
            html_escape(&task.agent_id),
            html_escape(&task.status)
        ));
        if let Some(report) = &task.report {
            html.push_str(&format!("<pre>{}</pre>", html_escape(report)));
        }
        if let Some(error) = &task.error {
            html.push_str(&format!(
                "<p><strong>Erreur :</strong> {}</p>",
                html_escape(error)
            ));
        }
    }
    if let Some(tests) = &detail.test_report {
        html.push_str(&format!(
            "<h2>Vérification déterministe</h2><p><code>{}</code> — {}</p><pre>{}</pre>",
            html_escape(&tests.command),
            if tests.success {
                "réussie"
            } else {
                "échouée"
            },
            html_escape(&tests.output)
        ));
    }
    if let Some(verification) = &detail.verification {
        html.push_str(&format!(
            "<h2>Vérification LLM — {}</h2><p>{}</p>",
            if verification.passed { "PASS" } else { "FAIL" },
            html_escape(&verification.summary)
        ));
    }
    if let Some(diff) = &detail.integration_diff {
        html.push_str(&format!(
            "<h2>Diff intégré</h2><pre>{}</pre>",
            html_escape(diff)
        ));
    }
    html.push_str("</body></html>");
    html
}

#[tauri::command(async)]
pub fn mission_export_html(
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> Result<String, String> {
    let mission = state
        .missions
        .get(&id)
        .ok_or_else(|| "Mission introuvable.".to_string())?;
    let detail = mission.detail(&state.db);
    let html = build_mission_html(&detail);
    let target = std::path::Path::new(path.trim());
    if target.as_os_str().is_empty() {
        return Err("Chemin d'export vide.".into());
    }
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
    }
    std::fs::write(target, html).map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().into_owned())
}

fn git_lines(repo: &str, args: &[&str]) -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|error| format!("git : {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {} : {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

#[tauri::command(async)]
pub fn mission_impacted_tests(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<String>, String> {
    let mission = state
        .missions
        .get(&id)
        .ok_or_else(|| "Mission introuvable.".to_string())?;
    Ok(mission_impacted_tests_for(&mission))
}

fn mission_impacted_tests_for(mission: &MissionState) -> Vec<String> {
    let worktree = if std::path::Path::new(&mission.integration_worktree).is_dir() {
        mission.integration_worktree.clone()
    } else {
        mission.repo.clone()
    };
    let range = format!("{}..HEAD", mission.base_commit);
    let changed = git_lines(&worktree, &["diff", "--name-only", &range]).unwrap_or_default();
    let changed = if changed.is_empty() {
        mission
            .integration_diff
            .as_deref()
            .unwrap_or("")
            .lines()
            .filter_map(|line| {
                line.strip_prefix("+++ b/")
                    .or_else(|| line.strip_prefix("--- a/"))
            })
            .map(str::to_string)
            .collect()
    } else {
        changed
    };
    let all = git_lines(&mission.repo, &["ls-files"]).unwrap_or_default();
    crate::code_index::impacted_test_candidates(&changed, &all)
}

/// Corps Markdown enrichi de la pull request d'une mission : objectif,
/// critères, tâches, rapport, vérification, diff stat et tests impactés.
pub fn mission_pr_body(
    mission: &MissionState,
    diff_stat: Option<&str>,
    impacted_tests: &[String],
) -> String {
    let mut out = String::new();
    out.push_str("## Objectif\n\n");
    out.push_str(mission.goal.trim());
    out.push_str("\n\n");
    if !mission.acceptance.trim().is_empty() {
        out.push_str("## Critères d'acceptation\n\n");
        out.push_str(mission.acceptance.trim());
        out.push_str("\n\n");
    }
    out.push_str("## Tâches\n\n");
    if mission.tasks.is_empty() {
        out.push_str("- Aucune tâche détaillée.\n");
    } else {
        for task in &mission.tasks {
            let first_line = task.prompt.lines().next().unwrap_or("Tâche").trim();
            let label: String = first_line.chars().take(100).collect();
            let checked = if task.status == "done" { "x" } else { " " };
            out.push_str(&format!(
                "- [{checked}] `{}` ({}) — {label}\n",
                task.id, task.status
            ));
        }
    }
    out.push('\n');
    if let Some(report) = mission
        .report
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        out.push_str("## Rapport\n\n");
        let truncated: String = report.chars().take(4_000).collect();
        out.push_str(&truncated);
        if report.chars().count() > 4_000 {
            out.push_str("\n…");
        }
        out.push_str("\n\n");
    }
    if let Some(report) = &mission.test_report {
        out.push_str("## Vérification\n\n");
        out.push_str(&format!("- Commande : `{}`\n", report.command));
        let status = if report.success {
            "réussite"
        } else {
            "échec"
        };
        let exit = report
            .exit_code
            .map(|code| format!(", code {code}"))
            .unwrap_or_default();
        out.push_str(&format!(
            "- Résultat : {status}{exit} ({} ms)\n",
            report.duration_ms
        ));
        let excerpt = report.output.trim();
        if !excerpt.is_empty() {
            let excerpt: String = excerpt.chars().take(1_500).collect();
            out.push_str("\n```text\n");
            out.push_str(&excerpt);
            if !excerpt.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("```\n");
        }
        out.push('\n');
    }
    if let Some(stat) = diff_stat.map(str::trim).filter(|value| !value.is_empty()) {
        out.push_str("## Fichiers modifiés\n\n```text\n");
        out.push_str(stat);
        if !stat.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("```\n\n");
    }
    if !impacted_tests.is_empty() {
        out.push_str("## Tests probablement impactés\n\n");
        for test in impacted_tests {
            out.push_str(&format!("- `{test}`\n"));
        }
        out.push('\n');
    }
    out.push_str(&format!(
        "---\nGénéré par GLM Desktop {} — mission `{}`.\n",
        glm_core::APP_VERSION,
        mission.id
    ));
    out
}

pub(crate) fn parse_github_remote(remote: &str) -> Option<(String, String)> {
    let trimmed = remote.trim().trim_end_matches('/');
    let path = [
        "https://github.com/",
        "http://github.com/",
        "git@github.com:",
        "ssh://git@github.com/",
    ]
    .iter()
    .find_map(|prefix| trimmed.strip_prefix(prefix))?;
    let path = path.trim_end_matches(".git");
    let (owner, repo) = path.split_once('/')?;
    let repo = repo.split('/').next().unwrap_or(repo);
    if owner.is_empty() || repo.is_empty() {
        return None;
    }
    Some((owner.to_string(), repo.to_string()))
}

fn github_token() -> Option<String> {
    std::env::var("GITHUB_TOKEN")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            crate::secrets::load("connection/github")
                .ok()
                .flatten()
                .filter(|value| !value.trim().is_empty())
        })
}

#[tauri::command(async)]
pub async fn mission_create_pr(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let mission = state
        .missions
        .get(&id)
        .ok_or_else(|| "Mission introuvable.".to_string())?;
    if mission.integration_commit.is_none() {
        return Err("La mission n'a pas encore de commit intégré.".into());
    }
    let token = github_token()
        .ok_or_else(|| "Jeton GitHub absent : connectez GitHub dans Réglages → Connexions ou définissez GITHUB_TOKEN.".to_string())?;
    let remote = git_lines(&mission.repo, &["remote", "get-url", "origin"])?
        .into_iter()
        .next()
        .ok_or_else(|| "Dépôt sans remote origin.".to_string())?;
    let (owner, repo_name) = parse_github_remote(&remote)
        .ok_or_else(|| format!("Remote GitHub non reconnu : {remote}"))?;
    let branch = mission.integration_branch.clone();
    let refspec = format!("refs/heads/{branch}:refs/heads/{branch}");
    if remote.starts_with("https://") || remote.starts_with("http://") {
        let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
        let askpass = directory.path().join("askpass.sh");
        std::fs::write(
            &askpass,
            "#!/bin/sh\ncase \"$1\" in *Username*) echo x-access-token;; *) printf '%s' \"$GLM_GIT_TOKEN\";; esac\n",
        )
        .map_err(|error| error.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&askpass, std::fs::Permissions::from_mode(0o700))
                .map_err(|error| error.to_string())?;
        }
        let output = Command::new("git")
            .args(["-C", &mission.repo, "push", &remote, &refspec])
            .env("GIT_ASKPASS", &askpass)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GLM_GIT_TOKEN", &token)
            .output()
            .map_err(|error| format!("git push : {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "Push GitHub impossible : {}",
                glm_core::secrets::redact_sensitive(String::from_utf8_lossy(&output.stderr).trim())
            ));
        }
    } else {
        let output = Command::new("git")
            .args(["-C", &mission.repo, "push", "origin", &refspec])
            .output()
            .map_err(|error| format!("git push : {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "Push GitHub impossible : {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
    }
    let client = reqwest::Client::builder()
        .user_agent(format!("GLM-Desktop/{}", glm_core::APP_VERSION))
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|error| error.to_string())?;
    let api = format!("https://api.github.com/repos/{owner}/{repo_name}");
    let repo_response = client
        .get(&api)
        .bearer_auth(&token)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|error| format!("API GitHub : {error}"))?;
    if !repo_response.status().is_success() {
        return Err(format!(
            "Dépôt GitHub inaccessible (HTTP {}).",
            repo_response.status().as_u16()
        ));
    }
    let repo_json: serde_json::Value = repo_response
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let base = repo_json
        .get("default_branch")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("main")
        .to_string();
    let existing = client
        .get(format!("{api}/pulls"))
        .query(&[("state", "open"), ("head", &format!("{owner}:{branch}"))])
        .bearer_auth(&token)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|error| format!("API GitHub : {error}"))?;
    if existing.status().is_success() {
        if let Ok(list) = existing.json::<serde_json::Value>().await {
            if let Some(url) = list
                .as_array()
                .and_then(|items| items.first())
                .and_then(|item| item.get("html_url"))
                .and_then(serde_json::Value::as_str)
            {
                return Ok(url.to_string());
            }
        }
    }
    let title = format!(
        "GLM Desktop — {}",
        mission
            .goal
            .lines()
            .next()
            .unwrap_or("Mission")
            .chars()
            .take(110)
            .collect::<String>()
    );
    let worktree = if std::path::Path::new(&mission.integration_worktree).is_dir() {
        mission.integration_worktree.clone()
    } else {
        mission.repo.clone()
    };
    let range = format!(
        "{}..{}",
        mission.base_commit,
        mission.integration_commit.as_deref().unwrap_or("HEAD")
    );
    let diff_stat = git_lines(&worktree, &["diff", "--stat", &range])
        .ok()
        .filter(|lines| !lines.is_empty())
        .map(|lines| lines.join("\n"));
    let impacted = mission_impacted_tests_for(&mission);
    let body = mission_pr_body(&mission, diff_stat.as_deref(), &impacted);
    let response = client
        .post(format!("{api}/pulls"))
        .bearer_auth(&token)
        .header("Accept", "application/vnd.github+json")
        .json(&serde_json::json!({
            "title": title,
            "head": branch,
            "base": base,
            "body": body,
        }))
        .send()
        .await
        .map_err(|error| format!("API GitHub : {error}"))?;
    if !response.status().is_success() {
        let status = response.status().as_u16();
        let detail = response.text().await.unwrap_or_default();
        return Err(format!(
            "Création de PR impossible (HTTP {status}) : {}",
            glm_core::secrets::redact_sensitive(
                detail.chars().take(400).collect::<String>().as_str()
            )
        ));
    }
    let created: serde_json::Value = response.json().await.map_err(|error| error.to_string())?;
    created
        .get("html_url")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "Réponse GitHub sans URL de PR.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impacted_tests_and_github_remote_are_detected() {
        assert_eq!(
            parse_github_remote("https://github.com/actionazero/glm-desktop.git"),
            Some(("actionazero".into(), "glm-desktop".into()))
        );
        assert_eq!(
            parse_github_remote("git@github.com:owner/repo.git"),
            Some(("owner".into(), "repo".into()))
        );
        assert!(parse_github_remote("https://gitlab.com/a/b").is_none());
        let all = vec![
            "src/auth/login.rs".to_string(),
            "tests/auth_login_test.rs".to_string(),
            "src/auth/tests/session.rs".to_string(),
            "docs/readme.md".to_string(),
        ];
        let changed = vec!["src/auth/login.rs".to_string()];
        let candidates = crate::code_index::impacted_test_candidates(&changed, &all);
        assert!(candidates.contains(&"tests/auth_login_test.rs".to_string()));
        assert!(candidates.contains(&"src/auth/tests/session.rs".to_string()));
        assert!(!candidates.contains(&"docs/readme.md".to_string()));
    }

    #[test]
    fn mission_pr_body_enriches_with_tasks_tests_and_impacted_files() {
        let mission: MissionState = serde_json::from_value(serde_json::json!({
            "id": "m-pr",
            "parentSession": "s1",
            "repo": "/repo",
            "goal": "Ajouter la recherche sémantique",
            "acceptance": "Tests verts et aucune régression",
            "status": "done",
            "createdAt": 1,
            "updatedAt": 2,
            "baseCommit": "aaa",
            "integrationWorktree": "/tmp/wt",
            "integrationBranch": "glm/m-pr",
            "tasks": [
                {
                    "id": "t1",
                    "agentId": "dev",
                    "prompt": "Implémenter la recherche\nDétails inutiles",
                    "status": "done"
                },
                {
                    "id": "t2",
                    "agentId": "dev",
                    "prompt": "Écrire les tests",
                    "status": "failed"
                }
            ],
            "report": "Rapport final de la mission",
            "testReport": {
                "command": "cargo test",
                "success": true,
                "exitCode": 0,
                "output": "test result: ok. 12 passed",
                "durationMs": 1234
            }
        }))
        .expect("mission");
        let body = mission_pr_body(
            &mission,
            Some("src/lib.rs | 12 +++++++++--\ntests/lib_test.rs | 8 ++++"),
            &["tests/lib_test.rs".to_string()],
        );
        assert!(body.contains("## Objectif"), "{body}");
        assert!(body.contains("Ajouter la recherche sémantique"), "{body}");
        assert!(body.contains("Tests verts et aucune régression"), "{body}");
        assert!(
            body.contains("- [x] `t1` (done) — Implémenter la recherche"),
            "{body}"
        );
        assert!(!body.contains("Détails inutiles"), "{body}");
        assert!(
            body.contains("- [ ] `t2` (failed) — Écrire les tests"),
            "{body}"
        );
        assert!(body.contains("Rapport final de la mission"), "{body}");
        assert!(body.contains("cargo test"), "{body}");
        assert!(body.contains("réussite, code 0 (1234 ms)"), "{body}");
        assert!(body.contains("test result: ok. 12 passed"), "{body}");
        assert!(body.contains("src/lib.rs | 12 +++++++++--"), "{body}");
        assert!(body.contains("- `tests/lib_test.rs`"), "{body}");
        assert!(body.contains("Généré par GLM Desktop"), "{body}");
        let minimal = mission_pr_body(
            &serde_json::from_value(serde_json::json!({
                "id": "m-min",
                "parentSession": "s1",
                "repo": "/repo",
                "goal": "But",
                "acceptance": "",
                "status": "done",
                "createdAt": 1,
                "updatedAt": 2,
                "baseCommit": "aaa",
                "integrationWorktree": "/tmp/wt",
                "integrationBranch": "glm/m-min",
                "tasks": []
            }))
            .expect("minimal"),
            None,
            &[],
        );
        assert!(minimal.contains("Aucune tâche détaillée"), "{minimal}");
        assert!(!minimal.contains("## Rapport"), "{minimal}");
        assert!(!minimal.contains("## Vérification"), "{minimal}");
        assert!(!minimal.contains("## Fichiers modifiés"), "{minimal}");
        assert!(
            !minimal.contains("## Tests probablement impactés"),
            "{minimal}"
        );
    }

    #[test]
    fn mission_html_escapes_and_includes_sections() {
        let detail = crate::mission_runtime::MissionDetail {
            id: "m1".into(),
            parent_session: "s1".into(),
            repo: "/repo".into(),
            provider_id: None,
            model: None,
            goal: "Corriger <script>alert(1)</script>".into(),
            acceptance: "tests & build OK".into(),
            budget_usd: Some(1.5),
            verify_command: Some("cargo test".into()),
            status: "done".into(),
            created_at: 1,
            updated_at: 2,
            finished_at: Some(2),
            duration_ms: 1,
            base_commit: "abc".into(),
            integration_worktree: "/tmp/wt".into(),
            integration_branch: "glm/m1".into(),
            integration_commit: Some("def".into()),
            integration_diff: Some("+ligne".into()),
            tasks: Vec::new(),
            test_report: None,
            verification: None,
            report: Some("Rapport <ok>".into()),
            error: None,
            replans: 0,
            cost: crate::mission_runtime::MissionCost::default(),
            events: vec![crate::mission_runtime::MissionEvent {
                at: 5,
                kind: "created".into(),
                message: "Créée & prête".into(),
            }],
            plan_critique: None,
            review: None,
        };
        let html = build_mission_html(&detail);
        assert!(
            html.contains("Corriger &lt;script&gt;alert(1)&lt;/script&gt;"),
            "{html}"
        );
        assert!(html.contains("tests &amp; build OK"));
        assert!(html.contains("Créée &amp; prête"));
        assert!(html.contains("+ligne"));
        assert!(!html.contains("<script>alert"));
    }

    #[test]
    fn git_repo_validation_accepts_git_directory_and_rejects_others() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().to_string_lossy().into_owned();
        assert!(validate_git_repo(&path).is_err());
        let status = Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(["init", "-q"])
            .status()
            .expect("git init");
        assert!(status.success());
        assert!(validate_git_repo(&path).is_ok());
        assert!(validate_git_repo("/chemin/inexistant").is_err());
        let empty = dir.path().join("fichier");
        std::fs::write(&empty, "x").expect("file");
        assert!(validate_git_repo(&empty.to_string_lossy()).is_err());
    }
}
