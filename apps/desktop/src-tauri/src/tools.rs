//! Registre d'outils du tool-calling : outils intégrés + outils MCP connectés.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use glm_connect::{Capability, ConnectorId};
use glm_llm::ToolDefinition;
use glm_tools::Sandbox;
use serde_json::{json, Value};
use tauri::Emitter;

use crate::state::AppState;
use crate::web;

const MAX_RESULT_CHARS: usize = 20_000;

tokio::task_local! {
    /// Worktree du sous-agent courant : les chemins relatifs et le sandbox
    /// shell sont résolus depuis ce dossier, pas depuis le dossier principal.
    static SUBAGENT_WORKTREE: String;
}

/// Exécute une future de sous-agent avec son worktree comme dossier courant.
pub fn with_subagent_worktree<F: std::future::Future>(
    worktree: String,
    future: F,
) -> impl std::future::Future<Output = F::Output> {
    SUBAGENT_WORKTREE.scope(worktree, future)
}

fn task_worktree() -> Option<String> {
    SUBAGENT_WORKTREE
        .try_with(|worktree| worktree.clone())
        .ok()
        .filter(|worktree| !worktree.trim().is_empty())
}

#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub definition: ToolDefinition,
    pub requires_approval: bool,
    pub mcp: Option<(String, String)>,
    pub connection: Option<(ConnectorId, Capability)>,
}

mod definitions;
mod execute;
mod git;
mod patch;
mod test_runner;
pub use definitions::cached_definitions;
#[cfg(test)]
pub use definitions::definitions;
#[cfg(test)]
pub(crate) use execute::finalize_tool_execution;
pub use execute::{execute, execute_detailed, ToolExecution};

fn schema(properties: Value, required: Vec<&str>) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

/// Vérifie qu'un outil est autorisé par l'allowlist du bot. Les outils
/// `skill__<id>` respectent en plus l'allowlist de compétences du bot.
pub fn tool_allowed_for_bot(bot: &glm_memory::Bot, name: &str) -> bool {
    let no_tools = bot.tools.len() == 1 && bot.tools[0].trim() == glm_core::NONE_ALLOWLIST;
    if no_tools {
        return false;
    }
    if let Some(skill_id) = name.strip_prefix("skill__") {
        // Les compétences ont leur propre allowlist, distincte des outils.
        return glm_core::allowlist_allows(&bot.skills, skill_id);
    }
    glm_core::allowlist_allows(&bot.tools, name)
}

/// Vérifie l'allowlist des outils d'un profil de sous-agent (liste vide =
/// aucun outil pour les profils, sentinelle `__none__` également).
#[allow(dead_code)]
pub fn tool_allowed_for_profile(tools: &[String], name: &str) -> bool {
    if tools.is_empty() {
        return false;
    }
    if tools.len() == 1 && tools[0].trim() == glm_core::NONE_ALLOWLIST {
        return false;
    }
    tools.iter().any(|tool| tool == name)
}

