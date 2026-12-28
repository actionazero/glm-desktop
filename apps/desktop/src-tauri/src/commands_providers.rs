//! Commandes Tauri : providers cloud/locaux, modèles et santé.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCatalogEntry {
    /// Identifiant stable suggéré à la création (réutilisé seulement s'il est
    /// libre ; jamais pour écraser un provider existant). `None` pour les
    /// providers personnalisés, qui reçoivent un UUID unique.
    pub id: Option<String>,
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
        "ollama" => Ok(Protocol::Ollama),
        "openai" => Ok(Protocol::OpenAiCompat),
        "anthropic" => Ok(Protocol::Anthropic),
        "google" => Ok(Protocol::Google),
        other => Err(format!("Protocole inconnu : {other}")),
    }
}

pub(crate) fn is_local(provider: &Provider) -> bool {
    provider.protocol == "ollama"
        || provider.base_url.contains("localhost")
        || provider.base_url.contains("127.0.0.1")
}

/// Fenêtre de contexte configurée pour un fournisseur Ollama.
///
/// La clé spécifique au fournisseur est prioritaire, puis le réglage global,
/// puis la valeur par défaut (32 768 tokens).
pub(crate) fn ollama_num_ctx(db: &glm_memory::Db, provider_id: &str) -> Option<u32> {
    let read = |key: &str| {
        db.get_setting(key)
            .ok()
            .flatten()
            .and_then(|value| value.trim().parse::<u32>().ok())
            .filter(|value| *value >= 512)
            .map(|value| value.min(glm_llm::ollama::MAX_NUM_CTX))
    };
    read(&format!("ollama.numCtx.{provider_id}")).or_else(|| read("ollama.numCtx"))
}

/// Maintien du modèle et du cache KV/prompt Ollama entre les tours.
pub(crate) fn ollama_keep_alive(db: &glm_memory::Db) -> Option<String> {
    let value = db
        .get_setting("ollama.keepAlive")
        .ok()
        .flatten()
        .unwrap_or_else(|| "30m".to_string());
    let trimmed = value.trim();
    if trimmed.is_empty()
        || matches!(
            trimmed.to_ascii_lowercase().as_str(),
            "false" | "off" | "none" | "0"
        )
    {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Configuration du décodage spéculatif Ollama pour un provider : modèle
/// brouillon (défaut `lfm3:1.7b`) et nombre de jetons brouillon (`draft_num_predict`).
pub(crate) fn ollama_speculative_config(
    db: &glm_memory::Db,
    provider_id: &str,
) -> (Option<String>, Option<u32>) {
    let disabled = std::env::var("GLM_DISABLE_SPECULATIVE_DECODING")
        .ok()
        .is_some_and(|value| matches!(value.trim(), "1" | "true" | "yes"));
    if disabled {
        return (None, None);
    }
    let enabled = db
        .get_setting("ollama.speculativeEnabled")
        .ok()
        .flatten()
        .map(|value| {
            !matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "false" | "0" | "off"
            )
        })
        .unwrap_or(true);
    if !enabled {
        return (None, None);
    }
    let read = |key: &str| db.get_setting(key).ok().flatten();
    let draft = read(&format!("ollama.speculativeDraftModel.{provider_id}"))
        .or_else(|| read("ollama.speculativeDraftModel"))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "lfm3:1.7b".to_string());
    if matches!(
        draft.to_ascii_lowercase().as_str(),
        "false" | "off" | "none" | "0"
    ) {
        return (None, None);
    }
    let tokens = read(&format!("ollama.speculativeDraftTokens.{provider_id}"))
        .or_else(|| read("ollama.speculativeDraftTokens"))
        .and_then(|value| value.trim().parse::<u32>().ok())
        .unwrap_or(4)
        .min(16);
    if tokens == 0 {
        return (None, None);
    }
    (Some(draft), Some(tokens))
}

