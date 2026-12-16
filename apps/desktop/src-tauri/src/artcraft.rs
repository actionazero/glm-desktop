//! Intégration native de la suite ArtCraft (17 apps + ArtCraft Studio).
//!
//! - Détection des binaires, versions, fichiers `.desktop` et de l'interface
//!   MCP officielle de chaque app (`<app>-cli mcp`, headless, racines confinées).
//! - Lancement/arrêt des applications natives avec logs et suivi de processus.
//! - Client MCP stdio par app (lazy, `glm_mcp::McpClient`) et cache des outils.
//! - Exécution d'outils avec classification SAFE/WRITE/DESTRUCTIVE/PRIVILEGED,
//!   collecte des artefacts (fichiers et images inline) avec provenance.
//! - Scénario de test réel par app (bouton Tester et test d'intégration).

use std::collections::{HashMap, HashSet};
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use glm_mcp::McpClient;
use glm_memory::{ArtCraftArtifact, Db, ExternalTool};
use glm_tools::artcraft::{self, CraftApp, STUDIO};
use glm_tools::security::SecurityClass;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{Emitter, State};

use crate::state::AppState;

pub const SUITE_DIR_KEY: &str = "artcraft.suiteDir";
pub const WORKSPACE_DIR_KEY: &str = "artcraft.workspaceDir";
pub const EVENT_ARTIFACT: &str = "artcraft://artifact";

/// Outil MCP mis en cache dans `external_tools.tools_json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedCraftTool {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub input_schema: Value,
    pub class: String,
}

struct ManagedProcess {
    child: Child,
    pid: u32,
    log_path: PathBuf,
}

#[derive(Default)]
pub struct ArtCraftManager {
    clients: Mutex<HashMap<String, Arc<McpClient>>>,
    processes: Mutex<HashMap<String, ManagedProcess>>,
}

impl ArtCraftManager {
    pub fn client(&self, app_id: &str) -> Option<Arc<McpClient>> {
        self.clients
            .lock()
            .ok()
            .and_then(|clients| clients.get(app_id).cloned())
    }

    fn insert_client(&self, app_id: &str, client: Arc<McpClient>) {
        if let Ok(mut clients) = self.clients.lock() {
            clients.insert(app_id.to_string(), client);
        }
    }

    pub async fn close_clients(&self) {
        let clients: Vec<Arc<McpClient>> = self
            .clients
            .lock()
            .map(|mut map| map.drain().map(|(_, client)| client).collect())
            .unwrap_or_default();
        for client in clients {
            client.close().await;
        }
    }

    fn running(&self) -> HashMap<String, (u32, PathBuf)> {
        let Ok(mut processes) = self.processes.lock() else {
            return HashMap::new();
        };
        let mut finished = Vec::new();
        let mut result = HashMap::new();
        for (id, process) in processes.iter_mut() {
            match process.child.try_wait() {
                Ok(Some(_)) => finished.push(id.clone()),
                Ok(None) => {
                    result.insert(id.clone(), (process.pid, process.log_path.clone()));
                }
                Err(_) => finished.push(id.clone()),
            }
        }
        for id in finished {
            processes.remove(&id);
        }
        result
    }

    fn stop(&self, app_id: &str) -> bool {
        let Ok(mut processes) = self.processes.lock() else {
            return false;
        };
        let Some(mut process) = processes.remove(app_id) else {
            return false;
        };
        let _ = process.child.kill();
        let _ = process.child.wait();
        true
    }

