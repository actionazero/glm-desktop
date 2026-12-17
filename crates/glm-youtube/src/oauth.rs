//! OAuth2 « application installée » Google : PKCE, redirect loopback, échange
//! de code, rafraîchissement et stockage Secret Service uniquement.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use base64::Engine as _;
use chrono::{DateTime, Local};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::time::{Duration, Instant};

use crate::client::TokenProvider;
use crate::error::YoutubeError;

/// Scope d'envoi de vidéos.
pub const SCOPE_YOUTUBE_UPLOAD: &str = "https://www.googleapis.com/auth/youtube.upload";
/// Scope complet YouTube (playlists, commentaires, métadonnées).
pub const SCOPE_YOUTUBE_FORCE_SSL: &str = "https://www.googleapis.com/auth/youtube.force-ssl";
/// Scope lecture des rapports Analytics.
pub const SCOPE_YT_ANALYTICS_READONLY: &str =
    "https://www.googleapis.com/auth/yt-analytics.readonly";
/// Scopes demandés par défaut (jamais le scope monétaire).
pub const DEFAULT_SCOPES: [&str; 3] = [
    SCOPE_YOUTUBE_UPLOAD,
    SCOPE_YOUTUBE_FORCE_SSL,
    SCOPE_YT_ANALYTICS_READONLY,
];

/// Comptes Secret Service utilisés pour les secrets YouTube.
pub const ACCOUNT_CLIENT: &str = "youtube/oauth-client";
pub const ACCOUNT_REFRESH: &str = "youtube/refresh-token";
pub const ACCOUNT_ACCESS: &str = "youtube/access-token";

const DEFAULT_AUTH_URI: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const DEFAULT_TOKEN_URI: &str = "https://oauth2.googleapis.com/token";
const REFRESH_MARGIN_MS: i64 = 60_000;
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

/// Accès abstrait aux secrets (Secret Service en production, mémoire en test).
pub trait SecretStore: Send + Sync {
    fn set(&self, account: &str, value: &str) -> Result<(), YoutubeError>;
    fn get(&self, account: &str) -> Result<Option<String>, YoutubeError>;
    fn delete(&self, account: &str) -> Result<(), YoutubeError>;
}

/// Implémentation réelle via `secret-tool` (`service=glm-desktop`).
#[derive(Debug, Default, Clone, Copy)]
pub struct SecretServiceStore;

impl SecretStore for SecretServiceStore {
    fn set(&self, account: &str, value: &str) -> Result<(), YoutubeError> {
        glm_core::secrets::store(account, &format!("GLM Desktop — {account}"), value)
            .map_err(YoutubeError::Secret)
    }

    fn get(&self, account: &str) -> Result<Option<String>, YoutubeError> {
        glm_core::secrets::load(account).map_err(YoutubeError::Secret)
    }

    fn delete(&self, account: &str) -> Result<(), YoutubeError> {
        glm_core::secrets::delete(account).map_err(YoutubeError::Secret)
    }
}

/// Stockage mémoire pour les tests (aucune écriture disque ni keyring).
#[derive(Debug, Default)]
pub struct MemorySecretStore {
    values: Mutex<HashMap<String, String>>,
}

impl MemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn contains(&self, account: &str) -> bool {
        self.values
            .lock()
            .map(|guard| guard.contains_key(account))
            .unwrap_or(false)
    }
}

impl SecretStore for MemorySecretStore {
    fn set(&self, account: &str, value: &str) -> Result<(), YoutubeError> {
        let mut guard = self
            .values
            .lock()
            .map_err(|error| YoutubeError::Secret(error.to_string()))?;
        guard.insert(account.to_string(), value.to_string());
        Ok(())
    }

    fn get(&self, account: &str) -> Result<Option<String>, YoutubeError> {
        let guard = self
            .values
            .lock()
            .map_err(|error| YoutubeError::Secret(error.to_string()))?;
        Ok(guard.get(account).cloned())
    }

    fn delete(&self, account: &str) -> Result<(), YoutubeError> {
        let mut guard = self
            .values
            .lock()
            .map_err(|error| YoutubeError::Secret(error.to_string()))?;
        guard.remove(account);
        Ok(())
    }
}

