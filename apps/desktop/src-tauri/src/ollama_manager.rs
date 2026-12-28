//! Gestionnaire de modèles locaux Ollama : liste avec métadonnées, pull
//! streamé annulable, suppression et test rapide de génération.

use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, State};
use tokio_util::sync::CancellationToken;

use crate::state::AppState;

pub const EVENT_PULL: &str = "ollama://pull";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManagerModel {
    pub name: String,
    pub size: u64,
    pub parameter_size: String,
    pub quantization: String,
    pub family: String,
    pub context_length: Option<u32>,
    pub vision: bool,
    pub tools: bool,
    pub modified_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagerStatus {
    pub base_url: String,
    pub reachable: bool,
    pub models: Vec<ManagerModel>,
    pub total_bytes: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullProgress {
    pub model: String,
    pub status: String,
    pub completed: Option<u64>,
    pub total: Option<u64>,
    pub digest: Option<String>,
    pub done: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelTestResult {
    pub ok: bool,
    pub latency_ms: u128,
    pub response: String,
    pub error: Option<String>,
}

fn resolve_base_url(state: &AppState) -> String {
    let providers = state.db.list_providers().unwrap_or_default();
    if let Some(provider) = providers
        .iter()
        .find(|provider| provider.id == "ollama-local" && provider.protocol == "ollama")
        .or_else(|| {
            providers
                .iter()
                .find(|provider| provider.enabled && provider.protocol == "ollama")
        })
    {
        return provider.base_url.trim_end_matches('/').to_string();
    }
    state.ollama.base_url().trim_end_matches('/').to_string()
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .build()
        .map_err(|error| format!("Client HTTP Ollama indisponible : {error}"))
}

/// Valide un nom de modèle Ollama (lettres, chiffres et séparateurs usuels).
pub fn validate_model_name(input: &str) -> Result<String, String> {
    let model = input.trim();
    if model.is_empty() {
        return Err("Nom de modèle vide.".into());
    }
    if model.len() > 200 {
        return Err("Nom de modèle trop long (200 caractères maximum).".into());
    }
    if !model
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || "._-:/@+".contains(character))
    {
        return Err(format!(
            "Nom de modèle invalide : « {model} » (caractères autorisés : lettres, chiffres, . _ - : / @ +)."
        ));
    }
    Ok(model.to_string())
}

fn parse_manager_models(body: &Value) -> Vec<ManagerModel> {
    let mut models = Vec::new();
    let Some(items) = body.get("models").and_then(Value::as_array) else {
        return models;
    };
    for item in items {
        let Some(name) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        let details = item.get("details").cloned().unwrap_or(Value::Null);
        let capabilities = item
            .get("capabilities")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let has_capability = |needle: &str| {
            capabilities
                .iter()
                .any(|value| value.as_str() == Some(needle))
        };
        models.push(ManagerModel {
            name: name.to_string(),
            size: item.get("size").and_then(Value::as_u64).unwrap_or(0),
            parameter_size: details
                .get("parameter_size")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            quantization: details
                .get("quantization_level")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            family: details
                .get("family")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            context_length: details
                .get("context_length")
                .and_then(Value::as_u64)
                .map(|value| value as u32),
            vision: has_capability("vision"),
            tools: has_capability("tools"),
            modified_at: item
                .get("modified_at")
                .and_then(Value::as_str)
                .map(str::to_string),
        });
    }
    models.sort_by(|left, right| left.name.cmp(&right.name));
    models
}

/// Interprète une ligne NDJSON de `/api/pull`.
pub fn parse_pull_event(model: &str, line: &str) -> Option<PullProgress> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let value: Value = serde_json::from_str(trimmed).ok()?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Some(PullProgress {
            model: model.to_string(),
            status: "error".into(),
            completed: None,
            total: None,
            digest: None,
            done: true,
            error: Some(error.to_string()),
        });
    }
    let status = value
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("…")
        .to_string();
    let done = status == "success";
    Some(PullProgress {
        model: model.to_string(),
        status,
        completed: value.get("completed").and_then(Value::as_u64),
        total: value.get("total").and_then(Value::as_u64),
        digest: value
            .get("digest")
            .and_then(Value::as_str)
            .map(str::to_string),
        done,
        error: None,
    })
}

