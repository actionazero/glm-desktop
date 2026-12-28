//! Connecteurs applicatifs de GLM Desktop.
//!
//! Ce crate ne touche jamais au Secret Service : il reçoit un jeton déjà
//! résolu par l'application. Il ne journalise jamais les secrets.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const OAUTH_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    #[error("réseau : {0}")]
    Network(String),
    #[error("authentification requise")]
    NeedsAuth,
    #[error("réponse invalide : {0}")]
    Invalid(String),
    #[error("entrée/sortie : {0}")]
    Io(#[from] std::io::Error),
    #[error("opération refusée : {0}")]
    Denied(String),
    #[error("limite de requêtes atteinte (réessayer dans {0} s)")]
    RateLimit(u64),
}

impl ConnectError {
    /// Code stable pour l'UI i18n et la télémétrie locale.
    pub fn code(&self) -> &'static str {
        match self {
            ConnectError::Network(_) => "network",
            ConnectError::NeedsAuth => "auth",
            ConnectError::Invalid(_) => "api",
            ConnectError::Io(_) => "io",
            ConnectError::Denied(_) => "denied",
            ConnectError::RateLimit(_) => "rate_limit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConnectorId {
    Telegram,
    Whatsapp,
    Discord,
    Matrix,
    Gmail,
    GoogleCalendar,
    Imap,
    Outlook,
    Notion,
    Github,
    Slack,
    Forgejo,
    Gitlab,
    Linear,
    Nextcloud,
    Rss,
}

impl ConnectorId {
    pub const ALL: [ConnectorId; 16] = [
        ConnectorId::Telegram,
        ConnectorId::Whatsapp,
        ConnectorId::Discord,
        ConnectorId::Matrix,
        ConnectorId::Gmail,
        ConnectorId::GoogleCalendar,
        ConnectorId::Imap,
        ConnectorId::Outlook,
        ConnectorId::Notion,
        ConnectorId::Github,
        ConnectorId::Slack,
        ConnectorId::Forgejo,
        ConnectorId::Gitlab,
        ConnectorId::Linear,
        ConnectorId::Nextcloud,
        ConnectorId::Rss,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ConnectorId::Telegram => "telegram",
            ConnectorId::Whatsapp => "whatsapp",
            ConnectorId::Discord => "discord",
            ConnectorId::Matrix => "matrix",
            ConnectorId::Gmail => "gmail",
            ConnectorId::GoogleCalendar => "google-calendar",
            ConnectorId::Imap => "imap",
            ConnectorId::Outlook => "outlook",
            ConnectorId::Notion => "notion",
            ConnectorId::Github => "github",
            ConnectorId::Slack => "slack",
            ConnectorId::Forgejo => "forgejo",
            ConnectorId::Gitlab => "gitlab",
            ConnectorId::Linear => "linear",
            ConnectorId::Nextcloud => "nextcloud",
            ConnectorId::Rss => "rss",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.as_str() == value)
    }