fn mcp_tool_is_read_only(tool: &glm_mcp::McpTool) -> bool {
    tool.annotations
        .as_ref()
        .and_then(|value| value.get("readOnlyHint"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Vrai si l'appel demande explicitement une exécution hors sandbox de
/// `run_command`.
pub fn unsandboxed_requested(name: &str, arguments: &Value) -> bool {
    name == "run_command"
        && arguments
            .get("unsandboxed")
            .and_then(Value::as_bool)
            .unwrap_or(false)
}

/// Autorise le mode privilégié uniquement pour `run_command` avec
/// `unsandboxed=true` et une approbation persistante explicite active.
pub fn privileged_allowed(state: &AppState, spec: &ToolSpec, arguments: &Value) -> bool {
    unsandboxed_requested(&spec.definition.name, arguments)
        && crate::approvals::explicit_persistent(state, spec)
}

/// Sandbox shell dédié : racine unique = dossier de travail effectif.
/// Contrairement à `sandbox_for` (outils fichiers, qui autorisent aussi le
/// HOME), aucune autre racine n'est montée : `~/.ssh` reste hors périmètre.
fn shell_sandbox_for_directory(directory: &std::path::Path) -> Result<Sandbox, String> {
    let canonical = std::fs::canonicalize(directory).map_err(|error| {
        format!(
            "Dossier de travail introuvable : {} ({error})",
            directory.display()
        )
    })?;
    if !canonical.is_dir() {
        return Err(format!(
            "Dossier de travail introuvable : {}",
            directory.display()
        ));
    }
    Sandbox::new(&canonical).map_err(|error| error.to_string())
}

fn shell_sandbox_for(state: &AppState) -> Result<Sandbox, String> {
    let cwd =
        working_directory(state).ok_or_else(|| "Dossier de travail introuvable.".to_string())?;
    shell_sandbox_for_directory(std::path::Path::new(&cwd))
}

pub(crate) fn sandbox_for(state: &AppState) -> Result<Sandbox, String> {
    if let Some(worktree) = task_worktree() {
        let home = std::env::var_os("HOME").ok_or("HOME introuvable")?;
        return Sandbox::with_extra_roots(PathBuf::from(worktree), [PathBuf::from(home)])
            .map_err(|error| error.to_string());
    }
    let home = std::env::var_os("HOME").ok_or("HOME introuvable")?;
    let working_dir: Vec<PathBuf> = state
        .db
        .get_setting(crate::commands_settings::WORKING_DIR_KEY)
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
        .into_iter()
        .collect();
    Sandbox::with_extra_roots(PathBuf::from(home), working_dir).map_err(|error| error.to_string())
}

async fn generate_image_tool(
    state: &AppState,
    arguments: &Value,
    directory_override: Option<&std::path::Path>,
) -> Result<String, String> {
    let prompt = arguments
        .get("prompt")
        .and_then(Value::as_str)
        .ok_or("prompt manquant")?
        .trim();
    if prompt.is_empty() {
        return Err("Prompt vide : décrivez l'image à générer.".into());
    }
    let config = crate::images::ImageConfig::load(&state.db);
    let preset = arguments
        .get("preset")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let image = if let Some(preset) = preset {
        let anchor =
            crate::images::parse_crop_anchor(arguments.get("anchor").and_then(Value::as_str))?;
        match directory_override {
            Some(directory) => {
                crate::images::generate_and_record_preset_in(
                    directory, &state.db, &config, prompt, None, preset, None, None, anchor, None,
                    None,
                )
                .await?
            }
            None => {
                crate::images::generate_and_record_preset(
                    &state.db, &config, prompt, None, preset, None, None, anchor, None, None,
                )
                .await?
            }
        }
    } else {
        let size = arguments
            .get("size")
            .and_then(Value::as_u64)
            .map(|value| value as u32);
        let (width, height) = match size {
            Some(size) => (size, size),
            None => (config.width, config.height),
        };
        crate::images::generate_and_record(&state.db, &config, prompt, width, height).await?
    };
    if let Some(app) = state.app_handle.lock().ok().and_then(|value| value.clone()) {
        let _ = app.emit(crate::images::EVENT_IMAGE_GENERATED, image.clone());
    }
    let format_line = match (image.platform.as_deref(), image.preset_id.as_deref()) {
        (Some(platform), Some(preset)) => format!("Format réseau : {platform} / {preset}.\n"),
        _ => String::new(),
    };
    Ok(format!(
        "Image générée avec {} ({}) en {}×{}.\n{format_line}Fichier : {}\nGalerie : enregistrée sous l'id {}. Utilise la vue Galerie pour l'envoyer dans le chat.",
        image.provider, image.model, image.width, image.height, image.path, image.id
    ))
}

pub fn requires_approval(state: &AppState, spec: &ToolSpec, _arguments: &Value) -> bool {
    if spec.definition.name == "generate_image" {
        let config = crate::images::ImageConfig::load(&state.db);
        return crate::images::is_cloud(&config.provider);
    }
    spec.requires_approval
}

/// Décision d'approbation commune au chat et aux sous-agents. La classification
/// de sécurité garde la main sur la politique des outils classifiés :
/// SAFE (lecture seule) s'exécute directement ; WRITE et DESTRUCTIVE demandent
/// une confirmation, comme toute écriture. Les outils non classifiés suivent
/// leur drapeau `requires_approval`.
pub fn approval_required(
    state: &AppState,
    spec: &ToolSpec,
    arguments: &Value,
    verdict: Option<&glm_tools::security::SecurityVerdict>,
) -> bool {
    match verdict.map(|value| value.class) {
        Some(glm_tools::security::SecurityClass::Destructive)
        | Some(glm_tools::security::SecurityClass::Write) => true,
        Some(glm_tools::security::SecurityClass::Safe) => {
            verdict.is_some_and(|value| value.escalated)
        }
        _ => requires_approval(state, spec, arguments),
    }
}

/// Outils de lecture sans état, sûrs à exécuter en parallèle dans une même
/// réponse du modèle. Volontairement limité : les navigateurs, MCP, captures,
/// sous-agents et tout ce qui peut écrire ou dépendre d'une exécution
/// précédente restent séquentiels.
pub fn parallel_safe(name: &str) -> bool {
    matches!(
        name,
        "read_file"
            | "read_file_range"
            | "list"
            | "list_files"
            | "list_directory"
            | "directory_tree"
            | "find_file"
            | "grep_search"
            | "count_lines"
            | "git_status"
            | "git_diff"
            | "git_log"
            | "web_search"
            | "rag_search"
            | "ocr"
            | "http_request"
            | "list_processes"
            | "check_background_task"
            | "subagent_status"
    )
}

/// Vrai si la spécification est une lecture sûre pouvant partir en parallèle :
/// lectures intégrées, outils MCP marqués lecture seule (`readOnlyHint`) ou
/// connecteurs en lecture seule, toujours sans approbation requise.
pub fn parallel_safe_spec(spec: &ToolSpec) -> bool {
    if parallel_safe(&spec.definition.name) {
        return true;
    }
    if spec.requires_approval {
        return false;
    }
    spec.mcp.is_some() || spec.connection.is_some()
}

/// Petit utilitaire pour mesurer une durée d'outil.
pub fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis() as u64
}

const MAX_LISTED_FILES: usize = 5000;
const MAX_GREP_RESULTS: usize = 200;

fn ignored_dir(name: &str) -> bool {
    matches!(name, ".git" | "node_modules" | ".venv" | "__pycache__")
}

fn collect_files(
    root: &std::path::Path,
    current: &std::path::Path,
    out: &mut Vec<String>,
    depth: usize,
) {
    if depth > 12 || out.len() >= MAX_LISTED_FILES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if glm_tools::security::is_sensitive_path(&name) {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if ignored_dir(&name) {
                continue;
            }
            collect_files(root, &path, out, depth + 1);
        } else if file_type.is_file() {
            if let Ok(relative) = path.strip_prefix(root) {
                out.push(relative.to_string_lossy().into_owned());
                if out.len() >= MAX_LISTED_FILES {
                    return;
                }
            }
        }
    }
}

fn grep_files(
    root: &std::path::Path,
    current: &std::path::Path,
    regex: &regex::Regex,
    out: &mut Vec<String>,
    depth: usize,
) {
    if depth > 12 || out.len() >= MAX_GREP_RESULTS {
        return;
    }
    let Ok(entries) = std::fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if glm_tools::security::is_sensitive_path(&name) {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if ignored_dir(&name) {
                continue;
            }
            grep_files(root, &path, regex, out, depth + 1);
        } else if file_type.is_file() {
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if metadata.len() > 2 * 1024 * 1024 {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let relative = path
                .strip_prefix(root)
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_else(|_| path.to_string_lossy().into_owned());
            for (index, line) in text.lines().enumerate() {
                if regex.is_match(line) {
                    out.push(format!("{relative}:{}: {line}", index + 1));
                    if out.len() >= MAX_GREP_RESULTS {
                        return;
                    }
                }
            }
        }
    }
}

fn tree_lines(
    current: &std::path::Path,
    prefix: &str,
    out: &mut Vec<String>,
    depth: usize,
    max_depth: usize,
) {
    if depth >= max_depth || out.len() >= MAX_LISTED_FILES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(current) else {
        return;
    };
    let mut items: Vec<(String, std::path::PathBuf, bool)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if glm_tools::security::is_sensitive_path(&name) {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if ignored_dir(&name) {
                continue;
            }
            items.push((name, entry.path(), true));
        } else if file_type.is_file() {
            items.push((name, entry.path(), false));
        }
    }
    items.sort_by(|left, right| {
        right
            .2
            .cmp(&left.2)
            .then_with(|| left.0.to_lowercase().cmp(&right.0.to_lowercase()))
    });
    let count = items.len();
    for (index, (name, path, is_dir)) in items.into_iter().enumerate() {
        if out.len() >= MAX_LISTED_FILES {
            return;
        }
        let last = index + 1 == count;
        let connector = if last { "└── " } else { "├── " };
        out.push(format!("{prefix}{connector}{name}"));
        if is_dir && depth + 1 < max_depth {
            let child_prefix = format!("{prefix}{}", if last { "    " } else { "│   " });
            tree_lines(&path, &child_prefix, out, depth + 1, max_depth);
        }
    }
}

