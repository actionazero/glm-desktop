//! Commandes Tauri : providers cloud/locaux, modèles et santé.

use std::time::Duration;

use glm_llm::provider::{self, ModelInfo, Protocol, ProviderConfig};
use glm_memory::Provider;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::secrets;
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub provider: Provider,
    pub has_key: bool,
    pub key_hint: Option<String>,
    pub local: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInput {
    pub id: Option<String>,
    pub name: String,
    pub protocol: String,
    pub base_url: String,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub clear_key: Option<bool>,
}

/// Brouillon de connexion testé sans l'enregistrer (formulaire).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderDraftInput {
    pub protocol: String,
    pub base_url: String,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub provider_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCatalogEntry {
    pub name: String,
    pub protocol: String,
    pub base_url: String,
    pub key_hint: String,
    pub local: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    pub ok: bool,
    pub latency_ms: u128,
    pub models: usize,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderModels {
    pub provider_id: String,
    pub provider_name: String,
    pub protocol: String,
    pub local: bool,
    pub models: Vec<ModelInfo>,
    pub error: Option<String>,
}

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn parse_protocol(value: &str) -> Result<Protocol, String> {
    match value {
        "openai" => Ok(Protocol::OpenAiCompat),
        "anthropic" => Ok(Protocol::Anthropic),
        "google" => Ok(Protocol::Google),
        "unsloth" => Ok(Protocol::Unsloth),
        other => Err(format!("Protocole inconnu : {other}")),
    }
}

pub(crate) fn is_local(provider: &Provider) -> bool {
    provider.protocol == "unsloth"
        || provider.base_url.contains("localhost")
        || provider.base_url.contains("127.0.0.1")
}

pub(crate) fn provider_config(provider: &Provider) -> Result<ProviderConfig, String> {
    let protocol = parse_protocol(&provider.protocol)?;
    Ok(ProviderConfig {
        id: provider.id.clone(),
        name: provider.name.clone(),
        protocol,
        base_url: provider.base_url.clone(),
        api_key: secrets::load(&provider.id)?,
    })
}

fn view(provider: Provider) -> ProviderView {
    let key = secrets::load(&provider.id).unwrap_or(None);
    ProviderView {
        has_key: key.is_some(),
        key_hint: key.as_deref().map(secrets::hint),
        local: is_local(&provider),
        provider,
    }
}

/// Réglage posé par la migration v19 pour afficher la bannière de
/// reconfiguration. Effacé après un test réussi ou l'enregistrement d'une clé.
pub const RECONFIGURE_KEY: &str = "setup.unsloth.reconfigure";
/// Identifiant stable du backend local Unsloth Studio.
pub const LOCAL_PROVIDER_ID: &str = "unsloth-local";

fn is_unsloth_provider(provider: &Provider) -> bool {
    provider.protocol == "unsloth"
}

/// Efface la bannière de reconfiguration (idempotent).
pub(crate) fn clear_reconfigure_flag(db: &glm_memory::Db) -> Result<(), String> {
    db.remove_setting(RECONFIGURE_KEY).map_err(failure)?;
    Ok(())
}

/// État de la bannière « Connexion locale à reconfigurer ».
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    pub reconfigure: bool,
    pub provider_id: String,
    pub has_key: bool,
    pub provider_ready: bool,
    pub base_url: Option<String>,
}

#[tauri::command]
pub fn unsloth_setup_status(state: State<'_, AppState>) -> Result<SetupStatus, String> {
    let reconfigure = state
        .db
        .get_setting(RECONFIGURE_KEY)
        .map_err(failure)?
        .is_some_and(|value| value.trim() == "1");
    let provider = state.db.get_provider(LOCAL_PROVIDER_ID).map_err(failure)?;
    let has_key = secrets::load(LOCAL_PROVIDER_ID)?.is_some();
    let provider_ready = provider
        .as_ref()
        .is_some_and(|stored| stored.enabled && is_unsloth_provider(stored));
    Ok(SetupStatus {
        reconfigure,
        provider_id: LOCAL_PROVIDER_ID.to_string(),
        has_key,
        provider_ready,
        base_url: provider.map(|stored| stored.base_url),
    })
}

