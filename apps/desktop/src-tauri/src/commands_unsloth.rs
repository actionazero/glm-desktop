//! Commandes Tauri : état du studio Unsloth, ouverture et contrôles doctor.
//!
//! Aucune clé n'est jamais renvoyée : seul un aperçu masqué (`sk-…1234`) et
//! un booléen `hasKey` sortent de cette couche.

use std::process::{Command, Stdio};
use std::time::Duration;

use glm_llm::provider::{ModelInfo, Provider};
use glm_llm::unsloth::{UnslothProvider, DEFAULT_BASE_URL};
use serde::Serialize;
use tauri::State;

use crate::documents::{self, EmbeddingStatus, UNSLOTH_PROVIDER_ID};
use crate::secrets;
use crate::state::AppState;

/// Provider virtuel quand aucune ligne SQLite n'existe encore.
fn provider_or_default(db: &glm_memory::Db) -> Result<(glm_memory::Provider, bool), String> {
    let providers = db.list_providers().map_err(|error| error.to_string())?;
    if let Some(provider) = providers
        .iter()
        .find(|provider| provider.protocol == "unsloth")
    {
        return Ok((provider.clone(), true));
    }
    Ok((
        glm_memory::Provider {
            id: UNSLOTH_PROVIDER_ID.to_string(),
            name: "Unsloth Studio (local)".to_string(),
            protocol: "unsloth".to_string(),
            base_url: DEFAULT_BASE_URL.to_string(),
            enabled: true,
            is_builtin: false,
            created_at: 0,
            updated_at: 0,
        },
        false,
    ))
}

fn binary_path() -> Option<String> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|directory| directory.join("unsloth"))
        .find(|candidate| candidate.is_file())
        .map(|candidate| candidate.to_string_lossy().into_owned())
}