/// Client OAuth Google normalisé (application installée / Desktop).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OAuthClient {
    pub client_id: String,
    #[serde(default)]
    pub client_secret: Option<String>,
    pub auth_uri: String,
    pub token_uri: String,
}

#[derive(Debug, Deserialize)]
struct InstalledClientFile {
    client_id: String,
    #[serde(default)]
    client_secret: Option<String>,
    #[serde(default)]
    auth_uri: Option<String>,
    #[serde(default)]
    token_uri: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ClientFile {
    #[serde(default)]
    installed: Option<InstalledClientFile>,
}

/// Analyse le JSON téléchargé depuis Google Cloud (client de type Desktop).
pub fn parse_client_json(raw: &str) -> Result<OAuthClient, YoutubeError> {
    let parsed: ClientFile = serde_json::from_str(raw).map_err(|error| {
        YoutubeError::InvalidInput(format!("JSON client OAuth invalide : {error}"))
    })?;
    let installed = parsed.installed.ok_or_else(|| {
        YoutubeError::InvalidInput(
            "le JSON doit contenir un client « installed » (créer un ID client OAuth de type Application de bureau)"
                .to_string(),
        )
    })?;
    if installed.client_id.trim().is_empty() {
        return Err(YoutubeError::InvalidInput(
            "client_id vide dans le JSON OAuth".to_string(),
        ));
    }
    Ok(OAuthClient {
        client_id: installed.client_id.trim().to_string(),
        client_secret: installed
            .client_secret
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        auth_uri: installed
            .auth_uri
            .unwrap_or_else(|| DEFAULT_AUTH_URI.to_string()),
        token_uri: installed
            .token_uri
            .unwrap_or_else(|| DEFAULT_TOKEN_URI.to_string()),
    })
}

/// Importe un fichier JSON de client OAuth et l'enregistre dans le Secret
/// Service uniquement.
pub fn import_client_file(
    path: &Path,
    store: &dyn SecretStore,
) -> Result<OAuthClient, YoutubeError> {
    let raw = std::fs::read_to_string(path)?;
    let client = parse_client_json(&raw)?;
    store.set(ACCOUNT_CLIENT, &serde_json::to_string(&client)?)?;
    Ok(client)
}

/// Charge le client OAuth depuis le Secret Service (format normalisé ou
/// fichier Google brut).
pub fn load_client(store: &dyn SecretStore) -> Result<OAuthClient, YoutubeError> {
    let raw = store.get(ACCOUNT_CLIENT)?.ok_or_else(|| {
        YoutubeError::NotConnected(
            "client OAuth absent — lancez `glm youtube status` pour la procédure Google Cloud"
                .to_string(),
        )
    })?;
    if let Ok(client) = serde_json::from_str::<OAuthClient>(&raw) {
        if !client.client_id.trim().is_empty() {
            return Ok(client);
        }
    }
    parse_client_json(&raw)
}

/// Paire PKCE S256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PkcePair {
    pub verifier: String,
    pub challenge: String,
}

fn random_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

pub fn generate_pkce() -> PkcePair {
    let verifier = random_token();
    let digest = Sha256::digest(verifier.as_bytes());
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest);
    PkcePair {
        verifier,
        challenge,
    }
}

pub fn generate_state() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// Construit l'URL d'autorisation Google.
pub fn authorization_url(
    client: &OAuthClient,
    redirect_uri: &str,
    state: &str,
    challenge: &str,
    scopes: &[&str],
) -> Result<String, YoutubeError> {
    let mut url = Url::parse(&client.auth_uri)
        .map_err(|error| YoutubeError::InvalidInput(format!("auth_uri invalide : {error}")))?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &client.client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("scope", &scopes.join(" "))
        .append_pair("code_challenge", challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", state)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent");
    Ok(url.to_string())
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    expires_in: Option<i64>,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    scope: Option<String>,
}

/// Jetons obtenus par échange de code ou rafraîchissement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenSet {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at_ms: i64,
    pub scopes: Vec<String>,
}