#[tauri::command]
pub async fn ollama_manager_status(state: State<'_, AppState>) -> Result<ManagerStatus, String> {
    let base_url = resolve_base_url(&state);
    let http = http_client()?;
    let response = http
        .get(format!("{base_url}/api/tags"))
        .timeout(Duration::from_secs(6))
        .send()
        .await;
    match response {
        Ok(response) if response.status().is_success() => {
            let body: Value = response.json().await.map_err(|error| error.to_string())?;
            let models = parse_manager_models(&body);
            let total_bytes = models.iter().map(|model| model.size).sum();
            Ok(ManagerStatus {
                base_url,
                reachable: true,
                models,
                total_bytes,
                error: None,
            })
        }
        Ok(response) => {
            let status = response.status();
            let detail = response.text().await.unwrap_or_default();
            Ok(ManagerStatus {
                base_url,
                reachable: false,
                models: Vec::new(),
                total_bytes: 0,
                error: Some(format!("Ollama a répondu {status} — {}", detail.trim())),
            })
        }
        Err(error) => Ok(ManagerStatus {
            base_url,
            reachable: false,
            models: Vec::new(),
            total_bytes: 0,
            error: Some(error.to_string()),
        }),
    }
}

fn emit_pull(app: &AppHandle, progress: PullProgress) {
    let _ = app.emit(EVENT_PULL, progress);
}

fn pull_error(app: &AppHandle, model: &str, error: String) -> PullProgress {
    let progress = PullProgress {
        model: model.to_string(),
        status: "error".into(),
        completed: None,
        total: None,
        digest: None,
        done: true,
        error: Some(error),
    };
    emit_pull(app, progress.clone());
    progress
}

async fn run_pull(
    app: &AppHandle,
    base_url: &str,
    model: &str,
    token: &CancellationToken,
) -> Result<(), String> {
    let http = http_client()?;
    let request = http
        .post(format!("{base_url}/api/pull"))
        .json(&json!({ "model": model, "stream": true }))
        .send();
    let mut response = tokio::select! {
        _ = token.cancelled() => {
            emit_pull(app, PullProgress {
                model: model.to_string(),
                status: "cancelled".into(),
                completed: None,
                total: None,
                digest: None,
                done: true,
                error: None,
            });
            return Ok(());
        }
        result = request => match result {
            Ok(response) => response,
            Err(error) => {
                let message = format!("Connexion à Ollama impossible : {error}");
                pull_error(app, model, message.clone());
                return Err(message);
            }
        }
    };
    if !response.status().is_success() {
        let status = response.status();
        let detail = response.text().await.unwrap_or_default();
        let message = format!("Ollama a répondu {status} — {}", detail.trim());
        pull_error(app, model, message.clone());
        return Err(message);
    }

    let mut buffer: Vec<u8> = Vec::new();
    let mut success = false;
    loop {
        let next = tokio::select! {
            _ = token.cancelled() => {
                emit_pull(app, PullProgress {
                    model: model.to_string(),
                    status: "cancelled".into(),
                    completed: None,
                    total: None,
                    digest: None,
                    done: true,
                    error: None,
                });
                return Ok(());
            }
            chunk = response.chunk() => chunk,
        };
        let chunk = match next {
            Ok(Some(chunk)) => chunk,
            Ok(None) => break,
            Err(error) => {
                let message = format!("Flux de téléchargement interrompu : {error}");
                pull_error(app, model, message.clone());
                return Err(message);
            }
        };
        buffer.extend_from_slice(&chunk);
        while let Some(position) = buffer.iter().position(|byte| *byte == b'\n') {
            let line = String::from_utf8_lossy(&buffer[..position]).into_owned();
            buffer.drain(..=position);
            if let Some(event) = parse_pull_event(model, &line) {
                let failed = event.error.is_some();
                if event.done && event.error.is_none() {
                    success = true;
                }
                emit_pull(app, event);
                if failed {
                    return Ok(());
                }
            }
        }
    }
    if !buffer.is_empty() {
        let line = String::from_utf8_lossy(&buffer).into_owned();
        if let Some(event) = parse_pull_event(model, &line) {
            let failed = event.error.is_some();
            if event.done && event.error.is_none() {
                success = true;
            }
            emit_pull(app, event);
            if failed {
                return Ok(());
            }
        }
    }
    if !success {
        let message = "Téléchargement interrompu avant la fin.".to_string();
        pull_error(app, model, message.clone());
        return Err(message);
    }
    Ok(())
}

#[tauri::command]
pub async fn ollama_pull_start(
    app: AppHandle,
    state: State<'_, AppState>,
    model: String,
) -> Result<(), String> {
    let model = validate_model_name(&model)?;
    let mut slot = state.model_pull.lock().map_err(|error| error.to_string())?;
    if slot.is_some() {
        return Err("Un téléchargement de modèle est déjà en cours.".into());
    }
    let token = CancellationToken::new();
    *slot = Some(token.clone());
    drop(slot);
    let base_url = resolve_base_url(&state);
    let state_clone = state.inner().clone();
    tauri::async_runtime::spawn(async move {
        let _ = run_pull(&app, &base_url, &model, &token).await;
        if let Ok(mut slot) = state_clone.model_pull.lock() {
            *slot = None;
        }
    });
    Ok(())
}