    fn stop_all(&self) {
        let Ok(mut processes) = self.processes.lock() else {
            return;
        };
        for (_, mut process) in processes.drain() {
            let _ = process.child.kill();
            let _ = process.child.wait();
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtCraftAppView {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub category: String,
    pub status: String,
    pub version: Option<String>,
    pub app_path: Option<String>,
    pub cli_path: Option<String>,
    pub desktop_path: Option<String>,
    pub interface: String,
    pub roots_required: bool,
    pub tool_count: usize,
    pub last_error: Option<String>,
    pub running: bool,
    pub pid: Option<u32>,
    pub install_url: String,
    pub workspace_dir: String,
    pub last_checked: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtCraftToolView {
    pub name: String,
    pub description: String,
    pub class: String,
    pub input_schema: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtCraftTestResult {
    pub app_id: String,
    pub message: String,
    pub artifacts: Vec<ArtCraftArtifact>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn workspace_root(db: &Db) -> PathBuf {
    if let Ok(Some(value)) = db.get_setting(WORKSPACE_DIR_KEY) {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return expand_path(trimmed);
        }
    }
    home()
        .join("Documents")
        .join("ArtCraft")
        .join("GLM-Desktop")
}

fn expand_path(value: &str) -> PathBuf {
    if let Some(rest) = value.strip_prefix("~/") {
        home().join(rest)
    } else if value == "~" {
        home()
    } else {
        PathBuf::from(value)
    }
}

fn app_workspace(db: &Db, app_id: &str) -> PathBuf {
    workspace_root(db).join(app_id)
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.is_file()
        && std::fs::metadata(path)
            .map(|meta| meta.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
}

fn suite_dir(db: &Db) -> Option<PathBuf> {
    db.get_setting(SUITE_DIR_KEY)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(|value| expand_path(&value))
}

fn find_executable(db: &Db, name: &str) -> Option<PathBuf> {
    if let Some(directory) = suite_dir(db) {
        let candidate = directory.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    let mut directories = Vec::new();
    if let Ok(path) = std::env::var("PATH") {
        directories.extend(
            path.split(':')
                .filter(|item| !item.is_empty())
                .map(PathBuf::from),
        );
    }
    directories.push(PathBuf::from("/usr/local/bin"));
    directories.push(PathBuf::from("/usr/bin"));
    directories.push(home().join(".local/bin"));
    for directory in directories {
        let candidate = directory.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn find_desktop(db: &Db, id: &str) -> Option<PathBuf> {
    let file = format!("ai.storyteller.{id}.desktop");
    let mut candidates = Vec::new();
    if let Some(directory) = suite_dir(db) {
        candidates.push(directory.join(&file));
    }
    candidates.push(PathBuf::from("/usr/share/applications").join(&file));
    candidates.push(home().join(".local/share/applications").join(&file));
    candidates.into_iter().find(|path| path.is_file())
}

fn extract_version(text: &str) -> Option<String> {
    let line = text.lines().next()?.trim();
    let token = line.split_whitespace().find(|part| {
        let cleaned =
            part.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-');
        !cleaned.is_empty()
            && cleaned.chars().next().is_some_and(|c| c.is_ascii_digit())
            && cleaned.contains('.')
    })?;
    Some(
        token
            .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-')
            .trim_end_matches('.')
            .to_string(),
    )
}

fn probe_version(cli: &Path) -> Option<String> {
    let output = Command::new(cli).arg("--version").output().ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if text.trim().is_empty() {
        text = String::from_utf8_lossy(&output.stderr).into_owned();
    }
    extract_version(&text)
}

fn string_path(path: Option<PathBuf>) -> Option<String> {
    path.map(|value| value.to_string_lossy().into_owned())
}

fn detect_app(db: &Db, app: &CraftApp, existing: Option<&ExternalTool>) -> ExternalTool {
    let app_path = find_executable(db, app.binary);
    let cli_path = find_executable(db, app.cli);
    let desktop_path = find_desktop(db, app.id);
    let installed = app_path.is_some() && cli_path.is_some();
    let version = if installed {
        cli_path.as_deref().and_then(probe_version)
    } else {
        None
    };
    let same_binary =
        existing.and_then(|item| item.cli_path.clone()) == string_path(cli_path.clone());
    let same_version = existing.and_then(|item| item.version.clone()) == version;
    let tools_json = if installed && same_binary && same_version {
        existing.and_then(|item| item.tools_json.clone())
    } else {
        None
    };
    let now = now_ms();
    ExternalTool {
        id: app.id.to_string(),
        name: app.name.to_string(),
        kind: "craft".to_string(),
        app_path: string_path(app_path),
        cli_path: string_path(cli_path),
        desktop_path: string_path(desktop_path),
        version,
        interface: if installed {
            "mcp".to_string()
        } else {
            "none".to_string()
        },
        status: if installed {
            "installed".to_string()
        } else {
            "missing".to_string()
        },
        roots_required: app.roots != artcraft::RootArgs::None,
        last_error: if installed {
            existing.and_then(|item| item.last_error.clone())
        } else {
            None
        },
        tools_json,
        last_checked: existing.map(|item| item.last_checked).unwrap_or(now),
        updated_at: now,
    }
}

fn detect_studio(db: &Db, existing: Option<&ExternalTool>) -> ExternalTool {
    let binary = STUDIO
        .binaries
        .iter()
        .find_map(|name| find_executable(db, name));
    let installed = binary.is_some();
    let version = if installed {
        binary.as_deref().and_then(probe_version)
    } else {
        None
    };
    let now = now_ms();
    ExternalTool {
        id: STUDIO.id.to_string(),
        name: STUDIO.name.to_string(),
        kind: "studio".to_string(),
        app_path: string_path(binary),
        cli_path: None,
        desktop_path: None,
        version,
        interface: "none".to_string(),
        status: if installed {
            "installed".to_string()
        } else {
            "missing".to_string()
        },
        roots_required: false,
        last_error: None,
        tools_json: None,
        last_checked: existing.map(|item| item.last_checked).unwrap_or(now),
        updated_at: now,
    }
}

fn detect_and_store(db: &Db) -> Result<(), String> {
    let existing: HashMap<String, ExternalTool> = db
        .list_external_tools()
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|item| (item.id.clone(), item))
        .collect();
    for app in &CraftApp::ALL {
        let tool = detect_app(db, app, existing.get(app.id));
        db.upsert_external_tool(&tool)
            .map_err(|error| error.to_string())?;
    }
    let studio = detect_studio(db, existing.get(STUDIO.id));
    db.upsert_external_tool(&studio)
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn ensure_registry(db: &Db) -> Result<Vec<ExternalTool>, String> {
    let mut tools = db
        .list_external_tools()
        .map_err(|error| error.to_string())?;
    let known: HashSet<String> = tools.iter().map(|item| item.id.clone()).collect();
    let missing =
        CraftApp::ALL.iter().any(|app| !known.contains(app.id)) || !known.contains(STUDIO.id);
    if missing {
        detect_and_store(db)?;
        tools = db
            .list_external_tools()
            .map_err(|error| error.to_string())?;
    }
    Ok(tools)
}

fn parse_cached_tools(raw: Option<&str>) -> Vec<CachedCraftTool> {
    raw.map(|value| serde_json::from_str::<Vec<CachedCraftTool>>(value).unwrap_or_default())
        .unwrap_or_default()
}

fn classify_to_class(value: &str) -> SecurityClass {
    match value {
        "safe" => SecurityClass::Safe,
        "destructive" => SecurityClass::Destructive,
        "privileged" => SecurityClass::Privileged,
        "blocked" => SecurityClass::Blocked,
        _ => SecurityClass::Write,
    }
}

fn cached_tools_from_client(client: &McpClient) -> Vec<CachedCraftTool> {
    client
        .tools
        .iter()
        .map(|tool| {
            let class =
                artcraft::classify_tool(&tool.name, &tool.description, tool.annotations.as_ref());
            CachedCraftTool {
                name: tool.name.clone(),
                description: tool.description.clone(),
                input_schema: tool.input_schema.clone(),
                class: class.as_str().to_string(),
            }
        })
        .collect()
}

async fn connect_app_client(
    state: &AppState,
    app: &CraftApp,
    cli_path: &Path,
) -> Result<McpClient, String> {
    let workspace = app_workspace(&state.db, app.id);
    std::fs::create_dir_all(&workspace).map_err(|error| error.to_string())?;
    let root = workspace.to_string_lossy().into_owned();
    let args = app.mcp_args(&root);
    let client = tokio::time::timeout(
        Duration::from_secs(25),
        McpClient::connect_in(&cli_path.to_string_lossy(), &args, &[], Some(&workspace)),
    )
    .await
    .map_err(|_| "délai MCP dépassé".to_string())?
    .map_err(|error| error.to_string())?;
    Ok(client)
}

async fn probe_app(
    state: &AppState,
    app: &CraftApp,
    cli_path: &Path,
) -> (Option<String>, Option<String>) {
    match connect_app_client(state, app, cli_path).await {
        Ok(client) => {
            let tools = cached_tools_from_client(&client);
            client.close().await;
            let json = serde_json::to_string(&tools).ok();
            (json, None)
        }
        Err(error) => (None, Some(error)),
    }
}

fn view_for(
    tool: &ExternalTool,
    app: Option<&CraftApp>,
    running: &HashMap<String, (u32, PathBuf)>,
    workspace: &Path,
) -> ArtCraftAppView {
    let cached = parse_cached_tools(tool.tools_json.as_deref());
    let (is_running, pid) = running
        .get(&tool.id)
        .map(|(pid, _)| (true, Some(*pid)))
        .unwrap_or((false, None));
    let category = app
        .map(|item| item.category)
        .unwrap_or("studio")
        .to_string();
    let install_url = app
        .map(|item| item.install_url.to_string())
        .unwrap_or_else(|| STUDIO.install_url.to_string());
    ArtCraftAppView {
        id: tool.id.clone(),
        name: tool.name.clone(),
        kind: tool.kind.clone(),
        category,
        status: tool.status.clone(),
        version: tool.version.clone(),
        app_path: tool.app_path.clone(),
        cli_path: tool.cli_path.clone(),
        desktop_path: tool.desktop_path.clone(),
        interface: tool.interface.clone(),
        roots_required: tool.roots_required,
        tool_count: cached.len(),
        last_error: tool.last_error.clone(),
        running: is_running,
        pid,
        install_url,
        workspace_dir: workspace.to_string_lossy().into_owned(),
        last_checked: tool.last_checked,
    }
}

fn collect_views(state: &AppState) -> Result<Vec<ArtCraftAppView>, String> {
    let tools = ensure_registry(&state.db)?;
    let by_id: HashMap<String, ExternalTool> = tools
        .into_iter()
        .map(|tool| (tool.id.clone(), tool))
        .collect();
    let running = state.artcraft.running();
    let workspace = workspace_root(&state.db);
    let mut views = Vec::new();
    for app in &CraftApp::ALL {
        if let Some(tool) = by_id.get(app.id) {
            views.push(view_for(tool, Some(app), &running, &workspace));
        }
    }
    if let Some(studio) = by_id.get(STUDIO.id) {
        views.push(view_for(studio, None, &running, &workspace));
    }
    Ok(views)
}

/// Réponse de `artcraft_list` : vue complète (détection rapide si vide).
#[tauri::command(async)]
pub fn artcraft_list(state: State<'_, AppState>) -> Result<Vec<ArtCraftAppView>, String> {
    collect_views(&state)
}

/// Redétecte les binaires et sonde le MCP de chaque app installée.
#[tauri::command]
pub async fn artcraft_refresh(state: State<'_, AppState>) -> Result<Vec<ArtCraftAppView>, String> {
    detect_and_store(&state.db)?;
    let tools = state
        .db
        .list_external_tools()
        .map_err(|error| error.to_string())?;
    for app in &CraftApp::ALL {
        let Some(tool) = tools.iter().find(|item| item.id == app.id) else {
            continue;
        };
        if tool.status != "installed" {
            continue;
        }
        let Some(cli_path) = tool.cli_path.as_deref().map(PathBuf::from) else {
            continue;
        };
        let (cached, error) = probe_app(&state, app, &cli_path).await;
        let _ = state.db.update_external_tool_probe(
            app.id,
            cached.as_deref(),
            error.as_deref(),
            now_ms(),
        );
    }
    collect_views(&state)
}

/// Sonde en arrière-plan les apps dont le catalogue d'outils n'est pas encore
/// en cache (premier lancement), sans bloquer l'interface.
pub async fn probe_missing(state: AppState) {
    if detect_and_store(&state.db).is_err() {
        return;
    }
    let Ok(tools) = state.db.list_external_tools() else {
        return;
    };
    for app in &CraftApp::ALL {
        let Some(tool) = tools.iter().find(|item| item.id == app.id) else {
            continue;
        };
        if tool.status != "installed" || tool.tools_json.is_some() {
            continue;
        }
        let Some(cli_path) = tool.cli_path.as_deref().map(PathBuf::from) else {
            continue;
        };
        let (cached, error) = probe_app(&state, app, &cli_path).await;
        let _ = state.db.update_external_tool_probe(
            app.id,
            cached.as_deref(),
            error.as_deref(),
            now_ms(),
        );
    }
}

#[tauri::command(async)]
pub fn artcraft_set_suite_dir(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<ArtCraftAppView>, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        state
            .db
            .set_setting(SUITE_DIR_KEY, "")
            .map_err(|error| error.to_string())?;
    } else {
        let directory = expand_path(trimmed);
        if !directory.is_dir() {
            return Err(format!("Dossier introuvable : {}", directory.display()));
        }
        state
            .db
            .set_setting(SUITE_DIR_KEY, &directory.to_string_lossy())
            .map_err(|error| error.to_string())?;
    }
    detect_and_store(&state.db)?;
    collect_views(&state)
}

#[tauri::command(async)]
pub fn artcraft_set_workspace_dir(
    state: State<'_, AppState>,
    path: String,
) -> Result<String, String> {
    let trimmed = path.trim();
    let directory = if trimmed.is_empty() {
        home()
            .join("Documents")
            .join("ArtCraft")
            .join("GLM-Desktop")
    } else {
        expand_path(trimmed)
    };
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    state
        .db
        .set_setting(WORKSPACE_DIR_KEY, &directory.to_string_lossy())
        .map_err(|error| error.to_string())?;
    Ok(directory.to_string_lossy().into_owned())
}

fn log_path(_state: &AppState, app_id: &str) -> PathBuf {
    glm_core::data_dir()
        .join("logs")
        .join("artcraft")
        .join(format!("{app_id}.log"))
}

#[tauri::command]
pub fn artcraft_open(
    state: State<'_, AppState>,
    app_id: String,
    file: Option<String>,
) -> Result<ArtCraftAppView, String> {
    let app = CraftApp::find(&app_id)
        .ok_or_else(|| format!("Application ArtCraft inconnue : {app_id}"))?;
    let tools = ensure_registry(&state.db)?;
    let tool = tools
        .into_iter()
        .find(|item| item.id == app_id)
        .ok_or_else(|| "Application non détectée.".to_string())?;
    if tool.status != "installed" {
        return Err(format!("{} n'est pas installée ou détectée.", app.name));
    }
    let binary = tool
        .app_path
        .clone()
        .ok_or_else(|| "Binaire natif introuvable.".to_string())?;
    if state.artcraft.running().contains_key(&app_id) {
        return collect_views(&state)?
            .into_iter()
            .find(|view| view.id == app_id)
            .ok_or_else(|| "Vue introuvable.".to_string());
    }
    let log = log_path(&state, &app_id);
    if let Some(parent) = log.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let log_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .map_err(|error| format!("Journal impossible : {error}"))?;
    let stderr_file = log_file
        .try_clone()
        .map_err(|error| format!("Journal impossible : {error}"))?;
    let workspace = app_workspace(&state.db, &app_id);
    let _ = std::fs::create_dir_all(&workspace);
    {
        use std::io::Write;
        let mut handle = log_file
            .try_clone()
            .map_err(|error| format!("Journal impossible : {error}"))?;
        let _ = writeln!(handle, "\n[{}] lancement de {}", now_ms(), app.name);
    }
    let mut command = Command::new(&binary);
    if let Some(path) = file.as_deref().filter(|value| !value.trim().is_empty()) {
        command.arg(path);
    }
    command
        .current_dir(&workspace)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(stderr_file));
    let child = command
        .spawn()
        .map_err(|error| format!("Lancement de {} impossible : {error}", app.name))?;
    let pid = child.id();
    if let Ok(mut processes) = state.artcraft.processes.lock() {
        processes.insert(
            app_id.clone(),
            ManagedProcess {
                child,
                pid,
                log_path: log,
            },
        );
    }
    collect_views(&state)?
        .into_iter()
        .find(|view| view.id == app_id)
        .ok_or_else(|| "Vue introuvable.".to_string())
}

#[tauri::command(async)]
pub fn artcraft_stop(state: State<'_, AppState>, app_id: String) -> Result<bool, String> {
    Ok(state.artcraft.stop(&app_id))
}

#[tauri::command(async)]
pub fn artcraft_logs(state: State<'_, AppState>, app_id: String) -> Result<String, String> {
    let path = log_path(&state, &app_id);
    let content = std::fs::read_to_string(&path).unwrap_or_default();
    let tail: String = content
        .chars()
        .rev()
        .take(6000)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    Ok(tail)
}

async fn ensure_client(state: &AppState, app_id: &str) -> Result<Arc<McpClient>, String> {
    if let Some(client) = state.artcraft.client(app_id) {
        return Ok(client);
    }
    let app = CraftApp::find(app_id)
        .ok_or_else(|| format!("Application ArtCraft inconnue : {app_id}"))?;
    let tools = ensure_registry(&state.db)?;
    let tool = tools
        .into_iter()
        .find(|item| item.id == app_id)
        .ok_or_else(|| "Application non détectée.".to_string())?;
    if tool.status != "installed" {
        return Err(format!("{} n'est pas installée ou détectée.", app.name));
    }
    let cli = tool
        .cli_path
        .ok_or_else(|| "CLI ArtCraft introuvable.".to_string())?;
    let client = Arc::new(connect_app_client(state, app, Path::new(&cli)).await?);
    state.artcraft.insert_client(app_id, client.clone());
    Ok(client)
}

#[tauri::command]
pub async fn artcraft_tools(
    state: State<'_, AppState>,
    app_id: String,
) -> Result<Vec<ArtCraftToolView>, String> {
    let client = ensure_client(&state, &app_id).await?;
    Ok(client
        .tools
        .iter()
        .map(|tool| {
            let class =
                artcraft::classify_tool(&tool.name, &tool.description, tool.annotations.as_ref());
            ArtCraftToolView {
                name: tool.name.clone(),
                description: tool.description.clone(),
                class: class.as_str().to_string(),
                input_schema: tool.input_schema.clone(),
            }
        })
        .collect())
}

type FileSnapshot = HashMap<PathBuf, (u64, u128)>;

fn snapshot_dir(root: &Path) -> FileSnapshot {
    let mut snapshot = HashMap::new();
    walk_snapshot(root, &mut snapshot, 0);
    snapshot
}

fn walk_snapshot(directory: &Path, snapshot: &mut FileSnapshot, depth: usize) {
    if depth > 6 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == ".git" || name == "node_modules" {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.is_dir() {
            walk_snapshot(&path, snapshot, depth + 1);
        } else if metadata.is_file() {
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            snapshot.insert(path, (metadata.len(), modified));
        }
    }
}

fn new_or_changed_files(before: &FileSnapshot, after: &FileSnapshot) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = after
        .iter()
        .filter(|(path, info)| before.get(*path) != Some(*info))
        .map(|(path, _)| path.clone())
        .collect();
    paths.sort();
    paths
}

fn emit_artifact(state: &AppState, artifact: &ArtCraftArtifact) {
    if let Some(app) = state.app_handle.lock().ok().and_then(|value| value.clone()) {
        let _ = app.emit(EVENT_ARTIFACT, artifact.clone());
    }
}

fn record_artifact(
    state: &AppState,
    app_id: &str,
    action: &str,
    path: &Path,
) -> Option<ArtCraftArtifact> {
    let session = state
        .active_session
        .lock()
        .ok()
        .and_then(|value| value.clone());
    let artifact = state
        .db
        .record_artcraft_artifact(app_id, action, &path.to_string_lossy(), session.as_deref())
        .ok()?;
    emit_artifact(state, &artifact);
    Some(artifact)
}

/// Exécute un outil MCP ArtCraft : approbation en amont, collecte des
/// artefacts (fichiers nouveaux/modifiés + images inline) et provenance.
pub async fn call_tool(
    state: &AppState,
    app_id: &str,
    tool_name: &str,
    arguments: &Value,
) -> Result<String, String> {
    if !artcraft::validate_arguments(arguments) {
        return Err("Arguments ArtCraft invalides : objet JSON attendu.".into());
    }
    if let Some(secret) = glm_tools::security::contains_sensitive_reference(&arguments.to_string())
    {
        return Err(format!(
            "Outil ArtCraft bloqué : référence à un fichier sensible interdite ({secret})."
        ));
    }
    let client = ensure_client(state, app_id).await?;
    let workspace = app_workspace(&state.db, app_id);
    std::fs::create_dir_all(&workspace).map_err(|error| error.to_string())?;
    let before = snapshot_dir(&workspace);
    let result = client
        .call_tool(tool_name, arguments.clone())
        .await
        .map_err(|error| format!("Appel MCP ArtCraft échoué : {error}"))?;
    if result.is_error {
        return Err(format!(
            "L'outil ArtCraft {tool_name} a retourné une erreur : {}",
            result.text
        ));
    }
    let after = snapshot_dir(&workspace);
    let mut artifacts: Vec<ArtCraftArtifact> = Vec::new();
    for path in new_or_changed_files(&before, &after) {
        if let Some(artifact) = record_artifact(state, app_id, tool_name, &path) {
            artifacts.push(artifact);
        }
    }
    if let Some(encoded) = result.images.first() {
        if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded) {
            let inline = workspace.join("inline");
            let _ = std::fs::create_dir_all(&inline);
            let filename = format!(
                "{}-{}.png",
                app_id,
                chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")
            );
            let path = inline.join(filename);
            if std::fs::write(&path, bytes).is_ok() {
                if let Some(artifact) = record_artifact(state, app_id, tool_name, &path) {
                    artifacts.push(artifact);
                }
            }
        }
    }
    let mut text = result.text;
    if !artifacts.is_empty() {
        text.push_str(&format!(
            "\n\nArtefacts ArtCraft ({app_id} · {tool_name}) :\n{}",
            artifacts
                .iter()
                .map(|artifact| format!("- {}", artifact.path))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    Ok(text)
}

fn scenario_calls(app_id: &str, workspace: &Path) -> Vec<(&'static str, Value)> {
    let root = workspace.to_string_lossy().into_owned();
    let path = |name: &str| format!("{root}/{name}");
    match app_id {
        "photocraft" => vec![
            (
                "doc_new",
                json!({"width": 32, "height": 32, "background": "#ff0000"}),
            ),
            ("doc_save", json!({"path": path("photo.png")})),
        ],
        "vectorcraft" => vec![
            (
                "draw_shape",
                json!({"shape": "rect", "x": 10, "y": 10, "width": 40, "height": 40, "fill": "#ff0000"}),
            ),
            ("save_file", json!({"path": path("vector.svg")})),
        ],
        "filmcraft" => vec![
            (
                "command_run",
                json!({"id": "file.newSequence", "params": {"name": "GLM Test", "width": 64, "height": 64}}),
            ),
            ("render_frame", json!({"max_side": 64})),
        ],
        "lightcraft" => vec![
            ("import", json!({"paths": [path("input.png")]})),
            ("render_preview", json!({"max_side": 64})),
        ],
        "pdfcraft" => vec![("doc_create", json!({"from": "blank", "pages": 1}))],
        "effectcraft" => vec![
            ("open_project", json!({"new": true})),
            (
                "execute_command",
                json!({"command": "comp.new", "params": {"name": "GLM Test", "width": 64, "height": 64}}),
            ),
            ("save_project", json!({"path": path("out.ecproj")})),
            ("render_frame", json!({"max_side": 64})),
        ],
        "anicraft" => vec![("anicraft_render", json!({"scale": 0.5}))],
        "designcraft" => vec![
            ("new_document", json!({"pages": 1})),
            ("export_png", json!({"path": path("out.png")})),
        ],
        "figcraft" => vec![
            (
                "create_node",
                json!({"type": "FRAME", "name": "GLM Test", "width": 100, "height": 100, "x": 0, "y": 0}),
            ),
            ("save_file", json!({"path": path("out.figcraft")})),
        ],
        "texturecraft" => vec![
            ("project_new", json!({})),
            ("project_save", json!({"path": "out.tcraft"})),
        ],
        "materialcraft" => vec![
            ("graph_new", json!({})),
            ("package_save", json!({"path": "out.materialcraft.sbs"})),
        ],
        "soundcraft" => vec![
            ("new_session", json!({"name": "GLM Test"})),
            ("save_session", json!({"path": path("out.scraft")})),
        ],
        "wordcraft" => vec![
            ("new_document", json!({"template": "letter"})),
            ("save_document", json!({"path": path("out.docx")})),
        ],
        "deckcraft" => vec![
            ("new_presentation", json!({})),
            ("save_presentation", json!({"path": path("out.deckcraft")})),
        ],
        "cadcraft" => vec![
            ("new_drawing", json!({"metric": true})),
            ("save", json!({"path": path("out.dxf")})),
        ],
        "gridcraft" => vec![
            ("new_workbook", json!({"sample": "budget"})),
            ("save_workbook", json!({"path": path("out.xlsx")})),
        ],
        "craft-anything" => vec![
            (
                "core_brief_write",
                json!({"question": "Test de vérification GLM Desktop", "done_when": "Rapport écrit"}),
            ),
            (
                "core_report_write",
                json!({"format": "markdown", "path": path("report.md")}),
            ),
        ],
        _ => Vec::new(),
    }
}

const TINY_PNG_BASE64: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

/// Scénario déterministe par app, exécuté via le serveur MCP officiel.
pub async fn run_test_action(state: &AppState, app_id: &str) -> Result<ArtCraftTestResult, String> {
    let app = CraftApp::find(app_id)
        .ok_or_else(|| format!("Application ArtCraft inconnue : {app_id}"))?;
    let _ = ensure_registry(&state.db)?;
    let _client = ensure_client(state, app_id).await?;
    let workspace = app_workspace(&state.db, app_id);
    std::fs::create_dir_all(&workspace).map_err(|error| error.to_string())?;
    if app_id == "lightcraft" {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(TINY_PNG_BASE64)
            .map_err(|error| error.to_string())?;
        std::fs::write(workspace.join("input.png"), bytes).map_err(|error| error.to_string())?;
    }
    let before_ids: HashSet<String> = state
        .db
        .list_artcraft_artifacts(500)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|item| item.id)
        .collect();
    let calls = scenario_calls(app_id, &workspace);
    let mut last_text = String::new();
    for (tool, arguments) in calls {
        if app_id == "pdfcraft" && tool == "doc_create" {
            // Le document créé reçoit l'identifiant 1 dans une session neuve ;
            // on le relit néanmoins depuis la réponse pour rester robuste.
            let created = call_tool(state, app_id, tool, &arguments).await?;
            let doc_id = serde_json::from_str::<Value>(created.trim())
                .ok()
                .and_then(|value| value.get("doc").and_then(Value::as_u64))
                .unwrap_or(1);
            let out = workspace.join("out.pdf").to_string_lossy().into_owned();
            last_text = call_tool(
                state,
                app_id,
                "doc_save",
                &json!({"doc": doc_id, "path": out}),
            )
            .await?;
            continue;
        }
        last_text = call_tool(state, app_id, tool, &arguments).await?;
    }
    let new_artifacts: Vec<ArtCraftArtifact> = state
        .db
        .list_artcraft_artifacts(200)
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|artifact| !before_ids.contains(&artifact.id))
        .collect();
    if new_artifacts.is_empty() {
        return Err(format!(
            "Le test de {} n'a produit aucun artefact (réponse : {}).",
            app.name,
            last_text.chars().take(300).collect::<String>()
        ));
    }
    Ok(ArtCraftTestResult {
        app_id: app_id.to_string(),
        message: format!(
            "{} : {} artefact(s) produit(s) via son serveur MCP officiel.",
            app.name,
            new_artifacts.len()
        ),
        artifacts: new_artifacts,
    })
}

#[tauri::command]
pub async fn artcraft_test_action(
    state: State<'_, AppState>,
    app_id: String,
) -> Result<ArtCraftTestResult, String> {
    run_test_action(&state, &app_id).await
}

#[tauri::command(async)]
pub fn artcraft_artifacts_list(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<ArtCraftArtifact>, String> {
    state
        .db
        .list_artcraft_artifacts(limit.unwrap_or(100).clamp(1, 500))
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn artcraft_artifact_open(
    state: State<'_, AppState>,
    artifact_id: String,
) -> Result<(), String> {
    let artifact = state
        .db
        .get_artcraft_artifact(&artifact_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Artefact introuvable.".to_string())?;
    if !Path::new(&artifact.path).is_file() {
        return Err(format!("Fichier introuvable : {}", artifact.path));
    }
    let tool = state
        .db
        .get_external_tool(&artifact.app_id)
        .map_err(|error| error.to_string())?;
    let binary = tool
        .and_then(|item| item.app_path)
        .filter(|path| Path::new(path).is_file());
    let mut command = if let Some(binary) = binary {
        let mut command = Command::new(binary);
        command.arg(&artifact.path);
        command
    } else {
        let mut command = Command::new("xdg-open");
        command.arg(&artifact.path);
        command
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Ouverture de l'artefact impossible : {error}"))?;
    Ok(())
}

/// Outils ArtCraft en cache à exposer au tool-calling (définitions).
pub fn cached_tool_specs(db: &Db) -> Vec<(String, String, CachedCraftTool)> {
    let mut specs = Vec::new();
    let Ok(tools) = db.list_external_tools() else {
        return specs;
    };
    for tool in tools {
        if tool.kind != "craft" || tool.status != "installed" {
            continue;
        }
        for cached in parse_cached_tools(tool.tools_json.as_deref()) {
            if !artcraft::validate_arguments(&cached.input_schema) {
                // Un schéma MCP sans `type: object` reste utilisable si c'est
                // un objet de propriétés ; sinon on l'ignore proprement.
                if !cached.input_schema.is_object() {
                    continue;
                }
            }
            specs.push((tool.id.clone(), tool.name.clone(), cached));
        }
    }
    specs
}

pub fn cached_tool_class(tool: &CachedCraftTool) -> SecurityClass {
    classify_to_class(&tool.class)
}

/// Ferme les clients MCP et processus ArtCraft au départ de l'application.
pub async fn shutdown(state: &AppState) {
    state.artcraft.stop_all();
    state.artcraft.close_clients().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extrait_les_versions_des_cli() {
        assert_eq!(
            extract_version("photocraft-cli 0.24.6 (3d66f4ef4, 2026-12-10)\n"),
            Some("0.24.6".into())
        );
        assert_eq!(
            extract_version("wordcraft-cli 0.21.0\n"),
            Some("0.21.0".into())
        );
        assert_eq!(extract_version("pas de version"), None);
    }

    #[test]
    fn parse_et_classe_les_outils_en_cache() {
        let raw = r#"[{"name":"doc_inspect","description":"","inputSchema":{"type":"object"},"class":"safe"},{"name":"doc_save","description":"","inputSchema":{"type":"object"},"class":"destructive"}]"#;
        let tools = parse_cached_tools(Some(raw));
        assert_eq!(tools.len(), 2);
        assert_eq!(cached_tool_class(&tools[0]), SecurityClass::Safe);
        assert_eq!(cached_tool_class(&tools[1]), SecurityClass::Destructive);
        assert!(parse_cached_tools(Some("pas du json")).is_empty());
    }

    /// Test réel sur les apps installées sur la machine : détecte chaque app,
    /// lance son serveur MCP officiel, exécute un scénario simple et vérifie
    /// qu'un artefact est enregistré. Les apps absentes (CI) sont ignorées.
    #[tokio::test]
    async fn real_mcp_smoke_for_installed_apps() {
        let directory = tempfile::tempdir().expect("dossier temporaire");
        let state = AppState::new(Db::open_in_memory().expect("base"));
        state
            .db
            .set_setting(WORKSPACE_DIR_KEY, &directory.path().to_string_lossy())
            .expect("workspace");
        detect_and_store(&state.db).expect("détection");
        let tools = state.db.list_external_tools().expect("outils");
        let mut tested = 0usize;
        for app in &CraftApp::ALL {
            let Some(tool) = tools.iter().find(|item| item.id == app.id) else {
                continue;
            };
            if tool.status != "installed" {
                continue;
            }
            let result = run_test_action(&state, app.id)
                .await
                .unwrap_or_else(|error| panic!("{} : {error}", app.name));
            assert!(!result.artifacts.is_empty(), "{}", app.name);
            for artifact in &result.artifacts {
                let path = Path::new(&artifact.path);
                assert!(path.is_file(), "artefact absent : {}", artifact.path);
                let metadata = std::fs::metadata(path).expect("métadonnées");
                assert!(metadata.len() > 0, "artefact vide : {}", artifact.path);
            }
            tested += 1;
        }
        if tested == 0 {
            eprintln!("Aucune app ArtCraft installée : test réel ignoré.");
        } else {
            eprintln!("{tested} app(s) ArtCraft testée(s) en réel via MCP.");
        }
        // Le cache d'outils est ensuite alimenté comme au démarrage de l'app
        // (sonde MCP des apps installées) et exposé aux définitions d'outils.
        probe_missing(state.clone()).await;
        let cached = state.db.list_external_tools().expect("outils");
        let with_tools = cached
            .iter()
            .filter(|tool| {
                tool.kind == "craft" && tool.status == "installed" && tool.tools_json.is_some()
            })
            .count();
        assert_eq!(with_tools, tested, "cache d'outils MCP incomplet");
        if tested > 0 {
            let specs = crate::tools::definitions(&state);
            assert!(
                specs
                    .iter()
                    .any(|spec| spec.definition.name.starts_with("artcraft__")),
                "aucun outil ArtCraft exposé dans les définitions"
            );
            eprintln!(
                "{} outil(s) ArtCraft exposé(s) via {} app(s) en cache.",
                specs
                    .iter()
                    .filter(|spec| spec.definition.name.starts_with("artcraft__"))
                    .count(),
                with_tools
            );
        }
        shutdown(&state).await;
    }
}