impl TokenSet {
    fn parse(response: TokenResponse, now_ms: i64) -> Self {
        let expires_in = response.expires_in.unwrap_or(3600).max(0);
        let scopes = response
            .scope
            .map(|raw| {
                raw.split_whitespace()
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .filter(|scopes| !scopes.is_empty())
            .unwrap_or_else(|| {
                DEFAULT_SCOPES
                    .iter()
                    .map(|scope| scope.to_string())
                    .collect()
            });
        Self {
            access_token: response.access_token,
            refresh_token: response.refresh_token,
            expires_at_ms: now_ms.saturating_add(expires_in.saturating_mul(1000)),
            scopes,
        }
    }
}

fn parse_token_response(status: u16, body: &str, now_ms: i64) -> Result<TokenSet, YoutubeError> {
    if !(200..300).contains(&status) {
        return Err(YoutubeError::Auth(format!(
            "échange de jeton refusé ({status}) : {}",
            summarize_error_body(body)
        )));
    }
    let response: TokenResponse = serde_json::from_str(body)
        .map_err(|error| YoutubeError::Auth(format!("réponse de jeton illisible : {error}")))?;
    Ok(TokenSet::parse(response, now_ms))
}

fn summarize_error_body(body: &str) -> String {
    let parsed: Option<serde_json::Value> = serde_json::from_str(body).ok();
    parsed
        .as_ref()
        .and_then(|value| value.get("error_description"))
        .and_then(serde_json::Value::as_str)
        .or_else(|| {
            parsed
                .as_ref()
                .and_then(|value| value.get("error"))
                .and_then(serde_json::Value::as_str)
        })
        .map(str::to_string)
        .unwrap_or_else(|| body.trim().chars().take(200).collect())
}

/// Échange le code d'autorisation contre des jetons (PKCE).
pub async fn exchange_code(
    http: &reqwest::Client,
    client: &OAuthClient,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
    now_ms: i64,
) -> Result<TokenSet, YoutubeError> {
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("client_id", client.client_id.as_str()),
        ("code_verifier", verifier),
        ("redirect_uri", redirect_uri),
    ];
    if let Some(secret) = client.client_secret.as_deref() {
        form.push(("client_secret", secret));
    }
    let response = http.post(&client.token_uri).form(&form).send().await?;
    let status = response.status().as_u16();
    let body = response.text().await.unwrap_or_default();
    let mut tokens = parse_token_response(status, &body, now_ms)?;
    if tokens
        .refresh_token
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        return Err(YoutubeError::Auth(
            "Google n'a pas renvoyé de refresh token — révoquez l'accès dans votre compte Google puis relancez `glm youtube login`"
                .to_string(),
        ));
    }
    tokens.refresh_token = tokens.refresh_token.map(|value| value.trim().to_string());
    Ok(tokens)
}

/// Rafraîchit un jeton d'accès à partir du refresh token.
pub async fn refresh_access_token(
    http: &reqwest::Client,
    client: &OAuthClient,
    refresh_token: &str,
    now_ms: i64,
) -> Result<TokenSet, YoutubeError> {
    let mut form = vec![
        ("grant_type", "refresh_token"),
        ("client_id", client.client_id.as_str()),
        ("refresh_token", refresh_token),
    ];
    if let Some(secret) = client.client_secret.as_deref() {
        form.push(("client_secret", secret));
    }
    let response = http.post(&client.token_uri).form(&form).send().await?;
    let status = response.status().as_u16();
    let body = response.text().await.unwrap_or_default();
    parse_token_response(status, &body, now_ms)
}

/// Jeton d'accès stocké (dans le Secret Service, jamais en SQLite).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredAccessToken {
    pub access_token: String,
    pub expires_at_ms: i64,
    #[serde(default)]
    pub scopes: Vec<String>,
}

/// Enregistre les jetons dans le Secret Service.
pub fn store_tokens(store: &dyn SecretStore, tokens: &TokenSet) -> Result<(), YoutubeError> {
    if let Some(refresh) = tokens.refresh_token.as_deref() {
        store.set(ACCOUNT_REFRESH, refresh)?;
    }
    let access = StoredAccessToken {
        access_token: tokens.access_token.clone(),
        expires_at_ms: tokens.expires_at_ms,
        scopes: tokens.scopes.clone(),
    };
    store.set(ACCOUNT_ACCESS, &serde_json::to_string(&access)?)?;
    Ok(())
}