    pub fn label(self) -> &'static str {
        match self {
            ConnectorId::Telegram => "Telegram",
            ConnectorId::Whatsapp => "WhatsApp",
            ConnectorId::Discord => "Discord",
            ConnectorId::Matrix => "Matrix",
            ConnectorId::Gmail => "Gmail",
            ConnectorId::GoogleCalendar => "Google Calendar",
            ConnectorId::Imap => "IMAP / SMTP",
            ConnectorId::Outlook => "Outlook / M365",
            ConnectorId::Notion => "Notion",
            ConnectorId::Github => "GitHub",
            ConnectorId::Slack => "Slack",
            ConnectorId::Forgejo => "Forgejo",
            ConnectorId::Gitlab => "GitLab",
            ConnectorId::Linear => "Linear",
            ConnectorId::Nextcloud => "Nextcloud",
            ConnectorId::Rss => "RSS / Atom",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            ConnectorId::Telegram => "send",
            ConnectorId::Whatsapp => "message-circle",
            ConnectorId::Discord => "gamepad-2",
            ConnectorId::Matrix => "grid-3x3",
            ConnectorId::Gmail => "mail",
            ConnectorId::GoogleCalendar => "calendar",
            ConnectorId::Imap => "inbox",
            ConnectorId::Outlook => "mail-check",
            ConnectorId::Notion => "file-text",
            ConnectorId::Github => "github",
            ConnectorId::Slack => "hash",
            ConnectorId::Forgejo => "git-branch",
            ConnectorId::Gitlab => "git-branch",
            ConnectorId::Linear => "list",
            ConnectorId::Nextcloud => "file-text",
            ConnectorId::Rss => "rss",
        }
    }

    pub fn category(self) -> Category {
        match self {
            ConnectorId::Telegram
            | ConnectorId::Whatsapp
            | ConnectorId::Discord
            | ConnectorId::Matrix => Category::Messaging,
            ConnectorId::Gmail
            | ConnectorId::GoogleCalendar
            | ConnectorId::Imap
            | ConnectorId::Outlook => Category::EmailCalendar,
            ConnectorId::Notion
            | ConnectorId::Github
            | ConnectorId::Slack
            | ConnectorId::Forgejo
            | ConnectorId::Gitlab
            | ConnectorId::Linear
            | ConnectorId::Nextcloud
            | ConnectorId::Rss => Category::Productivity,
        }
    }

    pub fn auth(self) -> AuthKind {
        match self {
            ConnectorId::Gmail
            | ConnectorId::GoogleCalendar
            | ConnectorId::Outlook
            | ConnectorId::Notion => AuthKind::OAuth2,
            ConnectorId::Imap | ConnectorId::Nextcloud => AuthKind::Password,
            ConnectorId::Whatsapp => AuthKind::Gateway,
            ConnectorId::Rss => AuthKind::None,
            _ => AuthKind::Token,
        }
    }

    pub fn capabilities(self) -> &'static [Capability] {
        use Capability::*;
        match self {
            ConnectorId::Telegram | ConnectorId::Discord | ConnectorId::Matrix => {
                &[ReadMessages, SendMessage, ListChannels]
            }
            ConnectorId::Whatsapp => &[ReadMessages, SendMessage, ListChannels],
            ConnectorId::Slack => &[ReadMessages, SendMessage, ListChannels],
            ConnectorId::Gmail => &[ReadMessages, SendMessage],
            ConnectorId::GoogleCalendar => &[ReadEvents, CreateEvent],
            ConnectorId::Imap => &[ReadMessages, SendMessage, ListChannels],
            ConnectorId::Outlook => &[ReadMessages, SendMessage, ReadEvents],
            ConnectorId::Notion => &[SearchNotes, ReadNote, CreatePage],
            ConnectorId::Github => &[ListRepos, ReadIssues, CreateIssue],
            ConnectorId::Forgejo | ConnectorId::Gitlab => &[ListRepos, ReadIssues, CreateIssue],
            ConnectorId::Linear => &[ReadIssues, CreateIssue],
            ConnectorId::Nextcloud => &[SearchNotes, ReadNote, CreateNote],
            ConnectorId::Rss => &[ReadFeed],
        }
    }

    pub fn default_base_url(self) -> Option<&'static str> {
        match self {
            ConnectorId::Telegram => Some("https://api.telegram.org"),
            ConnectorId::Discord => Some("https://discord.com/api/v10"),
            ConnectorId::Slack => Some("https://slack.com/api"),
            ConnectorId::Gmail => Some("https://gmail.googleapis.com"),
            ConnectorId::GoogleCalendar => Some("https://www.googleapis.com"),
            ConnectorId::Outlook => Some("https://graph.microsoft.com/v1.0"),
            ConnectorId::Notion => Some("https://api.notion.com/v1"),
            ConnectorId::Github => Some("https://api.github.com"),
            ConnectorId::Matrix => Some("https://matrix.org"),
            ConnectorId::Gitlab => Some("https://gitlab.com"),
            ConnectorId::Linear => Some("https://api.linear.app"),
            ConnectorId::Forgejo
            | ConnectorId::Nextcloud
            | ConnectorId::Imap
            | ConnectorId::Whatsapp
            | ConnectorId::Rss => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    Messaging,
    EmailCalendar,
    Productivity,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Messaging => "messaging",
            Category::EmailCalendar => "email-calendar",
            Category::Productivity => "productivity",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuthKind {
    OAuth2,
    Token,
    Password,
    Gateway,
    None,
}

impl AuthKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AuthKind::OAuth2 => "oauth2",
            AuthKind::Token => "token",
            AuthKind::Password => "password",
            AuthKind::Gateway => "gateway",
            AuthKind::None => "none",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    ReadMessages,
    SendMessage,
    ListChannels,
    ReadEvents,
    CreateEvent,
    SearchNotes,
    ReadNote,
    AppendNote,
    ListRepos,
    ReadIssues,
    CreateIssue,
    CreatePage,
    CreateNote,
    ReadFeed,
}

impl Capability {
    pub fn as_str(self) -> &'static str {
        match self {
            Capability::ReadMessages => "read_messages",
            Capability::SendMessage => "send_message",
            Capability::ListChannels => "list_channels",
            Capability::ReadEvents => "read_events",
            Capability::CreateEvent => "create_event",
            Capability::SearchNotes => "search_notes",
            Capability::ReadNote => "read_note",
            Capability::AppendNote => "append_note",
            Capability::ListRepos => "list_repos",
            Capability::ReadIssues => "read_issues",
            Capability::CreateIssue => "create_issue",
            Capability::CreatePage => "create_page",
            Capability::CreateNote => "create_note",
            Capability::ReadFeed => "read_feed",
        }
    }

    pub fn requires_approval(self) -> bool {
        matches!(
            self,
            Capability::SendMessage
                | Capability::CreateEvent
                | Capability::AppendNote
                | Capability::CreateIssue
                | Capability::CreatePage
                | Capability::CreateNote
        )
    }
}

/// Configuration non secrète persistée en SQLite.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorConfig {
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub extra: BTreeMap<String, String>,
}

/// Jeton (ou mot de passe IMAP) stocké uniquement dans le Secret Service.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredToken {
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub expires_at: Option<i64>,
    #[serde(default)]
    pub password: Option<String>,
}

