//! Recherche web et lecture de pages (délègue à `glm-tools`, avec les réglages
//! SQLite et les clés du Secret Service chargés côté application).

pub use glm_tools::web::{FetchedPage, WebSearchResult as SearchResult};
use glm_tools::web::{SearchOptions, WebConfig};

use crate::secrets;
use crate::state::AppState;

pub fn config(state: &AppState) -> WebConfig {
    let setting = |key: &str| {
        state
            .db
            .get_setting(key)
            .ok()
            .flatten()
            .filter(|value| !value.trim().is_empty())
    };
    let deepseek_base = state
        .db
        .list_providers()
        .ok()
        .and_then(|providers| {
            providers
                .into_iter()
                .find(|provider| {
                    provider.id.eq_ignore_ascii_case("deepseek")
                        || (provider.protocol != "ollama"
                            && provider.name.to_lowercase().contains("deepseek"))
                })
                .map(|provider| provider.base_url)
        })
        .filter(|base_url| !base_url.trim().is_empty())
        .unwrap_or_else(|| glm_tools::web::DEFAULT_DEEPSEEK_BASE_URL.to_string());
    let max_fetch_chars = setting("integrations.webFetchMaxChars")
        .and_then(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(glm_tools::web::DEFAULT_MAX_FETCH_CHARS);
    WebConfig {
        deepseek_api_key: secrets::load("deepseek").unwrap_or(None),
        deepseek_base_url: deepseek_base,
        searxng_url: setting("integrations.searxngUrl"),
        tavily_api_key: secrets::load("integration-tavily").unwrap_or(None),
        brave_api_key: secrets::load("integration-brave").unwrap_or(None),
        max_fetch_chars,
        timeout_secs: 20,
    }
}

pub async fn search(
    state: &AppState,
    query: &str,
    count: usize,
    need_content: bool,
    ori_question: Option<&str>,
) -> Result<Vec<SearchResult>, String> {
    let options = SearchOptions {
        query: query.to_string(),
        count,
        need_content,
        ori_question: ori_question.map(str::to_string),
    };
    glm_tools::web::search(&config(state), &options).await
}

pub async fn fetch_page(state: &AppState, url: &str) -> Result<FetchedPage, String> {
    fetch_page_with_limit(state, url, None).await
}

pub async fn fetch_page_with_limit(
    state: &AppState,
    url: &str,
    max_chars: Option<usize>,
) -> Result<FetchedPage, String> {
    glm_tools::web::fetch(&config(state), url, max_chars).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_memory::Db;

    #[test]
    fn builds_config_from_settings_and_provider_base() {
        let db = Db::open_in_memory().expect("base");
        db.set_setting("integrations.searxngUrl", "http://127.0.0.1:9999")
            .expect("réglage");
        db.set_setting("integrations.webFetchMaxChars", "42000")
            .expect("réglage");
        db.save_provider(
            Some("deepseek"),
            "DeepSeek",
            "openai",
            "https://proxy.example/v1",
            true,
        )
        .expect("provider");
        let state = AppState::new(db);
        let config = config(&state);
        assert_eq!(config.searxng_url.as_deref(), Some("http://127.0.0.1:9999"));
        assert_eq!(config.max_fetch_chars, 42_000);
        assert_eq!(config.deepseek_base_url, "https://proxy.example/v1");
    }

    #[tokio::test]
    async fn fetch_page_rejects_private_targets() {
        let state = AppState::new(Db::open_in_memory().expect("base"));
        let error = fetch_page(&state, "http://127.0.0.1:8888/")
            .await
            .expect_err("SSRF bloqué");
        assert!(error.contains("anti-SSRF") || error.contains("privée"));
    }
}