/// Supprime tous les secrets YouTube (client OAuth, refresh et access token).
pub fn clear_secrets(store: &dyn SecretStore) -> Result<(), YoutubeError> {
    store.delete(ACCOUNT_REFRESH)?;
    store.delete(ACCOUNT_ACCESS)?;
    store.delete(ACCOUNT_CLIENT)?;
    Ok(())
}

/// Fournisseur de jetons OAuth avec rafraîchissement automatique.
pub struct OAuthTokenProvider {
    http: reqwest::Client,
    client: OAuthClient,
    store: Arc<dyn SecretStore>,
    lock: tokio::sync::Mutex<()>,
}

impl OAuthTokenProvider {
    pub fn new(http: reqwest::Client, client: OAuthClient, store: Arc<dyn SecretStore>) -> Self {
        Self {
            http,
            client,
            store,
            lock: tokio::sync::Mutex::new(()),
        }
    }

    fn load_access(&self) -> Result<Option<StoredAccessToken>, YoutubeError> {
        let Some(raw) = self.store.get(ACCOUNT_ACCESS)? else {
            return Ok(None);
        };
        match serde_json::from_str::<StoredAccessToken>(&raw) {
            Ok(token) => Ok(Some(token)),
            Err(_) => Ok(None),
        }
    }
}

#[async_trait]
impl TokenProvider for OAuthTokenProvider {
    async fn token(&self, force_refresh: bool) -> Result<String, YoutubeError> {
        let _guard = self.lock.lock().await;
        let now = glm_memory::now_ms();
        if !force_refresh {
            if let Some(access) = self.load_access()? {
                if access.expires_at_ms > now.saturating_add(REFRESH_MARGIN_MS) {
                    return Ok(access.access_token);
                }
            }
        }
        let refresh_token = self.store.get(ACCOUNT_REFRESH)?.ok_or_else(|| {
            YoutubeError::NotConnected(
                "refresh token YouTube absent — relancez `glm youtube login --client <fichier.json>`"
                    .to_string(),
            )
        })?;
        let mut refreshed =
            refresh_access_token(&self.http, &self.client, &refresh_token, now).await?;
        refreshed.refresh_token = Some(refresh_token);
        store_tokens(self.store.as_ref(), &refreshed)?;
        Ok(refreshed.access_token)
    }
}

/// Résumé non secret de l'état du stockage pour `glm youtube status`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TokenStatus {
    pub client_present: bool,
    pub refresh_token_present: bool,
    pub access_token_present: bool,
    pub expires_at_ms: Option<i64>,
    pub expired: bool,
    pub scopes: Vec<String>,
}

pub fn token_status(store: &dyn SecretStore, now_ms: i64) -> Result<TokenStatus, YoutubeError> {
    let client_present = store.get(ACCOUNT_CLIENT)?.is_some();
    let refresh_token_present = store.get(ACCOUNT_REFRESH)?.is_some();
    let access = store
        .get(ACCOUNT_ACCESS)?
        .and_then(|raw| serde_json::from_str::<StoredAccessToken>(&raw).ok());
    let (access_token_present, expires_at_ms, expired, scopes) = match access {
        Some(access) => (
            true,
            Some(access.expires_at_ms),
            access.expires_at_ms <= now_ms,
            access.scopes,
        ),
        None => (false, None, true, Vec::new()),
    };
    Ok(TokenStatus {
        client_present,
        refresh_token_present,
        access_token_present,
        expires_at_ms,
        expired,
        scopes,
    })
}

