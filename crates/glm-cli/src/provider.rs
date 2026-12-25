//! Accès commun aux providers configurés (base locale + trousseau système).

use std::sync::Arc;
use std::time::Duration;

use glm_llm::provider::{self, Protocol, Provider, ProviderConfig};
use glm_memory::{Db, Provider as StoredProvider};

use crate::args::Global;

/// Ouvre la base de l'application (ou celle passée par `--db`).
pub fn open_db(global: &Global) -> Result<Db, String> {
    let path = global
        .db
        .clone()
        .unwrap_or_else(|| glm_core::data_dir().join(glm_memory::DATABASE_FILE));
    Db::open(&path).map_err(|error| format!("Base de données : {error}"))
}

pub fn is_local(provider: &StoredProvider) -> bool {
    provider.protocol == "ollama"
        || provider.base_url.contains("localhost")
        || provider.base_url.contains("127.0.0.1")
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

/// Fenêtre de contexte Ollama : clé du provider, puis réglage global.
pub fn ollama_num_ctx(db: &Db, provider_id: &str) -> Option<u32> {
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
pub fn ollama_keep_alive(db: &Db) -> Option<String> {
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

/// Modèle brouillon et jetons du décodage spéculatif Ollama.
pub fn ollama_speculative_config(db: &Db, provider_id: &str) -> (Option<String>, Option<u32>) {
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

/// Construit le client d'un provider (clé lue dans le trousseau).
pub fn build_provider(db: &Db, stored: &StoredProvider) -> Result<Arc<dyn Provider>, String> {
    let protocol = parse_protocol(&stored.protocol)?;
    let api_key = if protocol == Protocol::Ollama {
        None
    } else {
        glm_core::secrets::load(&stored.id)?
    };
    let (keep_alive, draft_model, draft_num_predict) = if protocol == Protocol::Ollama {
        let (draft_model, draft_num_predict) = ollama_speculative_config(db, &stored.id);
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
    let config = ProviderConfig {
        id: stored.id.clone(),
        name: stored.name.clone(),
        protocol,
        base_url: stored.base_url.clone(),
        api_key,
        num_ctx: ollama_num_ctx(db, &stored.id),
        keep_alive,
        draft_num_predict,
        model_aliases,
    };
    Ok(provider::build(&config))
}

/// Provider actif et modèle choisi.
pub struct Target {
    pub client: Arc<dyn Provider>,
    pub provider_id: String,
    pub provider_name: String,
    pub model: String,
    pub local: bool,
}

/// Opt-in cloud global (`providers.cloudEnabled`, actif par défaut).
pub fn cloud_enabled(db: &Db) -> bool {
    db.get_setting("providers.cloudEnabled")
        .ok()
        .flatten()
        .map(|value| value != "false")
        .unwrap_or(true)
}

/// Providers activés, dans l'ordre local d'abord. Le cloud coupé est filtré.
pub fn enabled_providers(db: &Db) -> Result<Vec<StoredProvider>, String> {
    let cloud = cloud_enabled(db);
    let mut providers = db
        .list_providers()
        .map_err(|error| format!("Providers : {error}"))?
        .into_iter()
        .filter(|provider| provider.enabled && (cloud || is_local(provider)))
        .collect::<Vec<_>>();
    providers.sort_by_key(|provider| !is_local(provider));
    Ok(providers)
}

const LIST_TIMEOUT: Duration = Duration::from_secs(12);

/// Liste les modèles de tous les providers actifs (les erreurs sont conservées).
pub async fn list_all_models(db: &Db) -> Vec<ProviderModels> {
    let providers = match enabled_providers(db) {
        Ok(providers) => providers,
        Err(error) => {
            return vec![ProviderModels {
                provider_id: String::new(),
                provider_name: "Erreur".into(),
                protocol: String::new(),
                local: false,
                models: Vec::new(),
                error: Some(error),
            }]
        }
    };
    let mut results = Vec::new();
    for stored in providers {
        let local = is_local(&stored);
        let client = match build_provider(db, &stored) {
            Ok(client) => client,
            Err(error) => {
                results.push(ProviderModels {
                    provider_id: stored.id,
                    provider_name: stored.name,
                    protocol: stored.protocol,
                    local,
                    models: Vec::new(),
                    error: Some(error),
                });
                continue;
            }
        };
        let list = tokio::time::timeout(LIST_TIMEOUT, client.list_models()).await;
        let (mut models, error) = match list {
            Ok(Ok(models)) => (models, None),
            Ok(Err(error)) => (Vec::new(), Some(error.to_string())),
            Err(_) => (Vec::new(), Some("délai dépassé".into())),
        };
        models.sort_by(|a, b| a.name.cmp(&b.name));
        results.push(ProviderModels {
            provider_id: stored.id,
            provider_name: stored.name,
            protocol: stored.protocol,
            local,
            models,
            error,
        });
    }
    results
}

/// Résultat du listing d'un provider.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderModels {
    pub provider_id: String,
    pub provider_name: String,
    pub protocol: String,
    pub local: bool,
    pub models: Vec<glm_llm::provider::ModelInfo>,
    pub error: Option<String>,
}

/// Choisit un provider et un modèle : `--provider` explicite, préfixe
/// `provider/modèle`, sinon recherche du modèle parmi les providers actifs.
pub async fn resolve_target(
    db: &Db,
    model: Option<&str>,
    provider_id: Option<&str>,
) -> Result<Target, String> {
    let providers = enabled_providers(db)?;
    if providers.is_empty() {
        return Err(
            "Aucun provider actif. Ouvrez GLM Desktop → Réglages → Modèles & Providers.".into(),
        );
    }
    let requested = model.unwrap_or("").trim();

    if let Some(provider_id) = provider_id {
        let stored = providers
            .iter()
            .find(|provider| provider.id == provider_id)
            .ok_or_else(|| {
                format!(
                    "Provider inconnu ou désactivé : {provider_id}. Providers actifs : {}.",
                    providers
                        .iter()
                        .map(|provider| provider.id.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })?;
        let model = if requested.is_empty() {
            let client = build_provider(db, stored)?;
            let models = tokio::time::timeout(LIST_TIMEOUT, client.list_models())
                .await
                .map_err(|_| "Délai dépassé lors du listing des modèles.".to_string())?
                .map_err(|error| error.to_string())?;
            models
                .into_iter()
                .next()
                .map(|model| model.name)
                .ok_or_else(|| format!("Aucun modèle disponible chez {}.", stored.name))?
        } else {
            requested.to_string()
        };
        return Ok(Target {
            client: build_provider(db, stored)?,
            provider_id: stored.id.clone(),
            provider_name: stored.name.clone(),
            model,
            local: is_local(stored),
        });
    }

    // Préfixe `<provider>/<modèle>`.
    if let Some((prefix, rest)) = requested.split_once('/') {
        if let Some(stored) = providers.iter().find(|provider| provider.id == prefix) {
            if !rest.trim().is_empty() {
                return Ok(Target {
                    client: build_provider(db, stored)?,
                    provider_id: stored.id.clone(),
                    provider_name: stored.name.clone(),
                    model: rest.trim().to_string(),
                    local: is_local(stored),
                });
            }
        }
    }

    let mut candidates = Vec::new();
    for stored in &providers {
        let client = match build_provider(db, stored) {
            Ok(client) => client,
            Err(error) => {
                eprintln!("Provider {} ignoré : {error}", stored.name);
                continue;
            }
        };
        match tokio::time::timeout(LIST_TIMEOUT, client.list_models()).await {
            Ok(Ok(models)) => {
                for entry in models {
                    if requested.is_empty() || entry.name == requested {
                        candidates.push((stored.clone(), entry.name, is_local(stored)));
                    }
                }
            }
            Ok(Err(error)) => eprintln!("Provider {} : {error}", stored.name),
            Err(_) => eprintln!("Provider {} : délai dépassé", stored.name),
        }
    }

    let (stored, model, local) = candidates
        .into_iter()
        .next()
        .ok_or_else(|| {
            if requested.is_empty() {
                "Aucun modèle disponible. Installez un modèle (ollama pull …) ou configurez un provider."
                    .to_string()
            } else {
                format!(
                    "Modèle introuvable : {requested}. Utilisez `glm models` pour lister les modèles."
                )
            }
        })?;
    Ok(Target {
        client: build_provider(db, &stored)?,
        provider_id: stored.id.clone(),
        provider_name: stored.name.clone(),
        model,
        local,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_ollama_context_settings() {
        let db = Db::open_in_memory().expect("base");
        assert_eq!(ollama_num_ctx(&db, "ollama-local"), None);
        db.set_setting("ollama.numCtx", "65536").expect("réglage");
        assert_eq!(ollama_num_ctx(&db, "ollama-local"), Some(65_536));
        db.set_setting("ollama.numCtx.ollama-local", "131072")
            .expect("réglage");
        assert_eq!(ollama_num_ctx(&db, "ollama-local"), Some(131_072));
    }

    #[test]
    fn disabling_the_cloud_filters_remote_providers() {
        let db = Db::open_in_memory().expect("base");
        db.save_provider(None, "Cloud", "openai", "https://api.example.com/v1", true)
            .expect("provider");
        assert!(enabled_providers(&db)
            .expect("actifs")
            .iter()
            .any(|provider| !is_local(provider)));
        db.set_setting("providers.cloudEnabled", "false")
            .expect("réglage");
        assert!(enabled_providers(&db).expect("actifs").iter().all(is_local));
    }

    #[test]
    fn local_providers_are_detected() {
        let mut stored = StoredProvider {
            id: "p".into(),
            name: "P".into(),
            protocol: "ollama".into(),
            base_url: "http://127.0.0.1:11434".into(),
            enabled: true,
            is_builtin: false,
            created_at: 0,
            updated_at: 0,
        };
        assert!(is_local(&stored));
        stored.protocol = "openai".into();
        stored.base_url = "https://api.example.com/v1".into();
        assert!(!is_local(&stored));
        stored.base_url = "http://localhost:1234/v1".into();
        assert!(is_local(&stored));
    }
}