pub(crate) fn provider_config(
    db: &glm_memory::Db,
    provider: &Provider,
    num_ctx: Option<u32>,
) -> Result<ProviderConfig, String> {
    let protocol = parse_protocol(&provider.protocol)?;
    let api_key = if protocol == Protocol::Ollama {
        None
    } else {
        secrets::load(&provider.id)?
    };
    let (keep_alive, draft_model, draft_num_predict) = if protocol == Protocol::Ollama {
        let (draft_model, draft_num_predict) = ollama_speculative_config(db, &provider.id);
        (ollama_keep_alive(db), draft_model, draft_num_predict)
    } else {
        (None, None, None)
    };
    let model_aliases = if draft_model.is_some() {
        db.get_setting("ollama.speculativeAliases")
            .ok()
            .flatten()
            .and_then(|raw| {
                serde_json::from_str::<std::collections::HashMap<String, String>>(&raw).ok()
            })
            .map(|aliases| aliases.into_iter().collect::<Vec<_>>())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    Ok(ProviderConfig {
        id: provider.id.clone(),
        name: provider.name.clone(),
        protocol,
        base_url: provider.base_url.clone(),
        api_key,
        num_ctx,
        keep_alive,
        draft_num_predict,
        model_aliases,
    })
}

/// Empreinte de tout ce qui influence la construction d'un provider. Les
/// réglages Ollama sont inclus pour que leur modification soit prise en compte
/// sans redémarrage ; la clé API est invalidée explicitement à l'enregistrement.
fn provider_fingerprint(db: &glm_memory::Db, provider: &Provider) -> u64 {
    let mut hasher = DefaultHasher::new();
    provider.id.hash(&mut hasher);
    provider.name.hash(&mut hasher);
    provider.protocol.hash(&mut hasher);
    provider.base_url.hash(&mut hasher);
    provider.enabled.hash(&mut hasher);
    provider.updated_at.hash(&mut hasher);
    // Les providers cloud ne dépendent que de l'opt-in cloud ; les réglages
    // Ollama ne sont lus que pour un provider Ollama (une seule lecture SQLite
    // au lieu d'une douzaine sur le chemin chaud des tâches cloud).
    let mut keys = vec!["providers.cloudEnabled".to_string()];
    if provider.protocol == "ollama" {
        keys.extend([
            "ollama.numCtx".to_string(),
            format!("ollama.numCtx.{}", provider.id),
            "ollama.keepAlive".to_string(),
            "ollama.speculativeEnabled".to_string(),
            "ollama.speculativeDraftModel".to_string(),
            format!("ollama.speculativeDraftModel.{}", provider.id),
            "ollama.speculativeDraftTokens".to_string(),
            format!("ollama.speculativeDraftTokens.{}", provider.id),
            "ollama.speculativeAliases".to_string(),
        ]);
    }
    for key in keys {
        key.hash(&mut hasher);
        db.get_setting(&key)
            .ok()
            .flatten()
            .unwrap_or_default()
            .hash(&mut hasher);
    }
    if provider.protocol == "ollama" {
        std::env::var("GLM_DISABLE_SPECULATIVE_DECODING")
            .unwrap_or_default()
            .hash(&mut hasher);
    }
    hasher.finish()
}

/// Construit le provider depuis le cache mémoire de l'application. Un cache
/// manquant (premier tour, clé modifiée, réglage changé) lit le Secret Service
/// une seule fois puis réutilise le client pour tous les tours suivants.
/// `last_keyring_ms` mesure le coût de résolution (quasi nul en cas de cache).
pub(crate) fn resolve_provider_cached(
    state: &AppState,
    provider_id: &str,
) -> Result<Arc<dyn glm_llm::provider::Provider>, String> {
    let started = Instant::now();
    let result = resolve_provider_cached_inner(state, provider_id);
    state
        .last_keyring_ms
        .store(started.elapsed().as_millis() as u64, Ordering::Relaxed);
    result
}

fn resolve_provider_cached_inner(
    state: &AppState,
    provider_id: &str,
) -> Result<Arc<dyn glm_llm::provider::Provider>, String> {
    let stored = state.db.require_provider(provider_id).map_err(failure)?;
    if !stored.enabled {
        state.invalidate_provider_cache(provider_id);
        return Err("Ce provider est désactivé dans les réglages.".into());
    }
    let cloud_enabled = state
        .db
        .get_setting("providers.cloudEnabled")
        .ok()
        .flatten()
        .map(|value| value != "false")
        .unwrap_or(true);
    let local = is_local(&stored);
    if !cloud_enabled && !local {
        return Err("Le cloud est désactivé (Réglages → Confidentialité).".into());
    }
    let fingerprint = provider_fingerprint(&state.db, &stored);
    if let Ok(cache) = state.provider_cache.lock() {
        if let Some(entry) = cache.get(provider_id) {
            if entry.fingerprint == fingerprint {
                crate::state::CacheCounters::inc(&state.cache_counters.provider_hits);
                return Ok(entry.provider.clone());
            }
        }
    }
    crate::state::CacheCounters::inc(&state.cache_counters.provider_misses);
    let config = provider_config(&state.db, &stored, ollama_num_ctx(&state.db, &stored.id))?;
    let built = provider::build(&config);
    if let Ok(mut cache) = state.provider_cache.lock() {
        cache.insert(
            provider_id.to_string(),
            crate::state::CachedProvider {
                fingerprint,
                provider: built.clone(),
            },
        );
    }
    Ok(built)
}

const MODEL_CACHE_TTL: Duration = Duration::from_secs(300);

fn cached_provider_models(
    state: &AppState,
    provider_id: &str,
    fingerprint: u64,
) -> Option<Vec<ModelInfo>> {
    let cache = state.model_cache.lock().ok()?;
    let (cached_fingerprint, inserted, models) = cache.get(provider_id)?;
    if *cached_fingerprint == fingerprint && inserted.elapsed() <= MODEL_CACHE_TTL {
        return Some(models.clone());
    }
    None
}

fn store_provider_models(
    state: &AppState,
    provider_id: &str,
    fingerprint: u64,
    models: &[ModelInfo],
) {
    if let Ok(mut cache) = state.model_cache.lock() {
        if cache.len() >= 128 && !cache.contains_key(provider_id) {
            cache.clear();
        }
        cache.insert(
            provider_id.to_string(),
            (fingerprint, Instant::now(), models.to_vec()),
        );
    }
}

fn view(provider: Provider) -> ProviderView {
    let key = if provider.protocol == "ollama" {
        None
    } else {
        secrets::load(&provider.id).unwrap_or(None)
    };
    ProviderView {
        has_key: key.is_some(),
        key_hint: key.as_deref().map(secrets::hint),
        local: is_local(&provider),
        provider,
    }
}

#[tauri::command(async)]
pub fn list_provider_catalog() -> Vec<ProviderCatalogEntry> {
    let entries: [(&str, &str, &str, &str, &str, bool); 13] = [
        (
            "openai",
            "OpenAI",
            "openai",
            "https://api.openai.com/v1",
            "sk-…",
            false,
        ),
        (
            "anthropic-claude",
            "Anthropic (Claude)",
            "anthropic",
            "https://api.anthropic.com",
            "sk-ant-…",
            false,
        ),
        (
            "google-gemini",
            "Google Gemini",
            "google",
            "https://generativelanguage.googleapis.com",
            "AIza…",
            false,
        ),
        (
            "mistral",
            "Mistral",
            "openai",
            "https://api.mistral.ai/v1",
            "…",
            false,
        ),
        (
            "xai-grok",
            "xAI (Grok)",
            "openai",
            "https://api.x.ai/v1",
            "xai-…",
            false,
        ),
        (
            "groq",
            "Groq",
            "openai",
            "https://api.groq.com/openai/v1",
            "gsk_…",
            false,
        ),
        (
            "deepseek",
            "DeepSeek",
            "openai",
            "https://api.deepseek.com/v1",
            "sk-…",
            false,
        ),
        (
            "openrouter",
            "OpenRouter",
            "openai",
            "https://openrouter.ai/api/v1",
            "sk-or-v1-…",
            false,
        ),
        (
            "together-ai",
            "Together AI",
            "openai",
            "https://api.together.xyz/v1",
            "…",
            false,
        ),
        (
            "lm-studio-local",
            "LM Studio (local)",
            "openai",
            "http://localhost:1234/v1",
            "",
            true,
        ),
        (
            "vllm-llama-cpp-local",
            "vLLM / llama.cpp (local)",
            "openai",
            "http://localhost:8000/v1",
            "",
            true,
        ),
        (
            "ollama-compat-openai",
            "Ollama (compat OpenAI)",
            "openai",
            "http://localhost:11434/v1",
            "",
            true,
        ),
        ("", "Personnalisé", "openai", "", "", true),
    ];
    entries
        .into_iter()
        .map(
            |(id, name, protocol, base_url, key_hint, local)| ProviderCatalogEntry {
                id: (!id.is_empty()).then(|| id.to_string()),
                name: name.to_string(),
                protocol: protocol.to_string(),
                base_url: base_url.to_string(),
                key_hint: key_hint.to_string(),
                local,
            },
        )
        .collect()
}

#[tauri::command(async)]
pub fn list_providers(state: State<'_, AppState>) -> Result<Vec<ProviderView>, String> {
    let providers = state.db.list_providers().map_err(failure)?;
    Ok(providers.into_iter().map(view).collect())
}

/// Création pure d'un provider : ne modifie jamais un provider existant.
/// L'identifiant suggéré (catalogue) n'est conservé que s'il est libre ;
/// sinon un identifiant unique est généré par la base.
#[tauri::command(async)]
pub fn create_provider(
    state: State<'_, AppState>,
    input: ProviderInput,
) -> Result<ProviderView, String> {
    parse_protocol(&input.protocol)?;
    let enabled = input.enabled.unwrap_or(true);
    let provider = state
        .db
        .create_provider(
            input.id.as_deref(),
            &input.name,
            &input.protocol,
            &input.base_url,
            enabled,
        )
        .map_err(failure)?;
    persist_provider_key(&provider, &input)?;
    state.invalidate_provider_cache(&provider.id);
    Ok(view(provider))
}

/// Modification ciblée d'un provider existant (édition, activation, clé).
#[tauri::command(async)]
pub fn save_provider(
    state: State<'_, AppState>,
    input: ProviderInput,
) -> Result<ProviderView, String> {
    parse_protocol(&input.protocol)?;
    let id = input
        .id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Identifiant de provider manquant pour la modification.".to_string())?;
    let enabled = input.enabled.unwrap_or(true);
    let provider = state
        .db
        .update_provider(id, &input.name, &input.protocol, &input.base_url, enabled)
        .map_err(failure)?;
    persist_provider_key(&provider, &input)?;
    state.invalidate_provider_cache(&provider.id);
    Ok(view(provider))
}

fn persist_provider_key(provider: &Provider, input: &ProviderInput) -> Result<(), String> {
    if let Some(key) = input
        .api_key
        .as_deref()
        .filter(|key| !key.trim().is_empty())
    {
        secrets::store(
            &provider.id,
            &format!("GLM Desktop — {}", provider.name),
            key.trim(),
        )?;
    }
    if input.clear_key.unwrap_or(false) {
        secrets::delete(&provider.id)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn delete_provider(
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<(), String> {
    state.db.delete_provider(&provider_id).map_err(failure)?;
    state.invalidate_provider_cache(&provider_id);
    secrets::delete(&provider_id)?;
    Ok(())
}

/// Préchauffe la connexion du provider (résolution en cache + requête légère
/// `/models`) pour négocier TLS/HTTP/2 et remplir le pool keep-alive avant le
/// premier message. Anti-rebond de 30 s par provider.
pub(crate) async fn prewarm_provider_with_state(state: &AppState, provider_id: &str) -> bool {
    const MIN_INTERVAL: Duration = Duration::from_secs(30);
    {
        let Ok(mut times) = state.prewarm_times.lock() else {
            return false;
        };
        if let Some(previous) = times.get(provider_id) {
            if previous.elapsed() < MIN_INTERVAL {
                return false;
            }
        }
        times.insert(provider_id.to_string(), Instant::now());
        if times.len() > 32 {
            times.retain(|_, at| at.elapsed() < MIN_INTERVAL);
        }
    }
    let Ok(provider) = resolve_provider_cached(state, provider_id) else {
        return false;
    };
    tokio::time::timeout(Duration::from_secs(6), provider.test_connection())
        .await
        .map(|result| result.is_ok())
        .unwrap_or(false)
}

#[tauri::command]
pub async fn prewarm_provider(
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<bool, String> {
    // Mémorise les providers récents pour les préchauffer au prochain démarrage.
    let mut recent: Vec<String> = state
        .db
        .get_setting("providers.recentPrewarm")
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    recent.retain(|entry| entry != &provider_id);
    recent.insert(0, provider_id.clone());
    recent.truncate(3);
    if let Ok(raw) = serde_json::to_string(&recent) {
        let _ = state.db.set_setting("providers.recentPrewarm", &raw);
    }
    Ok(prewarm_provider_with_state(&state, &provider_id).await)
}

#[tauri::command]
pub async fn test_provider(
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<TestResult, String> {
    let provider = state.db.require_provider(&provider_id).map_err(failure)?;
    let config = provider_config(
        &state.db,
        &provider,
        ollama_num_ctx(&state.db, &provider.id),
    )?;
    let client = provider::build(&config);
    match tokio::time::timeout(Duration::from_secs(15), client.test_connection()).await {
        Ok(Ok(health)) => Ok(TestResult {
            ok: true,
            latency_ms: health.latency_ms,
            models: health.models,
            error: None,
        }),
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
    let fingerprint = provider_fingerprint(&state.db, &provider);
    if let Some(models) = cached_provider_models(&state, &provider_id, fingerprint) {
        return Ok(models);
    }
    let config = provider_config(
        &state.db,
        &provider,
        ollama_num_ctx(&state.db, &provider.id),
    )?;
    let client = provider::build(&config);
    let mut models = tokio::time::timeout(Duration::from_secs(15), client.list_models())
        .await
        .map_err(|_| "Délai dépassé lors du listing des modèles.".to_string())?
        .map_err(failure)?;
    for model in &mut models {
        enrich(&provider.name, model);
    }
    models.sort_by(|a, b| a.name.cmp(&b.name));
    store_provider_models(&state, &provider_id, fingerprint, &models);
    Ok(models)
}

#[tauri::command]
pub async fn list_all_models(state: State<'_, AppState>) -> Result<Vec<ProviderModels>, String> {
    let providers = state.db.list_providers().map_err(failure)?;
    let mut set = tokio::task::JoinSet::new();
    let mut results = Vec::new();

    for provider in providers.into_iter().filter(|provider| provider.enabled) {
        let local = is_local(&provider);
        let fingerprint = provider_fingerprint(&state.db, &provider);
        if let Some(models) = cached_provider_models(&state, &provider.id, fingerprint) {
            results.push(ProviderModels {
                provider_id: provider.id,
                provider_name: provider.name,
                protocol: provider.protocol,
                local,
                models,
                error: None,
            });
            continue;
        }
        let config = match provider_config(
            &state.db,
            &provider,
            ollama_num_ctx(&state.db, &provider.id),
        ) {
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
            (
                ProviderModels {
                    provider_id,
                    provider_name,
                    protocol,
                    local,
                    models,
                    error,
                },
                fingerprint,
            )
        });
    }

    while let Some(joined) = set.join_next().await {
        if let Ok((result, fingerprint)) = joined {
            if result.error.is_none() {
                store_provider_models(&state, &result.provider_id, fingerprint, &result.models);
            }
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

#[tauri::command(async)]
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

#[tauri::command(async)]
pub fn list_model_pins(state: State<'_, AppState>) -> Result<Vec<(String, String)>, String> {
    state.db.list_model_pins().map_err(failure)
}

/// Prix indicatifs du catalogue local (dollars par million de tokens).
pub(crate) fn estimate_prices(model: &str) -> Option<(f64, f64)> {
    let id = model.to_lowercase();
    if id.contains("deepseek") {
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
    }
}

/// Estime le coût d'un usage avec les prix indicatifs du modèle.
pub(crate) fn estimate_cost(model: &str, prompt_tokens: u32, eval_tokens: u32) -> f64 {
    match estimate_prices(model) {
        Some((input, output)) => {
            (prompt_tokens as f64 * input + eval_tokens as f64 * output) / 1_000_000.0
        }
        None => 0.0,
    }
}

/// Prix effectifs pour un message : ceux transmis par l'UI s'ils sont valides,
/// sinon repli backend sur le catalogue indicatif du modèle (deepseek, etc.)
/// pour que le coût et le budget quotidien ne restent jamais à zéro quand
/// l'interface n'a pas fourni de prix.
pub(crate) fn effective_prices(
    model: &str,
    price_in: Option<f64>,
    price_out: Option<f64>,
) -> Option<(f64, f64)> {
    match (price_in, price_out) {
        (Some(input), Some(output))
            if input.is_finite() && output.is_finite() && input >= 0.0 && output >= 0.0 =>
        {
            Some((input, output))
        }
        _ => estimate_prices(model),
    }
}

/// Enrichit les modèles avec des capacités/prix indicatifs du catalogue local.
fn enrich(provider_name: &str, model: &mut ModelInfo) {
    let id = model.name.to_lowercase();
    let name = provider_name.to_lowercase();

    if model.price_in.is_none() {
        if let Some((input, output)) = estimate_prices(&model.name) {
            model.price_in = Some(input);
            model.price_out = Some(output);
        }
    }
    if model.context_length.is_none() {
        model.context_length = if name.contains("ollama") {
            Some(8192)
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

    #[test]
    fn catalog_uses_stable_ids_and_no_fixed_id_for_custom() {
        let entries = list_provider_catalog();
        let custom = entries
            .iter()
            .find(|entry| entry.name == "Personnalisé")
            .expect("entrée personnalisée");
        assert_eq!(
            custom.id, None,
            "un provider personnalisé doit recevoir un UUID"
        );
        let mut ids = std::collections::HashSet::new();
        for entry in &entries {
            if let Some(id) = &entry.id {
                assert!(
                    ids.insert(id.clone()),
                    "identifiant de catalogue dupliqué : {id}"
                );
                assert!(!id.is_empty());
            }
        }
        assert_eq!(ids.len(), entries.len() - 1);
        let deepseek = entries
            .iter()
            .find(|entry| entry.name == "DeepSeek")
            .expect("DeepSeek");
        assert_eq!(deepseek.id.as_deref(), Some("deepseek"));
    }

    #[test]
    fn model_cache_reuses_models_for_same_fingerprint_and_invalidates() {
        let state = AppState::new(glm_memory::Db::open_in_memory().expect("base"));
        let models = vec![ModelInfo::simple("deepseek-flash")];
        store_provider_models(&state, "deepseek", 42, &models);
        assert_eq!(
            cached_provider_models(&state, "deepseek", 42).expect("cache"),
            models
        );
        assert!(cached_provider_models(&state, "deepseek", 43).is_none());
        state.invalidate_provider_cache("deepseek");
        assert!(cached_provider_models(&state, "deepseek", 42).is_none());
    }

    #[test]
    fn provider_cache_reuses_client_until_configuration_changes() {
        let state = AppState::new(glm_memory::Db::open_in_memory().expect("base"));
        let first = resolve_provider_cached(&state, "ollama-local").expect("premier");
        let second = resolve_provider_cached(&state, "ollama-local").expect("second");
        assert!(Arc::ptr_eq(&first, &second), "cache provider attendu");
        state
            .db
            .set_setting("ollama.numCtx", "65536")
            .expect("réglage");
        let third = resolve_provider_cached(&state, "ollama-local").expect("après réglage");
        assert!(
            !Arc::ptr_eq(&second, &third),
            "un réglage Ollama doit invalider l'empreinte"
        );
        state.invalidate_provider_cache("ollama-local");
        let fourth = resolve_provider_cached(&state, "ollama-local").expect("après invalidation");
        assert!(!Arc::ptr_eq(&third, &fourth));
    }

    #[test]
    fn ollama_num_ctx_prefers_provider_then_global() {
        let db = glm_memory::Db::open_in_memory().expect("base");
        assert_eq!(ollama_num_ctx(&db, "ollama-local"), None);

        db.set_setting("ollama.numCtx", "65536").expect("global");
        assert_eq!(ollama_num_ctx(&db, "ollama-local"), Some(65_536));

        db.set_setting("ollama.numCtx.ollama-local", "131072")
            .expect("spécifique");
        assert_eq!(ollama_num_ctx(&db, "ollama-local"), Some(131_072));

        db.set_setting("ollama.numCtx.ollama-local", "10")
            .expect("invalide");
        assert_eq!(ollama_num_ctx(&db, "ollama-local"), Some(65_536));

        db.set_setting("ollama.numCtx.ollama-local", "999999999")
            .expect("trop grand");
        assert_eq!(
            ollama_num_ctx(&db, "ollama-local"),
            Some(glm_llm::ollama::MAX_NUM_CTX)
        );
    }
}