/// Formate l'expiration d'un jeton en heure locale.
pub fn format_expiry(expires_at_ms: i64) -> String {
    DateTime::from_timestamp_millis(expires_at_ms)
        .map(|utc| {
            utc.with_timezone(&Local)
                .format("%d/%m/%Y %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "date inconnue".to_string())
}

/// Paramètres extraits du callback loopback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopbackCallback {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

/// Analyse la cible HTTP (`/?code=...&state=...`) du callback loopback.
pub fn parse_loopback_target(target: &str) -> LoopbackCallback {
    let Ok(url) = Url::parse(&format!("http://127.0.0.1{target}")) else {
        return LoopbackCallback {
            code: None,
            state: None,
            error: Some("invalid_request".into()),
            error_description: Some("URL de callback illisible".into()),
        };
    };
    let mut callback = LoopbackCallback {
        code: None,
        state: None,
        error: None,
        error_description: None,
    };
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "code" => callback.code = Some(value.into_owned()),
            "state" => callback.state = Some(value.into_owned()),
            "error" => callback.error = Some(value.into_owned()),
            "error_description" => callback.error_description = Some(value.into_owned()),
            _ => {}
        }
    }
    callback
}

/// Session de login loopback prête à ouvrir dans le navigateur.
#[derive(Debug)]
pub struct LoopbackSession {
    pub listener: TcpListener,
    pub redirect_uri: String,
    pub state: String,
    pub pkce: PkcePair,
    pub authorization_url: String,
}

/// Prépare le listener loopback et l'URL d'autorisation.
pub async fn begin_loopback_login(client: &OAuthClient) -> Result<LoopbackSession, YoutubeError> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}");
    let state = generate_state();
    let pkce = generate_pkce();
    let authorization_url = authorization_url(
        client,
        &redirect_uri,
        &state,
        &pkce.challenge,
        &DEFAULT_SCOPES,
    )?;
    Ok(LoopbackSession {
        listener,
        redirect_uri,
        state,
        pkce,
        authorization_url,
    })
}

