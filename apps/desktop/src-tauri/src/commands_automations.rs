//! Commandes Tauri : automatisations et déclencheurs (M13).

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::automations::{
    self, clear_outgoing_token, clear_webhook_token, generate_webhook_token, next_scheduled_run,
    outgoing_token_account, outgoing_token_configured, parse_trigger, send_outgoing_webhook,
    set_outgoing_token, validate_outgoing_url, webhook_port, webhook_token_account,
    webhook_token_configured, webhook_url, TriggerSpec, WebhookStatus, WEBHOOK_PORT_KEY,
};
use crate::state::AppState;

#[tauri::command(async)]
pub fn automations_list(state: State<'_, AppState>) -> Result<Vec<glm_memory::Automation>, String> {
    state
        .db
        .list_automations()
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn automation_get(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<glm_memory::Automation>, String> {
    state
        .db
        .get_automation(&id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn automation_save(
    state: State<'_, AppState>,
    mut automation: glm_memory::AutomationInput,
) -> Result<glm_memory::Automation, String> {
    let spec = parse_trigger(&automation.trigger_kind, &automation.trigger_config)?;
    if automation.action_kind.trim().is_empty() {
        automation.action_kind = "prompt".to_string();
    }
    if automation.action_kind == "mission" {
        let repo = automation
            .action_config
            .get("repo")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if repo.is_empty() {
            return Err("Action mission : renseignez le dépôt (actionConfig.repo).".into());
        }
        let goal = automation
            .action_config
            .get("goal")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if goal.is_empty() && automation.prompt.trim().is_empty() {
            return Err("Action mission : renseignez un objectif (goal ou prompt).".into());
        }
    }
    if automation.action_kind == "webhook" {
        let url = automation
            .action_config
            .get("url")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        validate_outgoing_url(url)?;
    } else if automation.action_kind != "webhook" {
        // Une automatisation non-webhook ne conserve pas de jeton sortant orphelin.
        if let Some(id) = automation.id.as_deref() {
            let _ = clear_outgoing_token(id);
        }
    }
    if automation
        .profile_id
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        automation.profile_id = None;
    }
    if let TriggerSpec::Connector { connection_id, .. } = &spec {
        let known = state
            .db
            .list_connections()
            .map_err(|error| error.to_string())?
            .iter()
            .any(|connection| &connection.id == connection_id);
        if !known {
            return Err(format!("Connecteur inconnu : « {connection_id} »."));
        }
    }
    let now = glm_memory::now_ms();
    automation.next_run_at = next_scheduled_run(&spec, now)?;
    let existing = match automation.id.as_deref() {
        Some(id) => state
            .db
            .get_automation(id)
            .map_err(|error| error.to_string())?,
        None => None,
    };
    let saved = state
        .db
        .save_automation(&automation)
        .map_err(|error| error.to_string())?;
    if saved.trigger_kind == "webhook" && !webhook_token_configured(&saved.id) {
        let _ = generate_webhook_token(&saved.id);
    }
    if saved.trigger_kind != "webhook" {
        let _ = clear_webhook_token(&saved.id);
    }
    if saved.action_kind != "webhook" {
        let _ = clear_outgoing_token(&saved.id);
    }
    let trigger_unchanged = existing
        .as_ref()
        .map(|existing| {
            existing.trigger_kind == saved.trigger_kind
                && existing.trigger_config == saved.trigger_config
        })
        .unwrap_or(false);
    if !trigger_unchanged {
        state
            .db
            .update_automation_cursor(
                &saved.id,
                automations::initial_cursor(&saved.trigger_kind, now).as_deref(),
            )
            .map_err(|error| error.to_string())?;
        state
            .db
            .clear_automation_queue(&saved.id)
            .map_err(|error| error.to_string())?;
    }
    state
        .db
        .get_automation(&saved.id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Automatisation introuvable après enregistrement.".to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookInfo {
    pub url: String,
    pub configured: bool,
    pub port: u16,
    pub running: bool,
    pub active_port: Option<u16>,
    pub error: Option<String>,
    /// Renseigné uniquement lors d'une génération/régénération explicite.
    pub token: Option<String>,
}

fn webhook_info(state: &AppState, id: &str, token: Option<String>) -> WebhookInfo {
    let port = webhook_port(&state.db);
    let status = state.automation.webhook_status(&state.db);
    WebhookInfo {
        url: webhook_url(port, id),
        configured: webhook_token_configured(id),
        port,
        running: status.running,
        active_port: status.active_port,
        error: status.error,
        token,
    }
}

#[tauri::command(async)]
pub fn automation_webhook_status(state: State<'_, AppState>) -> WebhookStatus {
    state.automation.webhook_status(&state.db)
}

/// Applique à chaud un port webhook (ou relance sur le port configuré) et
/// renvoie le statut résultant (conflit de port compris).
#[tauri::command(async)]
pub async fn automation_webhook_restart(
    state: State<'_, AppState>,
    app: AppHandle,
    port: Option<u16>,
) -> Result<WebhookStatus, String> {
    let target = match port {
        Some(port) => {
            if port < 1024 {
                return Err("Le port webhook doit être compris entre 1024 et 65535.".into());
            }
            state
                .db
                .set_setting(WEBHOOK_PORT_KEY, &port.to_string())
                .map_err(|error| error.to_string())?;
            port
        }
        None => webhook_port(&state.db),
    };
    Ok(state.automation.start_webhook(&state, &app, target).await)
}

#[tauri::command(async)]
pub fn automation_webhook_info(
    state: State<'_, AppState>,
    id: String,
) -> Result<WebhookInfo, String> {
    state
        .db
        .get_automation(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Automatisation introuvable.".to_string())?;
    Ok(webhook_info(&state, &id, None))
}

/// Génère (ou régénère) le jeton webhook et le renvoie une seule fois.
#[tauri::command(async)]
pub fn automation_webhook_token_reset(
    state: State<'_, AppState>,
    id: String,
) -> Result<WebhookInfo, String> {
    state
        .db
        .get_automation(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Automatisation introuvable.".to_string())?;
    let token = generate_webhook_token(&id)?;
    Ok(webhook_info(&state, &id, Some(token)))
}

#[tauri::command(async)]
pub fn automation_webhook_token_clear(
    state: State<'_, AppState>,
    id: String,
) -> Result<WebhookInfo, String> {
    clear_webhook_token(&id)?;
    Ok(webhook_info(&state, &id, None))
}

#[tauri::command(async)]
pub fn automation_webhook_deliveries(
    state: State<'_, AppState>,
    id: String,
    limit: Option<u32>,
    ok: Option<bool>,
    since_ms: Option<i64>,
) -> Result<Vec<glm_memory::WebhookDelivery>, String> {
    state
        .db
        .list_webhook_deliveries_filtered(&id, limit.unwrap_or(10), ok, since_ms)
        .map_err(|error| error.to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookTestResult {
    pub status_code: u16,
    pub ok: bool,
    pub duration_ms: i64,
    pub body: String,
}

async fn send_webhook_payload(
    state: &AppState,
    id: &str,
    payload_body: String,
) -> Result<WebhookTestResult, String> {
    let automation = state
        .db
        .get_automation(id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Automatisation introuvable.".to_string())?;
    if automation.trigger_kind != "webhook" {
        return Err("Cette automatisation n'est pas un webhook.".into());
    }
    if !automation.enabled {
        return Err("Activez l'automatisation avant de tester le webhook.".into());
    }
    let token = crate::secrets::load(&webhook_token_account(id))
        .map_err(|error| error.to_string())?
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "Jeton webhook non configuré : générez-le d'abord.".to_string())?;
    let url = webhook_url(webhook_port(&state.db), id);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|error| format!("Client HTTP : {error}"))?;
    let started = std::time::Instant::now();
    let response = client
        .post(&url)
        .header("X-GLM-Token", token)
        .header("Content-Type", "application/json")
        .body(payload_body)
        .send()
        .await
        .map_err(|error| format!("Serveur webhook injoignable ({url}) : {error}"))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .unwrap_or_default()
        .chars()
        .take(500)
        .collect::<String>();
    Ok(WebhookTestResult {
        status_code: status.as_u16(),
        ok: status.is_success(),
        duration_ms: started.elapsed().as_millis() as i64,
        body,
    })
}

/// Envoie une requête HTTP locale réelle au webhook (jeton inclus) pour
/// vérifier de bout en bout le serveur, l'authentification et le déclenchement.
#[tauri::command(async)]
pub async fn automation_webhook_test(
    state: State<'_, AppState>,
    id: String,
) -> Result<WebhookTestResult, String> {
    let payload = serde_json::to_string(&serde_json::json!({
        "event": "test",
        "source": "glm-desktop",
        "automationId": id,
        "sentAt": glm_memory::now_ms(),
    }))
    .map_err(|error| format!("Payload de test : {error}"))?;
    send_webhook_payload(&state, &id, payload).await
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookReplaySummary {
    pub attempted: u32,
    pub succeeded: u32,
    pub failed: u32,
}

/// Rejoue toutes les livraisons en échec disposant d'un payload stocké.
#[tauri::command(async)]
pub async fn automation_webhook_replay_failures(
    state: State<'_, AppState>,
    id: String,
) -> Result<WebhookReplaySummary, String> {
    let deliveries = state
        .db
        .list_webhook_deliveries_filtered(&id, 200, Some(false), None)
        .map_err(|error| error.to_string())?;
    let mut summary = WebhookReplaySummary {
        attempted: 0,
        succeeded: 0,
        failed: 0,
    };
    for delivery in deliveries {
        let Some(payload) = delivery.payload.filter(|value| !value.trim().is_empty()) else {
            continue;
        };
        summary.attempted += 1;
        match send_webhook_payload(&state, &id, payload).await {
            Ok(result) if result.ok => summary.succeeded += 1,
            _ => summary.failed += 1,
        }
    }
    Ok(summary)
}

/// Purge les livraisons webhook plus anciennes que `older_than_days` jours
/// (ou toutes si `None`).
#[tauri::command(async)]
pub fn automation_webhook_deliveries_prune(
    state: State<'_, AppState>,
    id: String,
    older_than_days: Option<u32>,
) -> Result<usize, String> {
    let cutoff = older_than_days.map(|days| {
        let days = i64::from(days.clamp(1, 3650));
        glm_memory::now_ms() - days * 86_400_000
    });
    state
        .db
        .prune_webhook_deliveries(&id, cutoff)
        .map_err(|error| error.to_string())
}

/// Rejoue une livraison webhook avec son payload stocké (borné et expurgé).
#[tauri::command(async)]
pub async fn automation_webhook_delivery_replay(
    state: State<'_, AppState>,
    id: String,
    delivery_id: i64,
) -> Result<WebhookTestResult, String> {
    let delivery = state
        .db
        .get_webhook_delivery(delivery_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Livraison webhook introuvable.".to_string())?;
    if delivery.automation_id != id {
        return Err("Cette livraison n'appartient pas à cette automatisation.".into());
    }
    let payload = delivery
        .payload
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "Payload indisponible pour cette livraison.".to_string())?;
    send_webhook_payload(&state, &id, payload).await
}

#[tauri::command(async)]
pub fn automation_outgoing_token_status(
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, String> {
    state
        .db
        .get_automation(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Automatisation introuvable.".to_string())?;
    Ok(outgoing_token_configured(&id))
}

#[tauri::command(async)]
pub fn automation_outgoing_token_set(
    state: State<'_, AppState>,
    id: String,
    token: String,
) -> Result<bool, String> {
    state
        .db
        .get_automation(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Automatisation introuvable.".to_string())?;
    set_outgoing_token(&id, &token)?;
    Ok(outgoing_token_configured(&id))
}

#[tauri::command(async)]
pub fn automation_outgoing_token_clear(
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, String> {
    state
        .db
        .get_automation(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Automatisation introuvable.".to_string())?;
    clear_outgoing_token(&id)?;
    Ok(false)
}

/// Teste un webhook sortant avec l'URL et le jeton fournis (ou le jeton stocké).
#[tauri::command]
pub async fn automation_outgoing_test(
    state: State<'_, AppState>,
    id: Option<String>,
    url: String,
    token: Option<String>,
    timeout_sec: Option<u32>,
) -> Result<WebhookTestResult, String> {
    let url = validate_outgoing_url(&url)?;
    if let Some(id) = id.as_deref() {
        let _ = state
            .db
            .get_automation(id)
            .map_err(|error| error.to_string())?;
    }
    let token = match token
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    {
        Some(value) => Some(value),
        None => id.as_deref().and_then(|id| {
            crate::secrets::load(&outgoing_token_account(id))
                .ok()
                .flatten()
        }),
    };
    let payload = serde_json::json!({
        "event": "test",
        "source": "glm-desktop",
        "automationId": id,
        "sentAt": glm_memory::now_ms(),
    })
    .to_string();
    let result = send_outgoing_webhook(
        &url,
        token.as_deref(),
        timeout_sec
            .map(|value| value.clamp(1, 30) as u64)
            .unwrap_or(10),
        &payload,
        None,
    )
    .await?;
    Ok(WebhookTestResult {
        status_code: result.status_code,
        ok: result.ok,
        duration_ms: result.duration_ms,
        body: result.body,
    })
}

#[tauri::command(async)]
pub fn automation_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = clear_outgoing_token(&id);
    state
        .db
        .delete_automation(&id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn automation_set_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    let automation = state
        .db
        .get_automation(&id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Automatisation introuvable.".to_string())?;
    state
        .db
        .set_automation_enabled(&id, enabled)
        .map_err(|error| error.to_string())?;
    if !enabled {
        state
            .db
            .clear_automation_queue(&id)
            .map_err(|error| error.to_string())?;
        return Ok(());
    }
    let Ok(spec) = parse_trigger(&automation.trigger_kind, &automation.trigger_config) else {
        return Ok(());
    };
    if matches!(
        spec,
        TriggerSpec::Cron { .. } | TriggerSpec::Interval { .. }
    ) {
        let next = next_scheduled_run(&spec, glm_memory::now_ms())?;
        state
            .db
            .update_automation_schedule(
                &id,
                automation.cursor.as_deref(),
                next,
                automation.last_run_at,
            )
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command(async)]
pub fn automation_runs_list(
    state: State<'_, AppState>,
    automation_id: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<glm_memory::AutomationRun>, String> {
    state
        .db
        .list_automation_runs(automation_id.as_deref(), limit.unwrap_or(100))
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn automation_run_now(
    state: State<'_, AppState>,
    app: AppHandle,
    id: String,
) -> Result<Option<glm_memory::AutomationRun>, String> {
    state
        .automation
        .run_now(&state, &app, &id)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn automation_cancel_run(state: State<'_, AppState>, run_id: String) -> Result<bool, String> {
    Ok(state.automation.cancel(&run_id))
}

/// Vérifie une expression cron et renvoie sa prochaine exécution.
#[tauri::command(async)]
pub fn automation_preview_cron(
    expression: String,
    after: Option<i64>,
) -> Result<Option<i64>, String> {
    crate::cron::next_run_ms(&expression, after.unwrap_or_else(glm_memory::now_ms))
}
