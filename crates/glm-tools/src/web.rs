//! Recherche web et lecture de pages : API DeepSeek Search/Fetch, replis
//! SearXNG / Tavily / Brave, extraction HTML → Markdown et protection anti-SSRF.
//!
//! Aucune clé n'est journalisée ni incluse dans les messages d'erreur : les
//! clés sont passées explicitement par l'appelant (Secret Service côté app et
//! serveur MCP `glm-desktop --mcp`), et les détails d'erreur amont sont
//! tronqués puis expurgés avant d'être renvoyés.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const DEFAULT_DEEPSEEK_BASE_URL: &str = "https://api.deepseek.com/v1";
pub const DEFAULT_MAX_FETCH_CHARS: usize = 20_000;
pub const MIN_FETCH_CHARS: usize = 500;
pub const MAX_FETCH_CHARS: usize = 200_000;
pub const MAX_PAGE_BYTES: usize = 3 * 1024 * 1024;

const MAX_REDIRECTS: usize = 5;
const MAX_SEARCH_RESULTS: usize = 50;
const MAX_QUERY_CHARS: usize = 512;
const MAX_DEEPSEEK_QUERY_CHARS: usize = 128;
const USER_AGENT: &str = "GLM-Desktop/2.2 (+local)";

/// Configuration des outils web, construite par l'appelant (SQLite + trousseau).
#[derive(Debug, Clone)]
pub struct WebConfig {
    pub deepseek_api_key: Option<String>,
    pub deepseek_base_url: String,
    pub searxng_url: Option<String>,
    pub tavily_api_key: Option<String>,
    pub brave_api_key: Option<String>,
    pub max_fetch_chars: usize,
    pub timeout_secs: u64,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            deepseek_api_key: None,
            deepseek_base_url: DEFAULT_DEEPSEEK_BASE_URL.to_string(),
            searxng_url: None,
            tavily_api_key: None,
            brave_api_key: None,
            max_fetch_chars: DEFAULT_MAX_FETCH_CHARS,
            timeout_secs: 20,
        }
    }
}

impl WebConfig {
    pub fn fetch_limit(&self, requested: Option<usize>) -> usize {
        requested
            .unwrap_or(self.max_fetch_chars)
            .clamp(MIN_FETCH_CHARS, MAX_FETCH_CHARS)
    }
}

/// Options d'une recherche web.
#[derive(Debug, Clone)]
pub struct SearchOptions {
    pub query: String,
    pub count: usize,
    pub need_content: bool,
    pub ori_question: Option<String>,
}

impl SearchOptions {
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            count: 8,
            need_content: false,
            ori_question: None,
        }
    }
}

/// Résultat de recherche normalisé (DeepSeek / SearXNG / Tavily / Brave).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WebSearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authority: Option<i32>,
}

/// Page web lue et convertie en Markdown/texte tronqué.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FetchedPage {
    pub url: String,
    pub title: String,
    pub text: String,
    pub truncated: bool,
    pub source: String,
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
    #[serde(default, rename = "publishedDate")]
    published_date: Option<String>,
    #[serde(default)]
    score: Option<f64>,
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
    #[serde(default)]
    score: Option<f64>,
    #[serde(default)]
    published_date: Option<String>,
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
    #[serde(default)]
    age: Option<String>,
}

fn truncate_chars(input: &str, max: usize) -> String {
    input.chars().take(max).collect()
}

fn non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn redact_secret(text: &str, secret: Option<&str>) -> String {
    let mut value = text.to_string();
    if let Some(secret) = secret.map(str::trim).filter(|secret| !secret.is_empty()) {
        if value.contains(secret) {
            value = value.replace(secret, "***");
        }
    }
    truncate_chars(value.trim(), 240)
}