impl StoredToken {
    pub fn bearer(token: &str) -> Self {
        Self {
            access_token: token.to_string(),
            ..Self::default()
        }
    }
    pub fn password(value: &str) -> Self {
        Self {
            password: Some(value.to_string()),
            ..Self::default()
        }
    }
    pub fn secret(&self) -> &str {
        self.password
            .as_deref()
            .filter(|value| !value.is_empty())
            .unwrap_or(&self.access_token)
    }
    pub fn is_empty(&self) -> bool {
        self.access_token.is_empty() && self.password.as_deref().unwrap_or("").is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConnectionState {
    Connected,
    NeedsAuth,
    Error,
    Disabled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionStatus {
    pub state: ConnectionState,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorInfo {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub category: Category,
    pub auth: AuthKind,
    pub capabilities: Vec<String>,
    pub default_base_url: Option<String>,
    pub oauth_supported: bool,
}

pub fn connector_info(id: ConnectorId) -> ConnectorInfo {
    ConnectorInfo {
        id: id.as_str().to_string(),
        label: id.label().to_string(),
        icon: id.icon().to_string(),
        category: id.category(),
        auth: id.auth(),
        capabilities: id
            .capabilities()
            .iter()
            .map(|capability| capability.as_str().to_string())
            .collect(),
        default_base_url: id.default_base_url().map(str::to_string),
        oauth_supported: oauth_provider(id).is_some(),
    }
}

pub fn connector_infos() -> Vec<ConnectorInfo> {
    ConnectorId::ALL.into_iter().map(connector_info).collect()
}

/// Limiteur conservateur : au plus un appel toutes les 2 secondes par service.
#[derive(Debug)]
pub struct RateLimiter {
    last: tokio::sync::Mutex<Option<Instant>>,
    interval: Duration,
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self {
            last: tokio::sync::Mutex::new(None),
            interval: Duration::from_secs(2),
        }
    }
}

impl RateLimiter {
    pub fn with_interval(interval: Duration) -> Self {
        Self {
            last: tokio::sync::Mutex::new(None),
            interval,
        }
    }

    pub async fn wait(&self) {
        let mut last = self.last.lock().await;
        if let Some(previous) = *last {
            let elapsed = previous.elapsed();
            if elapsed < self.interval {
                tokio::time::sleep(self.interval - elapsed).await;
            }
        }
        *last = Some(Instant::now());
    }
}

// ---- OAuth2 ------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct OAuthProvider {
    pub authorize_url: String,
    pub token_url: String,
    pub scope: String,
    pub extra_auth: Vec<(String, String)>,
}

pub fn oauth_provider(id: ConnectorId) -> Option<OAuthProvider> {
    match id {
        ConnectorId::Gmail => Some(OAuthProvider {
            authorize_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            scope: "https://www.googleapis.com/auth/gmail.modify".into(),
            extra_auth: vec![
                ("access_type".into(), "offline".into()),
                ("prompt".into(), "consent".into()),
            ],
        }),
        ConnectorId::GoogleCalendar => Some(OAuthProvider {
            authorize_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            scope: "https://www.googleapis.com/auth/calendar.events".into(),
            extra_auth: vec![
                ("access_type".into(), "offline".into()),
                ("prompt".into(), "consent".into()),
            ],
        }),
        ConnectorId::Outlook => Some(OAuthProvider {
            authorize_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize".into(),
            token_url: "https://login.microsoftonline.com/common/oauth2/v2.0/token".into(),
            scope: "offline_access Mail.Read Calendars.Read".into(),
            extra_auth: vec![],
        }),
        ConnectorId::Notion => Some(OAuthProvider {
            authorize_url: "https://api.notion.com/v1/oauth/authorize".into(),
            token_url: "https://api.notion.com/v1/oauth/token".into(),
            scope: String::new(),
            extra_auth: vec![("owner".into(), "user".into())],
        }),
        ConnectorId::Github => Some(OAuthProvider {
            authorize_url: "https://github.com/login/oauth/authorize".into(),
            token_url: "https://github.com/login/oauth/access_token".into(),
            scope: "repo read:user".into(),
            extra_auth: vec![],
        }),
        ConnectorId::Slack => Some(OAuthProvider {
            authorize_url: "https://slack.com/oauth/v2/authorize".into(),
            token_url: "https://slack.com/api/oauth.v2.access".into(),
            scope: "channels:read channels:history chat:write".into(),
            extra_auth: vec![],
        }),
        _ => None,
    }
}

pub fn pkce_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

pub fn pkce_verifier() -> String {
    let seed = format!(
        "{}-{}-{}",
        std::process::id(),
        glm_now(),
        std::env::var("USER").unwrap_or_default()
    );
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(seed.as_bytes()))
}

fn glm_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

pub fn authorize_url(
    provider: &OAuthProvider,
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
) -> String {
    let mut url = format!(
        "{}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&code_challenge={}&code_challenge_method=S256",
        provider.authorize_url,
        urlencoding::encode(client_id),
        urlencoding::encode(redirect_uri),
        urlencoding::encode(&provider.scope),
        urlencoding::encode(state),
        urlencoding::encode(code_challenge),
    );
    for (key, value) in &provider.extra_auth {
        url.push('&');
        url.push_str(&urlencoding::encode(key));
        url.push('=');
        url.push_str(&urlencoding::encode(value));
    }
    url
}

pub fn exchange_code(
    provider: &OAuthProvider,
    client_id: &str,
    client_secret: &str,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Result<StoredToken, ConnectError> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|error| ConnectError::Network(error.to_string()))?;
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("client_id", client_id),
        ("client_secret", client_secret),
        ("redirect_uri", redirect_uri),
        ("code_verifier", verifier),
    ];
    if provider.authorize_url.contains("notion") {
        form.retain(|(key, _)| *key != "grant_type");
        form.push(("grant_type", "authorization_code"));
    }
    let response = client
        .post(&provider.token_url)
        .header("Accept", "application/json")
        .form(&form)
        .send()
        .map_err(|error| ConnectError::Network(error.to_string()))?;
    let status = response.status();
    let payload: Value = response
        .json()
        .map_err(|error| ConnectError::Invalid(error.to_string()))?;
    if !status.is_success() {
        return Err(ConnectError::Invalid(format!(
            "échange du code refusé ({status}) : {}",
            payload
                .get("error_description")
                .or_else(|| payload.get("error"))
                .and_then(Value::as_str)
                .unwrap_or("réponse inconnue")
        )));
    }
    let access = payload
        .get("access_token")
        .and_then(Value::as_str)
        .ok_or_else(|| ConnectError::Invalid("access_token manquant".into()))?;
    Ok(StoredToken {
        access_token: access.to_string(),
        refresh_token: payload
            .get("refresh_token")
            .and_then(Value::as_str)
            .map(str::to_string),
        expires_at: payload
            .get("expires_in")
            .and_then(Value::as_u64)
            .map(|seconds| glm_now() + seconds as i64 * 1000),
        password: None,
    })
}