fn find_files_by_name(
    root: &std::path::Path,
    current: &std::path::Path,
    needle_lower: &str,
    out: &mut Vec<String>,
    limit: usize,
    depth: usize,
) {
    if depth > 12 || out.len() >= limit {
        return;
    }
    let Ok(entries) = std::fs::read_dir(current) else {
        return;
    };
    let mut items: Vec<(String, std::path::PathBuf, bool)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if glm_tools::security::is_sensitive_path(&name) {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if ignored_dir(&name) {
                continue;
            }
            items.push((name, entry.path(), true));
        } else if file_type.is_file() {
            items.push((name, entry.path(), false));
        }
    }
    items.sort_by(|left, right| {
        left.0
            .to_lowercase()
            .cmp(&right.0.to_lowercase())
            .then_with(|| left.0.cmp(&right.0))
    });
    for (name, path, is_dir) in items {
        if out.len() >= limit {
            return;
        }
        if is_dir {
            find_files_by_name(root, &path, needle_lower, out, limit, depth + 1);
        } else if name.to_lowercase().contains(needle_lower) {
            let relative = path
                .strip_prefix(root)
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_else(|_| path.to_string_lossy().into_owned());
            out.push(relative);
            if out.len() >= limit {
                return;
            }
        }
    }
}

/// Classification de sécurité d'un appel d'outil terminal.
pub fn classify(
    state: &AppState,
    spec: &ToolSpec,
    arguments: &Value,
) -> Option<glm_tools::security::SecurityVerdict> {
    let name = spec.definition.name.as_str();
    if name == "web_search" {
        return Some(glm_tools::security::SecurityVerdict {
            class: glm_tools::security::SecurityClass::Safe,
            reason: "recherche web en lecture seule".into(),
            escalated: false,
        });
    }
    if name == "ocr" {
        return Some(glm_tools::security::SecurityVerdict {
            class: glm_tools::security::SecurityClass::Safe,
            reason: "lecture seule d'une image locale (OCR)".into(),
            escalated: false,
        });
    }
    if name == "http_request" {
        return Some(glm_tools::security::SecurityVerdict {
            class: glm_tools::security::SecurityClass::Safe,
            reason: "requête HTTP en lecture seule".into(),
            escalated: false,
        });
    }
    if name == "list_processes" {
        return Some(glm_tools::security::SecurityVerdict {
            class: glm_tools::security::SecurityClass::Safe,
            reason: "lecture seule des processus système".into(),
            escalated: false,
        });
    }
    if name == "generate_image" {
        // Local (ComfyUI/A1111) : direct. Cloud : approbation explicite via
        // `requires_approval` (aucun verdict => la décision est demandée).
        let config = crate::images::ImageConfig::load(&state.db);
        if !crate::images::is_cloud(&config.provider) {
            return Some(glm_tools::security::SecurityVerdict {
                class: glm_tools::security::SecurityClass::Safe,
                reason: format!("génération locale via {}", config.provider),
                escalated: false,
            });
        }
        let cloud_allowed = state
            .db
            .get_setting("providers.cloudEnabled")
            .ok()
            .flatten()
            .map(|value| value != "false")
            .unwrap_or(true);
        if !config.cloud_enabled || !cloud_allowed {
            // Rien ne quitte la machine : l'outil échouera avec un message
            // explicite, sans demander une approbation inutile.
            return Some(glm_tools::security::SecurityVerdict {
                class: glm_tools::security::SecurityClass::Safe,
                reason: "génération cloud désactivée".into(),
                escalated: false,
            });
        }
        return None;
    }
    if !matches!(name, "run_command" | "run_shell" | "rag_search") {
        return None;
    }
    if name == "rag_search" {
        return Some(glm_tools::security::SecurityVerdict {
            class: glm_tools::security::SecurityClass::Safe,
            reason: "lecture seule du corpus local".into(),
            escalated: false,
        });
    }
    if unsandboxed_requested(name, arguments) {
        return Some(glm_tools::security::SecurityVerdict {
            class: glm_tools::security::SecurityClass::Privileged,
            reason: "exécution non sandboxée : approbation persistante explicite requise".into(),
            escalated: false,
        });
    }
    let command = arguments
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or_default();
    Some(glm_tools::security::classify_command(command))
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PreviewPayload {
    url: String,
}

fn emit_preview(state: &AppState, url: &str) {
    let Some(app) = state.app_handle.lock().ok().and_then(|value| value.clone()) else {
        return;
    };
    let _ = app.emit("browser://preview", PreviewPayload { url: url.into() });
}

async fn call_playwright(
    state: &AppState,
    tool: &str,
    arguments: Value,
) -> Result<glm_mcp::client::ToolCallResult, String> {
    let result = crate::commands_mcp::call_tool_resilient(state, "playwright", tool, arguments)
        .await
        .map_err(|error| format!("Navigateur : {error}"))?;
    if result.is_error {
        Err(result.text)
    } else {
        Ok(result)
    }
}

pub(crate) fn looks_like_vision(model: &str) -> bool {
    let name = model.to_lowercase();
    [
        "vl",
        "vision",
        "llava",
        "minicpm-v",
        "glm-4v",
        "gpt-4o",
        "gpt-4.1",
        "gpt-5",
        "claude",
        "gemini",
        "pixtral",
        "qvq",
    ]
    .iter()
    .any(|marker| name.contains(marker))
}

fn vision_target(state: &AppState) -> Option<(String, String)> {
    let (provider, model) = state
        .active_model
        .lock()
        .ok()
        .and_then(|value| value.clone())?;
    if looks_like_vision(&model) {
        return Some((provider, model));
    }
    let vision_model = state
        .db
        .get_setting("vision.model")
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())?;
    let vision_provider = state
        .db
        .get_setting("vision.provider")
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(provider);
    Some((vision_provider, vision_model))
}

