//! Gestion des connexions applicatives : état, secrets, OAuth, sync, outils.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glm_connect::{Capability, ConnectorConfig, ConnectorId, HttpConnection, StoredToken};
use glm_memory::{ConnectionLog, ConnectionRecord, Db};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter};

use crate::secrets;

pub const EVENT_UPDATE: &str = "connections://update";
pub const EVENT_OAUTH: &str = "connections://oauth";
pub const EVENT_WHATSAPP: &str = "connections://whatsapp";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionLogView {
    pub level: String,
    pub message: String,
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
    pub config: ConnectorConfig,
    pub has_secret: bool,
    pub last_sync: Option<i64>,
    pub last_test: Option<i64>,
    pub logs: Vec<ConnectionLogView>,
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
}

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

fn token(id: ConnectorId) -> Option<StoredToken> {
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

impl ConnectionManager {
    pub fn new(db: Arc<Db>) -> Self {
        for id in ConnectorId::ALL {
            let _ = db.ensure_connection(id.as_str());
        }
        Self {
            db,
            limits: std::sync::Mutex::new(HashMap::new()),
            whatsapp: tokio::sync::Mutex::new(None),
            whatsapp_pending: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        }
    }

    fn record(&self, id: ConnectorId) -> Result<ConnectionRecord, String> {
        self.db
            .ensure_connection(id.as_str())
            .map_err(|error| error.to_string())
    }

    fn status(&self, id: ConnectorId, record: &ConnectionRecord) -> (String, Option<String>) {
        if !record.enabled {
            return ("disabled".into(), None);
        }
        if id == ConnectorId::Whatsapp {
            if let Ok(guard) = self.whatsapp.try_lock() {
                if let Some(gateway) = guard.as_ref() {
                    if gateway.connected.load(std::sync::atomic::Ordering::Relaxed) {
                        return ("connected".into(), None);
                    }
                    return ("needs-auth".into(), None);
                }
            }
            return (record.state.clone(), record.message.clone());
        }
        let secret = token(id);
        if secret.as_ref().map(StoredToken::is_empty).unwrap_or(true) {
            return ("needs-auth".into(), None);
        }
        match record.state.as_str() {
            "error" => ("error".into(), record.message.clone()),
            "disabled" => ("disabled".into(), None),
            _ => ("connected".into(), None),
        }
    }

    fn view(&self, id: ConnectorId, record: &ConnectionRecord) -> ConnectionView {
        let info = glm_connect::connector_info(id);
        let (status, message) = self.status(id, record);
        let logs = self
            .db
            .connection_logs(id.as_str(), 5)
            .unwrap_or_default()
            .into_iter()
            .map(|entry: ConnectionLog| ConnectionLogView {
                level: entry.level,
                message: entry.message,
                created_at: entry.created_at,
            })
            .collect();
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
            config: config(record),
            has_secret: token(id).is_some(),
            last_sync: record.last_sync,
            last_test: record.last_test,
            logs,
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
        self.get(id)
    }

    pub fn set_enabled(&self, id: ConnectorId, enabled: bool) -> Result<(), String> {
        self.db
            .set_connection_enabled(id.as_str(), enabled)
            .map_err(|error| error.to_string())?;
        if !enabled {
            self.db
                .set_connection_state(id.as_str(), "disabled", None)
                .map_err(|error| error.to_string())?;
        } else {
            let state = if token(id).is_some() {
                "connected"
            } else {
                "needs-auth"
            };
            self.db
                .set_connection_state(id.as_str(), state, None)
                .map_err(|error| error.to_string())?;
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
        Ok(())
    }

    pub fn store_secret(&self, id: ConnectorId, value: StoredToken) -> Result<(), String> {
        store_token(id, &value)?;
        self.db
            .set_connection_state(id.as_str(), "connected", None)
            .map_err(|error| error.to_string())?;
        let _ = self
            .db
            .add_connection_log(id.as_str(), "info", "Secret enregistré");
        Ok(())
    }

    pub fn disconnect(&self, id: ConnectorId) -> Result<(), String> {
        secrets::delete(&account(id))?;
        self.db
            .set_connection_state(id.as_str(), "needs-auth", None)
            .map_err(|error| error.to_string())?;
        let _ = self
            .db
            .add_connection_log(id.as_str(), "info", "Déconnecté");
        Ok(())
    }

    pub fn purge(&self, id: ConnectorId) -> Result<(), String> {
        self.db
            .purge_connection_data(id.as_str())
            .map_err(|error| error.to_string())?;
        let _ = self
            .db
            .add_connection_log(id.as_str(), "info", "Données de sync purgées");
        Ok(())
    }

    fn marked_error(&self, id: ConnectorId, message: &str) {
        let _ = self
            .db
            .set_connection_state(id.as_str(), "error", Some(message));
        let _ = self.db.add_connection_log(
            id.as_str(),
            "error",
            &message.chars().take(400).collect::<String>(),
        );
    }

    fn marked_connected(&self, id: ConnectorId) {
        let _ = self.db.set_connection_state(id.as_str(), "connected", None);
        let _ = self.db.mark_connection_tested(id.as_str());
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
                .map(|previous| Duration::from_secs(2).saturating_sub(previous.elapsed()))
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
        let token = token(id).ok_or("Authentification requise.")?;
        Ok(HttpConnection::new(id, &config(&record), token))
    }

    pub async fn test(&self, id: ConnectorId) -> Result<ConnectionView, String> {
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
            self.marked_connected(id);
            return self.get(id);
        }
        if id == ConnectorId::Imap {
            let secret = token(id).ok_or("Authentification requise.")?;
            let record = self.record(id)?;
            self.wait_rate(id).await;
            match imap_search(&config(&record), secret.secret(), 1) {
                Ok(value) => value,
                Err(error) => {
                    self.marked_error(id, &error);
                    return Err(error);
                }
            };
            self.marked_connected(id);
            return self.get(id);
        }
        let http = self.http(id)?;
        self.wait_rate(id).await;
        match http.ping().await {
            Ok(()) => {
                self.marked_connected(id);
                let _ = self
                    .db
                    .add_connection_log(id.as_str(), "success", "Test réussi");
                self.get(id)
            }
            Err(error) => {
                let message = error.to_string();
                self.marked_error(id, &message);
                Err(message)
            }
        }
    }

    pub async fn execute(
        &self,
        id: ConnectorId,
        capability: Capability,
        args: &Value,
    ) -> Result<String, String> {
        let record = self.record(id)?;
        if !record.enabled {
            return Err("Ce connecteur est désactivé.".into());
        }
        if capability.requires_approval() && !record.send_allowed {
            return Err("L'envoi est désactivé pour ce connecteur (lecture seule).".into());
        }
        if id == ConnectorId::Whatsapp {
            return self.whatsapp_execute(capability, args).await;
        }
        if id == ConnectorId::Imap {
            let secret = token(id).ok_or("Authentification requise.")?;
            self.wait_rate(id).await;
            let config = config(&record);
            let result = match capability {
                Capability::SendMessage => imap_send(
                    &config,
                    secret.secret(),
                    args.get("to").and_then(Value::as_str).unwrap_or(""),
                    args.get("subject").and_then(Value::as_str).unwrap_or(""),
                    args.get("text").and_then(Value::as_str).unwrap_or(""),
                ),
                _ => imap_search(&config, secret.secret(), 10),
            };
            return match result {
                Ok(value) => Ok(value),
                Err(error) => {
                    self.marked_error(id, &error);
                    Err(error)
                }
            };
        }
        let http = self.http(id)?;
        self.wait_rate(id).await;
        match http.execute(capability, args).await {
            Ok(text) => Ok(text),
            Err(error) => {
                let message = error.to_string();
                self.marked_error(id, &message);
                Err(message)
            }
        }
    }

    pub async fn sync_all(&self, app: &AppHandle) {
        for id in ConnectorId::ALL {
            let Ok(record) = self.record(id) else {
                continue;
            };
            if !record.enabled || self.status(id, &record).0 != "connected" {
                continue;
            }
            if id == ConnectorId::Whatsapp && id.capabilities().contains(&Capability::ReadMessages)
            {
                continue; // la passerelle pousse déjà ses événements
            }
            let capability = if id.capabilities().contains(&Capability::ReadMessages) {
                Capability::ReadMessages
            } else if id.capabilities().contains(&Capability::ReadEvents) {
                Capability::ReadEvents
            } else {
                continue;
            };
            let args = serde_json::json!({ "limit": 5 });
            if let Ok(text) = self.execute(id, capability, &args).await {
                let summary: String = text.chars().take(2000).collect();
                let last = self
                    .db
                    .connection_events(50)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|event| event.connection_id == id.as_str());
                if last.as_ref().map(|event| event.body.as_str()) != Some(summary.as_str()) {
                    let _ = self.db.add_connection_event(
                        id.as_str(),
                        capability.as_str(),
                        &format!("{} — nouveauté", id.label()),
                        &summary,
                    );
                    let _ = self.db.add_connection_log(
                        id.as_str(),
                        "success",
                        &format!("Sync {} : nouvelles données", capability.as_str()),
                    );
                }
                let _ = self.db.mark_connection_synced(id.as_str());
            }
            let _ = app.emit(EVENT_UPDATE, ());
        }
    }

    pub fn tool_specs(&self) -> Vec<(ConnectorId, Capability)> {
        let mut specs = Vec::new();
        let Ok(views) = self.list() else {
            return specs;
        };
        for view in views {
            let Some(id) = ConnectorId::from_str(&view.id) else {
                continue;
            };
            if view.status != "connected" || !view.enabled {
                continue;
            }
            for capability in id.capabilities() {
                specs.push((id, *capability));
            }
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
                        let _ = db.set_connection_state("whatsapp", "connected", None);
                        let _ = db.add_connection_log("whatsapp", "success", "Appairé");
                    } else if status == "error" {
                        let message = value
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("Erreur WhatsApp");
                        let _ = db.set_connection_state("whatsapp", "error", Some(message));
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
        config: ConnectorConfig::default(),
        has_secret: false,
        last_sync: None,
        last_test: None,
        logs: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_twelve_views() {
        let views: Vec<_> = ConnectorId::ALL.into_iter().map(empty_view).collect();
        assert_eq!(views.len(), 12);
        assert!(views.iter().all(|view| !view.capabilities.is_empty()));
        assert!(views.iter().all(|view| !view.send_allowed));
        assert_eq!(
            views
                .iter()
                .filter(|view| view.status == "needs-auth")
                .count(),
            12
        );
    }

    #[test]
    fn read_capabilities_do_not_require_approval() {
        for capability in [
            Capability::ReadMessages,
            Capability::ReadEvents,
            Capability::SearchNotes,
            Capability::ListRepos,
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
        assert_eq!(views.len(), 12);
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

    #[test]
    fn connector_categories_are_grouped() {
        let messaging: Vec<_> = ConnectorId::ALL
            .into_iter()
            .filter(|id| id.category() == glm_connect::Category::Messaging)
            .collect();
        assert_eq!(messaging.len(), 4);
    }
}
