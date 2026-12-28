//! Gestion des connexions applicatives : état, secrets, OAuth, sync, outils.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use glm_connect::{Capability, ConnectorConfig, ConnectorId, HttpConnection, StoredToken};
use glm_memory::{ConnectionConversation, ConnectionLog, ConnectionRecord, Db};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Runtime};

use crate::secrets;

pub const EVENT_UPDATE: &str = "connections://update";
pub const EVENT_OAUTH: &str = "connections://oauth";
pub const EVENT_WHATSAPP: &str = "connections://whatsapp";
const RATE_LIMIT_INTERVAL: Duration = Duration::from_secs(2);

/// Backoff de reprise après échec : 30 s → 2 min → 5 min (plafonné).
pub fn retry_delay_secs(failures: u32) -> u64 {
    match failures {
        0 | 1 => 30,
        2 => 120,
        _ => 300,
    }
}

/// Code d'erreur stable à partir du texte (connecteurs hors HTTP typé).
pub fn infer_error_code(message: &str) -> &'static str {
    let lower = message.to_lowercase();
    if lower.contains("dépendances whatsapp") || lower.contains("npm install") {
        return "dependency";
    }
    if lower.contains("limite de requêtes")
        || lower.contains("too many requests")
        || lower.contains(" 429")
        || lower.contains("http 429")
    {
        return "rate_limit";
    }
    if lower.contains("authentification requise")
        || lower.contains("unauthorized")
        || lower.contains("forbidden")
        || lower.contains(" 401")
        || lower.contains(" 403")
        || lower.contains("invalid token")
        || lower.contains("login failed")
        || lower.contains("authentication failed")
        || lower.contains("jeton invalide")
    {
        return "auth";
    }
    if lower.contains("réseau")
        || lower.contains("network")
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("délai")
        || lower.contains("could not resolve")
        || lower.contains("failed to connect")
        || lower.contains("connection refused")
        || lower.contains("error sending request")
        || lower.contains("curl: (6)")
        || lower.contains("curl: (7)")
        || lower.contains("curl: (28)")
        || lower.contains("curl: (35)")
    {
        return "network";
    }
    if lower.contains("refusé") || lower.contains("refusée") {
        return "denied";
    }
    "api"
}