/// Décrit une capture via le modèle actif (si vision) ou le modèle de secours.
async fn describe_screenshot(state: &AppState, bytes: &[u8]) -> Option<String> {
    use base64::Engine;
    let (provider_id, model) = vision_target(state)?;
    let provider = crate::commands_providers::resolve_provider_cached(state, &provider_id).ok()?;
    let provider = crate::llm_meter::metered_provider(
        provider,
        state.db.clone(),
        "vision",
        None,
        state
            .active_session
            .lock()
            .ok()
            .and_then(|session| session.clone()),
        provider_id.clone(),
    );
    let image = base64::engine::general_purpose::STANDARD.encode(bytes);
    let mut message = glm_llm::Message::new(
        glm_llm::Role::User,
        "Décris précisément cette capture d'écran de page web : structure visible, textes, erreurs éventuelles et différences avec l'interface attendue.".to_string(),
    );
    message.images = vec![image];
    let mut receiver = provider
        .chat(
            &model,
            vec![message],
            Vec::new(),
            tokio_util::sync::CancellationToken::new(),
        )
        .await
        .ok()?;
    let mut description = String::new();
    while let Some(event) = receiver.recv().await {
        if let glm_llm::ChatEvent::Token { delta } = event {
            description.push_str(&delta);
        }
    }
    let description = description.trim().to_string();
    if description.is_empty() {
        None
    } else {
        Some(description)
    }
}