#[tauri::command(async)]
pub fn ollama_pull_cancel(state: State<'_, AppState>) -> Result<bool, String> {
    let slot = state.model_pull.lock().map_err(|error| error.to_string())?;
    if let Some(token) = slot.as_ref() {
        token.cancel();
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
pub async fn ollama_model_delete(state: State<'_, AppState>, model: String) -> Result<(), String> {
    let model = validate_model_name(&model)?;
    let base_url = resolve_base_url(&state);
    let http = http_client()?;
    let response = http
        .post(format!("{base_url}/api/delete"))
        .json(&json!({ "model": model }))
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|error| format!("Suppression impossible : {error}"))?;
    if response.status().is_success() {
        Ok(())
    } else {
        let status = response.status();
        let detail = response.text().await.unwrap_or_default();
        Err(format!("Ollama a répondu {status} — {}", detail.trim()))
    }
}

#[tauri::command]
pub async fn ollama_model_test(
    state: State<'_, AppState>,
    model: String,
) -> Result<ModelTestResult, String> {
    let model = validate_model_name(&model)?;
    let base_url = resolve_base_url(&state);
    let http = http_client()?;
    let started = Instant::now();
    let response = http
        .post(format!("{base_url}/api/generate"))
        .json(&json!({
            "model": model,
            "prompt": "Réponds uniquement par OK.",
            "stream": false,
            "options": { "num_predict": 8, "temperature": 0 }
        }))
        .timeout(Duration::from_secs(60))
        .send()
        .await;
    let latency_ms = started.elapsed().as_millis();
    let response = match response {
        Ok(response) => response,
        Err(error) => {
            return Ok(ModelTestResult {
                ok: false,
                latency_ms,
                response: String::new(),
                error: Some(error.to_string()),
            });
        }
    };
    let status = response.status();
    let body: Value = match response.json().await {
        Ok(body) => body,
        Err(error) => {
            return Ok(ModelTestResult {
                ok: false,
                latency_ms,
                response: String::new(),
                error: Some(error.to_string()),
            });
        }
    };
    if !status.is_success() {
        let detail = body
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| format!("Ollama a répondu {status}"));
        return Ok(ModelTestResult {
            ok: false,
            latency_ms,
            response: String::new(),
            error: Some(detail),
        });
    }
    let text = body
        .get("response")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .chars()
        .take(200)
        .collect::<String>();
    Ok(ModelTestResult {
        ok: true,
        latency_ms,
        response: text,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_model_names() {
        assert_eq!(
            validate_model_name(" gemma4:e2b ").expect("valide"),
            "gemma4:e2b"
        );
        assert!(validate_model_name("qwen2.5-coder:7b").is_ok());
        assert!(validate_model_name("hf.co/user/repo:Q4_K_M").is_ok());
        assert!(validate_model_name("").is_err());
        assert!(validate_model_name("bad name").is_err());
        assert!(validate_model_name("model;rm -rf").is_err());
        assert!(validate_model_name(&"x".repeat(201)).is_err());
    }

    #[test]
    fn parses_pull_progress_lines() {
        let progress = parse_pull_event(
            "gemma4:e2b",
            r#"{"status":"downloading","digest":"sha256:abc","total":1000,"completed":250}"#,
        )
        .expect("événement");
        assert_eq!(progress.status, "downloading");
        assert_eq!(progress.total, Some(1000));
        assert_eq!(progress.completed, Some(250));
        assert!(!progress.done);
        let done = parse_pull_event("gemma4:e2b", r#"{"status":"success"}"#).expect("fin");
        assert!(done.done);
        let error =
            parse_pull_event("gemma4:e2b", r#"{"error":"model not found"}"#).expect("erreur");
        assert!(error.done);
        assert_eq!(error.error.as_deref(), Some("model not found"));
        assert!(parse_pull_event("gemma4:e2b", "").is_none());
        assert!(parse_pull_event("gemma4:e2b", "pas du json").is_none());
    }

    #[test]
    fn parses_tags_payload() {
        let body = json!({
            "models": [
                {
                    "name": "qwen2.5-coder:7b",
                    "size": 4_700_000_000u64,
                    "modified_at": "2026-01-02T10:00:00Z",
                    "details": {
                        "parameter_size": "7.6B",
                        "quantization_level": "Q4_K_M",
                        "family": "qwen2"
                    },
                    "capabilities": ["tools", "completion"]
                }
            ]
        });
        let models = parse_manager_models(&body);
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].name, "qwen2.5-coder:7b");
        assert_eq!(models[0].size, 4_700_000_000);
        assert_eq!(models[0].parameter_size, "7.6B");
        assert_eq!(models[0].quantization, "Q4_K_M");
        assert!(models[0].tools);
        assert!(!models[0].vision);
        assert_eq!(
            models[0].modified_at.as_deref(),
            Some("2026-01-02T10:00:00Z")
        );
    }
}