fn deepseek_error(action: &str, status: reqwest::StatusCode, body: &str, key: &str) -> String {
    let message = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| {
            value
                .pointer("/error/message")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .map(|detail| redact_secret(&detail, Some(key)))
        .filter(|detail| !detail.is_empty());
    let summary = match status.as_u16() {
        400 => "requête invalide",
        401 => "clé API DeepSeek refusée ou absente",
        402 => "solde DeepSeek insuffisant",
        403 => "requête refusée par la politique DeepSeek",
        404 => "page introuvable ou contenu inexploitable",
        408 => "délai dépassé",
        413 => "réponse trop volumineuse",
        429 => "limite de débit DeepSeek atteinte",
        500..=599 => "erreur serveur DeepSeek",
        _ => "erreur DeepSeek",
    };
    match message {
        Some(detail) => format!(
            "DeepSeek {action} : {summary} (HTTP {}) — {detail}",
            status.as_u16()
        ),
        None => format!("DeepSeek {action} : {summary} (HTTP {})", status.as_u16()),
    }
}

/// Normalise la base DeepSeek en terminant par `/v1`.
pub fn normalize_deepseek_base(base: &str) -> String {
    let trimmed = base.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return DEFAULT_DEEPSEEK_BASE_URL.to_string();
    }
    if trimmed.ends_with("/v1") {
        trimmed.to_string()
    } else {
        format!("{trimmed}/v1")
    }
}

fn client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs.clamp(5, 120)))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|error| format!("Client HTTP indisponible : {error}"))
}

/// Recherche web : DeepSeek d'abord si une clé est disponible, puis SearXNG,
/// Tavily et Brave. Une erreur d'un backend n'empêche pas le repli suivant.
pub async fn search(
    config: &WebConfig,
    options: &SearchOptions,
) -> Result<Vec<WebSearchResult>, String> {
    let query = options.query.trim();
    if query.is_empty() {
        return Err("Recherche vide.".into());
    }
    if query.chars().count() > MAX_QUERY_CHARS {
        return Err(format!(
            "Requête trop longue ({} caractères max).",
            MAX_QUERY_CHARS
        ));
    }
    let count = options.count.clamp(1, MAX_SEARCH_RESULTS);
    let http = client(config.timeout_secs)?;
    let mut errors: Vec<String> = Vec::new();

    if let Some(key) = config
        .deepseek_api_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty())
    {
        match deepseek_search(&http, config, key, query, count, options).await {
            Ok(results) if !results.is_empty() => return Ok(results),
            Ok(_) => {}
            Err(error) => errors.push(error),
        }
    }

    let searxng = config
        .searxng_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            std::env::var("GLM_SEARXNG_URL")
                .ok()
                .filter(|value| !value.trim().is_empty())
        });
    let searxng_base = searxng
        .clone()
        .unwrap_or_else(|| "http://127.0.0.1:8888".to_string());
    match searxng_search(&http, &searxng_base, query, count).await {
        Ok(results) if !results.is_empty() => return Ok(results),
        Ok(_) => {}
        Err(error) => {
            if searxng.is_some() {
                errors.push(format!("SearXNG : {error}"));
            }
        }
    }

    let tavily = config
        .tavily_api_key
        .as_deref()
        .map(str::to_string)
        .or_else(|| std::env::var("GLM_TAVILY_API_KEY").ok())
        .filter(|key| !key.trim().is_empty());
    if let Some(key) = tavily {
        match tavily_search(&http, &key, query, count).await {
            Ok(results) if !results.is_empty() => return Ok(results),
            Ok(_) => {}
            Err(error) => errors.push(format!("Tavily : {error}")),
        }
    }

    let brave = config
        .brave_api_key
        .as_deref()
        .map(str::to_string)
        .or_else(|| std::env::var("GLM_BRAVE_API_KEY").ok())
        .filter(|key| !key.trim().is_empty());
    if let Some(key) = brave {
        match brave_search(&http, &key, query, count).await {
            Ok(results) if !results.is_empty() => return Ok(results),
            Ok(_) => {}
            Err(error) => errors.push(format!("Brave : {error}")),
        }
    }

    if errors.is_empty() {
        Err(format!(
            "Aucune recherche web disponible. Configurez une clé DeepSeek, SearXNG ({searxng_base}), \
             Tavily ou Brave."
        ))
    } else {
        Err(errors.join(" ; "))
    }
}

