//! Recherche web et lecture de pages (SearXNG local, Tavily/Brave en opt-in).

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;

const USER_AGENT: &str = "GLM-Desktop/0.3 (+local)";
const MAX_PAGE_BYTES: usize = 3 * 1024 * 1024;
const MAX_TEXT_CHARS: usize = 20_000;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FetchedPage {
    pub url: String,
    pub title: String,
    pub text: String,
    pub truncated: bool,
}

#[derive(Debug, Deserialize)]
struct SearxResponse {
    #[serde(default)]
    results: Vec<SearxItem>,
}

#[derive(Debug, Deserialize)]
struct SearxItem {
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    content: String,
}

#[derive(Debug, Deserialize)]
struct TavilyResponse {
    #[serde(default)]
    results: Vec<TavilyItem>,
}

#[derive(Debug, Deserialize)]
struct TavilyItem {
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    content: String,
}

#[derive(Debug, Deserialize)]
struct BraveResponse {
    #[serde(default)]
    web: Option<BraveWeb>,
}

#[derive(Debug, Deserialize)]
struct BraveWeb {
    #[serde(default)]
    results: Vec<BraveItem>,
}

#[derive(Debug, Deserialize)]
struct BraveItem {
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    description: String,
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|error| error.to_string())
}

fn searxng_base() -> String {
    std::env::var("GLM_SEARXNG_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "http://127.0.0.1:8888".to_string())
        .trim_end_matches('/')
        .to_string()
}

/// Recherche web : SearXNG local d'abord, puis Tavily/Brave si configurés.
pub async fn search(
    query: &str,
    searxng_url: Option<&str>,
    tavily_key: Option<&str>,
    brave_key: Option<&str>,
) -> Result<Vec<SearchResult>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("Recherche vide.".into());
    }
    let http = client()?;
    let base = searxng_url
        .filter(|value| !value.trim().is_empty())
        .map(|value| value.trim_end_matches('/').to_string())
        .unwrap_or_else(searxng_base);

    if let Ok(results) = searxng_search(&http, &base, query).await {
        if !results.is_empty() {
            return Ok(results);
        }
    }

    let tavily = tavily_key
        .map(str::to_string)
        .or_else(|| std::env::var("GLM_TAVILY_API_KEY").ok());
    if let Some(key) = tavily.filter(|key| !key.trim().is_empty()) {
        if let Ok(results) = tavily_search(&http, &key, query).await {
            if !results.is_empty() {
                return Ok(results);
            }
        }
    }

    let brave = brave_key
        .map(str::to_string)
        .or_else(|| std::env::var("GLM_BRAVE_API_KEY").ok());
    if let Some(key) = brave.filter(|key| !key.trim().is_empty()) {
        if let Ok(results) = brave_search(&http, &key, query).await {
            if !results.is_empty() {
                return Ok(results);
            }
        }
    }

    Err(format!(
        "Aucune recherche web disponible. Lancez SearXNG sur {base} (format JSON activé) \
         ou définissez GLM_TAVILY_API_KEY / GLM_BRAVE_API_KEY."
    ))
}

async fn searxng_search(
    http: &reqwest::Client,
    base: &str,
    query: &str,
) -> Result<Vec<SearchResult>, String> {
    let response = http
        .get(format!("{base}/search"))
        .query(&[("q", query), ("format", "json")])
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("SearXNG a répondu {}", response.status()));
    }
    let payload: SearxResponse = response.json().await.map_err(|error| error.to_string())?;
    Ok(payload
        .results
        .into_iter()
        .take(8)
        .map(|item| SearchResult {
            title: item.title,
            url: item.url,
            snippet: item.content,
            source: "searxng".into(),
        })
        .collect())
}

