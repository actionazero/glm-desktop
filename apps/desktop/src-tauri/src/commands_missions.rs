//! Commandes Tauri : lecture des missions internes pour la vue Missions.

use tauri::State;

use crate::mission_runtime::{MissionDetail, MissionSummary};
use crate::state::AppState;

#[tauri::command(async)]
pub fn missions_list(state: State<'_, AppState>) -> Result<Vec<MissionSummary>, String> {
    Ok(state
        .missions
        .list()
        .iter()
        .map(|mission| mission.summary(&state.db))
        .collect())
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