async fn deepseek_search(
    http: &reqwest::Client,
    config: &WebConfig,
    key: &str,
    query: &str,
    count: usize,
    options: &SearchOptions,
) -> Result<Vec<WebSearchResult>, String> {
    let base = normalize_deepseek_base(&config.deepseek_base_url);
    let mut body = json!({
        "query": truncate_chars(query, MAX_DEEPSEEK_QUERY_CHARS),
        "count": count.clamp(1, MAX_SEARCH_RESULTS),
        "need_content": options.need_content,
    });
    if let Some(original) = options
        .ori_question
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        body["ori_question"] = json!(truncate_chars(original, MAX_DEEPSEEK_QUERY_CHARS));
    }
    let response = http
        .post(format!("{base}/tools/search"))
        .bearer_auth(key)
        .json(&body)
        .send()
        .await
        .map_err(|error| {
            format!(
                "DeepSeek Recherche : {}",
                redact_secret(&error.to_string(), Some(key))
            )
        })?;
    let status = response.status();
    if !status.is_success() {
        let detail = response.text().await.unwrap_or_default();
        return Err(deepseek_error("Recherche", status, &detail, key));
    }
    let payload: Value = response
        .json()
        .await
        .map_err(|error| format!("DeepSeek Recherche : réponse JSON invalide ({error})"))?;
    parse_deepseek_search(&payload)
}

fn parse_deepseek_search(payload: &Value) -> Result<Vec<WebSearchResult>, String> {
    let results = payload
        .get("results")
        .and_then(Value::as_array)
        .ok_or_else(|| "DeepSeek Recherche : champ « results » absent.".to_string())?;
    Ok(results
        .iter()
        .filter_map(|item| {
            let url = item.get("url").and_then(Value::as_str)?.trim().to_string();
            if url.is_empty() {
                return None;
            }
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_string();
            let summary = non_empty(
                item.get("summary")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            );
            let snippet = non_empty(
                item.get("snippet")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            )
            .or_else(|| summary.as_ref().map(|value| truncate_chars(value, 200)))
            .unwrap_or_default();
            Some(WebSearchResult {
                title,
                url,
                snippet,
                source: "deepseek".into(),
                date: non_empty(item.get("date").and_then(Value::as_str).map(str::to_string)),
                score: item.get("rerank_score").and_then(Value::as_f64),
                summary,
                site_name: non_empty(
                    item.get("site_name")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                ),
                authority: item
                    .get("authority")
                    .and_then(Value::as_i64)
                    .and_then(|value| i32::try_from(value).ok()),
            })
        })
        .collect())
}

async fn searxng_search(
    http: &reqwest::Client,
    base: &str,
    query: &str,
    count: usize,
) -> Result<Vec<WebSearchResult>, String> {
    let response = http
        .get(format!("{}/search", base.trim_end_matches('/')))
        .query(&[("q", query), ("format", "json")])
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("a répondu {}", response.status()));
    }
    let payload: SearxResponse = response.json().await.map_err(|error| error.to_string())?;
    Ok(payload
        .results
        .into_iter()
        .take(count)
        .map(|item| WebSearchResult {
            title: item.title,
            url: item.url,
            snippet: item.content,
            source: "searxng".into(),
            date: non_empty(item.published_date),
            score: item.score,
            summary: None,
            site_name: None,
            authority: None,
        })
        .collect())
}

async fn tavily_search(
    http: &reqwest::Client,
    key: &str,
    query: &str,
    count: usize,
) -> Result<Vec<WebSearchResult>, String> {
    let response = http
        .post("https://api.tavily.com/search")
        .json(&json!({ "api_key": key, "query": query, "max_results": count }))
        .send()
        .await
        .map_err(|error| {
            format!(
                "requête impossible ({})",
                error.status().map(|status| status.as_u16()).unwrap_or(0)
            )
        })?;
    if !response.status().is_success() {
        return Err(format!("a répondu {}", response.status()));
    }
    let payload: TavilyResponse = response.json().await.map_err(|error| error.to_string())?;
    Ok(payload
        .results
        .into_iter()
        .take(count)
        .map(|item| WebSearchResult {
            title: item.title,
            url: item.url,
            snippet: item.content,
            source: "tavily".into(),
            date: non_empty(item.published_date),
            score: item.score,
            summary: None,
            site_name: None,
            authority: None,
        })
        .collect())
}