/// Nombre d'éléments utile dans un résultat JSON de connecteur.
pub fn count_sync_items(text: &str) -> u32 {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return if text.trim().is_empty() { 0 } else { 1 };
    };
    let size = |value: &Value| value.as_array().map(|items| items.len() as u32);
    if let Some(count) = size(&value) {
        return count;
    }
    for pointer in [
        "/result",
        "/value",
        "/messages",
        "/items",
        "/chunk",
        "/data",
        "/events",
        "/results",
        "/repos",
    ] {
        if let Some(target) = value.pointer(pointer) {
            if let Some(count) = size(target) {
                return count;
            }
        }
    }
    if value.is_object() {
        u32::from(
            !value
                .as_object()
                .map(|object| object.is_empty())
                .unwrap_or(true),
        )
    } else {
        0
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionLogView {
    pub level: String,
    pub message: String,
    pub items: u32,
    pub kind: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionView {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub category: String,
    pub auth: String,
    pub capabilities: Vec<String>,
    pub default_base_url: Option<String>,
    pub oauth_supported: bool,
    pub enabled: bool,
    pub send_allowed: bool,
    pub status: String,
    pub message: Option<String>,
    pub error_code: Option<String>,
    pub retry_count: u32,
    pub next_retry_at: Option<i64>,
    pub identity: Option<String>,
    pub config: ConnectorConfig,
    pub has_secret: bool,
    pub last_sync: Option<i64>,
    pub last_sync_items: u32,
    pub last_test: Option<i64>,
    pub logs: Vec<ConnectionLogView>,
    pub sync_logs: Vec<ConnectionLogView>,
    pub conversations: Vec<ConnectionConversation>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthResult {
    pub id: String,
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayEvent {
    pub id: String,
    pub kind: String,
    pub data: Option<String>,
    pub message: Option<String>,
}

type PendingMap = HashMap<String, tokio::sync::oneshot::Sender<Result<String, String>>>;

pub struct ConnectionManager {
    db: Arc<Db>,
    limits: std::sync::Mutex<HashMap<String, Instant>>,
    whatsapp: tokio::sync::Mutex<Option<WhatsAppGateway>>,
    whatsapp_pending: Arc<tokio::sync::Mutex<PendingMap>>,
    rate_interval: Duration,
    /// Surcharge mémoire réservée aux tests (jamais utilisée en production).
    tokens_override: std::sync::Mutex<HashMap<String, StoredToken>>,
    /// Génération des outils exposés : incrémentée à chaque mutation d'état.
    tool_specs_generation: Arc<AtomicU64>,
    /// Cache court des spécifications d'outils (évite le trousseau à chaque tour).
    tool_specs_cache: std::sync::Mutex<ToolSpecsCache>,
}

type ToolSpecsCache = Option<(u64, Instant, Vec<(ConnectorId, Capability)>)>;

struct WhatsAppGateway {
    child: tokio::process::Child,
    connected: Arc<std::sync::atomic::AtomicBool>,
}

fn account(id: ConnectorId) -> String {
    format!("connection/{}", id.as_str())
}

fn config(record: &ConnectionRecord) -> ConnectorConfig {
    serde_json::from_str(&record.config).unwrap_or_default()
}

fn load_stored_token(id: ConnectorId) -> Option<StoredToken> {
    let raw = secrets::load(&account(id)).ok().flatten()?;
    serde_json::from_str(&raw).ok().or_else(|| {
        if raw.trim().is_empty() {
            None
        } else {
            Some(StoredToken::bearer(raw.trim()))
        }
    })
}

fn store_token(id: ConnectorId, token: &StoredToken) -> Result<(), String> {
    let raw = serde_json::to_string(token).map_err(|error| error.to_string())?;
    secrets::store(
        &account(id),
        &format!("GLM Desktop — connexion {}", id.label()),
        &raw,
    )
}

/// État public calculé sans effet de bord (utilisé aussi par les tests et le doctor).
pub fn status_for_record(record: &ConnectionRecord, has_secret: bool) -> (String, Option<String>) {
    if !record.enabled || record.state == "disabled" {
        return ("disabled".into(), None);
    }
    if !has_secret {
        return ("needs-auth".into(), None);
    }
    match record.state.as_str() {
        "error" => ("error".into(), record.message.clone()),
        "connected" => ("connected".into(), None),
        // Un secret fraîchement enregistré reste « à vérifier » jusqu'au ping.
        _ => ("needs-auth".into(), None),
    }
}

/// Vrai si le connecteur exige un secret stocké au trousseau.
pub fn requires_secret(id: ConnectorId) -> bool {
    id != ConnectorId::Rss
}

pub fn capability_for_sync(id: ConnectorId) -> Option<Capability> {
    match id {
        ConnectorId::Whatsapp => None,
        ConnectorId::Telegram => Some(Capability::ReadMessages),
        ConnectorId::Discord | ConnectorId::Matrix | ConnectorId::Slack => {
            Some(Capability::ListChannels)
        }
        ConnectorId::Github => Some(Capability::ListRepos),
        ConnectorId::Forgejo | ConnectorId::Gitlab => Some(Capability::ListRepos),
        ConnectorId::Linear => Some(Capability::ReadIssues),
        ConnectorId::Nextcloud | ConnectorId::Notion => Some(Capability::SearchNotes),
        ConnectorId::Rss => Some(Capability::ReadFeed),
        ConnectorId::Gmail
        | ConnectorId::GoogleCalendar
        | ConnectorId::Imap
        | ConnectorId::Outlook => id.capabilities().iter().copied().find(|capability| {
            matches!(
                capability,
                Capability::ReadMessages | Capability::ReadEvents
            )
        }),
    }
}

impl ConnectionManager {
    pub fn new(db: Arc<Db>) -> Self {
        let manager = Self::with_rate_interval(db, RATE_LIMIT_INTERVAL);
        manager.cleanup_removed_connectors();
        manager
    }

    /// Purge une seule fois le secret du connecteur Obsidian retiré (v2.7.2).
    fn cleanup_removed_connectors(&self) {
        #[cfg(not(test))]
        {
            let done = self
                .db
                .get_setting("connections.obsidianRemoved")
                .ok()
                .flatten()
                .as_deref()
                == Some("true");
            if !done {
                let _ = secrets::delete("connection/obsidian");
                let _ = self.db.set_setting("connections.obsidianRemoved", "true");
            }
        }
    }

    pub fn with_rate_interval(db: Arc<Db>, rate_interval: Duration) -> Self {
        for id in ConnectorId::ALL {
            let _ = db.ensure_connection(id.as_str());
        }
        Self {
            db,
            limits: std::sync::Mutex::new(HashMap::new()),
            whatsapp: tokio::sync::Mutex::new(None),
            whatsapp_pending: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            rate_interval,
            tokens_override: std::sync::Mutex::new(HashMap::new()),
            tool_specs_generation: Arc::new(AtomicU64::new(0)),
            tool_specs_cache: std::sync::Mutex::new(None),
        }
    }

    fn touch_tool_specs(&self) {
        self.tool_specs_generation.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut cache) = self.tool_specs_cache.lock() {
            *cache = None;
        }
    }

    /// Compteur de génération des outils exposés (invalidation de cache).
    pub fn tool_specs_generation(&self) -> u64 {
        self.tool_specs_generation.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub fn set_test_token(&self, id: ConnectorId, token: StoredToken) {
        if let Ok(mut map) = self.tokens_override.lock() {
            map.insert(id.as_str().to_string(), token);
        }
        self.touch_tool_specs();
    }

    fn token(&self, id: ConnectorId) -> Option<StoredToken> {
        if let Ok(map) = self.tokens_override.lock() {
            if let Some(token) = map.get(id.as_str()) {
                return Some(token.clone());
            }
        }
        #[cfg(test)]
        {
            let _ = id;
            None
        }
        #[cfg(not(test))]
        {
            load_stored_token(id)
        }
    }

    /// Accès explicite au trousseau pour les preuves réelles ignorées.
    #[cfg(test)]
    pub(crate) fn keychain_token(id: ConnectorId) -> Option<StoredToken> {
        load_stored_token(id)
    }

    fn has_secret(&self, id: ConnectorId) -> bool {
        self.token(id)
            .as_ref()
            .map(|token| !token.is_empty())
            .unwrap_or(false)
    }

    fn record(&self, id: ConnectorId) -> Result<ConnectionRecord, String> {
        self.db
            .ensure_connection(id.as_str())
            .map_err(|error| error.to_string())
    }

    fn status(&self, id: ConnectorId, record: &ConnectionRecord) -> (String, Option<String>) {
        if id == ConnectorId::Rss {
            if !record.enabled || record.state == "disabled" {
                return ("disabled".into(), None);
            }
            if record.state == "error" {
                return ("error".into(), record.message.clone());
            }
            if record.state == "connected" {
                return ("connected".into(), None);
            }
            return ("needs-auth".into(), None);
        }
        if id == ConnectorId::Whatsapp {
            if let Ok(guard) = self.whatsapp.try_lock() {
                if let Some(gateway) = guard.as_ref() {
                    if gateway.connected.load(std::sync::atomic::Ordering::Relaxed) {
                        return ("connected".into(), None);
                    }
                    if record.enabled {
                        return ("needs-auth".into(), None);
                    }
                }
            }
        }
        status_for_record(record, self.has_secret(id))
    }

    fn identity(&self, id: ConnectorId) -> Option<String> {
        self.db
            .get_setting(&format!("connection.{}.identity", id.as_str()))
            .ok()
            .flatten()
            .filter(|value| !value.trim().is_empty())
    }

    fn view(&self, id: ConnectorId, record: &ConnectionRecord) -> ConnectionView {
        let info = glm_connect::connector_info(id);
        let (status, message) = self.status(id, record);
        let map_log = |entry: ConnectionLog| ConnectionLogView {
            level: entry.level,
            message: entry.message,
            items: entry.items.max(0) as u32,
            kind: entry.kind,
            created_at: entry.created_at,
        };
        let logs = self
            .db
            .connection_logs(id.as_str(), 5)
            .unwrap_or_default()
            .into_iter()
            .map(map_log)
            .collect();
        let sync_logs = self
            .db
            .connection_sync_logs(id.as_str(), 5)
            .unwrap_or_default()
            .into_iter()
            .map(map_log)
            .collect();
        let error_code = if status == "error" {
            Some(record.error_code.clone().unwrap_or_else(|| {
                infer_error_code(record.message.as_deref().unwrap_or("")).to_string()
            }))
        } else {
            None
        };
        let identity = self.identity(id);
        ConnectionView {
            id: info.id,
            label: info.label,
            icon: info.icon,
            category: info.category.as_str().to_string(),
            auth: info.auth.as_str().to_string(),
            capabilities: info.capabilities,
            default_base_url: info.default_base_url,
            oauth_supported: info.oauth_supported,
            enabled: record.enabled,
            send_allowed: record.send_allowed,
            status,
            message,
            error_code,
            retry_count: record.retry_count.max(0) as u32,
            next_retry_at: record.next_retry_at,
            identity,
            config: config(record),
            has_secret: self.has_secret(id),
            last_sync: record.last_sync,
            last_sync_items: record.last_sync_items.max(0) as u32,
            last_test: record.last_test,
            logs,
            sync_logs,
            conversations: if id == ConnectorId::Telegram {
                self.db
                    .connection_conversations(id.as_str(), 20)
                    .unwrap_or_default()
            } else {
                Vec::new()
            },
        }
    }

    pub fn list(&self) -> Result<Vec<ConnectionView>, String> {
        let mut views = Vec::new();
        for id in ConnectorId::ALL {
            let record = self.record(id)?;
            views.push(self.view(id, &record));
        }
        Ok(views)
    }

    pub fn get(&self, id: ConnectorId) -> Result<ConnectionView, String> {
        let record = self.record(id)?;
        Ok(self.view(id, &record))
    }

    pub fn save_config(
        &self,
        id: ConnectorId,
        config: ConnectorConfig,
    ) -> Result<ConnectionView, String> {
        let raw = serde_json::to_string(&config).map_err(|error| error.to_string())?;
        self.db
            .update_connection_config(id.as_str(), &raw)
            .map_err(|error| error.to_string())?;
        self.touch_tool_specs();
        self.get(id)
    }

    pub fn set_enabled(&self, id: ConnectorId, enabled: bool) -> Result<(), String> {
        self.touch_tool_specs();
        self.db
            .set_connection_enabled(id.as_str(), enabled)
            .map_err(|error| error.to_string())?;
        if !enabled {
            let _ = self.db.set_connection_state(id.as_str(), "disabled", None);
        } else if self.has_secret(id) {
            // Toute réactivation exige une vérification live avant « Connecté ».
            if let Ok(record) = self.record(id) {
                if record.state != "connected" && record.state != "error" {
                    let _ = self.db.set_connection_needs_auth(id.as_str());
                }
            }
        } else {
            let _ = self.db.set_connection_needs_auth(id.as_str());
        }
        let _ = self.db.add_connection_log(
            id.as_str(),
            "info",
            if enabled {
                "Connecteur activé"
            } else {
                "Connecteur désactivé"
            },
        );
        Ok(())
    }

    pub fn set_send_allowed(&self, id: ConnectorId, allowed: bool) -> Result<(), String> {
        self.db
            .set_connection_send_allowed(id.as_str(), allowed)
            .map_err(|error| error.to_string())?;
        let _ = self.db.add_connection_log(
            id.as_str(),
            "info",
            if allowed {
                "Envoi autorisé"
            } else {
                "Envoi désactivé (lecture seule)"
            },
        );
        self.touch_tool_specs();
        Ok(())
    }

    /// Stocke le secret au trousseau sans déclarer la connexion vérifiée.
    pub fn store_secret(&self, id: ConnectorId, value: StoredToken) -> Result<(), String> {
        store_token(id, &value)?;
        if let Ok(mut map) = self.tokens_override.lock() {
            map.remove(id.as_str());
        }
        self.db
            .set_connection_needs_auth(id.as_str())
            .map_err(|error| error.to_string())?;
        let _ = self
            .db
            .add_connection_log(id.as_str(), "info", "Secret enregistré");
        self.touch_tool_specs();
        Ok(())
    }

    /// Enregistre le secret puis vérifie réellement le service (ping live).
    pub async fn store_and_verify(
        &self,
        id: ConnectorId,
        value: StoredToken,
    ) -> Result<ConnectionView, String> {
        self.store_secret(id, value)?;
        match self.test(id).await {
            Ok(view) => Ok(view),
            Err(_) => self.get(id),
        }
    }

    pub fn disconnect(&self, id: ConnectorId) -> Result<(), String> {
        secrets::delete(&account(id))?;
        if let Ok(mut map) = self.tokens_override.lock() {
            map.remove(id.as_str());
        }
        self.db
            .set_connection_needs_auth(id.as_str())
            .map_err(|error| error.to_string())?;
        let _ = self
            .db
            .set_setting(&format!("connection.{}.identity", id.as_str()), "");
        let _ = self
            .db
            .add_connection_log(id.as_str(), "info", "Déconnecté");
        self.touch_tool_specs();
        Ok(())
    }

    pub fn purge(&self, id: ConnectorId) -> Result<(), String> {
        self.db
            .purge_connection_data(id.as_str())
            .map_err(|error| error.to_string())?;
        let _ = self
            .db
            .set_setting(&format!("connection.{}.offset", id.as_str()), "");
        let _ = self
            .db
            .add_connection_log(id.as_str(), "info", "Données de sync purgées");
        self.touch_tool_specs();
        Ok(())
    }

    fn sanitize(&self, id: ConnectorId, message: &str) -> String {
        let mut clean = message.replace(['\r', '\n'], " ");
        if let Some(token) = self.token(id) {
            let secret = token.secret().to_string();
            if secret.len() >= 4 {
                clean = clean.replace(&secret, "••••");
            }
        }
        clean.chars().take(400).collect()
    }

    fn record_failure_with_code(
        &self,
        id: ConnectorId,
        message: &str,
        code: Option<&str>,
        log_kind: &str,
        prefix: Option<&str>,
    ) -> String {
        let clean = self.sanitize(id, message);
        let code = code
            .map(str::to_string)
            .unwrap_or_else(|| infer_error_code(&clean).to_string());
        let retry_count = self
            .record(id)
            .map(|record| record.retry_count.max(0) as u32 + 1)
            .unwrap_or(1);
        let next_retry_at = glm_memory::now_ms() + retry_delay_secs(retry_count) as i64 * 1000;
        self.touch_tool_specs();
        let _ = self.db.set_connection_failure(
            id.as_str(),
            &clean,
            Some(&code),
            retry_count as i64,
            Some(next_retry_at),
        );
        let log_message = match prefix {
            Some(prefix) => format!("{prefix} : {clean}"),
            None => clean.clone(),
        };
        let _ = self
            .db
            .add_connection_log_with(id.as_str(), "error", &log_message, 0, log_kind);
        clean
    }

    fn record_failure(
        &self,
        id: ConnectorId,
        error: &str,
        log_kind: &str,
        prefix: Option<&str>,
    ) -> String {
        self.record_failure_with_code(id, error, None, log_kind, prefix)
    }

    fn record_success(&self, id: ConnectorId, identity: Option<String>, log: bool) {
        self.touch_tool_specs();
        let _ = self.db.set_connection_healthy(id.as_str(), true);
        if let Some(identity) = identity.filter(|value| !value.trim().is_empty()) {
            let identity = identity.chars().take(160).collect::<String>();
            let _ = self
                .db
                .set_setting(&format!("connection.{}.identity", id.as_str()), &identity);
        }
        if log {
            let _ = self
                .db
                .add_connection_log(id.as_str(), "success", "Test réussi");
        }
    }

    async fn wait_rate(&self, id: ConnectorId) {
        let wait = {
            let limits = self
                .limits
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            limits
                .get(id.as_str())
                .copied()
                .map(|previous| self.rate_interval.saturating_sub(previous.elapsed()))
                .unwrap_or_default()
        };
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
        let mut limits = self
            .limits
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        limits.insert(id.as_str().to_string(), Instant::now());
    }

    fn http(&self, id: ConnectorId) -> Result<HttpConnection, String> {
        let record = self.record(id)?;
        let token = if requires_secret(id) {
            self.token(id).ok_or("Authentification requise.")?
        } else {
            StoredToken::default()
        };
        Ok(HttpConnection::new(id, &config(&record), token))
    }

    fn rss_interval_minutes(record: &ConnectionRecord) -> u64 {
        config(record)
            .extra
            .get("intervalMinutes")
            .and_then(|value| value.trim().parse::<u64>().ok())
            .unwrap_or(60)
            .clamp(5, 1_440)
    }

    async fn ping_only(&self, id: ConnectorId) -> Result<Option<String>, String> {
        if id == ConnectorId::Whatsapp {
            let guard = self.whatsapp.lock().await;
            let connected = guard
                .as_ref()
                .map(|gateway| gateway.connected.load(std::sync::atomic::Ordering::Relaxed))
                .unwrap_or(false);
            drop(guard);
            if !connected {
                return Err("WhatsApp n'est pas appairé.".into());
            }
            return Ok(None);
        }
        if id == ConnectorId::Rss {
            let record = self.record(id)?;
            if config(&record).base_url.trim().is_empty() {
                return Err("URL de flux RSS / Atom manquante.".into());
            }
            self.wait_rate(id).await;
            let http = self.http(id)?;
            let xml = http
                .execute(Capability::ReadFeed, &serde_json::json!({}))
                .await
                .map_err(|error| error.to_string())?;
            let feed = crate::rss::parse_feed(&xml)?;
            return Ok(Some(feed.title));
        }
        let record = self.record(id)?;
        if id == ConnectorId::Imap {
            let secret = self.token(id).ok_or("Authentification requise.")?;
            self.wait_rate(id).await;
            let config = config(&record);
            let password = secret.secret().to_string();
            let config_for_search = config.clone();
            tokio::task::spawn_blocking(move || imap_search(&config_for_search, &password, 1))
                .await
                .map_err(|error| error.to_string())??;
            let identity = if config.username.trim().is_empty() {
                None
            } else {
                Some(config.username.trim().to_string())
            };
            return Ok(identity);
        }
        let http = self.http(id)?;
        self.wait_rate(id).await;
        http.ping().await.map_err(|error| error.to_string())
    }

    pub async fn test(&self, id: ConnectorId) -> Result<ConnectionView, String> {
        if id == ConnectorId::Whatsapp {
            match self.ping_only(id).await {
                Ok(_) => {
                    self.record_success(id, None, true);
                    return self.get(id);
                }
                Err(error) => {
                    let clean = self.record_failure_with_code(
                        id,
                        &error,
                        Some("pairing"),
                        "event",
                        Some("Test échoué"),
                    );
                    return Err(clean);
                }
            }
        }
        if requires_secret(id) && !self.has_secret(id) {
            return Err("Authentification requise.".into());
        }
        match self.ping_only(id).await {
            Ok(identity) => {
                self.record_success(id, identity, true);
                self.get(id)
            }
            Err(error) => {
                let code = if error.contains("authentification requise") {
                    Some("auth")
                } else if error.contains("limite de requêtes") {
                    Some("rate_limit")
                } else if error.contains("réseau") {
                    Some("network")
                } else {
                    None
                };
                let clean =
                    self.record_failure_with_code(id, &error, code, "event", Some("Test échoué"));
                Err(clean)
            }
        }
    }

    fn ensure_executable(
        &self,
        id: ConnectorId,
        capability: Capability,
    ) -> Result<ConnectionRecord, String> {
        let record = self.record(id)?;
        if !record.enabled {
            return Err("Ce connecteur est désactivé.".into());
        }
        if capability.requires_approval() && !record.send_allowed {
            return Err("L'envoi est désactivé pour ce connecteur (lecture seule).".into());
        }
        Ok(record)
    }

    async fn execute_raw(
        &self,
        id: ConnectorId,
        capability: Capability,
        args: &Value,
    ) -> Result<String, String> {
        if id == ConnectorId::Whatsapp {
            return self.whatsapp_execute(capability, args).await;
        }
        if id == ConnectorId::Imap {
            let record = self.record(id)?;
            let secret = self.token(id).ok_or("Authentification requise.")?;
            self.wait_rate(id).await;
            let config = config(&record);
            let password = secret.secret().to_string();
            let capability_owned = capability;
            let args = args.clone();
            return tokio::task::spawn_blocking(move || match capability_owned {
                Capability::SendMessage => imap_send(
                    &config,
                    &password,
                    args.get("to").and_then(Value::as_str).unwrap_or(""),
                    args.get("subject").and_then(Value::as_str).unwrap_or(""),
                    args.get("text").and_then(Value::as_str).unwrap_or(""),
                ),
                _ => imap_search(&config, &password, 10),
            })
            .await
            .map_err(|error| error.to_string())?;
        }
        if id == ConnectorId::Telegram && matches!(capability, Capability::ReadMessages) {
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(10)
                .clamp(1, 50) as usize;
            let events = self
                .db
                .connection_events(200)
                .unwrap_or_default()
                .into_iter()
                .filter(|event| event.connection_id == "telegram")
                .take(limit)
                .map(|event| {
                    serde_json::json!({
                        "title": event.title,
                        "message": event.body,
                        "createdAt": event.created_at,
                    })
                })
                .collect::<Vec<_>>();
            return serde_json::to_string_pretty(&events).map_err(|error| error.to_string());
        }
        if id == ConnectorId::Telegram && matches!(capability, Capability::ListChannels) {
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(20)
                .clamp(1, 100) as u32;
            let conversations = self
                .db
                .connection_conversations("telegram", limit)
                .map_err(|error| error.to_string())?;
            return serde_json::to_string_pretty(&conversations).map_err(|error| error.to_string());
        }
        let http = self.http(id)?;
        self.wait_rate(id).await;
        let result = http
            .execute(capability, args)
            .await
            .map_err(|error| error.to_string())?;
        if id == ConnectorId::Rss && capability == Capability::ReadFeed {
            let feed = crate::rss::parse_feed(&result)?;
            return serde_json::to_string_pretty(&feed).map_err(|error| error.to_string());
        }
        Ok(result)
    }

    pub async fn execute(
        &self,
        id: ConnectorId,
        capability: Capability,
        args: &Value,
    ) -> Result<String, String> {
        self.ensure_executable(id, capability)?;
        match self.execute_raw(id, capability, args).await {
            Ok(text) => Ok(text),
            Err(error) => {
                let prefix = format!("Outil {} {}", id.as_str(), capability.as_str());
                Err(self.record_failure(id, &error, "event", Some(&prefix)))
            }
        }
    }

    async fn sync_telegram(&self, record: &ConnectionRecord) -> Result<(Capability, u32), String> {
        let offset = self
            .db
            .get_setting("connection.telegram.offset")
            .ok()
            .flatten()
            .and_then(|value| value.trim().parse::<i64>().ok())
            .unwrap_or(0);
        let http = self.http(ConnectorId::Telegram)?;
        self.wait_rate(ConnectorId::Telegram).await;
        let text = http
            .execute(
                Capability::ReadMessages,
                &serde_json::json!({ "limit": 50, "offset": offset, "timeout": 0 }),
            )
            .await
            .map_err(|error| error.to_string())?;
        let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let updates = value
            .get("result")
            .and_then(Value::as_array)
            .cloned()
            .or_else(|| value.as_array().cloned())
            .unwrap_or_default();
        let mut max_update = offset.saturating_sub(1);
        let mut count = 0u32;
        for update in &updates {
            let update_id = update.get("update_id").and_then(Value::as_i64).unwrap_or(0);
            if offset > 0 && update_id < offset {
                continue;
            }
            if update_id > max_update {
                max_update = update_id;
            }
            let Some(message) = update.get("message") else {
                continue;
            };
            let message_text = message
                .get("text")
                .and_then(Value::as_str)
                .or_else(|| message.get("caption").and_then(Value::as_str))
                .unwrap_or("[message sans texte]");
            let chat = message.get("chat");
            let chat_id = match chat.and_then(|value| value.get("id")) {
                Some(Value::Number(number)) => number.to_string(),
                Some(Value::String(text)) => text.clone(),
                _ => continue,
            };
            let chat_title = chat
                .and_then(|value| {
                    value
                        .get("title")
                        .and_then(Value::as_str)
                        .or_else(|| value.get("username").and_then(Value::as_str))
                        .or_else(|| value.get("first_name").and_then(Value::as_str))
                })
                .unwrap_or(&chat_id)
                .to_string();
            let sender = message
                .get("from")
                .map(|from| {
                    let first = from.get("first_name").and_then(Value::as_str).unwrap_or("");
                    let last = from.get("last_name").and_then(Value::as_str).unwrap_or("");
                    let full = format!("{first} {last}").trim().to_string();
                    if !full.is_empty() {
                        full
                    } else {
                        from.get("username")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| chat_title.clone())
                    }
                })
                .unwrap_or_else(|| chat_title.clone());
            let timestamp = message
                .get("date")
                .and_then(Value::as_i64)
                .map(|seconds| seconds.saturating_mul(1000))
                .unwrap_or_else(glm_memory::now_ms);
            let _ = self.db.upsert_connection_conversation(
                "telegram",
                &chat_id,
                &chat_title,
                Some(&sender),
                message_text,
                timestamp,
            );
            let _ = self.db.add_connection_event(
                "telegram",
                "read_messages",
                &format!("Telegram — message de {sender}"),
                message_text,
            );
            count += 1;
        }
        if !updates.is_empty() {
            let next = max_update.saturating_add(1);
            if next > offset {
                let _ = self
                    .db
                    .set_setting("connection.telegram.offset", &next.to_string());
            }
        }
        let _ = record;
        Ok((Capability::ReadMessages, count))
    }

    async fn sync_rss(&self, record: &ConnectionRecord) -> Result<(Capability, u32), String> {
        if config(record).base_url.trim().is_empty() {
            return Err("URL de flux RSS / Atom manquante.".into());
        }
        let text = self
            .execute_raw(
                ConnectorId::Rss,
                Capability::ReadFeed,
                &serde_json::json!({}),
            )
            .await?;
        let feed: crate::rss::ParsedFeed =
            serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let existing_raw = self
            .db
            .get_setting("connection.rss.seen")
            .ok()
            .flatten()
            .unwrap_or_default();
        let mut seen: Vec<String> = serde_json::from_str(&existing_raw).unwrap_or_default();
        let mut seen_set: std::collections::HashSet<String> = seen.iter().cloned().collect();
        let mut count = 0u32;
        let mut added: Vec<String> = Vec::new();
        for entry in feed.entries.iter().take(20) {
            if !seen_set.insert(entry.id.clone()) {
                continue;
            }
            let context = serde_json::json!({
                "feed": feed.title,
                "id": entry.id,
                "title": entry.title,
                "link": entry.link,
                "summary": entry.summary,
                "published": entry.published,
                "publishedAt": entry.published_at,
            });
            let body: String = context.to_string().chars().take(8_000).collect();
            let title: String = format!("RSS — {}", entry.title).chars().take(300).collect();
            self.db
                .add_connection_event("rss", Capability::ReadFeed.as_str(), &title, &body)
                .map_err(|error| error.to_string())?;
            added.push(entry.id.clone());
            count += 1;
        }
        if !added.is_empty() {
            seen.extend(added);
            if seen.len() > 500 {
                let drop = seen.len() - 500;
                seen.drain(0..drop);
            }
            let raw = serde_json::to_string(&seen).map_err(|error| error.to_string())?;
            let _ = self.db.set_setting("connection.rss.seen", &raw);
        }
        if !feed.title.trim().is_empty() {
            let _ = self
                .db
                .set_setting("connection.rss.identity", feed.title.trim());
        }
        Ok((Capability::ReadFeed, count))
    }

    async fn sync_generic(
        &self,
        id: ConnectorId,
        capability: Capability,
    ) -> Result<(Capability, u32), String> {
        let text = self
            .execute_raw(id, capability, &serde_json::json!({ "limit": 5 }))
            .await?;
        let summary: String = text.chars().take(2000).collect();
        let last = self
            .db
            .connection_events(50)
            .unwrap_or_default()
            .into_iter()
            .find(|event| event.connection_id == id.as_str());
        let changed = last.as_ref().map(|event| event.body.as_str()) != Some(summary.as_str());
        let count = count_sync_items(&summary);
        let items = if changed && count > 0 {
            let _ = self.db.add_connection_event(
                id.as_str(),
                capability.as_str(),
                &format!("{} — nouveauté", id.label()),
                &summary,
            );
            count
        } else {
            0
        };
        Ok((capability, items))
    }

    /// Cycle de synchronisation non bloquant : santé, lecture, journal et reprise.
    pub async fn sync_all<R: Runtime>(&self, app: &AppHandle<R>) {
        for id in ConnectorId::ALL {
            let Ok(record) = self.record(id) else {
                continue;
            };
            if !record.enabled || id == ConnectorId::Whatsapp {
                continue;
            }
            if id == ConnectorId::Rss && config(&record).base_url.trim().is_empty() {
                continue;
            }
            if requires_secret(id) && !self.has_secret(id) {
                if record.state != "needs-auth" {
                    let _ = self.db.set_connection_needs_auth(id.as_str());
                    let _ = app.emit(EVENT_UPDATE, ());
                }
                continue;
            }
            let now = glm_memory::now_ms();
            if id == ConnectorId::Rss {
                let interval = Self::rss_interval_minutes(&record) as i64 * 60_000;
                if let Some(last) = record.last_sync {
                    if now < last.saturating_add(interval) {
                        continue;
                    }
                }
            }
            if record.state == "error" {
                let due = record.next_retry_at.map(|at| at <= now).unwrap_or(true);
                if !due {
                    continue;
                }
                match self.ping_only(id).await {
                    Ok(identity) => {
                        self.record_success(id, identity, false);
                        let _ = self.db.add_connection_log_with(
                            id.as_str(),
                            "success",
                            "Reconnexion automatique réussie",
                            0,
                            "sync",
                        );
                    }
                    Err(error) => {
                        self.record_failure(id, &error, "sync", Some("Reprise échouée"));
                        let _ = app.emit(EVENT_UPDATE, ());
                        continue;
                    }
                }
            }
            let Some(capability) = capability_for_sync(id) else {
                continue;
            };
            let result = if id == ConnectorId::Telegram {
                self.sync_telegram(&record).await
            } else if id == ConnectorId::Rss {
                self.sync_rss(&record).await
            } else {
                self.sync_generic(id, capability).await
            };
            match result {
                Ok((capability, items)) => {
                    let _ = self.db.set_connection_healthy(id.as_str(), true);
                    let _ = self
                        .db
                        .mark_connection_synced_items(id.as_str(), items as i64);
                    let _ = self.db.add_connection_log_with(
                        id.as_str(),
                        "success",
                        &format!("Sync {} : {} élément(s)", capability.as_str(), items),
                        items as i64,
                        "sync",
                    );
                    let _ = app.emit(EVENT_UPDATE, ());
                }
                Err(error) => {
                    let prefix = format!("Sync {}", capability.as_str());
                    self.record_failure(id, &error, "sync", Some(&prefix));
                    let _ = app.emit(EVENT_UPDATE, ());
                }
            }
        }
    }

    pub fn tool_specs(&self) -> Vec<(ConnectorId, Capability)> {
        const CACHE_TTL: Duration = Duration::from_secs(2);
        let generation = self.tool_specs_generation.load(Ordering::Relaxed);
        if let Ok(cache) = self.tool_specs_cache.lock() {
            if let Some((cached_generation, inserted, specs)) = cache.as_ref() {
                if *cached_generation == generation && inserted.elapsed() <= CACHE_TTL {
                    return specs.clone();
                }
            }
        }
        let mut specs = Vec::new();
        if let Ok(views) = self.list() {
            for view in views {
                let Some(id) = ConnectorId::from_str(&view.id) else {
                    continue;
                };
                if view.status != "connected" || !view.enabled {
                    continue;
                }
                for capability in id.capabilities() {
                    // Lecture seule par défaut : les outils d'envoi n'apparaissent
                    // qu'après activation explicite du toggle « permettre l'envoi ».
                    if capability.requires_approval() && !view.send_allowed {
                        continue;
                    }
                    specs.push((id, *capability));
                }
            }
        }
        if let Ok(mut cache) = self.tool_specs_cache.lock() {
            *cache = Some((generation, Instant::now(), specs.clone()));
        }
        specs
    }

    // ---- WhatsApp gateway ---------------------------------------------

    async fn whatsapp_execute(
        &self,
        capability: Capability,
        args: &Value,
    ) -> Result<String, String> {
        let mut guard = self.whatsapp.lock().await;
        let Some(gateway) = guard.as_mut() else {
            return Err("La passerelle WhatsApp n'est pas démarrée.".into());
        };
        if !gateway.connected.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("WhatsApp n'est pas encore appairé.".into());
        }
        let request_id = format!("{}-{}", glm_memory::now_ms(), capability.as_str());
        let (sender, receiver) = tokio::sync::oneshot::channel();
        self.whatsapp_pending
            .lock()
            .await
            .insert(request_id.clone(), sender);
        let payload = serde_json::json!({
            "id": request_id,
            "capability": capability.as_str(),
            "args": args,
        });
        use tokio::io::AsyncWriteExt;
        let stdin = gateway
            .child
            .stdin
            .as_mut()
            .ok_or("Entrée de la passerelle indisponible.")?;
        stdin
            .write_all(format!("{payload}\n").as_bytes())
            .await
            .map_err(|error| error.to_string())?;
        match tokio::time::timeout(Duration::from_secs(30), receiver).await {
            Ok(Ok(result)) => result,
            _ => Err("La passerelle WhatsApp n'a pas répondu.".into()),
        }
    }

    pub async fn start_whatsapp(
        &self,
        app: AppHandle,
        command: Option<String>,
    ) -> Result<(), String> {
        let mut guard = self.whatsapp.lock().await;
        if guard.is_some() {
            return Ok(());
        }
        let (program, args) = match command.filter(|value| !value.trim().is_empty()) {
            Some(custom) => ("/bin/sh".to_string(), vec!["-lc".to_string(), custom]),
            None => {
                let script = materialize_gateway_script()?;
                (
                    "node".to_string(),
                    vec![script.to_string_lossy().into_owned()],
                )
            }
        };
        let mut child = tokio::process::Command::new(&program)
            .args(&args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| format!("Passerelle WhatsApp : {error}"))?;
        let stdout = child.stdout.take().ok_or("stdout indisponible")?;
        let stderr = child.stderr.take().ok_or("stderr indisponible")?;
        let connected = Arc::new(std::sync::atomic::AtomicBool::new(false));
        *guard = Some(WhatsAppGateway {
            child,
            connected: connected.clone(),
        });
        drop(guard);

        let manager_app = app.clone();
        let db = self.db.clone();
        let pending = self.whatsapp_pending.clone();
        let specs_generation = self.tool_specs_generation.clone();
        tokio::spawn(async move {
            use tokio::io::{AsyncBufReadExt, BufReader};
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(value) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                let kind = value.get("type").and_then(Value::as_str).unwrap_or("");
                if kind == "result" {
                    if let Some(id) = value.get("id").and_then(Value::as_str) {
                        let ok = value.get("ok").and_then(Value::as_bool).unwrap_or(false);
                        let result = if ok {
                            Ok(value
                                .get("data")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string())
                        } else {
                            Err(value
                                .get("message")
                                .and_then(Value::as_str)
                                .unwrap_or("Erreur de la passerelle WhatsApp")
                                .to_string())
                        };
                        if let Some(sender) = pending.lock().await.remove(id) {
                            let _ = sender.send(result);
                        }
                    }
                    continue;
                }
                let _ = manager_app.emit(
                    EVENT_WHATSAPP,
                    GatewayEvent {
                        id: "whatsapp".into(),
                        kind: kind.into(),
                        data: value
                            .get("qr")
                            .or_else(|| value.get("data"))
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        message: value
                            .get("message")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                    },
                );
                if kind == "status" {
                    let status = value.get("status").and_then(Value::as_str).unwrap_or("");
                    if status == "connected" {
                        connected.store(true, std::sync::atomic::Ordering::Relaxed);
                        specs_generation.fetch_add(1, Ordering::Relaxed);
                        let _ = db.set_connection_healthy("whatsapp", false);
                        let _ = db.add_connection_log("whatsapp", "success", "Appairé");
                    } else if status == "error" {
                        let message = value
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("Erreur WhatsApp");
                        let code = infer_error_code(message);
                        let _ = db.set_connection_failure(
                            "whatsapp",
                            message,
                            Some(code),
                            1,
                            Some(glm_memory::now_ms() + 30_000),
                        );
                        let _ = db.add_connection_log("whatsapp", "error", message);
                    } else if status == "disconnected" {
                        connected.store(false, std::sync::atomic::Ordering::Relaxed);
                        specs_generation.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        });
        tokio::spawn(async move {
            use tokio::io::{AsyncBufReadExt, BufReader};
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                eprintln!(
                    "WHATSAPP_GATEWAY: {}",
                    line.chars().take(300).collect::<String>()
                );
            }
        });
        self.touch_tool_specs();
        Ok(())
    }

    pub async fn stop_whatsapp(&self) {
        let mut guard = self.whatsapp.lock().await;
        if let Some(mut gateway) = guard.take() {
            let _ = gateway.child.kill().await;
            gateway
                .connected
                .store(false, std::sync::atomic::Ordering::Relaxed);
        }
        self.touch_tool_specs();
    }
}

fn materialize_gateway_script() -> Result<PathBuf, String> {
    let directory = glm_core::data_dir().join("gateway");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let path = directory.join("whatsapp-gateway.mjs");
    if !path.exists() {
        std::fs::write(&path, include_str!("../gateway/whatsapp-gateway.mjs"))
            .map_err(|error| error.to_string())?;
    }
    Ok(path)
}

/// IMAP/SMTP via curl, sans jamais exposer le mot de passe dans les arguments.
fn curl_imap(config: &ConnectorConfig, password: &str, request: &str) -> Result<String, String> {
    use std::io::Write;
    let host = config
        .extra
        .get("imapHost")
        .cloned()
        .unwrap_or_else(|| "127.0.0.1".into());
    let port = config
        .extra
        .get("imapPort")
        .cloned()
        .unwrap_or_else(|| "993".into());
    let scheme = if config.extra.get("imapSsl").map(String::as_str) == Some("false") {
        "imap"
    } else {
        "imaps"
    };
    let user = config.username.trim();
    if user.is_empty() || password.is_empty() {
        return Err("Identifiant IMAP manquant.".into());
    }
    let escaped = password.replace('\\', "\\\\").replace('"', "\\\"");
    let config_text = format!(
        "url = \"{scheme}://{host}:{port}/INBOX\"\nuser = \"{user}:{escaped}\"\nrequest = \"{request}\"\n"
    );
    let mut child = std::process::Command::new("curl")
        .args(["--silent", "--show-error", "--config", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("curl indisponible : {error}"))?;
    if let Some(stdin) = child.stdin.as_mut() {
        stdin
            .write_all(config_text.as_bytes())
            .map_err(|error| error.to_string())?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "IMAP : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn imap_search(config: &ConnectorConfig, password: &str, limit: u64) -> Result<String, String> {
    curl_imap(
        config,
        password,
        &format!("FETCH 1:{limit} (BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE)])"),
    )
}

fn imap_send(
    config: &ConnectorConfig,
    password: &str,
    to: &str,
    subject: &str,
    text: &str,
) -> Result<String, String> {
    use std::io::Write;
    if to.trim().is_empty() {
        return Err("Destinataire manquant.".into());
    }
    let host = config
        .extra
        .get("smtpHost")
        .cloned()
        .unwrap_or_else(|| "127.0.0.1".into());
    let port = config
        .extra
        .get("smtpPort")
        .cloned()
        .unwrap_or_else(|| "465".into());
    let user = config.username.trim();
    let escaped = password.replace('\\', "\\\\").replace('"', "\\\"");
    let message = format!("From: {user}\r\nTo: {to}\r\nSubject: {subject}\r\n\r\n{text}\r\n");
    let file = std::env::temp_dir().join(format!("glm-mail-{}.eml", glm_memory::now_ms()));
    {
        let mut handle = std::fs::File::create(&file).map_err(|error| error.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = handle.set_permissions(std::fs::Permissions::from_mode(0o600));
        }
        handle
            .write_all(message.as_bytes())
            .map_err(|error| error.to_string())?;
    }
    let config_text = format!(
        "url = \"smtps://{host}:{port}\"\nuser = \"{user}:{escaped}\"\nmail-from = \"{user}\"\nmail-rcpt = \"{to}\"\nupload-file = \"{}\"\nssl-reqd\n",
        file.to_string_lossy()
    );
    let mut child = std::process::Command::new("curl")
        .args(["--silent", "--show-error", "--config", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("curl indisponible : {error}"))?;
    if let Some(stdin) = child.stdin.as_mut() {
        stdin
            .write_all(config_text.as_bytes())
            .map_err(|error| error.to_string())?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    let _ = std::fs::remove_file(&file);
    if !output.status.success() {
        return Err(format!(
            "SMTP : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok("Message envoyé par SMTP.".into())
}

/// Vue initiale sans Secret Service (tests unitaires).
#[cfg(test)]
pub fn empty_view(id: ConnectorId) -> ConnectionView {
    let info = glm_connect::connector_info(id);
    ConnectionView {
        id: info.id,
        label: info.label,
        icon: info.icon,
        category: info.category.as_str().to_string(),
        auth: info.auth.as_str().to_string(),
        capabilities: info.capabilities,
        default_base_url: info.default_base_url,
        oauth_supported: info.oauth_supported,
        enabled: true,
        send_allowed: false,
        status: "needs-auth".into(),
        message: None,
        error_code: None,
        retry_count: 0,
        next_retry_at: None,
        identity: None,
        config: ConnectorConfig::default(),
        has_secret: false,
        last_sync: None,
        last_sync_items: 0,
        last_test: None,
        logs: Vec::new(),
        sync_logs: Vec::new(),
        conversations: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;

    #[test]
    fn exposes_sixteen_views() {
        let views: Vec<_> = ConnectorId::ALL.into_iter().map(empty_view).collect();
        assert_eq!(views.len(), 16);
        assert!(views.iter().all(|view| !view.capabilities.is_empty()));
        assert!(views.iter().all(|view| !view.send_allowed));
        assert_eq!(
            views
                .iter()
                .filter(|view| view.status == "needs-auth")
                .count(),
            16
        );
    }

    #[test]
    fn read_capabilities_do_not_require_approval() {
        for capability in [
            Capability::ReadMessages,
            Capability::ReadEvents,
            Capability::SearchNotes,
            Capability::ListRepos,
            Capability::ReadFeed,
        ] {
            assert!(!capability.requires_approval());
        }
    }

    #[test]
    fn manager_lists_connections_and_never_stores_secrets() {
        let directory = tempfile::tempdir().expect("tempdir");
        let db = Db::open(directory.path().join("glm.db")).expect("db");
        let manager = ConnectionManager::new(Arc::new(db));
        let views = manager.list().expect("list");
        assert_eq!(views.len(), 16);
        assert!(views
            .iter()
            .all(|view| view.status == "needs-auth" || view.status == "connected"));
        assert!(views.iter().all(|view| !view.send_allowed));

        let config = ConnectorConfig {
            base_url: "http://127.0.0.1:9999".into(),
            client_id: "mock-client".into(),
            extra: [("imapHost".to_string(), "127.0.0.1".to_string())]
                .into_iter()
                .collect(),
            ..ConnectorConfig::default()
        };
        manager
            .save_config(ConnectorId::Gmail, config)
            .expect("config");
        let view = manager.get(ConnectorId::Gmail).expect("get");
        assert_eq!(view.config.client_id, "mock-client");
        let record = manager.record(ConnectorId::Gmail).expect("record");
        assert!(!record.config.contains("access_token"));
        assert!(!record.config.contains("secret"));

        manager
            .set_send_allowed(ConnectorId::Gmail, true)
            .expect("send");
        assert!(manager.get(ConnectorId::Gmail).expect("get").send_allowed);
        manager
            .set_enabled(ConnectorId::Gmail, false)
            .expect("disable");
        assert_eq!(
            manager.get(ConnectorId::Gmail).expect("get").status,
            "disabled"
        );
        assert!(!manager
            .tool_specs()
            .iter()
            .any(|(id, _)| *id == ConnectorId::Gmail));
    }

    struct TestServer {
        addr: String,
        stop: Arc<std::sync::atomic::AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl TestServer {
        fn start<F>(handler: F) -> Self
        where
            F: Fn(&str, usize) -> (u16, String, Vec<(String, String)>) + Send + Sync + 'static,
        {
            use std::io::{Read, Write};
            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
            listener.set_nonblocking(true).expect("nonblocking");
            let addr = format!("http://{}", listener.local_addr().expect("addr"));
            let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let stop_thread = stop.clone();
            let thread = std::thread::spawn(move || {
                let mut count = 0usize;
                while !stop_thread.load(std::sync::atomic::Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                            let mut buffer = [0u8; 8192];
                            let read = stream.read(&mut buffer).unwrap_or(0);
                            let request = String::from_utf8_lossy(&buffer[..read]);
                            let path = request
                                .lines()
                                .next()
                                .and_then(|line| line.split_whitespace().nth(1))
                                .unwrap_or("/")
                                .to_string();
                            let (status, body, headers) = handler(&path, count);
                            count += 1;
                            let reason = match status {
                                200 => "OK",
                                401 => "Unauthorized",
                                429 => "Too Many Requests",
                                500 => "Internal Server Error",
                                _ => "Status",
                            };
                            let mut response = format!(
                                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
                                body.len()
                            );
                            for (key, value) in headers {
                                response.push_str(&format!("{key}: {value}\r\n"));
                            }
                            response.push_str("\r\n");
                            response.push_str(&body);
                            let _ = stream.write_all(response.as_bytes());
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                addr,
                stop,
                thread: Some(thread),
            }
        }
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    fn manager_with(
        server: &TestServer,
        id: ConnectorId,
        token: &str,
    ) -> (Arc<Db>, ConnectionManager) {
        let db = Arc::new(Db::open_in_memory().expect("db"));
        let manager = ConnectionManager::with_rate_interval(db.clone(), Duration::from_millis(5));
        manager
            .save_config(
                id,
                ConnectorConfig {
                    base_url: server.addr.clone(),
                    ..ConnectorConfig::default()
                },
            )
            .expect("config");
        manager.set_test_token(id, StoredToken::bearer(token));
        (db, manager)
    }

    #[test]
    fn backoff_progresse_30_120_300_plafonne() {
        assert_eq!(retry_delay_secs(1), 30);
        assert_eq!(retry_delay_secs(2), 120);
        assert_eq!(retry_delay_secs(3), 300);
        assert_eq!(retry_delay_secs(8), 300);
    }

    #[test]
    fn compte_les_elements_de_sync_et_classe_les_erreurs() {
        assert_eq!(count_sync_items(r#"{"result":[{"id":1},{"id":2}]}"#), 2);
        assert_eq!(count_sync_items(r#"[{"id":1}]"#), 1);
        assert_eq!(count_sync_items("[]"), 0);
        assert_eq!(infer_error_code("authentification requise"), "auth");
        assert_eq!(
            infer_error_code("limite de requêtes atteinte (réessayer dans 3 s)"),
            "rate_limit"
        );
        assert_eq!(
            infer_error_code("réseau : error sending request"),
            "network"
        );
        assert_eq!(
            infer_error_code("Dépendances WhatsApp absentes. Exécutez npm install"),
            "dependency"
        );
    }

    #[test]
    fn statut_exige_verification_live_et_persiste_les_erreurs() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("glm.db");
        let db = Arc::new(Db::open(&path).expect("db"));
        let manager = ConnectionManager::new(db.clone());
        manager.set_test_token(
            ConnectorId::Github,
            StoredToken::bearer("ghp_test_secret_123456"),
        );
        // Secret présent mais jamais vérifié : pas de vert fantôme.
        let before = manager.get(ConnectorId::Github).expect("avant");
        assert!(before.has_secret);
        assert_eq!(before.status, "needs-auth");
        // Erreur structurée persistée + reprise planifiée.
        db.set_connection_failure(
            "github",
            "authentification requise",
            Some("auth"),
            1,
            Some(12345),
        )
        .expect("échec");
        let after = manager.get(ConnectorId::Github).expect("après");
        assert_eq!(after.status, "error");
        assert_eq!(after.error_code.as_deref(), Some("auth"));
        assert_eq!(after.retry_count, 1);
        assert_eq!(after.next_retry_at, Some(12345));
        drop(manager);
        drop(db);
        // Redémarrage : l'état Erreur persiste.
        let reopened = ConnectionManager::new(Arc::new(Db::open(&path).expect("reopen")));
        reopened.set_test_token(
            ConnectorId::Github,
            StoredToken::bearer("ghp_test_secret_123456"),
        );
        let persisted = reopened.get(ConnectorId::Github).expect("persisté");
        assert_eq!(persisted.status, "error");
        assert_eq!(persisted.error_code.as_deref(), Some("auth"));
    }

    #[tokio::test]
    async fn ping_live_mocke_connecte_ou_passe_en_erreur_et_redige_le_secret() {
        let server = TestServer::start(|path, _| {
            if path == "/user" {
                (200, r#"{"login":"octo"}"#.into(), vec![])
            } else {
                (
                    500,
                    r#"{"message":"boom ghp_test_secret_123456"}"#.into(),
                    vec![],
                )
            }
        });
        let (db, manager) = manager_with(&server, ConnectorId::Github, "ghp_test_secret_123456");
        let view = manager.test(ConnectorId::Github).await.expect("test ok");
        assert_eq!(view.status, "connected");
        assert_eq!(view.identity.as_deref(), Some("octo"));
        assert!(view.last_test.is_some());
        assert!(view.sync_logs.is_empty());
        assert!(view.logs.iter().any(|log| log.message == "Test réussi"));

        let fail_server = TestServer::start(|_, _| {
            (
                500,
                r#"{"message":"boom ghp_test_secret_123456"}"#.into(),
                vec![],
            )
        });
        manager
            .save_config(
                ConnectorId::Github,
                ConnectorConfig {
                    base_url: fail_server.addr.clone(),
                    ..ConnectorConfig::default()
                },
            )
            .expect("config");
        let error = manager.test(ConnectorId::Github).await.expect_err("échec");
        assert!(
            !error.contains("ghp_test_secret_123456"),
            "secret fuité : {error}"
        );
        assert!(error.contains("••••"));
        let view = manager.get(ConnectorId::Github).expect("vue");
        assert_eq!(view.status, "error");
        assert_eq!(view.retry_count, 1);
        assert!(view.next_retry_at.is_some());
        assert!(!view.message.unwrap_or_default().contains("ghp_test_secret"));
        // Aucun secret dans la base (config + logs + message).
        let record = db
            .get_connection("github")
            .expect("record")
            .expect("present");
        assert!(!format!("{record:?}").contains("ghp_test_secret"));
    }

    #[tokio::test]
    async fn rate_limit_espace_les_appels_par_connecteur() {
        let times: Arc<std::sync::Mutex<Vec<Instant>>> =
            Arc::new(std::sync::Mutex::new(Vec::new()));
        let times_server = times.clone();
        let server = TestServer::start(move |path, _| {
            if path == "/user" {
                if let Ok(mut list) = times_server.lock() {
                    list.push(Instant::now());
                }
                (200, r#"{"login":"octo"}"#.into(), vec![])
            } else {
                (404, r#"{}"#.into(), vec![])
            }
        });
        let db = Arc::new(Db::open_in_memory().expect("db"));
        let manager = ConnectionManager::with_rate_interval(db, Duration::from_millis(120));
        manager
            .save_config(
                ConnectorId::Github,
                ConnectorConfig {
                    base_url: server.addr.clone(),
                    ..ConnectorConfig::default()
                },
            )
            .expect("config");
        manager.set_test_token(ConnectorId::Github, StoredToken::bearer("ghp_123456"));
        manager.test(ConnectorId::Github).await.expect("test 1");
        manager.test(ConnectorId::Github).await.expect("test 2");
        let times = times.lock().expect("times");
        assert_eq!(times.len(), 2);
        let gap = times[1].duration_since(times[0]);
        assert!(
            gap >= Duration::from_millis(90),
            "appels trop rapprochés : {gap:?}"
        );
    }

    #[tokio::test]
    async fn http_401_et_429_sont_classes_sans_crash() {
        let unauthorized =
            TestServer::start(|_, _| (401, r#"{"message":"Unauthorized"}"#.into(), vec![]));
        let (_db, manager) = manager_with(&unauthorized, ConnectorId::Github, "ghp_123456");
        assert!(manager.test(ConnectorId::Github).await.is_err());
        let view = manager.get(ConnectorId::Github).expect("vue");
        assert_eq!(view.status, "error");
        assert_eq!(view.error_code.as_deref(), Some("auth"));

        let limited = TestServer::start(|_, _| {
            (
                429,
                r#"{"message":"Too Many Requests"}"#.into(),
                vec![("Retry-After".into(), "7".into())],
            )
        });
        let (_db2, manager2) = manager_with(&limited, ConnectorId::Github, "ghp_123456");
        assert!(manager2.test(ConnectorId::Github).await.is_err());
        let view = manager2.get(ConnectorId::Github).expect("vue");
        assert_eq!(view.status, "error");
        assert_eq!(view.error_code.as_deref(), Some("rate_limit"));
        assert!(view
            .message
            .unwrap_or_default()
            .contains("limite de requêtes"));
    }

    #[tokio::test]
    async fn sync_echoue_puis_reprend_avec_backoff_et_journal() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let calls_server = calls.clone();
        let server = TestServer::start(move |path, _| {
            if path.starts_with("/user/repos") {
                let previous = calls_server.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if previous == 0 {
                    (500, r#"{"message":"panne"}"#.into(), vec![])
                } else {
                    (200, r#"[{"id":1},{"id":2}]"#.into(), vec![])
                }
            } else if path == "/user" {
                (200, r#"{"login":"octo"}"#.into(), vec![])
            } else {
                (404, r#"{}"#.into(), vec![])
            }
        });
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let (db, manager) = manager_with(&server, ConnectorId::Github, "ghp_123456");
        manager
            .db
            .set_connection_state("github", "connected", None)
            .expect("connecté");
        manager.sync_all(&handle).await;
        let view = manager.get(ConnectorId::Github).expect("vue");
        assert_eq!(view.status, "error");
        assert_eq!(view.retry_count, 1);
        assert!(view.next_retry_at.is_some());
        assert_eq!(view.sync_logs.len(), 1);
        assert_eq!(view.sync_logs[0].level, "error");
        assert_eq!(view.sync_logs[0].items, 0);
        // Un second cycle immédiat respecte le backoff (aucune nouvelle requête).
        let before = calls.load(std::sync::atomic::Ordering::SeqCst);
        manager.sync_all(&handle).await;
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), before);

        // Rétablissement : prochaine tentative due, ping OK puis sync 2 éléments.
        db.set_connection_failure("github", "panne", Some("api"), 1, Some(0))
            .expect("échéance");
        manager.sync_all(&handle).await;
        let view = manager.get(ConnectorId::Github).expect("vue rétablie");
        assert_eq!(view.status, "connected");
        assert_eq!(view.error_code, None);
        assert_eq!(view.retry_count, 0);
        assert_eq!(view.last_sync_items, 2);
        assert!(view.last_sync.is_some());
        assert!(view
            .sync_logs
            .iter()
            .any(|log| log.message.contains("Reconnexion automatique")));
        assert!(view
            .sync_logs
            .iter()
            .any(|log| log.message.contains("2 élément(s)") && log.items == 2));
        assert!(db
            .connection_events(10)
            .expect("events")
            .iter()
            .any(|event| event.connection_id == "github"));
    }

    #[tokio::test]
    async fn telegram_offset_persiste_et_aucune_relecture() {
        let requests = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let requests_server = requests.clone();
        let server = TestServer::start(move |path, _| {
            requests_server.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if path.contains("/getUpdates") {
                if path.contains("offset=101") {
                    (200, r#"{"ok":true,"result":[]}"#.into(), vec![])
                } else {
                    (
                        200,
                        r#"{"ok":true,"result":[{"update_id":100,"message":{"message_id":7,"date":1700000000,"chat":{"id":42,"title":"Alice"},"from":{"id":42,"first_name":"Alice"},"text":"Bonjour réel"}}]}"#.into(),
                        vec![],
                    )
                }
            } else {
                (200, r#"{"ok":true,"result":{}}"#.into(), vec![])
            }
        });
        let (db, manager) = manager_with(&server, ConnectorId::Telegram, "123456:secret-token");
        let record = manager.record(ConnectorId::Telegram).expect("record");
        let (capability, count) = manager.sync_telegram(&record).await.expect("sync 1");
        assert_eq!(capability, Capability::ReadMessages);
        assert_eq!(count, 1);
        assert_eq!(
            db.get_setting("connection.telegram.offset")
                .expect("setting"),
            Some("101".into())
        );
        let conversations = db
            .connection_conversations("telegram", 10)
            .expect("conversations");
        assert_eq!(conversations.len(), 1);
        assert_eq!(conversations[0].title, "Alice");
        assert_eq!(conversations[0].last_message, "Bonjour réel");
        let events_before = db.connection_events(20).expect("events").len();
        let (_cap2, count2) = manager.sync_telegram(&record).await.expect("sync 2");
        assert_eq!(count2, 0);
        assert_eq!(
            db.connection_events(20).expect("events").len(),
            events_before
        );
        assert_eq!(
            db.get_setting("connection.telegram.offset")
                .expect("setting"),
            Some("101".into())
        );
        // L'outil de lecture du chat lit l'historique persisté sans relancer getUpdates.
        let tool_output = manager
            .execute(
                ConnectorId::Telegram,
                Capability::ReadMessages,
                &serde_json::json!({"limit": 5}),
            )
            .await
            .expect("outil lecture");
        assert!(tool_output.contains("Bonjour réel"));
        assert!(requests.load(std::sync::atomic::Ordering::SeqCst) >= 2);
        // Aucune trace du jeton dans la base.
        let record = db
            .get_connection("telegram")
            .expect("record")
            .expect("present");
        assert!(!format!("{record:?}").contains("secret-token"));
    }

    #[tokio::test]
    async fn envoi_refuse_sans_toggle_et_outils_envoi_masques() {
        let server = TestServer::start(|_, _| (200, r#"{"ok":true}"#.into(), vec![]));
        let (_db, manager) = manager_with(&server, ConnectorId::Telegram, "123:token");
        manager
            .db
            .set_connection_state("telegram", "connected", None)
            .expect("connected");
        assert!(!manager
            .tool_specs()
            .iter()
            .any(|(id, cap)| *id == ConnectorId::Telegram && cap.requires_approval()));
        let error = manager
            .execute(
                ConnectorId::Telegram,
                Capability::SendMessage,
                &serde_json::json!({"channel":"42","text":"test"}),
            )
            .await
            .expect_err("lecture seule");
        assert!(error.contains("lecture seule"));
        manager
            .set_send_allowed(ConnectorId::Telegram, true)
            .expect("envoi");
        assert!(manager
            .tool_specs()
            .iter()
            .any(|(id, cap)| *id == ConnectorId::Telegram && *cap == Capability::SendMessage));
    }

    #[test]
    fn journal_conserve_les_cinq_dernieres_syncs_et_conversations() {
        let db = Db::open_in_memory().expect("db");
        for index in 1..=6 {
            db.add_connection_log_with(
                "telegram",
                "success",
                &format!("Sync {index}"),
                index,
                "sync",
            )
            .expect("log");
        }
        let logs = db.connection_sync_logs("telegram", 5).expect("logs");
        assert_eq!(logs.len(), 5);
        assert_eq!(logs[0].message, "Sync 6");
        assert_eq!(logs[0].items, 6);
        db.upsert_connection_conversation("telegram", "42", "Alice", Some("Alice"), "Salut", 1000)
            .expect("conv");
        db.upsert_connection_conversation("telegram", "42", "", Some("Alice"), "Encore", 2000)
            .expect("conv2");
        let conversations = db.connection_conversations("telegram", 10).expect("convs");
        assert_eq!(conversations.len(), 1);
        assert_eq!(conversations[0].last_message, "Encore");
        assert_eq!(conversations[0].title, "Alice");
        db.purge_connection_data("telegram").expect("purge");
        assert!(db
            .connection_conversations("telegram", 10)
            .expect("convs")
            .is_empty());
    }

    fn proof_db() -> Option<String> {
        std::env::var("GLM_CONNECTION_PROOF_DB").ok()
    }

    fn proof_manager(path: &str) -> (Arc<Db>, ConnectionManager) {
        let db = Arc::new(Db::open(path).expect("copie base réelle"));
        let manager = ConnectionManager::with_rate_interval(db.clone(), Duration::from_millis(120));
        let token = ConnectionManager::keychain_token(ConnectorId::Telegram)
            .expect("jeton Telegram absent du trousseau");
        manager.set_test_token(ConnectorId::Telegram, token);
        (db, manager)
    }

    #[tokio::test]
    #[ignore = "preuve réelle : copie de base + jeton Telegram au trousseau"]
    async fn manual_telegram_connect_real_proof() {
        let Some(path) = proof_db() else {
            eprintln!("GLM_CONNECTION_PROOF_DB absent : preuve ignorée.");
            return;
        };
        let (db, manager) = proof_manager(&path);
        // Repart d'un état « à vérifier » avec le secret réel présent.
        db.set_connection_needs_auth("telegram").expect("reset");
        let before = manager.get(ConnectorId::Telegram).expect("avant");
        assert!(before.has_secret);
        assert_eq!(before.status, "needs-auth");
        let verified = manager
            .test(ConnectorId::Telegram)
            .await
            .expect("getMe réel");
        assert_eq!(verified.status, "connected");
        let identity = verified.identity.clone().expect("identité getMe");
        assert!(
            identity.starts_with('@'),
            "identité inattendue : {identity}"
        );
        assert!(verified.last_test.is_some());
        eprintln!(
            "PREUVE connexion telegram: status={} identite={} dernier_ping={:?}",
            verified.status, identity, verified.last_test
        );
        drop(manager);
        drop(db);
        // Redémarrage : l'état connecté et l'identité persistent.
        let reopened_db = Arc::new(Db::open(&path).expect("réouverture"));
        let reopened =
            ConnectionManager::with_rate_interval(reopened_db.clone(), Duration::from_millis(120));
        let token = ConnectionManager::keychain_token(ConnectorId::Telegram).expect("jeton");
        reopened.set_test_token(ConnectorId::Telegram, token);
        let persisted = reopened.get(ConnectorId::Telegram).expect("persisté");
        assert_eq!(persisted.status, "connected");
        assert_eq!(persisted.identity.as_deref(), Some(identity.as_str()));
        eprintln!(
            "PREUVE persistance telegram: status={} identite={:?}",
            persisted.status, persisted.identity
        );

        // Jeton invalide réel (123:invalid) : Erreur auth localisée, aucun crash.
        let bad_db = Arc::new(Db::open_in_memory().expect("db invalide"));
        let bad = ConnectionManager::with_rate_interval(bad_db, Duration::from_millis(10));
        bad.set_test_token(ConnectorId::Telegram, StoredToken::bearer("123:invalid"));
        let error = bad
            .test(ConnectorId::Telegram)
            .await
            .expect_err("jeton invalide");
        let view = bad.get(ConnectorId::Telegram).expect("vue erreur");
        assert_eq!(view.status, "error");
        assert_eq!(view.error_code.as_deref(), Some("auth"));
        assert!(view.next_retry_at.is_some());
        eprintln!(
            "PREUVE jeton invalide: status={} error_code={:?} message={:?}",
            view.status, view.error_code, error
        );
    }

    #[tokio::test]
    #[ignore = "preuve réelle : message envoyé par l'utilisateur au bot + copie de base"]
    async fn manual_telegram_read_real_proof() {
        let Some(path) = proof_db() else {
            eprintln!("GLM_CONNECTION_PROOF_DB absent : preuve ignorée.");
            return;
        };
        let (db, manager) = proof_manager(&path);
        let record = manager.record(ConnectorId::Telegram).expect("record");
        let (_cap, count) = manager
            .sync_telegram(&record)
            .await
            .expect("sync Telegram réel");
        let offset = db
            .get_setting("connection.telegram.offset")
            .expect("setting")
            .unwrap_or_default();
        let conversations = db
            .connection_conversations("telegram", 20)
            .expect("conversations");
        let events = db
            .connection_events(200)
            .expect("events")
            .into_iter()
            .filter(|event| event.connection_id == "telegram")
            .collect::<Vec<_>>();
        eprintln!(
            "PREUVE lecture telegram: nouveaux={} offset={} conversations={} events={}",
            count,
            offset,
            conversations.len(),
            events.len()
        );
        if let Ok(expected) = std::env::var("GLM_EXPECT_MESSAGE") {
            let found = events.iter().any(|event| event.body.contains(&expected))
                || conversations
                    .iter()
                    .any(|conv| conv.last_message.contains(&expected));
            assert!(found, "message attendu introuvable : {expected}");
            eprintln!("PREUVE message réel retrouvé: {:?}", expected);
        }
        assert!(count >= 1, "aucun nouvel update Telegram");
        let (_cap2, count2) = manager.sync_telegram(&record).await.expect("second sync");
        assert_eq!(count2, 0, "les anciens updates ne doivent pas être relus");
        let events_after = db
            .connection_events(200)
            .expect("events")
            .into_iter()
            .filter(|event| event.connection_id == "telegram")
            .count();
        assert_eq!(events_after, events.len());
        eprintln!(
            "PREUVE offset telegram: second_sync_nouveaux={} offset={} events={}",
            count2,
            db.get_setting("connection.telegram.offset")
                .ok()
                .flatten()
                .unwrap_or_default(),
            events_after
        );
    }

    #[tokio::test]
    #[ignore = "preuve réelle : modèle DeepSeek + outil connection_telegram sur la copie de base"]
    async fn manual_telegram_chat_tool_real_proof() {
        use glm_llm::{ChatEvent, Message};
        let Some(path) = proof_db() else {
            eprintln!("GLM_CONNECTION_PROOF_DB absent : preuve ignorée.");
            return;
        };
        let token = ConnectionManager::keychain_token(ConnectorId::Telegram).expect("jeton");
        let state = AppState::new(Db::open(&path).expect("copie base"));
        state
            .connections
            .set_test_token(ConnectorId::Telegram, token);
        // S'assure que le connecteur est dans l'état connecté de la copie.
        if state
            .connections
            .get(ConnectorId::Telegram)
            .expect("vue")
            .status
            != "connected"
        {
            let manager =
                ConnectionManager::with_rate_interval(state.db.clone(), Duration::from_millis(120));
            let token = ConnectionManager::keychain_token(ConnectorId::Telegram).expect("jeton");
            manager.set_test_token(ConnectorId::Telegram, token);
            manager.test(ConnectorId::Telegram).await.expect("ping");
        }
        let definitions = crate::tools::definitions(&state);
        let read_spec = definitions
            .iter()
            .find(|spec| spec.definition.name == "connection_telegram_read_messages")
            .expect("outil lecture Telegram exposé")
            .clone();
        let direct = crate::tools::execute(&state, &read_spec, &serde_json::json!({"limit":10}))
            .await
            .expect("lecture événements");
        if let Ok(expected) = std::env::var("GLM_EXPECT_MESSAGE") {
            assert!(
                direct.contains(&expected),
                "message absent de l'outil: {direct}"
            );
        }
        let provider =
            crate::commands::resolve_provider(&state.db, "deepseek").expect("provider DeepSeek");
        let model = std::env::var("GLM_PROOF_MODEL").unwrap_or_else(|_| "deepseek-flash".into());
        let tools = definitions
            .iter()
            .filter(|spec| spec.definition.name.starts_with("connection_telegram_"))
            .map(|spec| spec.definition.clone())
            .collect::<Vec<_>>();
        let mut conversation = vec![
            Message::system(
                "Tu es GLM Desktop. Utilise les outils connecteurs disponibles pour répondre.",
            ),
            Message::user("Qu'est-ce que j'ai raté sur Telegram ? Cite les messages réels."),
        ];
        let mut final_answer = String::new();
        let mut tool_called = false;
        for _ in 0..4 {
            let mut receiver = provider
                .chat_with_options(
                    &model,
                    conversation.clone(),
                    tools.clone(),
                    glm_llm::SamplingOptions::default(),
                    tokio_util::sync::CancellationToken::new(),
                )
                .await
                .expect("appel modèle");
            let mut text = String::new();
            let mut calls = Vec::new();
            while let Some(event) = receiver.recv().await {
                match event {
                    ChatEvent::Token { delta } => text.push_str(&delta),
                    ChatEvent::ToolCall {
                        id,
                        name,
                        arguments,
                    } => calls.push(glm_llm::ToolCall {
                        id,
                        name,
                        arguments,
                    }),
                    ChatEvent::Error { message } => panic!("erreur modèle: {message}"),
                    ChatEvent::Done { .. } => break,
                    _ => {}
                }
            }
            if calls.is_empty() {
                final_answer = text;
                break;
            }
            conversation.push(glm_llm::Message::assistant_tool_calls(
                text.clone(),
                calls.clone(),
            ));
            for call in calls {
                let spec = definitions
                    .iter()
                    .find(|spec| spec.definition.name == call.name)
                    .expect("outil appelé connu");
                let result = crate::tools::execute(&state, spec, &call.arguments)
                    .await
                    .expect("exécution outil connecteur");
                if call.name == "connection_telegram_read_messages" {
                    tool_called = true;
                }
                if let Ok(expected) = std::env::var("GLM_EXPECT_MESSAGE") {
                    assert!(
                        result.contains(&expected)
                            || call.name != "connection_telegram_read_messages"
                    );
                }
                conversation.push(glm_llm::Message::tool_result(&call, result));
            }
        }
        assert!(
            tool_called,
            "le modèle n'a pas appelé connection_telegram_read_messages"
        );
        assert!(!final_answer.trim().is_empty());
        eprintln!(
            "PREUVE chat sourcé telegram: outil_appele={} modele={} reponse={:?}",
            tool_called,
            model,
            final_answer.chars().take(300).collect::<String>()
        );
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_telegram_send_generation(
        app: &tauri::App<tauri::test::MockRuntime>,
        state: &AppState,
        session_id: &str,
        assistant_id: &str,
        chat_id: &str,
        text: &str,
        approvals: Arc<std::sync::Mutex<Vec<Value>>>,
        allow: bool,
    ) -> Vec<glm_memory::ToolCallRecord> {
        use glm_llm::Message;
        let provider =
            crate::commands::resolve_provider(&state.db, "deepseek").expect("provider DeepSeek");
        let model = std::env::var("GLM_PROOF_MODEL").unwrap_or_else(|_| "deepseek-flash".into());
        let conversation = vec![
            Message::system(format!(
                "Tu es GLM Desktop. Utilise UNE SEULE FOIS l'outil connection_telegram_send_message pour envoyer le texte exact « {text} » au chat {chat_id}. N'utilise aucun autre outil."
            )),
            Message::user("Envoie le message Telegram demandé."),
        ];
        let _cancel = crate::chat::start_generation(
            app.handle().clone(),
            state.clone(),
            session_id.to_string(),
            assistant_id.to_string(),
            provider,
            "deepseek".into(),
            model,
            None,
            None,
            None,
            conversation,
        );
        let mut approved_once = false;
        for _ in 0..1200 {
            // Traite les demandes d'approbation en attente.
            let pending = {
                let mut map = state.approvals.lock().expect("approvals");
                let key = map
                    .keys()
                    .find(|key| {
                        map.get(*key)
                            .map(|entry| entry.tool_name == "connection_telegram_send_message")
                            .unwrap_or(false)
                    })
                    .cloned();
                key.and_then(|key| map.remove(&key))
            };
            if let Some(pending) = pending {
                let decision = allow && !approved_once;
                approved_once = approved_once || decision;
                let _ = pending.sender.send(decision);
            }
            let running = state
                .generations
                .lock()
                .map(|map| map.contains_key(session_id))
                .unwrap_or(false);
            if !running && (approved_once || !allow) {
                // Laisse le temps à la persistance finale si nécessaire.
                tokio::time::sleep(Duration::from_millis(50)).await;
                let still = state
                    .generations
                    .lock()
                    .map(|map| map.contains_key(session_id))
                    .unwrap_or(false);
                if !still {
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let _ = approvals;
        state.db.list_tool_calls(session_id).unwrap_or_default()
    }

    #[tokio::test]
    #[ignore = "preuve réelle : approbation/refus d'envoi Telegram via chat (accord explicite requis)"]
    async fn manual_telegram_chat_approval_real_proof() {
        use tauri::Listener;
        let Some(path) = proof_db() else {
            eprintln!("GLM_CONNECTION_PROOF_DB absent : preuve ignorée.");
            return;
        };
        let token = ConnectionManager::keychain_token(ConnectorId::Telegram).expect("jeton");
        let state = AppState::new(Db::open(&path).expect("copie base"));
        state
            .connections
            .set_test_token(ConnectorId::Telegram, token);
        state
            .db
            .set_setting("memory.autoExtract", "false")
            .expect("autoExtract");
        state
            .connections
            .set_send_allowed(ConnectorId::Telegram, true)
            .expect("send allowed");
        let chat_id = state
            .db
            .connection_conversations("telegram", 5)
            .expect("conversations")
            .first()
            .expect("conversation Telegram")
            .external_id
            .clone();
        let app = tauri::test::mock_app();
        let payloads: Arc<std::sync::Mutex<Vec<Value>>> =
            Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured = payloads.clone();
        app.listen(crate::chat::EVENT_APPROVAL, move |event| {
            if let Ok(value) = serde_json::from_str::<Value>(event.payload()) {
                if let Ok(mut list) = captured.lock() {
                    list.push(value);
                }
            }
        });

        // 1) Refus explicite : rien n'est envoyé, l'appel est journalisé denied.
        let deny_text =
            std::env::var("GLM_DENY_TEXT").unwrap_or_else(|_| "TEST-GLM-REFUS-2026".into());
        let session = state
            .db
            .create_session("Audit approbation refus", None, "glm")
            .expect("session refus");
        state
            .db
            .append_message(glm_memory::NewMessage {
                session_id: &session.id,
                role: "user",
                content: "Envoie le message Telegram demandé.",
                reasoning: None,
                model: None,
            })
            .expect("user");
        let assistant = state
            .db
            .append_message(glm_memory::NewMessage {
                session_id: &session.id,
                role: "assistant",
                content: "",
                reasoning: None,
                model: Some("deepseek-flash"),
            })
            .expect("assistant");
        let calls = run_telegram_send_generation(
            &app,
            &state,
            &session.id,
            &assistant.id,
            &chat_id,
            &deny_text,
            payloads.clone(),
            false,
        )
        .await;
        let denied = calls
            .iter()
            .find(|call| call.name == "connection_telegram_send_message")
            .expect("appel outil send_message journalisé");
        assert_eq!(denied.status, "denied");
        assert!(denied.result.contains("refusé"));
        let captured = payloads.lock().expect("payloads").clone();
        let approval = captured
            .iter()
            .find(|payload| {
                payload.get("name").and_then(Value::as_str)
                    == Some("connection_telegram_send_message")
            })
            .expect("payload d'approbation capturé");
        let approval_text = |key: &str| {
            approval
                .pointer(&format!("/arguments/{key}"))
                .map(|value| match value {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                })
                .unwrap_or_default()
        };
        let target = if approval_text("channel").is_empty() {
            approval_text("to")
        } else {
            approval_text("channel")
        };
        assert_eq!(target, chat_id);
        assert_eq!(approval_text("text"), deny_text);
        assert_eq!(
            approval.get("autoApprovable").and_then(Value::as_bool),
            Some(false)
        );
        assert_eq!(
            approval.get("alwaysAllowEnabled").and_then(Value::as_bool),
            Some(false)
        );
        eprintln!(
            "PREUVE refus approbation: statut={} resultat={:?} apercu_channel={} autoApprovable={} alwaysAllow={}",
            denied.status,
            denied.result,
            target,
            approval.get("autoApprovable").and_then(Value::as_bool).unwrap_or(true),
            approval.get("alwaysAllowEnabled").and_then(Value::as_bool).unwrap_or(true)
        );

        // 2) Accord explicite : l'outil exécute l'envoi réel et journalise done.
        if std::env::var("GLM_APPROVAL_TEXT").is_ok() {
            let send_text = std::env::var("GLM_APPROVAL_TEXT").expect("texte");
            let session = state
                .db
                .create_session("Audit approbation accord", None, "glm")
                .expect("session accord");
            state
                .db
                .append_message(glm_memory::NewMessage {
                    session_id: &session.id,
                    role: "user",
                    content: "Envoie le message Telegram demandé.",
                    reasoning: None,
                    model: None,
                })
                .expect("user");
            let assistant = state
                .db
                .append_message(glm_memory::NewMessage {
                    session_id: &session.id,
                    role: "assistant",
                    content: "",
                    reasoning: None,
                    model: Some("deepseek-flash"),
                })
                .expect("assistant");
            let calls = run_telegram_send_generation(
                &app,
                &state,
                &session.id,
                &assistant.id,
                &chat_id,
                &send_text,
                payloads.clone(),
                true,
            )
            .await;
            let done = calls
                .iter()
                .find(|call| call.name == "connection_telegram_send_message")
                .expect("appel outil send_message journalisé");
            assert_eq!(done.status, "done", "resultat: {}", done.result);
            let value: Value = serde_json::from_str(&done.result).unwrap_or(Value::Null);
            assert_eq!(
                value.get("ok").and_then(Value::as_bool),
                Some(true),
                "{}",
                done.result
            );
            let message_id = value
                .pointer("/result/message_id")
                .map(Value::to_string)
                .unwrap_or_default();
            eprintln!(
                "PREUVE accord approbation: statut={} ok=true message_id={} texte={:?}",
                done.status, message_id, send_text
            );
        }
    }

    #[tokio::test]
    #[ignore = "preuve réelle : coupure réseau simulée, backoff 30 s et reconnexion Telegram"]
    async fn manual_telegram_network_recovery_real_proof() {
        let Some(path) = proof_db() else {
            eprintln!("GLM_CONNECTION_PROOF_DB absent : preuve ignorée.");
            return;
        };
        let (db, manager) = proof_manager(&path);
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        manager
            .db
            .set_connection_healthy("telegram", true)
            .expect("healthy");
        let mut config = manager.get(ConnectorId::Telegram).expect("vue").config;
        config.base_url = "http://127.0.0.1:9".into();
        manager
            .save_config(ConnectorId::Telegram, config.clone())
            .expect("base coupée");
        manager.sync_all(&handle).await;
        let failed = manager.get(ConnectorId::Telegram).expect("échec");
        assert_eq!(failed.status, "error");
        assert_eq!(failed.error_code.as_deref(), Some("network"));
        assert_eq!(failed.retry_count, 1);
        let next_retry = failed.next_retry_at.expect("reprise planifiée");
        assert!(failed
            .sync_logs
            .iter()
            .any(|log| log.level == "error" && log.message.contains("Sync read_messages")));
        eprintln!(
            "PREUVE coupure réseau: status={} error_code={:?} retry_count={} prochaine_tentative_dans={}s journal_error={:?}",
            failed.status,
            failed.error_code,
            failed.retry_count,
            (next_retry - glm_memory::now_ms()).max(0) / 1000,
            failed.sync_logs.first().map(|log| log.message.clone())
        );
        // Rétablissement du réseau mais backoff pas encore échu : aucun appel.
        config.base_url = String::new();
        manager
            .save_config(ConnectorId::Telegram, config)
            .expect("réseau rétabli");
        let logs_before = manager.get(ConnectorId::Telegram).expect("vue").logs.len();
        manager.sync_all(&handle).await;
        assert_eq!(
            manager.get(ConnectorId::Telegram).expect("vue").logs.len(),
            logs_before,
            "le backoff doit empêcher une reprise prématurée"
        );
        let wait_ms = (next_retry - glm_memory::now_ms()).max(0) as u64 + 600;
        eprintln!(
            "PREUVE backoff: attente réelle de {} ms avant reprise",
            wait_ms
        );
        tokio::time::sleep(Duration::from_millis(wait_ms)).await;
        manager.sync_all(&handle).await;
        let recovered = manager.get(ConnectorId::Telegram).expect("rétabli");
        assert_eq!(recovered.status, "connected");
        assert_eq!(recovered.error_code, None);
        assert_eq!(recovered.retry_count, 0);
        assert!(recovered
            .sync_logs
            .iter()
            .any(|log| log.message.contains("Reconnexion automatique réussie")));
        assert!(recovered
            .sync_logs
            .iter()
            .any(|log| log.level == "success" && log.message.starts_with("Sync read_messages")));
        eprintln!(
            "PREUVE reconnexion automatique: status={} error_code={:?} retry_count={} journal={:?}",
            recovered.status,
            recovered.error_code,
            recovered.retry_count,
            recovered
                .sync_logs
                .iter()
                .map(|log| format!("{}:{}", log.level, log.message))
                .collect::<Vec<_>>()
        );
        let _ = db;
    }

    #[tokio::test]
    #[ignore = "preuve réelle : espacement des appels Telegram (rate-limit 2 s)"]
    async fn manual_telegram_rate_limit_real_proof() {
        let db = Arc::new(Db::open_in_memory().expect("db"));
        let manager = ConnectionManager::new(db);
        let token = ConnectionManager::keychain_token(ConnectorId::Telegram).expect("jeton");
        manager.set_test_token(ConnectorId::Telegram, token);
        let started = Instant::now();
        manager
            .test(ConnectorId::Telegram)
            .await
            .expect("premier appel");
        manager
            .test(ConnectorId::Telegram)
            .await
            .expect("second appel");
        let elapsed = started.elapsed();
        assert!(
            elapsed >= Duration::from_millis(1900),
            "appels trop rapprochés : {elapsed:?}"
        );
        eprintln!(
            "PREUVE rate-limit Telegram: 2 appels réels espacés de {:?} (limite conservatrice 2 s)",
            elapsed
        );
    }

    #[tokio::test]
    #[ignore = "preuve réelle : envoi Telegram après accord explicite de l'utilisateur"]
    async fn manual_telegram_send_real_proof() {
        let Some(path) = proof_db() else {
            eprintln!("GLM_CONNECTION_PROOF_DB absent : preuve ignorée.");
            return;
        };
        let text = std::env::var("GLM_SEND_TEXT").expect("GLM_SEND_TEXT requis");
        let (db, manager) = proof_manager(&path);
        let record = manager.record(ConnectorId::Telegram).expect("record");
        let conversations = db
            .connection_conversations("telegram", 20)
            .expect("conversations");
        let chat_id = std::env::var("GLM_SEND_CHAT_ID")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| {
                conversations
                    .first()
                    .map(|conv| conv.external_id.clone())
                    .expect("aucune conversation Telegram")
            });
        // Sans l'autorisation d'envoi, refus immédiat et aucun appel réseau.
        manager
            .set_send_allowed(ConnectorId::Telegram, false)
            .expect("send off");
        let refused = manager
            .execute(
                ConnectorId::Telegram,
                Capability::SendMessage,
                &serde_json::json!({"channel": chat_id, "text": text}),
            )
            .await
            .expect_err("envoi lecture seule");
        assert!(refused.contains("lecture seule"));
        eprintln!("PREUVE refus sans autorisation: {:?}", refused);
        manager
            .set_send_allowed(ConnectorId::Telegram, true)
            .expect("send on");
        let _ = record;
        let result = manager
            .execute(
                ConnectorId::Telegram,
                Capability::SendMessage,
                &serde_json::json!({"channel": chat_id, "text": text}),
            )
            .await
            .expect("envoi Telegram réel");
        let value: Value = serde_json::from_str(&result).unwrap_or(Value::Null);
        assert_eq!(
            value.get("ok").and_then(Value::as_bool),
            Some(true),
            "réponse Telegram: {result}"
        );
        let message_id = value
            .pointer("/result/message_id")
            .map(|value| value.to_string())
            .unwrap_or_default();
        eprintln!(
            "PREUVE envoi telegram: chat_id={} ok=true message_id={} texte={:?}",
            chat_id, message_id, text
        );
    }

    #[test]
    fn connector_categories_are_grouped() {
        let messaging: Vec<_> = ConnectorId::ALL
            .into_iter()
            .filter(|id| id.category() == glm_connect::Category::Messaging)
            .collect();
        assert_eq!(messaging.len(), 4);
    }
    #[tokio::test]
    async fn rss_feed_test_sync_dedup_and_events() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let calls_server = calls.clone();
        let server = TestServer::start(move |_, _| {
            calls_server.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            (
                200,
                r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Veille GLM</title>
                <item><title>Premier article</title><link>https://example.org/1</link>
                <description>Résumé un</description><pubDate>Mon, 28 Dec 2026 10:00:00 +0000</pubDate><guid>one</guid></item>
                <item><title>Second article</title><link>https://example.org/2</link>
                <description>Résumé deux</description><pubDate>Mon, 28 Dec 2026 11:00:00 +0000</pubDate><guid>two</guid></item>
                </channel></rss>"#
                    .into(),
                vec![],
            )
        });
        let (db, manager) = manager_with(&server, ConnectorId::Rss, "");
        let view = manager.test(ConnectorId::Rss).await.expect("test rss");
        assert_eq!(view.status, "connected");
        assert_eq!(view.identity.as_deref(), Some("Veille GLM"));
        let record = manager.record(ConnectorId::Rss).expect("record");
        let (_, first) = manager.sync_rss(&record).await.expect("sync 1");
        assert_eq!(first, 2);
        let (_, second) = manager.sync_rss(&record).await.expect("sync 2");
        assert_eq!(second, 0);
        let events = db.connection_events(10).expect("events");
        let rss_events: Vec<_> = events
            .iter()
            .filter(|event| event.connection_id == "rss")
            .collect();
        assert_eq!(rss_events.len(), 2);
        assert!(rss_events.iter().all(|event| event.kind == "read_feed"));
        assert!(rss_events
            .iter()
            .any(|event| event.title.contains("Premier article")
                && event.body.contains("https://example.org/1")
                && event.body.contains("publishedAt")));
        assert!(manager
            .execute(
                ConnectorId::Rss,
                Capability::ReadFeed,
                &serde_json::json!({}),
            )
            .await
            .expect("outil rss")
            .contains("Premier article"));
        assert!(calls.load(std::sync::atomic::Ordering::SeqCst) >= 3);
    }
}