fn binary_version() -> Option<String> {
    let output = Command::new("unsloth").arg("--version").output().ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnslothModelState {
    pub id: String,
    pub loaded: bool,
    pub context_length: Option<u32>,
    pub vision: bool,
    pub tools: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnslothCheck {
    /// `binary`, `studio`, `auth`, `model`, `embeddings`.
    pub id: String,
    /// `ok`, `warn` ou `error`.
    pub state: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnslothStatus {
    pub configured: bool,
    pub provider_id: String,
    pub provider_name: String,
    pub base_url: String,
    pub has_key: bool,
    pub key_hint: Option<String>,
    pub binary_path: Option<String>,
    pub version: Option<String>,
    pub reachable: bool,
    pub authenticated: bool,
    pub models: Vec<UnslothModelState>,
    pub loaded_models: Vec<String>,
    pub error: Option<String>,
    pub embedding: EmbeddingStatus,
    pub embedding_dimension: Option<usize>,
    pub embedding_error: Option<String>,
    pub checks: Vec<UnslothCheck>,
}

fn check(id: &str, state: &str, detail: Option<String>) -> UnslothCheck {
    UnslothCheck {
        id: id.to_string(),
        state: state.to_string(),
        detail,
    }
}

async fn probe_studio(
    base_url: &str,
    api_key: Option<String>,
) -> (bool, bool, Vec<ModelInfo>, Option<String>) {
    let provider = UnslothProvider::new(base_url, api_key);
    match tokio::time::timeout(Duration::from_secs(6), provider.list_models()).await {
        Ok(Ok(models)) => (true, true, models, None),
        Ok(Err(error)) => {
            let message = error.to_string();
            match &error {
                glm_llm::LlmError::Unauthorized(_) => (true, false, Vec::new(), Some(message)),
                glm_llm::LlmError::Unreachable(_) => (false, false, Vec::new(), Some(message)),
                _ => (true, false, Vec::new(), Some(message)),
            }
        }
        Err(_) => (
            false,
            false,
            Vec::new(),
            Some("délai dépassé (studio Unsloth)".into()),
        ),
    }
}

#[tauri::command]
pub async fn unsloth_status(state: State<'_, AppState>) -> Result<UnslothStatus, String> {
    status_for(&state.db).await
}

/// Construit l'état complet : utilisé par la commande Tauri et par le test
/// manuel réel sur une copie de base.
pub async fn status_for(db: &glm_memory::Db) -> Result<UnslothStatus, String> {
    let (provider, configured) = provider_or_default(db)?;
    let key = secrets::load(&provider.id)?;
    let key_hint = key.as_deref().map(secrets::hint);
    let path = binary_path();
    let version = path.as_ref().and_then(|_| binary_version());
    let (reachable, authenticated, models, error) =
        probe_studio(&provider.base_url, key.clone()).await;

    let model_states: Vec<UnslothModelState> = models
        .iter()
        .map(|model| UnslothModelState {
            id: model.name.clone(),
            loaded: model.loaded.unwrap_or(false),
            context_length: model.context_length,
            vision: model.vision,
            tools: model.tools,
        })
        .collect();
    let loaded_models: Vec<String> = model_states
        .iter()
        .filter(|model| model.loaded)
        .map(|model| model.id.clone())
        .collect();

    let embedding = EmbeddingStatus::load(db);
    let (embedding_dimension, embedding_error) = if embedding.ready {
        match tokio::time::timeout(Duration::from_secs(30), documents::probe_embedding(db)).await {
            Ok(Ok(dimension)) => (Some(dimension), None),
            Ok(Err(error)) => (None, Some(error)),
            Err(_) => (None, Some("délai dépassé (embeddings)".into())),
        }
    } else {
        (None, embedding.error.clone())
    };

    let mut checks = Vec::new();
    checks.push(if path.is_some() {
        check(
            "binary",
            "ok",
            Some(version.clone().unwrap_or_else(|| "unsloth".to_string())),
        )
    } else {
        check(
            "binary",
            "warn",
            Some("Unsloth Studio n'est pas installé.".into()),
        )
    });
    checks.push(if reachable {
        check("studio", "ok", Some(provider.base_url.clone()))
    } else {
        check(
            "studio",
            "error",
            error.clone().or_else(|| Some("studio injoignable.".into())),
        )
    });
    checks.push(if authenticated {
        check("auth", "ok", key_hint.clone())
    } else if key.is_none() {
        check(
            "auth",
            "error",
            Some(format!("Clé API absente (compte « {} »).", provider.id)),
        )
    } else {
        check(
            "auth",
            "error",
            error.clone().or_else(|| Some("clé API refusée.".into())),
        )
    });
    checks.push(if !loaded_models.is_empty() {
        check("model", "ok", Some(loaded_models.join(", ")))
    } else {
        check(
            "model",
            "warn",
            Some(glm_llm::unsloth::LOAD_GUIDANCE.to_string()),
        )
    });
    checks.push(if embedding.ready && embedding_dimension.is_some() {
        check(
            "embeddings",
            "ok",
            Some(format!(
                "{} · {} dimensions",
                embedding.model,
                embedding_dimension.unwrap_or_default()
            )),
        )
    } else {
        check(
            "embeddings",
            "error",
            embedding_error
                .clone()
                .or_else(|| Some("embeddings non configurés.".into())),
        )
    });

    Ok(UnslothStatus {
        configured,
        provider_id: provider.id,
        provider_name: provider.name,
        base_url: provider.base_url,
        has_key: key.is_some(),
        key_hint,
        binary_path: path,
        version,
        reachable,
        authenticated,
        models: model_states,
        loaded_models,
        error,
        embedding,
        embedding_dimension,
        embedding_error,
        checks,
    })
}

/// Ouvre l'interface du studio : URL locale si elle répond, sinon lancement
/// détaché de `unsloth studio` puis ouverture de l'URL.
#[tauri::command]
pub async fn unsloth_open_studio(state: State<'_, AppState>) -> Result<String, String> {
    let (provider, _) = provider_or_default(&state.db)?;
    let origin = provider
        .base_url
        .trim_end_matches('/')
        .trim_end_matches("/v1")
        .trim_end_matches('/')
        .to_string();
    let http = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .build()
        .map_err(|error| error.to_string())?;
    let running = http.get(format!("{origin}/v1/models")).send().await.is_ok();

    if !running {
        if binary_path().is_none() {
            return Err(
                "Unsloth Studio n'est pas installé : `uv tool install unsloth` puis \
                 `unsloth studio run --model <modèle>`."
                    .into(),
            );
        }
        Command::new("unsloth")
            .arg("studio")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("Lancement d'Unsloth Studio impossible : {error}"))?;
    }

    Command::new("xdg-open")
        .arg(&origin)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Ouverture du navigateur impossible : {error}"))?;

    Ok(if running {
        format!("Unsloth Studio est déjà lancé : {origin}")
    } else {
        format!("Unsloth Studio démarre, interface : {origin}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_provider_uses_the_stable_identifier_and_default_url() {
        let db = glm_memory::Db::open_in_memory().expect("base");
        let (provider, configured) = provider_or_default(&db).expect("provider");
        // Le provider local Unsloth est intégré au schéma depuis la v19.
        assert!(configured);
        assert_eq!(provider.id, UNSLOTH_PROVIDER_ID);
        assert_eq!(provider.protocol, "unsloth");
        assert_eq!(provider.base_url, DEFAULT_BASE_URL);
    }

    #[tokio::test]
    #[ignore = "test manuel réel : GLM_TEST_UNSLOTH=1 et GLM_TEST_DB=<copie de base>"]
    async fn manual_unsloth_status_against_the_real_studio() {
        if std::env::var("GLM_TEST_UNSLOTH").as_deref() != Ok("1") {
            eprintln!("GLM_TEST_UNSLOTH absent : test ignoré.");
            return;
        }
        let path = std::env::var("GLM_TEST_DB").expect("GLM_TEST_DB");
        let db = glm_memory::Db::open(std::path::Path::new(&path)).expect("base");
        let status = status_for(&db).await.expect("état Unsloth");
        eprintln!(
            "studio={} auth={} modèles={} chargés={:?} embeddings={:?}",
            status.reachable,
            status.authenticated,
            status.models.len(),
            status.loaded_models,
            status.embedding_dimension
        );
        for check in &status.checks {
            eprintln!("{} : {} {:?}", check.id, check.state, check.detail);
        }
        assert!(status.reachable, "studio injoignable : {}", status.base_url);
        assert!(status.authenticated, "clé refusée");
        assert!(!status.loaded_models.is_empty(), "aucun modèle chargé");
        assert_eq!(status.embedding_dimension, Some(384));
        assert!(status.checks.iter().all(|check| check.state == "ok"));
    }

    #[test]
    fn configured_provider_is_preferred() {
        let db = glm_memory::Db::open_in_memory().expect("base");
        db.save_provider(
            Some("unsloth-local"),
            "Unsloth Studio (local)",
            "unsloth",
            "http://127.0.0.1:9999/v1",
            true,
        )
        .expect("provider");
        let (provider, configured) = provider_or_default(&db).expect("provider");
        assert!(configured);
        assert_eq!(provider.base_url, "http://127.0.0.1:9999/v1");
    }
}
