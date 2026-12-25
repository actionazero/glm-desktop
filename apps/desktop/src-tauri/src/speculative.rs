//! Préparation des alias Ollama de décodage spéculatif (`lfm3:1.7b` comme
//! brouillon séparé) et configuration du cache KV/prompt.

use std::collections::HashMap;
use std::sync::Arc;

use glm_llm::ollama::{ensure_speculative_alias, OllamaClient, DEFAULT_BASE_URL};
use glm_memory::Db;

/// Réglage JSON `{ "modèle_base": "glm-spec-..." }` relu par
/// `commands_providers::provider_config` et le CLI.
pub const SETTING_ALIASES: &str = "ollama.speculativeAliases";

fn should_skip_model(name: &str, draft: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let draft_lower = draft.to_ascii_lowercase();
    let base_name = lower.split(':').next().unwrap_or(&lower);
    let draft_name = draft_lower.split(':').next().unwrap_or(&draft_lower);
    name == draft
        || base_name == draft_name
        || lower.starts_with("glm-spec-")
        || lower.contains("embed")
        || lower.contains("mmproj")
        || lower.contains("whisper")
}

fn speculative_base_url(db: &Db) -> String {
    db.get_setting("ollama.speculativeBaseUrl")
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            db.get_provider("ollama-local")
                .ok()
                .flatten()
                .map(|provider| provider.base_url)
                .filter(|value| !value.trim().is_empty())
        })
        .or_else(|| std::env::var("OLLAMA_HOST").ok())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
}

/// Crée les alias `glm-spec-*` pour les modèles Ollama installés (hors
/// embeddings/brouillon) et enregistre la table dans `ollama.speculativeAliases`.
pub async fn prepare_aliases(db: Arc<Db>) -> Result<usize, String> {
    let (draft, tokens) = crate::commands_providers::ollama_speculative_config(&db, "ollama-local");
    let (Some(draft), Some(tokens)) = (draft, tokens) else {
        return Ok(0);
    };
    let base_url = speculative_base_url(&db);
    let client = OllamaClient::new(Some(base_url.clone()));
    let models = client
        .list_models()
        .await
        .map_err(|error| error.to_string())?;
    let mut aliases: HashMap<String, String> = HashMap::new();
    for model in models {
        let lower_family = model.family.to_ascii_lowercase();
        if should_skip_model(&model.name, &draft)
            || lower_family.contains("bert")
            || model.parameter_size.is_empty()
        {
            continue;
        }
        match ensure_speculative_alias(&base_url, &model.name, &draft, tokens).await {
            Ok(alias) => {
                aliases.insert(model.name, alias);
            }
            Err(error) => {
                eprintln!(
                    "SPECULATIVE_DECODING alias ignoré model={} draft={} raison={error}",
                    model.name, draft
                );
            }
        }
    }
    let serialized = serde_json::to_string(&aliases).map_err(|error| error.to_string())?;
    db.set_setting(SETTING_ALIASES, &serialized)
        .map_err(|error| error.to_string())?;
    Ok(aliases.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_draft_embedding_and_generated_models() {
        assert!(should_skip_model("lfm3:1.7b", "lfm3:1.7b"));
        assert!(should_skip_model("lfm3:latest", "lfm3:1.7b"));
        assert!(should_skip_model("nomic-embed-text:latest", "lfm3:1.7b"));
        assert!(should_skip_model(
            "glm-spec-gemma4-e2b-lfm3-1-7b-d4",
            "lfm3:1.7b"
        ));
        assert!(should_skip_model("mmproj-bf16:latest", "lfm3:1.7b"));
        assert!(!should_skip_model("gemma4:e2b", "lfm3:1.7b"));
        assert!(!should_skip_model("gemma4:9b", "lfm3:1.7b"));
    }

    #[tokio::test]
    #[ignore = "nécessite Ollama avec gemma4:e2b et lfm3:1.7b installés"]
    async fn live_creates_speculative_alias_and_cleans_up() {
        // Utilise 5 jetons pour créer un alias distinct de celui préparé par
        // l'application (d4) et ne pas l'écraser pendant le test.
        let alias = ensure_speculative_alias(DEFAULT_BASE_URL, "gemma4:e2b", "lfm3:1.7b", 5)
            .await
            .expect("alias spéculatif");
        assert!(alias.starts_with("glm-spec-"));
        let client = OllamaClient::new(Some(DEFAULT_BASE_URL.to_string()));
        let modelfile = client.modelfile(&alias).await.expect("modelfile alias");
        assert!(modelfile.contains("DRAFT "), "{modelfile}");
        assert!(
            modelfile.contains("PARAMETER draft_num_predict 5"),
            "{modelfile}"
        );
        let status = std::process::Command::new("ollama")
            .args(["rm", alias.as_str()])
            .env("OLLAMA_HOST", DEFAULT_BASE_URL)
            .status()
            .expect("ollama rm");
        assert!(status.success(), "nettoyage de l'alias échoué");
    }
}
