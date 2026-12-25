//! Commandes Tauri : lecture des missions internes pour la vue Missions.

use std::process::Command;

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

fn is_test_path(path: &str) -> bool {
    let lower = path.to_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    lower.contains("/tests/")
        || lower.starts_with("tests/")
        || lower.contains("/test/")
        || lower.starts_with("test/")
        || lower.contains("/__tests__/")
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.contains("_test.")
        || name.contains("_spec.")
        || name.starts_with("test_")
}

fn file_stem_for_match(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let stem = name.split_once('.').map(|(stem, _)| stem).unwrap_or(&name);
    let mut stem = stem
        .trim_start_matches("test_")
        .trim_start_matches("test-")
        .strip_suffix("_test")
        .or_else(|| stem.strip_suffix("-test"))
        .or_else(|| stem.strip_suffix("_spec"))
        .or_else(|| stem.strip_suffix("-spec"))
        .unwrap_or(stem)
        .to_string();
    if stem.is_empty() {
        stem = name;
    }
    stem
}

/// Heuristique déterministe de sélection des tests probablement impactés par
/// une liste de fichiers modifiés (conventions de nommage et proximité).
pub fn impacted_test_candidates(changed: &[String], all_files: &[String]) -> Vec<String> {
    let mut changed_set: std::collections::HashSet<String> = std::collections::HashSet::new();
    for path in changed {
        changed_set.insert(path.trim().trim_start_matches("./").to_string());
    }
    let mut out: Vec<String> = Vec::new();
    for candidate in all_files {
        let candidate = candidate.trim().trim_start_matches("./");
        if !is_test_path(candidate) {
            continue;
        }
        let candidate_stem = file_stem_for_match(candidate);
        let candidate_dir = candidate.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
        let related = changed_set.iter().any(|changed| {
            if changed == candidate {
                return true;
            }
            let changed_stem = file_stem_for_match(changed);
            let stem_match = changed_stem.len() >= 3
                && (candidate_stem == changed_stem
                    || candidate_stem.contains(&changed_stem)
                    || changed_stem.contains(&candidate_stem));
            if stem_match {
                return true;
            }
            if let Some((module, _)) = candidate.split_once("/tests/") {
                if !module.is_empty() && changed.starts_with(&format!("{module}/")) {
                    return true;
                }
            }
            !candidate_dir.is_empty()
                && changed.rsplit_once('/').map(|(dir, _)| dir) == Some(candidate_dir)
        });
        if related {
            out.push(candidate.to_string());
        }
    }
    out.sort();
    out.dedup();
    out.truncate(50);
    out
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
    Ok(impacted_test_candidates(&changed, &all))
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
    let body = mission
        .report
        .clone()
        .unwrap_or_else(|| format!("Mission {} — {}", mission.id, mission.goal));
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
        let candidates = impacted_test_candidates(&changed, &all);
        assert!(candidates.contains(&"tests/auth_login_test.rs".to_string()));
        assert!(candidates.contains(&"src/auth/tests/session.rs".to_string()));
        assert!(!candidates.contains(&"docs/readme.md".to_string()));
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