/// Flux loopback complet et bloquant (tests, ou commande Tauri en tâche de fond).
pub fn oauth_loopback(
    provider: &OAuthProvider,
    client_id: &str,
    client_secret: &str,
    open_browser: bool,
) -> Result<StoredToken, ConnectError> {
    oauth_loopback_with(provider, client_id, client_secret, |url| {
        if open_browser {
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        } else {
            eprintln!("GLM_CONNECT_OAUTH_URL={url}");
        }
    })
}

/// Variante testable : `opener` reçoit l'URL d'autorisation.
pub fn oauth_loopback_with<F>(
    provider: &OAuthProvider,
    client_id: &str,
    client_secret: &str,
    opener: F,
) -> Result<StoredToken, ConnectError>
where
    F: FnOnce(&str),
{
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    let state = pkce_verifier();
    let verifier = pkce_verifier();
    let url = authorize_url(
        provider,
        client_id,
        &redirect_uri,
        &state,
        &pkce_challenge(&verifier),
    );
    opener(&url);

    let started = Instant::now();
    let mut stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if started.elapsed() >= OAUTH_TIMEOUT {
                    return Err(ConnectError::Invalid("délai OAuth dépassé".into()));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(error) => return Err(ConnectError::Io(error)),
        }
    };
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut buffer = [0u8; 8192];
    let read = stream.read(&mut buffer)?;
    let request = String::from_utf8_lossy(&buffer[..read]).to_string();
    let line = request.lines().next().unwrap_or_default();
    let path = line.split_whitespace().nth(1).unwrap_or_default();
    let query = path.split_once('?').map(|(_, query)| query).unwrap_or("");
    let mut code = None;
    let mut returned_state = None;
    let mut error = None;
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let value = urlencoding::decode(value)
            .map(|value| value.into_owned())
            .unwrap_or_default();
        match key {
            "code" => code = Some(value),
            "state" => returned_state = Some(value),
            "error" => error = Some(value),
            _ => {}
        }
    }
    let body = if error.is_some() {
        "<h2>Connexion refusée</h2><p>Vous pouvez fermer cet onglet.</p>"
    } else if code.is_some() && returned_state.as_deref() == Some(state.as_str()) {
        "<h2>Connexion réussie</h2><p>Vous pouvez fermer cet onglet et revenir à GLM Desktop.</p>"
    } else {
        "<h2>Réponse invalide</h2><p>Vous pouvez fermer cet onglet.</p>"
    };
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());

    if let Some(error) = error {
        return Err(ConnectError::Denied(error));
    }
    let code = code.ok_or_else(|| ConnectError::Invalid("code OAuth absent".into()))?;
    if returned_state.as_deref() != Some(state.as_str()) {
        return Err(ConnectError::Invalid("state OAuth invalide".into()));
    }
    exchange_code(
        provider,
        client_id,
        client_secret,
        &code,
        &redirect_uri,
        &verifier,
    )
}

// ---- Clients HTTP ------------------------------------------------------

pub struct HttpConnection {
    pub id: ConnectorId,
    pub base_url: String,
    pub token: StoredToken,
    pub config: ConnectorConfig,
    pub limiter: RateLimiter,
}

fn http_client() -> Result<reqwest::Client, ConnectError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .user_agent("GLM-Desktop/1.7 (connections)")
        .build()
        .map_err(|error| ConnectError::Network(error.to_string()))
}