#[tauri::command]
pub fn list_provider_catalog() -> Vec<ProviderCatalogEntry> {
    let entries = [
        (
            "OpenAI",
            "openai",
            "https://api.openai.com/v1",
            "sk-…",
            false,
        ),
        (
            "Anthropic (Claude)",
            "anthropic",
            "https://api.anthropic.com",
            "sk-ant-…",
            false,
        ),
        (
            "Google Gemini",
            "google",
            "https://generativelanguage.googleapis.com",
            "AIza…",
            false,
        ),
        ("Mistral", "openai", "https://api.mistral.ai/v1", "…", false),
        (
            "xAI (Grok)",
            "openai",
            "https://api.x.ai/v1",
            "xai-…",
            false,
        ),
        (
            "Groq",
            "openai",
            "https://api.groq.com/openai/v1",
            "gsk_…",
            false,
        ),
        (
            "DeepSeek",
            "openai",
            "https://api.deepseek.com/v1",
            "sk-…",
            false,
        ),
        (
            "OpenRouter",
            "openai",
            "https://openrouter.ai/api/v1",
            "sk-or-v1-…",
            false,
        ),
        (
            "Together AI",
            "openai",
            "https://api.together.xyz/v1",
            "…",
            false,
        ),
        (
            "LM Studio (local)",
            "openai",
            "http://localhost:1234/v1",
            "",
            true,
        ),
        (
            "vLLM / llama.cpp (local)",
            "openai",
            "http://localhost:8000/v1",
            "",
            true,
        ),
        (
            "Unsloth Studio (local)",
            "unsloth",
            glm_llm::unsloth::DEFAULT_BASE_URL,
            "sk-unsloth-…",
            true,
        ),
        ("Personnalisé", "openai", "", "", true),
    ];
    entries
        .into_iter()
        .map(
            |(name, protocol, base_url, key_hint, local)| ProviderCatalogEntry {
                name: name.to_string(),
                protocol: protocol.to_string(),
                base_url: base_url.to_string(),
                key_hint: key_hint.to_string(),
                local,
            },
        )
        .collect()
}

#[tauri::command]
pub fn list_providers(state: State<'_, AppState>) -> Result<Vec<ProviderView>, String> {
    let providers = state.db.list_providers().map_err(failure)?;
    Ok(providers.into_iter().map(view).collect())
}

#[tauri::command]
pub fn save_provider(
    state: State<'_, AppState>,
    input: ProviderInput,
) -> Result<ProviderView, String> {
    parse_protocol(&input.protocol)?;
    let enabled = input.enabled.unwrap_or(true);
    let provider = state
        .db
        .save_provider(
            input.id.as_deref(),
            &input.name,
            &input.protocol,
            &input.base_url,
            enabled,
        )
        .map_err(failure)?;

    let stored_key = input
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty());
    if let Some(key) = stored_key {
        secrets::store(
            &provider.id,
            &format!("GLM Desktop — {}", provider.name),
            key,
        )?;
    }
    if input.clear_key.unwrap_or(false) {
        secrets::delete(&provider.id)?;
    }
    let has_key = stored_key.is_some()
        || (!input.clear_key.unwrap_or(false) && secrets::load(&provider.id)?.is_some());
    if has_key && is_unsloth_provider(&provider) {
        clear_reconfigure_flag(&state.db)?;
    }
    Ok(view(provider))
}