async fn brave_search(
    http: &reqwest::Client,
    key: &str,
    query: &str,
    count: usize,
) -> Result<Vec<WebSearchResult>, String> {
    let response = http
        .get("https://api.search.brave.com/res/v1/web/search")
        .header("X-Subscription-Token", key)
        .query(&[("q", query), ("count", &count.to_string())])
        .send()
        .await
        .map_err(|error| format!("requête impossible ({error})"))?;
    if !response.status().is_success() {
        return Err(format!("a répondu {}", response.status()));
    }
    let payload: BraveResponse = response.json().await.map_err(|error| error.to_string())?;
    Ok(payload
        .web
        .map(|web| web.results)
        .unwrap_or_default()
        .into_iter()
        .take(count)
        .map(|item| WebSearchResult {
            title: item.title,
            url: item.url,
            snippet: item.description,
            source: "brave".into(),
            date: non_empty(item.age),
            score: None,
            summary: None,
            site_name: None,
            authority: None,
        })
        .collect())
}

/// Lit une page web : API DeepSeek Fetch si une clé est disponible, sinon
/// lecture HTTP(S) directe avec extraction HTML → Markdown. Les adresses
/// locales/privées sont refusées (anti-SSRF) avant toute requête.
pub async fn fetch(
    config: &WebConfig,
    raw_url: &str,
    max_chars: Option<usize>,
) -> Result<FetchedPage, String> {
    let limit = config.fetch_limit(max_chars);
    let url = validate_fetch_url(raw_url)?;
    let target = resolve_public_target(&url).await?;

    if let Some(key) = config
        .deepseek_api_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty())
    {
        match deepseek_fetch(config, key, url.as_str(), limit).await {
            Ok(page) => return Ok(page),
            Err(api_error) => {
                return match direct_fetch(config, &url, &target, limit).await {
                    Ok(page) => Ok(page),
                    Err(local_error) => Err(format!(
                        "{api_error} ; lecture directe impossible : {local_error}"
                    )),
                };
            }
        }
    }

    direct_fetch(config, &url, &target, limit).await
}

async fn deepseek_fetch(
    config: &WebConfig,
    key: &str,
    url: &str,
    limit: usize,
) -> Result<FetchedPage, String> {
    let base = normalize_deepseek_base(&config.deepseek_base_url);
    let http = client(config.timeout_secs)?;
    let response = http
        .post(format!("{base}/tools/fetch"))
        .bearer_auth(key)
        .json(&json!({ "url": url }))
        .send()
        .await
        .map_err(|error| {
            format!(
                "DeepSeek Fetch : {}",
                redact_secret(&error.to_string(), Some(key))
            )
        })?;
    let status = response.status();
    if !status.is_success() {
        let detail = response.text().await.unwrap_or_default();
        return Err(deepseek_error("Fetch", status, &detail, key));
    }
    let payload: Value = response
        .json()
        .await
        .map_err(|error| format!("DeepSeek Fetch : réponse JSON invalide ({error})"))?;
    let title = payload
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let content = payload
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if content.is_empty() {
        return Err("DeepSeek Fetch : contenu vide.".into());
    }
    let (text, truncated) = truncate_page(&content, limit);
    Ok(FetchedPage {
        url: url.to_string(),
        title,
        text,
        truncated,
        source: "deepseek".into(),
    })
}

fn truncate_page(text: &str, limit: usize) -> (String, bool) {
    let chars = text.chars().count();
    if chars > limit {
        (text.chars().take(limit).collect(), true)
    } else {
        (text.to_string(), false)
    }
}

/// Refuse les schémas non HTTP(S), les identifiants intégrés, localhost et
/// les adresses IP littérales locales/privées.
pub fn validate_fetch_url(raw: &str) -> Result<reqwest::Url, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL vide.".into());
    }
    if trimmed.chars().count() > 8192 {
        return Err("URL trop longue (8192 caractères maximum).".into());
    }
    let url = reqwest::Url::parse(trimmed).map_err(|_| "URL invalide.".to_string())?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err("Seules les URL http(s) sont autorisées.".into());
    }
    if url.host_str().map(str::trim).unwrap_or_default().is_empty() {
        return Err("URL sans hôte.".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("URL avec identifiants intégrés refusée.".into());
    }
    let host_raw = url.host_str().unwrap_or_default();
    let host = host_raw
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host.is_empty() {
        return Err("URL sans hôte.".into());
    }
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host == "metadata.google.internal"
    {
        return Err("Accès refusé : hôte local ou interne interdit (anti-SSRF).".into());
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        if !is_public_ip(ip) {
            return Err(format!(
                "Accès refusé : l'adresse {ip} est locale/privée (anti-SSRF)."
            ));
        }
    }
    Ok(url)
}