fn identity_from_ping(id: ConnectorId, value: &Value) -> Option<String> {
    let nested = value.get("result").unwrap_or(value);
    let text = |pointer: &str| {
        nested
            .pointer(pointer)
            .or_else(|| value.pointer(pointer))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(str::to_string)
    };
    if id == ConnectorId::Linear {
        return value
            .pointer("/data/viewer/name")
            .or_else(|| value.pointer("/data/viewer/email"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(str::to_string);
    }
    if id == ConnectorId::Nextcloud {
        return value
            .pointer("/ocs/data/id")
            .or_else(|| value.pointer("/ocs/data/displayname"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(str::to_string);
    }
    match id {
        ConnectorId::Telegram => text("/username")
            .map(|username| format!("@{username}"))
            .or_else(|| text("/first_name")),
        ConnectorId::Github => text("/login"),
        ConnectorId::Forgejo => text("/login").or_else(|| text("/username")),
        ConnectorId::Gitlab => text("/username").or_else(|| text("/name")),
        ConnectorId::Discord => text("/username"),
        ConnectorId::Slack => text("/user"),
        ConnectorId::Matrix => text("/user_id"),
        ConnectorId::Gmail => text("/emailAddress"),
        ConnectorId::Outlook => text("/userPrincipalName")
            .or_else(|| text("/mail"))
            .or_else(|| text("/displayName")),
        ConnectorId::Notion => text("/bot/owner/user/name")
            .or_else(|| text("/name"))
            .or_else(|| text("/id")),
        _ => text("/name").or_else(|| text("/id")),
    }
}

impl HttpConnection {
    pub fn new(id: ConnectorId, config: &ConnectorConfig, token: StoredToken) -> Self {
        let base_url = if config.base_url.trim().is_empty() {
            id.default_base_url().unwrap_or_default().to_string()
        } else if id == ConnectorId::Rss {
            // Un flux peut légitimement se terminer par « / » : on conserve l'URL telle quelle.
            config.base_url.trim().to_string()
        } else {
            config.base_url.trim_end_matches('/').to_string()
        };
        Self {
            id,
            base_url,
            token,
            config: config.clone(),
            limiter: RateLimiter::default(),
        }
    }

    fn bearer(&self) -> Result<&str, ConnectError> {
        if self.token.secret().is_empty() {
            return Err(ConnectError::NeedsAuth);
        }
        Ok(self.token.secret())
    }

    async fn request(
        &self,
        method: reqwest::Method,
        url: &str,
        body: Option<Value>,
    ) -> Result<Value, ConnectError> {
        self.limiter.wait().await;
        let client = http_client()?;
        let mut request = client.request(method, url);
        match self.id {
            ConnectorId::Notion => {
                request = request
                    .header("Authorization", format!("Bearer {}", self.bearer()?))
                    .header("Notion-Version", "2022-06-28");
            }
            ConnectorId::Forgejo => {
                request = request.header("Authorization", format!("token {}", self.bearer()?));
            }
            ConnectorId::Gitlab => {
                request = request.header("PRIVATE-TOKEN", self.bearer()?);
            }
            ConnectorId::Linear => {
                request = request.header("Authorization", self.bearer()?);
            }
            ConnectorId::Nextcloud => {
                let credentials = format!("{}:{}", self.config.username.trim(), self.bearer()?);
                let encoded = base64::engine::general_purpose::STANDARD.encode(credentials);
                request = request
                    .header("Authorization", format!("Basic {encoded}"))
                    .header("OCS-APIRequest", "true");
            }
            _ => {
                if !self.token.secret().is_empty() {
                    request =
                        request.header("Authorization", format!("Bearer {}", self.token.secret()));
                }
            }
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request
            .send()
            .await
            .map_err(|error| ConnectError::Network(error.to_string()))?;
        let status = response.status();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<u64>().ok());
        let text = response
            .text()
            .await
            .map_err(|error| ConnectError::Network(error.to_string()))?;
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(ConnectError::NeedsAuth);
        }
        if status.as_u16() == 429 {
            return Err(ConnectError::RateLimit(
                retry_after.unwrap_or(60).clamp(1, 900),
            ));
        }
        if !status.is_success() {
            return Err(ConnectError::Invalid(format!(
                "HTTP {status} : {}",
                text.chars().take(400).collect::<String>()
            )));
        }
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&text)
            .or(Ok::<Value, serde_json::Error>(Value::String(text)))
            .map_err(|error| ConnectError::Invalid(error.to_string()))
    }

    async fn get(&self, path: &str) -> Result<Value, ConnectError> {
        self.request(
            reqwest::Method::GET,
            &format!("{}{}", self.base_url, path),
            None,
        )
        .await
    }

    async fn post(&self, path: &str, body: Value) -> Result<Value, ConnectError> {
        self.request(
            reqwest::Method::POST,
            &format!("{}{}", self.base_url, path),
            Some(body),
        )
        .await
    }

    async fn put(&self, path: &str, body: Value) -> Result<Value, ConnectError> {
        self.request(
            reqwest::Method::PUT,
            &format!("{}{}", self.base_url, path),
            Some(body),
        )
        .await
    }

    pub async fn ping(&self) -> Result<Option<String>, ConnectError> {
        let value = match self.id {
            ConnectorId::Telegram => self.get(&format!("/bot{}/getMe", self.bearer()?)).await?,
            ConnectorId::Github => self.get("/user").await?,
            ConnectorId::Discord => self.get("/users/@me").await?,
            ConnectorId::Slack => self.post("/auth.test", json!({})).await?,
            ConnectorId::Matrix => self.get("/_matrix/client/v3/account/whoami").await?,
            ConnectorId::Gmail => self.get("/gmail/v1/users/me/profile").await?,
            ConnectorId::GoogleCalendar => self.get("/calendar/v3/users/me/calendarList").await?,
            ConnectorId::Outlook => self.get("/me").await?,
            ConnectorId::Notion => self.get("/users/me").await?,
            ConnectorId::Forgejo => self.get("/api/v1/user").await?,
            ConnectorId::Gitlab => self.get("/api/v4/user").await?,
            ConnectorId::Linear => {
                self.post(
                    "/graphql",
                    json!({ "query": "query { viewer { id name email } }" }),
                )
                .await?
            }
            ConnectorId::Nextcloud => self.get("/ocs/v2.php/cloud/user?format=json").await?,
            ConnectorId::Imap => return Err(ConnectError::Denied("IMAP géré séparément".into())),
            ConnectorId::Whatsapp => {
                return Err(ConnectError::Denied(
                    "WhatsApp géré par la passerelle".into(),
                ))
            }
            ConnectorId::Rss => return Err(ConnectError::Denied("RSS géré séparément".into())),
        };
        Ok(identity_from_ping(self.id, &value))
    }

    pub async fn execute(
        &self,
        capability: Capability,
        args: &Value,
    ) -> Result<String, ConnectError> {
        let text = |args: &Value, key: &str| -> String {
            args.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let channel = |args: &Value| -> String {
            ["channel", "chat_id", "to"]
                .iter()
                .find_map(|key| args.get(*key).and_then(Value::as_str))
                .unwrap_or("")
                .to_string()
        };
        let recipient = |args: &Value| -> String {
            ["to", "channel", "chat_id"]
                .iter()
                .find_map(|key| args.get(*key).and_then(Value::as_str))
                .unwrap_or("")
                .to_string()
        };
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(10)
            .clamp(1, 50);
        let value = match (self.id, capability) {
            (ConnectorId::Telegram, Capability::ReadMessages) => {
                let offset = args
                    .get("offset")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    .max(0);
                let timeout = args
                    .get("timeout")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    .min(50);
                let allowed = urlencoding::encode("[\"message\"]");
                let offset_part = if offset > 0 {
                    format!("&offset={offset}")
                } else {
                    String::new()
                };
                self.get(&format!(
                    "/bot{}/getUpdates?limit={limit}&timeout={timeout}{offset_part}&allowed_updates={allowed}",
                    self.bearer()?
                ))
                .await?
            }
            (ConnectorId::Telegram, Capability::SendMessage) => {
                self.post(
                    &format!("/bot{}/sendMessage", self.bearer()?),
                    json!({ "chat_id": channel(args), "text": text(args, "text") }),
                )
                .await?
            }
            (ConnectorId::Telegram, Capability::ListChannels) => {
                self.get(&format!(
                    "/bot{}/getUpdates?limit={limit}",
                    self.bearer()?
                ))
                .await?
            }
            (ConnectorId::Discord, Capability::ListChannels) => {
                self.get("/users/@me/guilds").await?
            }
            (ConnectorId::Discord, Capability::ReadMessages) => {
                self.get(&format!(
                    "/channels/{}/messages?limit={limit}",
                    channel(args)
                ))
                .await?
            }
            (ConnectorId::Discord, Capability::SendMessage) => {
                self.post(
                    &format!("/channels/{}/messages", channel(args)),
                    json!({ "content": text(args, "text") }),
                )
                .await?
            }
            (ConnectorId::Slack, Capability::ListChannels) => {
                self.post("/conversations.list", json!({ "limit": limit }))
                    .await?
            }
            (ConnectorId::Slack, Capability::ReadMessages) => {
                self.post(
                    "/conversations.history",
                    json!({ "channel": channel(args), "limit": limit }),
                )
                .await?
            }
            (ConnectorId::Slack, Capability::SendMessage) => {
                self.post(
                    "/chat.postMessage",
                    json!({ "channel": channel(args), "text": text(args, "text") }),
                )
                .await?
            }
            (ConnectorId::Matrix, Capability::ListChannels) => {
                self.get("/_matrix/client/v3/joined_rooms").await?
            }
            (ConnectorId::Matrix, Capability::ReadMessages) => {
                self.get(&format!(
                    "/_matrix/client/v3/rooms/{}/messages?dir=b&limit={limit}",
                    channel(args)
                ))
                .await?
            }
            (ConnectorId::Matrix, Capability::SendMessage) => {
                self.put(
                    &format!(
                        "/_matrix/client/v3/rooms/{}/send/m.room.message/{}",
                        channel(args),
                        glm_now()
                    ),
                    json!({ "msgtype": "m.text", "body": text(args, "text") }),
                )
                .await?
            }
            (ConnectorId::Gmail, Capability::ReadMessages) => {
                let query = text(args, "query");
                self.get(&format!(
                    "/gmail/v1/users/me/messages?maxResults={limit}&q={}",
                    urlencoding::encode(&query)
                ))
                .await?
            }
            (ConnectorId::Gmail, Capability::SendMessage) => {
                let mail = format!(
                    "To: {}\r\nSubject: {}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{}",
                    recipient(args),
                    text(args, "subject"),
                    text(args, "text")
                );
                let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD
                    .encode(mail.as_bytes());
                self.post("/gmail/v1/users/me/messages/send", json!({ "raw": raw }))
                    .await?
            }
            (ConnectorId::GoogleCalendar, Capability::ReadEvents) => {
                self.get(&format!(
                    "/calendar/v3/calendars/primary/events?maxResults={limit}&singleEvents=true&orderBy=startTime"
                ))
                .await?
            }
            (ConnectorId::GoogleCalendar, Capability::CreateEvent) => {
                self.post(
                    "/calendar/v3/calendars/primary/events",
                    json!({
                        "summary": text(args, "title"),
                        "start": { "dateTime": text(args, "start") },
                        "end": { "dateTime": text(args, "end") }
                    }),
                )
                .await?
            }
            (ConnectorId::Outlook, Capability::ReadMessages) => {
                self.get(&format!("/me/messages?$top={limit}")).await?
            }
            (ConnectorId::Outlook, Capability::ReadEvents) => {
                self.get(&format!("/me/events?$top={limit}")).await?
            }
            (ConnectorId::Outlook, Capability::SendMessage) => {
                self.post(
                    "/me/sendMail",
                    json!({ "message": {
                        "subject": text(args, "subject"),
                        "body": { "contentType": "Text", "content": text(args, "text") },
                        "toRecipients": [{ "emailAddress": { "address": recipient(args) } }]
                    }}),
                )
                .await?
            }
            (ConnectorId::Notion, Capability::SearchNotes) => {
                self.post("/search", json!({ "query": text(args, "query") }))
                    .await?
            }
            (ConnectorId::Notion, Capability::ReadNote) => {
                self.get(&format!(
                    "/blocks/{}/children",
                    text(args, "id")
                ))
                .await?
            }
            (ConnectorId::Notion, Capability::CreatePage) => {
                self.post(
                    "/pages",
                    json!({
                        "parent": { "page_id": text(args, "parent") },
                        "properties": {
                            "title": { "title": [{ "text": { "content": text(args, "title") } }] }
                        }
                    }),
                )
                .await?
            }
            (ConnectorId::Github, Capability::ListRepos) => {
                self.get(&format!("/user/repos?per_page={limit}")).await?
            }
            (ConnectorId::Github, Capability::ReadIssues) => {
                self.get(&format!(
                    "/repos/{}/issues?per_page={limit}",
                    text(args, "repo")
                ))
                .await?
            }
            (ConnectorId::Github, Capability::CreateIssue) => {
                self.post(
                    &format!("/repos/{}/issues", text(args, "repo")),
                    json!({ "title": text(args, "title"), "body": text(args, "text") }),
                )
                .await?
            }
            (ConnectorId::Forgejo, Capability::ListRepos) => {
                self.get(&format!("/api/v1/user/repos?limit={limit}"))
                    .await?
            }
            (ConnectorId::Forgejo, Capability::ReadIssues) => {
                self.get(&format!(
                    "/api/v1/repos/{}/issues?state=all&limit={limit}",
                    text(args, "repo")
                ))
                .await?
            }
            (ConnectorId::Forgejo, Capability::CreateIssue) => {
                self.post(
                    &format!("/api/v1/repos/{}/issues", text(args, "repo")),
                    json!({ "title": text(args, "title"), "body": text(args, "text") }),
                )
                .await?
            }
            (ConnectorId::Gitlab, Capability::ListRepos) => {
                self.get(&format!(
                    "/api/v4/projects?membership=true&per_page={limit}&simple=true"
                ))
                .await?
            }
            (ConnectorId::Gitlab, Capability::ReadIssues) => {
                let repo = text(args, "repo");
                let project = urlencoding::encode(&repo);
                self.get(&format!("/api/v4/projects/{project}/issues?per_page={limit}"))
                    .await?
            }
            (ConnectorId::Gitlab, Capability::CreateIssue) => {
                let repo = text(args, "repo");
                let project = urlencoding::encode(&repo);
                self.post(
                    &format!("/api/v4/projects/{project}/issues"),
                    json!({ "title": text(args, "title"), "description": text(args, "text") }),
                )
                .await?
            }
            (ConnectorId::Linear, Capability::ReadIssues) => {
                self.post(
                    "/graphql",
                    json!({
                        "query": "query Issues($first: Int!) { issues(first: $first) { nodes { identifier title state { name } url } } }",
                        "variables": { "first": limit }
                    }),
                )
                .await?
            }
            (ConnectorId::Linear, Capability::CreateIssue) => {
                let team_id = ["team_id", "teamId", "team"]
                    .iter()
                    .find_map(|key| args.get(*key).and_then(Value::as_str))
                    .unwrap_or("")
                    .to_string();
                self.post(
                    "/graphql",
                    json!({
                        "query": "mutation IssueCreate($teamId: String!, $title: String!, $description: String) { issueCreate(input: { teamId: $teamId, title: $title, description: $description }) { success issue { identifier title url } } }",
                        "variables": {
                            "teamId": team_id,
                            "title": text(args, "title"),
                            "description": text(args, "text")
                        }
                    }),
                )
                .await?
            }
            (ConnectorId::Nextcloud, Capability::SearchNotes) => {
                let category = text(args, "category");
                let path = if category.trim().is_empty() {
                    "/index.php/apps/notes/api/v1/notes".to_string()
                } else {
                    format!(
                        "/index.php/apps/notes/api/v1/notes?category={}",
                        urlencoding::encode(category.trim())
                    )
                };
                self.get(&path).await?
            }
            (ConnectorId::Nextcloud, Capability::ReadNote) => {
                let note_id = match args.get("id") {
                    Some(Value::String(value)) => value.trim().to_string(),
                    Some(Value::Number(value)) => value.to_string(),
                    _ => String::new(),
                };
                self.get(&format!("/index.php/apps/notes/api/v1/notes/{note_id}"))
                    .await?
            }
            (ConnectorId::Nextcloud, Capability::CreateNote) => {
                self.post(
                    "/index.php/apps/notes/api/v1/notes",
                    json!({
                        "title": text(args, "title"),
                        "category": text(args, "category"),
                        "content": text(args, "text")
                    }),
                )
                .await?
            }
            (ConnectorId::Rss, Capability::ReadFeed) => {
                let parsed = reqwest::Url::parse(&self.base_url)
                    .map_err(|_| ConnectError::Invalid("URL de flux invalide.".into()))?;
                if !matches!(parsed.scheme(), "http" | "https") {
                    return Err(ConnectError::Invalid(
                        "Seules les URL http(s) sont autorisées pour un flux RSS / Atom.".into(),
                    ));
                }
                if !parsed.username().is_empty() || parsed.password().is_some() {
                    return Err(ConnectError::Invalid(
                        "URL de flux refusée : identifiants intégrés.".into(),
                    ));
                }
                self.get("").await?
            }
            _ => {
                return Err(ConnectError::Denied(format!(
                    "Capacité {} non disponible pour {}",
                    capability.as_str(),
                    self.id.label()
                )))
            }
        };
        Ok(match value {
            Value::String(text) => text,
            other => serde_json::to_string_pretty(&other).unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_contains_sixteen_connectors() {
        assert_eq!(ConnectorId::ALL.len(), 16);
        let infos = connector_infos();
        assert_eq!(infos.len(), 16);
        assert!(infos.iter().all(|info| !info.capabilities.is_empty()));
        assert_eq!(
            ConnectorId::from_str("google-calendar"),
            Some(ConnectorId::GoogleCalendar)
        );
        assert_eq!(ConnectorId::from_str("forgejo"), Some(ConnectorId::Forgejo));
        assert_eq!(ConnectorId::from_str("gitlab"), Some(ConnectorId::Gitlab));
        assert_eq!(ConnectorId::from_str("linear"), Some(ConnectorId::Linear));
        assert_eq!(
            ConnectorId::from_str("nextcloud"),
            Some(ConnectorId::Nextcloud)
        );
        assert_eq!(ConnectorId::from_str("rss"), Some(ConnectorId::Rss));
        let rss = connector_info(ConnectorId::Rss);
        assert_eq!(rss.auth, AuthKind::None);
        assert_eq!(rss.capabilities, vec!["read_feed".to_string()]);
    }

    #[test]
    fn write_capabilities_require_approval() {
        assert!(Capability::SendMessage.requires_approval());
        assert!(Capability::AppendNote.requires_approval());
        assert!(Capability::CreateNote.requires_approval());
        assert!(Capability::CreateIssue.requires_approval());
        assert!(!Capability::ReadMessages.requires_approval());
    }

    #[test]
    fn new_forge_and_productivity_connectors_have_expected_capabilities() {
        let info = |id| connector_info(id);
        let forgejo = info(ConnectorId::Forgejo);
        assert_eq!(forgejo.category, Category::Productivity);
        assert_eq!(forgejo.auth, AuthKind::Token);
        assert!(forgejo.capabilities.contains(&"list_repos".to_string()));
        assert!(forgejo.capabilities.contains(&"create_issue".to_string()));

        let gitlab = info(ConnectorId::Gitlab);
        assert_eq!(
            gitlab.default_base_url.as_deref(),
            Some("https://gitlab.com")
        );

        let linear = info(ConnectorId::Linear);
        assert_eq!(
            linear.default_base_url.as_deref(),
            Some("https://api.linear.app")
        );
        assert!(linear.capabilities.contains(&"read_issues".to_string()));
        assert!(!linear.capabilities.contains(&"list_repos".to_string()));

        let nextcloud = info(ConnectorId::Nextcloud);
        assert_eq!(nextcloud.auth, AuthKind::Password);
        assert!(nextcloud.capabilities.contains(&"search_notes".to_string()));
        assert!(nextcloud.capabilities.contains(&"create_note".to_string()));
    }

    #[test]
    fn oauth_url_has_pkce_and_state() {
        let provider = oauth_provider(ConnectorId::Gmail).expect("provider");
        let url = authorize_url(
            &provider,
            "client",
            "http://127.0.0.1:1234/callback",
            "state42",
            &pkce_challenge("verifier"),
        );
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("state=state42"));
        assert!(url.contains("gmail.modify"));
    }

    #[test]
    fn limiter_waits_between_calls() {
        let limiter = RateLimiter::with_interval(Duration::from_millis(60));
        let started = Instant::now();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("runtime");
        runtime.block_on(async {
            limiter.wait().await;
            limiter.wait().await;
        });
        assert!(started.elapsed() >= Duration::from_millis(50));
    }

    #[test]
    fn oauth_loopback_completes_against_a_local_mock() {
        use std::io::{BufRead, BufReader};
        use std::net::TcpListener as MockListener;
        use std::sync::Arc;

        let server = MockListener::bind("127.0.0.1:0").expect("mock server");
        let port = server.local_addr().unwrap().port();
        let token_url = format!("http://127.0.0.1:{port}/token");
        let provider = OAuthProvider {
            authorize_url: format!("http://127.0.0.1:{port}/authorize"),
            token_url,
            scope: "test".into(),
            extra_auth: vec![],
        };
        let server = Arc::new(server);
        let handle = {
            let server = server.clone();
            std::thread::spawn(move || {
                let mut seen = 0;
                while seen < 2 {
                    let Ok((stream, _)) = server.accept() else {
                        return;
                    };
                    let mut reader = BufReader::new(stream);
                    let mut request_line = String::new();
                    let _ = reader.read_line(&mut request_line);
                    let mut content_length = 0;
                    loop {
                        let mut line = String::new();
                        let _ = reader.read_line(&mut line);
                        if line == "\r\n" || line.is_empty() {
                            break;
                        }
                        if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                            content_length = value.trim().parse().unwrap_or(0);
                        }
                    }
                    let mut body = vec![0u8; content_length];
                    use std::io::Read;
                    let _ = reader.read_exact(&mut body);
                    let mut out = reader.into_inner();
                    if request_line.starts_with("GET /authorize") {
                        let query = request_line
                            .split_whitespace()
                            .nth(1)
                            .and_then(|path| path.split_once('?').map(|(_, query)| query))
                            .unwrap_or("");
                        let mut state = "";
                        let mut redirect = "";
                        for pair in query.split('&') {
                            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
                            if key == "state" {
                                state = value;
                            }
                            if key == "redirect_uri" {
                                redirect = value;
                            }
                        }
                        let redirect = urlencoding::decode(redirect)
                            .map(|value| value.into_owned())
                            .unwrap_or_default();
                        let location = format!("{redirect}?code=test-code&state={state}");
                        let response = format!(
                            "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        );
                        let _ = out.write_all(response.as_bytes());
                    } else {
                        let response = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"access_token\":\"token-123\",\"refresh_token\":\"refresh-123\",\"expires_in\":3600}";
                        let _ = out.write_all(response.as_bytes());
                    }
                    seen += 1;
                }
            })
        };

        let token = oauth_loopback_with(&provider, "client", "secret", |url| {
            std::thread::spawn({
                let url = url.to_string();
                move || {
                    std::thread::sleep(Duration::from_millis(80));
                    let client = reqwest::blocking::Client::builder()
                        .redirect(reqwest::redirect::Policy::none())
                        .build()
                        .unwrap();
                    let response = client.get(&url).send().unwrap();
                    let location = response
                        .headers()
                        .get("location")
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .to_string();
                    let _ = client.get(location).send();
                }
            });
        })
        .expect("oauth");

        assert_eq!(token.access_token, "token-123");
        assert_eq!(token.refresh_token.as_deref(), Some("refresh-123"));
        handle.join().ok();
    }

    #[test]
    fn tokens_and_secrets_are_never_in_debug_of_config() {
        let config = ConnectorConfig {
            base_url: "http://127.0.0.1:8888".into(),
            ..ConnectorConfig::default()
        };
        let serialized = serde_json::to_string(&config).expect("json");
        assert!(!serialized.contains("token"));
        assert!(StoredToken::password("secret").secret() == "secret");
    }
}