/// Racine canonique du dossier de travail explicite (worktree de sous-agent
/// ou dossier configuré). Contrairement à `working_directory`, aucun repli sur
/// HOME : l'approbation « modifications du dossier » ne couvre jamais tout le
/// répertoire personnel.
pub(crate) fn workspace_root(state: &AppState) -> Option<PathBuf> {
    let raw = if let Some(worktree) = task_worktree() {
        worktree
    } else {
        state
            .db
            .get_setting(crate::commands_settings::WORKING_DIR_KEY)
            .ok()
            .flatten()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())?
    };
    let canonical = std::fs::canonicalize(&raw).ok()?;
    canonical.is_dir().then_some(canonical)
}

fn working_directory(state: &AppState) -> Option<String> {
    if let Some(worktree) = task_worktree() {
        return Some(worktree);
    }
    state
        .db
        .get_setting(crate::commands_settings::WORKING_DIR_KEY)
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| std::env::var("HOME").ok())
}

async fn run_command(state: &AppState, arguments: &Value) -> Result<String, String> {
    let command = arguments
        .get("command")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Commande vide.".to_string())?;
    let timeout_secs = arguments
        .get("timeout")
        .and_then(Value::as_u64)
        .unwrap_or(120)
        .clamp(1, 600);
    let unsandboxed = arguments
        .get("unsandboxed")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if unsandboxed && !crate::approvals::explicit_persistent_for(state, "run_command") {
        return Err(
            "Exécution non sandboxée refusée : une approbation persistante explicite de run_command est requise."
                .to_string(),
        );
    }
    let cwd = arguments
        .get("cwd")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            state
                .db
                .get_setting(crate::commands_settings::WORKING_DIR_KEY)
                .ok()
                .flatten()
                .filter(|value| !value.trim().is_empty())
                .map(PathBuf::from)
        })
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .ok_or_else(|| "Dossier de travail introuvable.".to_string())?;
    if !cwd.is_dir() {
        return Err(format!(
            "Dossier de travail introuvable : {}",
            cwd.display()
        ));
    }
    let cwd = std::fs::canonicalize(&cwd).map_err(|error| {
        format!(
            "Dossier de travail introuvable : {} ({error})",
            cwd.display()
        )
    })?;

    let mut process = if unsandboxed {
        let shell = std::env::var("SHELL")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "/bin/sh".to_string());
        let mut process = tokio::process::Command::new(&shell);
        process
            .arg("-lc")
            .arg(command)
            .current_dir(&cwd)
            .env_clear()
            .env(
                "PATH",
                std::env::var("PATH").unwrap_or_else(|_| "/usr/local/bin:/usr/bin:/bin".into()),
            )
            .env("HOME", std::env::var("HOME").unwrap_or_default())
            .env(
                "LANG",
                std::env::var("LANG").unwrap_or_else(|_| "C.UTF-8".into()),
            )
            .env("TERM", "xterm-256color")
            .env("SHELL", &shell)
            .env("USER", std::env::var("USER").unwrap_or_default())
            .env("LOGNAME", std::env::var("LOGNAME").unwrap_or_default())
            .env("TMPDIR", "/tmp");
        process
    } else {
        // Même sandbox bwrap que `run_shell` : réseau coupé, tmpfs /tmp,
        // racine unique = dossier de travail effectif.
        let sandbox = shell_sandbox_for_directory(&cwd)?;
        tokio::process::Command::from(sandbox.sandboxed_shell(command, false))
    };
    process
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);

    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), process.output())
        .await
        .map_err(|_| format!("Commande interrompue après {timeout_secs} s (timeout)."))?
        .map_err(|error| format!("Exécution impossible : {error}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let code = output.status.code().unwrap_or(-1);
    let mut report = format!("$ {command}\nDossier : {}\n", cwd.display());
    if !stdout.trim().is_empty() {
        report.push_str("stdout:\n");
        report.push_str(&stdout);
        if !stdout.ends_with('\n') {
            report.push('\n');
        }
    }
    if !stderr.trim().is_empty() {
        report.push_str("stderr:\n");
        report.push_str(&stderr);
        if !stderr.ends_with('\n') {
            report.push('\n');
        }
    }
    report.push_str(&format!("[code de sortie : {code}]"));
    Ok(report.chars().take(MAX_RESULT_CHARS).collect())
}

#[cfg(test)]
mod tests;