#[tauri::command]
pub async fn delete_provider(
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<(), String> {
    state.db.delete_provider(&provider_id).map_err(failure)?;
    secrets::delete(&provider_id)?;
    Ok(())
}

#[tauri::command]
pub async fn test_provider(
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<TestResult, String> {
    let provider = state.db.require_provider(&provider_id).map_err(failure)?;
    let config = provider_config(&provider)?;
    let client = provider::build(&config);
    match tokio::time::timeout(Duration::from_secs(15), client.test_connection()).await {
        Ok(Ok(health)) => {
            if is_unsloth_provider(&provider) {
                clear_reconfigure_flag(&state.db)?;
            }
            Ok(TestResult {
                ok: true,
                latency_ms: health.latency_ms,
                models: health.models,
                error: None,
            })
        }
        Ok(Err(error)) => Ok(TestResult {
            ok: false,
            latency_ms: 0,
            models: 0,
            error: Some(error.to_string()),
        }),
        Err(_) => Ok(TestResult {
            ok: false,
            latency_ms: 15_000,
            models: 0,
            error: Some("délai dépassé".into()),
        }),
    }
}

/// Teste le formulaire courant sans enregistrer le provider.
///
/// La clé saisie n'est jamais conservée : elle est utilisée pour l'appel puis
/// oubliée. Sans clé saisie, celle du trousseau (`providerId` ou
/// `unsloth-local`) est utilisée.
#[tauri::command]
pub async fn test_provider_draft(
    state: State<'_, AppState>,
    input: ProviderDraftInput,
) -> Result<TestResult, String> {
    let protocol = parse_protocol(&input.protocol)?;
    let typed_key = input
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let api_key = if typed_key.is_some() {
        typed_key
    } else {
        let account = input
            .provider_id
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(LOCAL_PROVIDER_ID);
        secrets::load(account)?
    };
    let provider_id = input.provider_id.unwrap_or_else(|| "draft".to_string());
    let config = ProviderConfig {
        id: provider_id.clone(),
        name: "Test".to_string(),
        protocol,
        base_url: input.base_url,
        api_key,
    };
    let client = provider::build(&config);
    match tokio::time::timeout(Duration::from_secs(15), client.test_connection()).await {
        Ok(Ok(health)) => {
            if protocol == Protocol::Unsloth
                && (provider_id == LOCAL_PROVIDER_ID || provider_id == "unsloth")
            {
                clear_reconfigure_flag(&state.db)?;
            }
            Ok(TestResult {
                ok: true,
                latency_ms: health.latency_ms,
                models: health.models,
                error: None,
            })
        }
        Ok(Err(error)) => Ok(TestResult {
            ok: false,
            latency_ms: 0,
            models: 0,
            error: Some(error.to_string()),
        }),
        Err(_) => Ok(TestResult {
            ok: false,
            latency_ms: 15_000,
            models: 0,
            error: Some("délai dépassé".into()),
        }),
    }
}

#[tauri::command]
pub async fn list_provider_models(
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<Vec<ModelInfo>, String> {
    let provider = state.db.require_provider(&provider_id).map_err(failure)?;
    let config = provider_config(&provider)?;
    let client = provider::build(&config);
    let mut models = tokio::time::timeout(Duration::from_secs(15), client.list_models())
        .await
        .map_err(|_| "Délai dépassé lors du listing des modèles.".to_string())?
        .map_err(failure)?;
    for model in &mut models {
        enrich(&provider.name, model);
    }
    models.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(models)
}

#[tauri::command]
pub async fn list_all_models(state: State<'_, AppState>) -> Result<Vec<ProviderModels>, String> {
    let providers = state.db.list_providers().map_err(failure)?;
    let mut set = tokio::task::JoinSet::new();
    let mut results = Vec::new();

    for provider in providers.into_iter().filter(|provider| provider.enabled) {
        let local = is_local(&provider);
        let config = match provider_config(&provider) {
            Ok(config) => config,
            Err(error) => {
                results.push(ProviderModels {
                    provider_id: provider.id,
                    provider_name: provider.name,
                    protocol: provider.protocol,
                    local,
                    models: Vec::new(),
                    error: Some(error),
                });
                continue;
            }
        };
        let client = provider::build(&config);
        let provider_id = provider.id.clone();
        let provider_name = provider.name.clone();
        let protocol = provider.protocol.clone();
        set.spawn(async move {
            let result = tokio::time::timeout(Duration::from_secs(12), client.list_models()).await;
            let (mut models, error) = match result {
                Ok(Ok(models)) => (models, None),
                Ok(Err(error)) => (Vec::new(), Some(error.to_string())),
                Err(_) => (Vec::new(), Some("délai dépassé".into())),
            };
            for model in &mut models {
                enrich(&provider_name, model);
            }
            models.sort_by(|a, b| a.name.cmp(&b.name));
            ProviderModels {
                provider_id,
                provider_name,
                protocol,
                local,
                models,
                error,
            }
        });
    }

    while let Some(joined) = set.join_next().await {
        if let Ok(result) = joined {
            results.push(result);
        }
    }
    results.sort_by(|a, b| {
        b.local
            .cmp(&a.local)
            .then_with(|| a.provider_name.cmp(&b.provider_name))
    });
    Ok(results)
}

#[tauri::command]
pub fn toggle_model_pin(
    state: State<'_, AppState>,
    provider_id: String,
    model: String,
) -> Result<bool, String> {
    state
        .db
        .toggle_model_pin(&provider_id, &model)
        .map_err(failure)
}

#[tauri::command]
pub fn list_model_pins(state: State<'_, AppState>) -> Result<Vec<(String, String)>, String> {
    state.db.list_model_pins().map_err(failure)
}

/// Enrichit les modèles avec des capacités/prix indicatifs du catalogue local.
fn enrich(provider_name: &str, model: &mut ModelInfo) {
    let id = model.name.to_lowercase();
    let name = provider_name.to_lowercase();

    if model.price_in.is_none() {
        let prices: Option<(f64, f64)> = if id.contains("deepseek") {
            Some((0.27, 1.10))
        } else if id.contains("claude") {
            Some((3.0, 15.0))
        } else if id.contains("gemini") && id.contains("flash") {
            Some((0.10, 0.40))
        } else if id.contains("gemini") {
            Some((1.25, 5.0))
        } else if id.contains("gpt-4o-mini") {
            Some((0.15, 0.60))
        } else if id.contains("gpt-4o") {
            Some((2.50, 10.0))
        } else if id.contains("o3") || id.contains("o4") {
            Some((1.10, 4.40))
        } else if id.contains("mistral-large") {
            Some((2.0, 6.0))
        } else if id.contains("grok") {
            Some((3.0, 15.0))
        } else if id.contains("llama-3.3-70b") {
            Some((0.59, 0.79))
        } else {
            None
        };
        if let Some((input, output)) = prices {
            model.price_in = Some(input);
            model.price_out = Some(output);
        }
    }
    if model.context_length.is_none() {
        model.context_length = if name.contains("unsloth") {
            Some(128_000)
        } else if id.contains("gemini") {
            Some(1_000_000)
        } else if id.contains("claude") {
            Some(200_000)
        } else {
            Some(128_000)
        };
    }
    let vision = id.contains("vl")
        || id.contains("vision")
        || id.contains("gpt-4o")
        || id.contains("gemini")
        || id.contains("claude")
        || id.contains("grok");
    let tools = !id.contains("embed") && !id.contains("whisper");
    model.vision = model.vision || vision;
    model.tools = model.tools || tools;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(id: &str, protocol: &str, base_url: &str) -> Provider {
        Provider {
            id: id.into(),
            name: id.into(),
            protocol: protocol.into(),
            base_url: base_url.into(),
            enabled: true,
            is_builtin: false,
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn local_providers_are_unsloth_or_loopback() {
        assert!(is_local(&stored(
            "unsloth-local",
            "unsloth",
            "http://127.0.0.1:8888/v1"
        )));
        assert!(is_local(&stored(
            "lmstudio",
            "openai",
            "http://localhost:1234/v1"
        )));
        assert!(!is_local(&stored(
            "cloud",
            "openai",
            "https://api.example.com/v1"
        )));
    }

    #[test]
    fn setup_flag_is_cleared_once_and_idempotently() {
        let db = glm_memory::Db::open_in_memory().expect("base");
        db.set_setting(RECONFIGURE_KEY, "1").expect("drapeau");
        assert_eq!(
            db.get_setting(RECONFIGURE_KEY).expect("lecture"),
            Some("1".into())
        );
        clear_reconfigure_flag(&db).expect("effacement");
        assert_eq!(db.get_setting(RECONFIGURE_KEY).expect("lecture"), None);
        clear_reconfigure_flag(&db).expect("effacement idempotent");
    }
}