/// Attend le callback loopback et renvoie le code d'autorisation.
pub async fn wait_for_loopback_code(session: LoopbackSession) -> Result<String, YoutubeError> {
    let deadline = Instant::now() + LOGIN_TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(YoutubeError::Auth(
                "délai de connexion Google dépassé (5 minutes)".to_string(),
            ));
        }
        let (mut stream, _) = tokio::time::timeout(remaining, session.listener.accept())
            .await
            .map_err(|_| {
                YoutubeError::Auth("délai de connexion Google dépassé (5 minutes)".to_string())
            })?
            .map_err(YoutubeError::Io)?;
        let mut buffer = [0u8; 8192];
        let read = stream.read(&mut buffer).await.unwrap_or(0);
        let request = String::from_utf8_lossy(&buffer[..read]);
        let first_line = request.lines().next().unwrap_or("");
        let target = first_line.split_whitespace().nth(1).unwrap_or("/");
        let callback = parse_loopback_target(target);
        if callback.code.is_none() && callback.error.is_none() {
            let response =
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = stream.write_all(response.as_bytes()).await;
            continue;
        }
        if let Some(error) = callback.error {
            let detail = callback.error_description.unwrap_or_else(|| error.clone());
            let body = format!(
                "<html><body><h1>Autorisation refusée</h1><p>{}</p></body></html>",
                html_escape(&detail)
            );
            let response = format!(
                "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes()).await;
            return Err(YoutubeError::Auth(format!(
                "autorisation Google refusée : {detail}"
            )));
        }
        if callback.state.as_deref() != Some(session.state.as_str()) {
            let body = "<html><body><h1>État OAuth invalide</h1></body></html>";
            let response = format!(
                "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes()).await;
            return Err(YoutubeError::Auth(
                "paramètre state OAuth invalide — relancez la connexion".to_string(),
            ));
        }
        let body = "<html><body><h1>GLM Desktop : autorisation reçue</h1><p>Vous pouvez fermer cet onglet et revenir dans le terminal.</p></body></html>";
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(response.as_bytes()).await;
        if let Some(code) = callback.code {
            return Ok(code);
        }
        return Err(YoutubeError::Auth(
            "callback Google sans code d'autorisation".to_string(),
        ));
    }
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wiremock::matchers::{body_string_contains, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn memory_store() -> Arc<MemorySecretStore> {
        Arc::new(MemorySecretStore::new())
    }

    #[test]
    fn parses_installed_desktop_client_and_rejects_web_only() {
        let json = r#"{"installed":{"client_id":"cid-1","client_secret":"secret-xyz","auth_uri":"https://accounts.google.com/o/oauth2/v2/auth","token_uri":"https://oauth2.googleapis.com/token","redirect_uris":["http://localhost"]}}"#;
        let client = parse_client_json(json).expect("client");
        assert_eq!(client.client_id, "cid-1");
        assert_eq!(client.client_secret.as_deref(), Some("secret-xyz"));
        assert_eq!(client.token_uri, DEFAULT_TOKEN_URI);

        let web_only = r#"{"web":{"client_id":"cid-2"}}"#;
        let error = parse_client_json(web_only).expect_err("web refusé");
        assert!(error.to_string().contains("installed"));
        assert!(parse_client_json("{").is_err());
    }

    #[test]
    fn pkce_and_authorization_url_use_s256_and_expected_scopes() {
        let client = OAuthClient {
            client_id: "cid".into(),
            client_secret: None,
            auth_uri: DEFAULT_AUTH_URI.into(),
            token_uri: DEFAULT_TOKEN_URI.into(),
        };
        let pkce = generate_pkce();
        assert!(pkce.verifier.len() >= 43 && pkce.verifier.len() <= 128);
        assert!(!pkce.challenge.contains('='));
        let url = authorization_url(
            &client,
            "http://127.0.0.1:4321",
            "state-1",
            &pkce.challenge,
            &DEFAULT_SCOPES,
        )
        .expect("url");
        let parsed = Url::parse(&url).expect("parse");
        let pairs: HashMap<String, String> = parsed.query_pairs().into_owned().collect();
        assert_eq!(pairs.get("response_type").map(String::as_str), Some("code"));
        assert_eq!(
            pairs.get("code_challenge_method").map(String::as_str),
            Some("S256")
        );
        assert_eq!(
            pairs.get("access_type").map(String::as_str),
            Some("offline")
        );
        assert_eq!(pairs.get("prompt").map(String::as_str), Some("consent"));
        let scope = pairs.get("scope").cloned().unwrap_or_default();
        assert!(scope.contains("youtube.upload"));
        assert!(scope.contains("youtube.force-ssl"));
        assert!(scope.contains("yt-analytics.readonly"));
        assert!(!scope.contains("monetary"));
    }

    #[test]
    fn loopback_callback_parser_handles_code_state_and_errors() {
        let ok = parse_loopback_target("/?code=4%2F0abc&state=xyz");
        assert_eq!(ok.code.as_deref(), Some("4/0abc"));
        assert_eq!(ok.state.as_deref(), Some("xyz"));
        assert!(ok.error.is_none());
        let denied = parse_loopback_target("/?error=access_denied&error_description=refus%C3%A9");
        assert_eq!(denied.error.as_deref(), Some("access_denied"));
        assert_eq!(denied.error_description.as_deref(), Some("refusé"));
    }

    #[tokio::test]
    async fn exchanges_code_and_refreshes_token_against_mock() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/token"))
            .and(body_string_contains("grant_type=authorization_code"))
            .and(body_string_contains("code_verifier=verifier-123"))
            .and(body_string_contains("code=code-abc"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "access_token": "access-1",
                "expires_in": 3600,
                "refresh_token": "refresh-1",
                "scope": "https://www.googleapis.com/auth/youtube.upload"
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/token"))
            .and(body_string_contains("grant_type=refresh_token"))
            .and(body_string_contains("refresh_token=refresh-1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "access_token": "access-2",
                "expires_in": 3600
            })))
            .expect(1)
            .mount(&server)
            .await;
        let client = OAuthClient {
            client_id: "cid".into(),
            client_secret: Some("secret".into()),
            auth_uri: DEFAULT_AUTH_URI.into(),
            token_uri: format!("{}/token", server.uri()),
        };
        let http = reqwest::Client::new();
        let tokens = exchange_code(
            &http,
            &client,
            "code-abc",
            "verifier-123",
            "http://127.0.0.1:4321",
            1_000_000,
        )
        .await
        .expect("exchange");
        assert_eq!(tokens.access_token, "access-1");
        assert_eq!(tokens.refresh_token.as_deref(), Some("refresh-1"));
        assert_eq!(tokens.expires_at_ms, 1_000_000 + 3_600_000);

        let refreshed = refresh_access_token(&http, &client, "refresh-1", 2_000_000)
            .await
            .expect("refresh");
        assert_eq!(refreshed.access_token, "access-2");
        assert_eq!(refreshed.expires_at_ms, 2_000_000 + 3_600_000);
        assert!(refreshed.refresh_token.is_none());
    }

    #[tokio::test]
    async fn token_provider_refreshes_expired_access_token_and_keeps_secrets_in_store() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/token"))
            .and(body_string_contains("grant_type=refresh_token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "access_token": "fresh-access",
                "expires_in": 3600
            })))
            .expect(2)
            .mount(&server)
            .await;
        let store = memory_store();
        let client = OAuthClient {
            client_id: "cid".into(),
            client_secret: Some("client-secret-value".into()),
            auth_uri: DEFAULT_AUTH_URI.into(),
            token_uri: format!("{}/token", server.uri()),
        };
        store
            .set(
                ACCOUNT_CLIENT,
                &serde_json::to_string(&client).expect("json"),
            )
            .expect("client");
        store
            .set(ACCOUNT_REFRESH, "refresh-secret-value")
            .expect("refresh");
        store
            .set(
                ACCOUNT_ACCESS,
                &serde_json::to_string(&StoredAccessToken {
                    access_token: "expired-access".into(),
                    expires_at_ms: 0,
                    scopes: Vec::new(),
                })
                .expect("json"),
            )
            .expect("access");
        let provider = OAuthTokenProvider::new(reqwest::Client::new(), client, store.clone());
        let token = provider.token(false).await.expect("token");
        assert_eq!(token, "fresh-access");
        let stored = store.get(ACCOUNT_ACCESS).expect("read").expect("present");
        assert!(stored.contains("fresh-access"));
        // Force refresh force un deuxième appel au endpoint de rafraîchissement.
        let forced = provider.token(true).await.expect("force");
        assert_eq!(forced, "fresh-access");

        let status = token_status(store.as_ref(), glm_memory::now_ms()).expect("status");
        assert!(status.client_present);
        assert!(status.refresh_token_present);
        assert!(status.access_token_present);
        assert!(!status.expired);
    }

    #[tokio::test]
    async fn secrets_never_land_in_sqlite_metadata() {
        let directory = tempfile::tempdir().expect("tempdir");
        let db_path = directory.path().join("glm.db");
        let store = memory_store();
        let client = OAuthClient {
            client_id: "client-id-test".into(),
            client_secret: Some("super-client-secret-value".into()),
            auth_uri: DEFAULT_AUTH_URI.into(),
            token_uri: DEFAULT_TOKEN_URI.into(),
        };
        store
            .set(
                ACCOUNT_CLIENT,
                &serde_json::to_string(&client).expect("json"),
            )
            .expect("client");
        let tokens = TokenSet {
            access_token: "super-access-token-value".into(),
            refresh_token: Some("super-refresh-token-value".into()),
            expires_at_ms: 9_999_999_999_999,
            scopes: DEFAULT_SCOPES
                .iter()
                .map(|scope| scope.to_string())
                .collect(),
        };
        store_tokens(store.as_ref(), &tokens).expect("tokens");
        let db = glm_memory::Db::open(&db_path).expect("db");
        db.save_youtube_account("UC1", "Chaîne test", &tokens.scopes, 1_700_000_000_000)
            .expect("account");
        let raw = std::fs::read(&db_path).expect("read db");
        let text = String::from_utf8_lossy(&raw);
        for secret in [
            "super-client-secret-value",
            "super-access-token-value",
            "super-refresh-token-value",
        ] {
            assert!(
                !text.contains(secret),
                "secret trouvé dans la base SQLite : {secret}"
            );
        }
        let account = db.get_youtube_account().expect("account").expect("present");
        assert_eq!(account.channel_id, "UC1");
        assert_eq!(account.title, "Chaîne test");
    }

    #[test]
    fn logout_clears_all_secrets() {
        let store = memory_store();
        store.set(ACCOUNT_CLIENT, "{}").expect("client");
        store.set(ACCOUNT_REFRESH, "r").expect("refresh");
        store.set(ACCOUNT_ACCESS, "a").expect("access");
        clear_secrets(store.as_ref()).expect("clear");
        assert!(!store.contains(ACCOUNT_CLIENT));
        assert!(!store.contains(ACCOUNT_REFRESH));
        assert!(!store.contains(ACCOUNT_ACCESS));
    }
}
