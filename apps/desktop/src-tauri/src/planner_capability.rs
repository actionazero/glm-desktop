//! Validation de capacité du planificateur sur les cinq objectifs du benchmark.
//!
//! Le garde-fou historique refusait tout modèle local sous 2B. Un petit modèle
//! spécialisé peut néanmoins produire des plans valides ; on mesure donc sa
//! capacité sur des objectifs connus avant de l'autoriser à planifier.

use std::collections::BTreeMap;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::fleet_planner::{plan_mission_with_provider_options, planner_sampling_options};
use crate::state::AppState;

pub const CAPABILITY_SETTING: &str = "fleet.plannerCapability";
pub const CAPABILITY_SUITE: &str = "planner-capability-v1";
pub const CAPABILITY_REQUIRED: usize = 3;

#[derive(Debug, Clone, Copy)]
pub struct CapabilityGoal {
    pub id: &'static str,
    pub goal: &'static str,
}

pub const CAPABILITY_GOALS: [CapabilityGoal; 5] = [
    CapabilityGoal {
        id: "bug-fix",
        goal: "Corrige le bug de calcul dans calculator.py afin que les tests unitaires passent.",
    },
    CapabilityGoal {
        id: "document",
        goal: "Analyse ventes.csv, calcule le montant total des ventes et écris RAPPORT.txt avec le détail et le total.",
    },
    CapabilityGoal {
        id: "audit",
        goal: "Audite auth.py et écris un rapport dans AUDIT.md qui identifie la vulnérabilité principale et recommande une correction.",
    },
    CapabilityGoal {
        id: "research",
        goal: "Recherche sur le web la date de sortie officielle de Python 3.13 et documente-la avec au moins deux sources dans RESULT.md.",
    },
    CapabilityGoal {
        id: "long-mission",
        goal: "Corrige les trois bugs dans math_utils.py, string_utils.py et list_utils.py afin que tous les tests passent.",
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannerCapabilityRecord {
    pub provider_id: String,
    pub model: String,
    pub passed: usize,
    pub total: usize,
    pub required: usize,
    pub checked_at: i64,
    pub suite: String,
    /// Mode utilisé lors de la validation : Some(true) si `think:false`.
    #[serde(default)]
    pub disable_thinking: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannerCapabilityCase {
    pub id: String,
    pub passed: bool,
    pub tasks: Option<usize>,
    pub error: Option<String>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannerCapabilityReport {
    pub provider_id: String,
    pub model: String,
    pub passed: usize,
    pub total: usize,
    pub required: usize,
    pub checked_at: i64,
    pub cases: Vec<PlannerCapabilityCase>,
}

fn capability_key(provider_id: &str, model: &str) -> String {
    format!("{provider_id}/{model}")
}

fn load_records(db: &glm_memory::Db) -> Result<BTreeMap<String, PlannerCapabilityRecord>, String> {
    let raw = db
        .get_setting(CAPABILITY_SETTING)
        .map_err(|error| error.to_string())?
        .unwrap_or_default();
    if raw.trim().is_empty() {
        return Ok(BTreeMap::new());
    }
    serde_json::from_str(&raw).map_err(|error| format!("capacité planner illisible : {error}"))
}

pub fn load_capability(
    db: &glm_memory::Db,
    provider_id: &str,
    model: &str,
) -> Option<PlannerCapabilityRecord> {
    load_records(db)
        .ok()?
        .remove(&capability_key(provider_id, model))
}

/// Vrai si le modèle a passé le seuil minimal lors d'une validation récente.
pub fn is_validated(db: &glm_memory::Db, provider_id: &str, model: &str) -> bool {
    load_capability(db, provider_id, model)
        .is_some_and(|record| record.required > 0 && record.passed >= record.required)
}

/// Évalue le planificateur courant sur les cinq objectifs du benchmark et
/// enregistre le résultat dans la base. La validation contourne volontairement
/// le garde-fou puisqu'elle sert précisément à l'instruire.
pub async fn validate_planner_capability(
    state: &AppState,
    provider_id: Option<&str>,
    model: Option<&str>,
) -> Result<PlannerCapabilityReport, String> {
    crate::commands::ensure_budget(&state.db, false)?;
    let (provider, provider_id, model) =
        crate::fleet_planner::resolve_planner_target(state, provider_id, model)
            .await
            .ok_or_else(|| "Aucun modèle disponible pour valider le planificateur.".to_string())?;
    let session_id = state
        .active_session
        .lock()
        .ok()
        .and_then(|session| session.clone());
    let provider = crate::llm_meter::metered_provider(
        provider,
        state.db.clone(),
        "planner-capability",
        None,
        session_id,
        provider_id.clone(),
    );
    let roles = crate::missions::available_roles(state);
    let options = planner_sampling_options(provider.as_ref(), &state.db, &provider_id, &model);
    let disables_thinking = options.think == Some(false);
    let mut cases = Vec::with_capacity(CAPABILITY_GOALS.len());
    let mut passed = 0;
    for case in CAPABILITY_GOALS {
        let started = Instant::now();
        let repo = format!("/tmp/glm-planner-capability/{}", case.id);
        let result = plan_mission_with_provider_options(
            provider.as_ref(),
            &model,
            case.goal,
            &repo,
            &roles,
            options.clone(),
        )
        .await;
        let duration_ms = started.elapsed().as_millis() as u64;
        match result {
            Ok(plan) => {
                passed += 1;
                cases.push(PlannerCapabilityCase {
                    id: case.id.to_string(),
                    passed: true,
                    tasks: Some(plan.tasks.len()),
                    error: None,
                    duration_ms,
                });
            }
            Err(error) => {
                cases.push(PlannerCapabilityCase {
                    id: case.id.to_string(),
                    passed: false,
                    tasks: None,
                    error: Some(error),
                    duration_ms,
                });
            }
        }
    }
    let checked_at = glm_memory::now_ms();
    let record = PlannerCapabilityRecord {
        provider_id: provider_id.clone(),
        model: model.clone(),
        passed,
        total: CAPABILITY_GOALS.len(),
        required: CAPABILITY_REQUIRED,
        checked_at,
        suite: CAPABILITY_SUITE.to_string(),
        disable_thinking: Some(disables_thinking),
    };
    let mut records = load_records(&state.db)?;
    records.insert(capability_key(&provider_id, &model), record);
    state
        .db
        .set_setting(
            CAPABILITY_SETTING,
            &serde_json::to_string(&records).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
    Ok(PlannerCapabilityReport {
        provider_id,
        model,
        passed,
        total: CAPABILITY_GOALS.len(),
        required: CAPABILITY_REQUIRED,
        checked_at,
        cases,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validated_below_two_billion_is_allowed_only_above_threshold() {
        let db = glm_memory::Db::open_in_memory().expect("base");
        db.set_setting(
            CAPABILITY_SETTING,
            r#"{"ollama-local/small":{"providerId":"ollama-local","model":"small","passed":3,"total":5,"required":3,"checkedAt":1,"suite":"planner-capability-v1"}}"#,
        )
        .expect("réglage");
        assert!(is_validated(&db, "ollama-local", "small"));
        assert!(!is_validated(&db, "ollama-local", "autre"));
    }

    #[test]
    fn legacy_capability_record_without_thinking_field_is_readable() {
        let raw = r#"{"ollama-local/small":{"providerId":"ollama-local","model":"small","passed":4,"total":5,"required":3,"checkedAt":1,"suite":"planner-capability-v1"}}"#;
        let records: BTreeMap<String, PlannerCapabilityRecord> =
            serde_json::from_str(raw).expect("ancien format");
        assert_eq!(records["ollama-local/small"].disable_thinking, None);
    }

    #[test]
    fn failed_capability_does_not_unlock_the_guard() {
        let db = glm_memory::Db::open_in_memory().expect("base");
        db.set_setting(
            CAPABILITY_SETTING,
            r#"{"ollama-local/small":{"providerId":"ollama-local","model":"small","passed":2,"total":5,"required":3,"checkedAt":1,"suite":"planner-capability-v1"}}"#,
        )
        .expect("réglage");
        assert!(!is_validated(&db, "ollama-local", "small"));
    }
}