/// Vrai si l'adresse IP est routable publiquement (aucune plage locale,
/// privée, lien-local, réservée ou multicast).
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_ipv4(v4),
        IpAddr::V6(v6) => is_public_ipv6(v6),
    }
}

fn is_public_ipv4(ip: Ipv4Addr) -> bool {
    if ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_multicast()
    {
        return false;
    }
    let octets = ip.octets();
    if octets[0] == 0 {
        return false;
    }
    if octets[0] == 100 && (octets[1] & 0xC0) == 64 {
        return false;
    }
    if octets[0] == 192 && octets[1] == 0 && matches!(octets[2], 0 | 2) {
        return false;
    }
    if octets[0] == 198 && matches!(octets[1], 18 | 19) {
        return false;
    }
    if octets[0] >= 240 {
        return false;
    }
    true
}

fn is_public_ipv6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_public_ipv4(mapped);
    }
    if ip.is_unspecified() || ip.is_loopback() || ip.is_multicast() {
        return false;
    }
    let segments = ip.segments();
    let first = segments[0];
    if (first & 0xfe00) == 0xfc00 {
        return false;
    }
    if (first & 0xffc0) == 0xfe80 || (first & 0xffc0) == 0xfec0 {
        return false;
    }
    if first == 0x2001 && segments[1] == 0x0db8 {
        return false;
    }
    if first == 0x0064 && segments[1] == 0xff9b {
        return false;
    }
    if first == 0 && segments[1] == 0 && segments[2] == 0 && segments[3] == 0 {
        return false;
    }
    true
}

struct ResolvedTarget {
    ip: IpAddr,
    port: u16,
    host: String,
}

/// Résout l'hôte et refuse s'il pointe vers une adresse locale/privée.
async fn resolve_public_target(url: &reqwest::Url) -> Result<ResolvedTarget, String> {
    let host_raw = url.host_str().ok_or_else(|| "URL sans hôte.".to_string())?;
    let host = host_raw
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let port = url
        .port_or_known_default()
        .ok_or_else(|| "Port indisponible pour cette URL.".to_string())?;
    let addresses: Vec<IpAddr> = if let Ok(ip) = host.parse::<IpAddr>() {
        vec![ip]
    } else {
        let resolved: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), port))
            .await
            .map_err(|error| format!("Résolution DNS impossible pour « {host} » : {error}"))?
            .collect();
        if resolved.is_empty() {
            return Err(format!("Résolution DNS vide pour « {host} »."));
        }
        resolved.into_iter().map(|address| address.ip()).collect()
    };
    for ip in &addresses {
        if !is_public_ip(*ip) {
            return Err(format!(
                "Accès refusé : « {host} » résout vers l'adresse locale/privée {ip} (anti-SSRF)."
            ));
        }
    }
    Ok(ResolvedTarget {
        ip: addresses[0],
        port,
        host,
    })
}

fn pinned_client(timeout_secs: u64, target: &ResolvedTarget) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs.clamp(5, 120)))
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::none());
    if target.host.parse::<IpAddr>().is_err() {
        builder = builder.resolve(&target.host, SocketAddr::new(target.ip, target.port));
    }
    builder
        .build()
        .map_err(|error| format!("Client HTTP indisponible : {error}"))
}