async fn tavily_search(
    http: &reqwest::Client,
    key: &str,
    query: &str,
) -> Result<Vec<SearchResult>, String> {
    let response = http
        .post("https://api.tavily.com/search")
        .json(&json!({ "api_key": key, "query": query, "max_results": 8 }))
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("Tavily a répondu {}", response.status()));
    }
    let payload: TavilyResponse = response.json().await.map_err(|error| error.to_string())?;
    Ok(payload
        .results
        .into_iter()
        .take(8)
        .map(|item| SearchResult {
            title: item.title,
            url: item.url,
            snippet: item.content,
            source: "tavily".into(),
        })
        .collect())
}

async fn brave_search(
    http: &reqwest::Client,
    key: &str,
    query: &str,
) -> Result<Vec<SearchResult>, String> {
    let response = http
        .get("https://api.search.brave.com/res/v1/web/search")
        .header("X-Subscription-Token", key)
        .query(&[("q", query), ("count", "8")])
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("Brave a répondu {}", response.status()));
    }
    let payload: BraveResponse = response.json().await.map_err(|error| error.to_string())?;
    Ok(payload
        .web
        .map(|web| web.results)
        .unwrap_or_default()
        .into_iter()
        .take(8)
        .map(|item| SearchResult {
            title: item.title,
            url: item.url,
            snippet: item.description,
            source: "brave".into(),
        })
        .collect())
}

/// Lit une page HTTP(S) et en extrait un texte lisible.
pub async fn fetch_page(url: &str) -> Result<FetchedPage, String> {
    let parsed = reqwest::Url::parse(url.trim()).map_err(|_| "URL invalide.".to_string())?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err("Seules les URL http(s) sont autorisées.".into());
    }

    let http = client()?;
    let response = http
        .get(parsed.clone())
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("La page a répondu {}", response.status()));
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    if !(content_type.contains("text/html") || content_type.contains("text/plain")) {
        return Err(format!(
            "Type de contenu non pris en charge : {content_type}"
        ));
    }

    let bytes = response.bytes().await.map_err(|error| error.to_string())?;
    let slice = if bytes.len() > MAX_PAGE_BYTES {
        &bytes[..MAX_PAGE_BYTES]
    } else {
        &bytes[..]
    };
    let html = String::from_utf8_lossy(slice);

    let document = scraper::Html::parse_document(&html);
    let title = scraper::Selector::parse("title")
        .ok()
        .and_then(|selector| document.select(&selector).next())
        .map(|element| element.text().collect::<String>().trim().to_string())
        .unwrap_or_else(|| parsed.to_string());

    let content_selector =
        scraper::Selector::parse("article, main, body").map_err(|error| error.to_string())?;
    let root = document
        .select(&content_selector)
        .next()
        .map(|element| element.html())
        .unwrap_or_else(|| html.to_string());
    let root_document = scraper::Html::parse_fragment(&root);

    let blocks = scraper::Selector::parse("h1, h2, h3, h4, p, li, pre, blockquote")
        .map_err(|error| error.to_string())?;
    let mut lines: Vec<String> = Vec::new();
    for element in root_document.select(&blocks) {
        let text = normalize_whitespace(&element.text().collect::<Vec<_>>().join(" "));
        if text.len() < 2 || lines.last() == Some(&text) {
            continue;
        }
        let tag = element.value().name();
        let line = match tag {
            "h1" => format!("# {text}"),
            "h2" => format!("## {text}"),
            "h3" | "h4" => format!("### {text}"),
            "li" => format!("- {text}"),
            "pre" => format!("```\n{text}\n```"),
            _ => text,
        };
        lines.push(line);
    }

    let mut text = lines.join("\n\n");
    let truncated = text.chars().count() > MAX_TEXT_CHARS;
    if truncated {
        text = text.chars().take(MAX_TEXT_CHARS).collect();
    }

    Ok(FetchedPage {
        url: parsed.to_string(),
        title,
        text,
        truncated,
    })
}

fn normalize_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_http_urls() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let error = runtime
            .block_on(fetch_page("file:///etc/passwd"))
            .expect_err("url refusée");
        assert!(error.contains("http"));
    }

    #[test]
    fn normalizes_whitespace() {
        assert_eq!(normalize_whitespace("  a \n  b\t c "), "a b c");
    }
}