async fn direct_fetch(
    config: &WebConfig,
    initial: &reqwest::Url,
    _initial_target: &ResolvedTarget,
    limit: usize,
) -> Result<FetchedPage, String> {
    let mut current = initial.clone();
    let mut redirects = 0usize;

    loop {
        let target = resolve_public_target(&current).await?;
        let http = pinned_client(config.timeout_secs, &target)?;
        let response = http
            .get(current.clone())
            .send()
            .await
            .map_err(|error| format!("La page est inaccessible ({})", error.without_url()))?;
        let status = response.status();
        if status.is_redirection() {
            if redirects >= MAX_REDIRECTS {
                return Err(format!("Trop de redirections (maximum {MAX_REDIRECTS})."));
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .filter(|value| !value.trim().is_empty())
                .ok_or_else(|| "Redirection sans en-tête Location.".to_string())?;
            let next = current
                .join(location)
                .map_err(|_| "Redirection invalide.".to_string())?;
            if current.scheme() == "https" && next.scheme() == "http" {
                return Err("Redirection HTTPS vers HTTP refusée.".into());
            }
            current = validate_fetch_url(next.as_str())?;
            redirects += 1;
            continue;
        }
        if !status.is_success() {
            return Err(format!("La page a répondu HTTP {status}."));
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        let is_html =
            content_type.contains("text/html") || content_type.contains("application/xhtml+xml");
        let is_text = content_type.contains("text/plain")
            || content_type.contains("text/markdown")
            || content_type.contains("text/x-markdown");
        if !(is_html || is_text) {
            let label = if content_type.is_empty() {
                "inconnu".to_string()
            } else {
                truncate_chars(&content_type, 80)
            };
            return Err(format!("Type de contenu non pris en charge : {label}."));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|error| format!("Lecture de la page impossible ({})", error.without_url()))?;
        let slice = if bytes.len() > MAX_PAGE_BYTES {
            &bytes[..MAX_PAGE_BYTES]
        } else {
            &bytes[..]
        };
        let body = String::from_utf8_lossy(slice);
        let (title, text) = if is_html {
            extract_html(&body)
        } else {
            (current.to_string(), body.trim().to_string())
        };
        let (text, truncated) = truncate_page(&text, limit);
        return Ok(FetchedPage {
            url: current.to_string(),
            title,
            text,
            truncated,
            source: "direct".into(),
        });
    }
}

/// Extrait titre et Markdown lisible d'un document HTML.
fn extract_html(html: &str) -> (String, String) {
    let document = scraper::Html::parse_document(html);
    let title = scraper::Selector::parse("title")
        .ok()
        .and_then(|selector| document.select(&selector).next())
        .map(|element| normalize_whitespace(&element.text().collect::<Vec<_>>().join(" ")))
        .filter(|title| !title.is_empty())
        .unwrap_or_default();

    let root = ["article", "main", "body"]
        .iter()
        .find_map(|candidate| {
            let selector = scraper::Selector::parse(candidate).ok()?;
            document
                .select(&selector)
                .next()
                .map(|element| element.html())
        })
        .unwrap_or_else(|| html.to_string());
    let root_document = scraper::Html::parse_fragment(&root);
    let blocks = scraper::Selector::parse("h1, h2, h3, h4, h5, h6, p, li, pre, blockquote")
        .expect("sélecteur valide");
    let mut lines: Vec<String> = Vec::new();
    for element in root_document.select(&blocks) {
        let tag = element.value().name();
        let raw: String = if tag == "pre" {
            element.text().collect()
        } else {
            normalize_whitespace(&element.text().collect::<Vec<_>>().join(" "))
        };
        let text = if tag == "pre" {
            raw.trim().to_string()
        } else {
            raw
        };
        if text.chars().count() < 2 || lines.last() == Some(&text) {
            continue;
        }
        let line = match tag {
            "h1" => format!("# {text}"),
            "h2" => format!("## {text}"),
            "h3" => format!("### {text}"),
            "h4" | "h5" | "h6" => format!("#### {text}"),
            "li" => format!("- {text}"),
            "pre" => format!("```\n{text}\n```"),
            "blockquote" => format!("> {text}"),
            _ => text,
        };
        if lines.last() != Some(&line) {
            lines.push(line);
        }
    }
    (title, lines.join("\n\n"))
}

fn normalize_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Mise en forme compacte des résultats pour le modèle (titre, URL, date,
/// score, extrait et résumé).
pub fn format_search_results(results: &[WebSearchResult]) -> String {
    if results.is_empty() {
        return "Aucun résultat.".to_string();
    }
    results
        .iter()
        .enumerate()
        .map(|(index, result)| {
            let title = if result.title.trim().is_empty() {
                "(sans titre)"
            } else {
                result.title.trim()
            };
            let mut meta: Vec<String> = Vec::new();
            if let Some(date) = result
                .date
                .as_deref()
                .filter(|value| !value.trim().is_empty())
            {
                meta.push(format!("date {date}"));
            }
            if let Some(score) = result.score {
                meta.push(format!("score {score:.2}"));
            }
            if let Some(site) = result
                .site_name
                .as_deref()
                .filter(|value| !value.trim().is_empty())
            {
                meta.push(format!("site {site}"));
            }
            meta.push(format!("source {}", result.source));
            let mut block = format!(
                "{}. {}\n   URL: {}\n   {}\n   {}",
                index + 1,
                title,
                result.url,
                meta.join(" · "),
                result.snippet.trim()
            );
            if let Some(summary) = result
                .summary
                .as_deref()
                .map(str::trim)
                .filter(|summary| !summary.is_empty() && *summary != result.snippet.trim())
            {
                block.push_str(&format!("\n   Résumé : {}", truncate_chars(summary, 700)));
            }
            block
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Mise en forme d'une page lue pour le modèle.
pub fn format_fetched_page(page: &FetchedPage) -> String {
    let title = if page.title.trim().is_empty() {
        "(sans titre)"
    } else {
        page.title.trim()
    };
    let mut text = format!("{}\n{}\n", title, page.url);
    if page.truncated {
        text.push_str(&format!(
            "[contenu tronqué à {} caractères · source {}]\n",
            page.text.chars().count(),
            page.source
        ));
    }
    text.push('\n');
    text.push_str(&page.text);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_deepseek_base_url() {
        assert_eq!(
            normalize_deepseek_base("https://api.deepseek.com"),
            "https://api.deepseek.com/v1"
        );
        assert_eq!(
            normalize_deepseek_base("https://api.deepseek.com/v1/"),
            "https://api.deepseek.com/v1"
        );
        assert_eq!(normalize_deepseek_base("  "), DEFAULT_DEEPSEEK_BASE_URL);
        assert_eq!(
            normalize_deepseek_base("http://127.0.0.1:9999"),
            "http://127.0.0.1:9999/v1"
        );
    }

    #[test]
    fn rejects_private_and_reserved_ips() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.10",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "::1",
            "::",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "::ffff:192.168.0.1",
        ] {
            let parsed: IpAddr = ip.parse().expect("ip");
            assert!(!is_public_ip(parsed), "{ip} doit être bloquée");
        }
        for ip in [
            "1.1.1.1",
            "8.8.8.8",
            "93.184.216.34",
            "2606:4700:4700::1111",
        ] {
            let parsed: IpAddr = ip.parse().expect("ip");
            assert!(is_public_ip(parsed), "{ip} doit être publique");
        }
    }

    #[test]
    fn validates_fetch_urls_and_blocks_ssrf_targets() {
        assert!(validate_fetch_url("https://example.com/article").is_ok());
        for url in [
            "file:///etc/passwd",
            "ftp://example.com/x",
            "http://localhost/",
            "http://127.0.0.1:8080/",
            "http://192.168.1.5/",
            "http://[::1]/",
            "http://10.0.0.1/",
            "http://printer.local/",
            "http://user:pass@example.com/",
            "http://metadata.google.internal/",
            "",
        ] {
            assert!(validate_fetch_url(url).is_err(), "{url} doit être refusée");
        }
    }

    #[tokio::test]
    async fn blocks_domains_resolving_to_private_addresses() {
        // `localhost` est déjà refusé en amont ; on vérifie aussi un hôte local
        // sans passer par le réseau public.
        assert!(
            resolve_public_target(&reqwest::Url::parse("http://localhost/").expect("url"))
                .await
                .is_err()
        );
    }

    #[test]
    fn parses_deepseek_search_results_with_metadata() {
        let payload = json!({
            "results": [{
                "rerank_score": 2.4,
                "title": "DeepSeek V4",
                "url": "https://example.com/v4",
                "snippet": "Extrait court",
                "summary": "Résumé long",
                "content": "",
                "site_name": "Example News",
                "site_icon": null,
                "date": "2026-06-01T00:00:00+00:00",
                "authority": 3
            }, {
                "title": "",
                "url": "https://example.com/other",
                "snippet": "",
                "summary": "",
                "date": null
            }, {
                "title": "sans url",
                "url": ""
            }]
        });
        let results = parse_deepseek_search(&payload).expect("résultats");
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].title, "DeepSeek V4");
        assert_eq!(results[0].source, "deepseek");
        assert_eq!(results[0].score, Some(2.4));
        assert_eq!(
            results[0].date.as_deref(),
            Some("2026-06-01T00:00:00+00:00")
        );
        assert_eq!(results[0].site_name.as_deref(), Some("Example News"));
        assert_eq!(results[0].authority, Some(3));
        assert_eq!(results[1].snippet, "");
        assert_eq!(results[1].summary, None);
    }

    #[test]
    fn extracts_markdown_from_html() {
        let html = r#"
            <html><head><title>Ma page</title><style>.x{}</style></head>
            <body>
              <nav><p>Navigation ignorée si article présent</p></nav>
              <article>
                <h1>Titre principal</h1>
                <p>Un paragraphe <strong>important</strong>.</p>
                <ul><li>Premier</li><li>Second</li></ul>
                <pre>let x = 1;</pre>
                <blockquote>Citation</blockquote>
              </article>
            </body></html>
        "#;
        let (title, markdown) = extract_html(html);
        assert_eq!(title, "Ma page");
        assert!(markdown.contains("# Titre principal"));
        assert!(markdown.contains("Un paragraphe important ."));
        assert!(markdown.contains("- Premier"));
        assert!(markdown.contains("- Second"));
        assert!(markdown.contains("```\nlet x = 1;\n```"));
        assert!(markdown.contains("> Citation"));
        assert!(!markdown.contains("Navigation ignorée"));
    }

    #[test]
    fn truncates_fetched_content_strictly() {
        let config = WebConfig::default();
        assert_eq!(config.fetch_limit(None), DEFAULT_MAX_FETCH_CHARS);
        assert_eq!(config.fetch_limit(Some(10)), MIN_FETCH_CHARS);
        assert_eq!(config.fetch_limit(Some(usize::MAX)), MAX_FETCH_CHARS);
        let (text, truncated) = truncate_page("ééééé", 3);
        assert_eq!(text, "ééé");
        assert!(truncated);
        let (text, truncated) = truncate_page("ok", 3);
        assert_eq!(text, "ok");
        assert!(!truncated);
    }

    #[test]
    fn formats_search_results_and_pages() {
        let results = vec![WebSearchResult {
            title: "Titre".into(),
            url: "https://example.com".into(),
            snippet: "Extrait".into(),
            source: "deepseek".into(),
            date: Some("2026-01-02T00:00:00Z".into()),
            score: Some(1.5),
            summary: Some("Résumé long".into()),
            site_name: Some("Example".into()),
            authority: Some(3),
        }];
        let text = format_search_results(&results);
        assert!(text.contains("URL: https://example.com"));
        assert!(text.contains("date 2026-01-02T00:00:00Z"));
        assert!(text.contains("score 1.50"));
        assert!(text.contains("Résumé : Résumé long"));
        assert_eq!(format_search_results(&[]), "Aucun résultat.");

        let page = FetchedPage {
            url: "https://example.com".into(),
            title: "Page".into(),
            text: "Contenu".into(),
            truncated: true,
            source: "deepseek".into(),
        };
        let formatted = format_fetched_page(&page);
        assert!(formatted.contains("Page\nhttps://example.com"));
        assert!(formatted.contains("contenu tronqué"));
        assert!(formatted.contains("Contenu"));
    }

    #[test]
    fn errors_never_leak_api_keys() {
        let key = "sk-secret-123456";
        let body = json!({ "error": { "message": format!("clé {key} invalide") } }).to_string();
        let message = deepseek_error("Recherche", reqwest::StatusCode::UNAUTHORIZED, &body, key);
        assert!(!message.contains(key));
        assert!(message.contains("***"));
        assert!(message.contains("401"));
    }
}
