//! Approbations « Toujours autoriser » : portées, liste noire et mode confiance.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::state::{AppState, SessionApproval};
use crate::tools::ToolSpec;

pub const ALWAYS_ALLOW_KEY: &str = "tools.alwaysAllow";
pub const TRUST_MODE_KEY: &str = "tools.trustMode";
pub const INJECTION_POLICY_KEY: &str = "security.injectionPolicy";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalView {
    pub tool_name: String,
    pub scope: String,
    pub created_at: i64,
    pub times_used: i64,
    pub last_used_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolSecurityView {
    pub name: String,
    pub requires_approval: bool,
    pub blacklisted: bool,
    pub default_blacklisted: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalsView {
    pub approvals: Vec<ApprovalView>,
    pub tools: Vec<ToolSecurityView>,
    pub always_allow: bool,
    pub trust_mode: bool,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// Outils en lecture seule qui n'ont jamais besoin d'une confirmation.
fn is_read_only(name: &str) -> bool {
    matches!(
        name,
        "read_file"
            | "read_file_range"
            | "list_directory"
            | "list_files"
            | "find_file"
            | "directory_tree"
            | "count_lines"
            | "grep_search"
            | "git_status"
            | "git_diff"
            | "git_log"
            | "web_search"
            | "screenshot"
            | "rag_search"
            | "ocr"
            | "plan_mission"
            | "verify_mission"
            | "mission_status"
            | "wait_mission"
            | "list_missions"
            | "search_tools"
    ) || name.starts_with("skill__")
}

/// Raison de liste noire par défaut, `None` si l'outil est auto-approuvable.
pub fn default_blacklist_reason(spec: &ToolSpec) -> Option<&'static str> {
    let name = spec.definition.name.as_str();
    if spec.connection.is_some() {
        return if spec.requires_approval {
            Some("connection-write")
        } else {
            None
        };
    }
    // Les outils MCP restent soumis à approbation (`requires_approval`), mais
    // l'utilisateur peut choisir de les mémoriser comme n'importe quel outil.
    // Les arguments référençant un secret restent bloqués dans `tools::execute`.
    if spec.mcp.is_some() {
        return None;
    }
    if crate::computer::is_computer_tool(name) {
        return Some("computer");
    }
    match name {
        "run_shell" | "run_command" => Some("shell"),
        "write_file" | "delete_file" | "remove_file" | "edit_file" => Some("write"),
        "fetch_url" | "web_fetch" => Some("outbound"),
        "generate_image" => Some("image-generation"),
        _ if is_read_only(name) => None,
        _ => Some("unknown"),
    }
}

pub fn always_allow_enabled(state: &AppState) -> bool {
    state
        .db
        .get_setting(ALWAYS_ALLOW_KEY)
        .ok()
        .flatten()
        .map(|value| value != "false")
        .unwrap_or(true)
}

pub fn trust_mode_enabled(state: &AppState) -> bool {
    state
        .db
        .get_setting(TRUST_MODE_KEY)
        .ok()
        .flatten()
        .map(|value| value == "true")
        .unwrap_or(false)
}

/// Politique anti-injection : `log` (défaut) ou `strict`.
pub fn injection_policy(state: &AppState) -> String {
    state
        .db
        .get_setting(INJECTION_POLICY_KEY)
        .ok()
        .flatten()
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| value == "strict")
        .unwrap_or_else(|| "log".to_string())
}

pub fn injection_strict(state: &AppState) -> bool {
    injection_policy(state) == "strict"
}

/// Outils d'écriture ou d'effet sortant soumis à l'approbation renforcée
/// après un contenu marqué en politique `strict`.
pub fn is_write_tool_for_injection(
    state: &AppState,
    tool_name: &str,
    security: Option<&str>,
) -> bool {
    crate::checkpoints::is_write_tool(tool_name, security)
        || matches!(
            tool_name,
            "run_command"
                | "run_shell"
                | "write_file"
                | "edit_file"
                | "delete_file"
                | "remove_file"
        )
        || is_connection_write(state, tool_name)
}

/// Vrai si un résultat marqué impose une approbation explicite pour le
/// prochain outil d'écriture (politique `strict` uniquement).
pub fn injection_forces_approval(
    state: &AppState,
    pending: bool,
    tool_name: &str,
    security: Option<&str>,
) -> bool {
    pending && injection_strict(state) && is_write_tool_for_injection(state, tool_name, security)
}

pub fn is_blacklisted(state: &AppState, spec: &ToolSpec) -> bool {
    let name = spec.definition.name.as_str();
    match state.db.get_tool_blacklist_override(name) {
        Ok(Some(value)) => value,
        _ => default_blacklist_reason(spec).is_some(),
    }
}

/// Liste noire par nom, utilisée par la commande de résolution.
pub fn tool_blacklisted_by_name(state: &AppState, name: &str) -> bool {
    crate::tools::cached_definitions(state)
        .iter()
        .find(|spec| spec.definition.name == name)
        .map(|spec| is_blacklisted(state, spec))
        .unwrap_or(true)
}

fn session_has(state: &AppState, tool: &str) -> bool {
    state
        .approval_session
        .lock()
        .map(|entries| entries.contains_key(tool))
        .unwrap_or(false)
}

fn persistent_has(state: &AppState, tool: &str) -> bool {
    state.db.get_tool_approval(tool).ok().flatten().is_some()
}

/// Vrai si l'outil dispose d'une approbation persistante explicite, active et
/// non neutralisée par la liste noire ou le réglage « Toujours autoriser ».
/// Utilisé pour les modes privilégiés (ex. `run_command` non sandboxé) qui ne
/// doivent jamais être couverts par une portée session ou le mode confiance.
pub fn explicit_persistent(state: &AppState, spec: &ToolSpec) -> bool {
    let name = spec.definition.name.as_str();
    always_allow_enabled(state)
        && !is_blacklisted(state, spec)
        && !is_connection_write(state, name)
        && persistent_has(state, name)
}

/// Même vérification à partir du seul nom d'outil (défense en profondeur
/// dans l'exécution des outils).
pub fn explicit_persistent_for(state: &AppState, tool: &str) -> bool {
    always_allow_enabled(state)
        && !tool_blacklisted_by_name(state, tool)
        && !is_connection_write(state, tool)
        && persistent_has(state, tool)
}

/// Portée d'auto-approbation active pour cet outil : `session`, `persistent`
/// ou `trust`. `None` signifie qu'il faut afficher la modale.
pub fn auto_scope(state: &AppState, spec: &ToolSpec) -> Option<&'static str> {
    // Sécurité prioritaire : un envoi via connecteur exige TOUJOURS une
    // approbation explicite, même en mode confiance ou avec une approbation
    // persistante.
    if spec
        .connection
        .is_some_and(|(_, capability)| capability.requires_approval())
    {
        return None;
    }
    if crate::computer::is_computer_tool(&spec.definition.name) {
        if !crate::computer::enabled(&state.db) {
            return None;
        }
        return (crate::computer::scope(&state.db) == "always").then_some("persistent");
    }
    if trust_mode_enabled(state) {
        return Some("trust");
    }
    if !always_allow_enabled(state) || is_blacklisted(state, spec) {
        return None;
    }
    let name = spec.definition.name.as_str();
    if session_has(state, name) {
        Some("session")
    } else if persistent_has(state, name) {
        Some("persistent")
    } else {
        None
    }
}

/// Résout un chemin cible sous la racine du dossier de travail, même si le
/// fichier n'existe pas encore (canonicalisation du parent le plus proche).
fn resolve_under_workspace(root: &Path, raw: &str) -> Option<PathBuf> {
    let candidate = Path::new(raw);
    if candidate
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return None;
    }
    let joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        root.join(candidate)
    };
    if joined.exists() {
        let canonical = std::fs::canonicalize(&joined).ok()?;
        return canonical.starts_with(root).then_some(canonical);
    }
    let mut existing = joined.as_path();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    while !existing.exists() {
        tail.push(existing.file_name()?.to_os_string());
        existing = existing.parent()?;
        if tail.len() > 64 {
            return None;
        }
    }
    let mut resolved = std::fs::canonicalize(existing).ok()?;
    if !resolved.starts_with(root) {
        return None;
    }
    for part in tail.into_iter().rev() {
        resolved.push(part);
    }
    resolved.starts_with(root).then_some(resolved)
}

/// Racine du dossier de travail éligible à l'approbation groupée « modifier
/// les fichiers du dossier pour cette session ». Réservé aux écritures de
/// fichiers simples (`write_file`, `edit_file`, `append_file`), hors secrets,
/// hors liste noire explicite, hors MCP/connecteurs et hors opérations
/// destructrices ou privilégiées. Le shell, les suppressions et les chemins
/// hors dossier restent toujours soumis à confirmation individuelle.
pub fn workspace_write_root(
    state: &AppState,
    call: &glm_llm::ToolCall,
    spec: &ToolSpec,
    verdict: Option<&glm_tools::security::SecurityVerdict>,
) -> Option<String> {
    let name = spec.definition.name.as_str();
    if !matches!(name, "write_file" | "edit_file" | "append_file") {
        return None;
    }
    if spec.mcp.is_some() || spec.connection.is_some() {
        return None;
    }
    if let Some(verdict) = verdict {
        if verdict.escalated
            || matches!(
                verdict.class,
                glm_tools::security::SecurityClass::Destructive
                    | glm_tools::security::SecurityClass::Blocked
                    | glm_tools::security::SecurityClass::Privileged
            )
        {
            return None;
        }
    }
    if state.db.get_tool_blacklist_override(name).ok().flatten() == Some(true) {
        return None;
    }
    let raw = call
        .arguments
        .get("path")
        .and_then(|value| value.as_str())?
        .trim();
    if raw.is_empty() || glm_tools::security::is_sensitive_path(raw) {
        return None;
    }
    let root = crate::tools::workspace_root(state)?;
    let resolved = resolve_under_workspace(&root, raw)?;
    let filename = resolved.file_name()?.to_string_lossy();
    if glm_tools::security::is_sensitive_path(&filename) {
        return None;
    }
    Some(root.to_string_lossy().into_owned())
}

/// Portée `workspace` active pour une écriture dans le dossier approuvé pour
/// cette session de conversation.
pub fn workspace_scope(
    state: &AppState,
    session_id: &str,
    call: &glm_llm::ToolCall,
    spec: &ToolSpec,
    verdict: Option<&glm_tools::security::SecurityVerdict>,
) -> Option<&'static str> {
    let root = workspace_write_root(state, call, spec, verdict)?;
    let approved = state
        .approval_workspace
        .lock()
        .ok()
        .and_then(|entries| entries.get(session_id).cloned())?;
    (approved == root).then_some("workspace")
}

/// Mémorise l'approbation « modifications du dossier » pour une session.
pub fn store_workspace_approval(
    state: &AppState,
    session_id: &str,
    root: &str,
) -> Result<(), String> {
    let mut entries = state
        .approval_workspace
        .lock()
        .map_err(|error| error.to_string())?;
    entries.insert(session_id.to_string(), root.to_string());
    Ok(())
}

/// Révoque toutes les approbations de dossier (révocation globale).
pub fn revoke_workspace_approvals(state: &AppState) {
    if let Ok(mut entries) = state.approval_workspace.lock() {
        entries.clear();
    }
}

/// Enregistre une approbation. `scope` vaut `session` ou `persistent`.
pub fn store_approval(state: &AppState, tool: &str, scope: &str) -> Result<(), String> {
    match scope {
        "session" => {
            let mut entries = state
                .approval_session
                .lock()
                .map_err(|error| error.to_string())?;
            entries.entry(tool.to_string()).or_insert(SessionApproval {
                created_at: now_ms(),
                times_used: 0,
                last_used_at: None,
            });
            Ok(())
        }
        "persistent" => state
            .db
            .upsert_tool_approval(tool, "persistent")
            .map(|_| ())
            .map_err(|error| error.to_string()),
        other => Err(format!("Portée d'approbation inconnue : {other}")),
    }
}

/// Vrai si l'outil est un envoi/écriture de connecteur (jamais mémorisable).
pub fn is_connection_write(state: &AppState, tool_name: &str) -> bool {
    if !tool_name.starts_with("connection_") {
        return false;
    }
    if let Some(capability) = crate::tools::cached_definitions(state)
        .iter()
        .find(|spec| spec.definition.name == tool_name)
        .and_then(|spec| spec.connection.map(|(_, capability)| capability))
    {
        return capability.requires_approval();
    }
    // Repli sur le suffixe de capacité (approbation résiduelle ou test).
    [
        "send_message",
        "create_event",
        "append_note",
        "create_issue",
        "create_page",
    ]
    .iter()
    .any(|capability| tool_name.ends_with(&format!("_{capability}")))
}

/// Incrémente le compteur de l'approbation réellement utilisée.
pub fn mark_used(state: &AppState, tool: &str) {
    let session = session_has(state, tool);
    if session {
        if let Ok(mut entries) = state.approval_session.lock() {
            if let Some(entry) = entries.get_mut(tool) {
                entry.times_used += 1;
                entry.last_used_at = Some(now_ms());
            }
        }
    } else {
        let _ = state.db.touch_tool_approval(tool);
    }
}

pub fn revoke(state: &AppState, tool: &str) -> Result<(), String> {
    if let Ok(mut entries) = state.approval_session.lock() {
        entries.remove(tool);
    }
    state
        .db
        .delete_tool_approval(tool)
        .map_err(|error| error.to_string())
}

pub fn revoke_all(state: &AppState) -> Result<(), String> {
    if let Ok(mut entries) = state.approval_session.lock() {
        entries.clear();
    }
    revoke_workspace_approvals(state);
    state
        .db
        .clear_tool_approvals()
        .map_err(|error| error.to_string())
}

pub fn view(state: &AppState) -> Result<ApprovalsView, String> {
    let mut approvals = Vec::new();
    if let Ok(entries) = state.approval_session.lock() {
        for (tool_name, entry) in entries.iter() {
            approvals.push(ApprovalView {
                tool_name: tool_name.clone(),
                scope: "session".into(),
                created_at: entry.created_at,
                times_used: entry.times_used,
                last_used_at: entry.last_used_at,
            });
        }
    }
    for record in state
        .db
        .list_tool_approvals()
        .map_err(|error| error.to_string())?
    {
        approvals.push(ApprovalView {
            tool_name: record.tool_name,
            scope: record.scope,
            created_at: record.created_at,
            times_used: record.times_used,
            last_used_at: record.last_used_at,
        });
    }
    approvals.sort_by(|left, right| {
        left.tool_name
            .to_lowercase()
            .cmp(&right.tool_name.to_lowercase())
    });

    let overrides: HashMap<String, bool> = state
        .db
        .list_tool_blacklist()
        .map_err(|error| error.to_string())?
        .into_iter()
        .collect();
    let mut tools = Vec::new();
    for spec in crate::tools::cached_definitions(state).iter() {
        if !spec.requires_approval {
            continue;
        }
        let name = spec.definition.name.clone();
        let default_reason = default_blacklist_reason(spec);
        let default_blacklisted = default_reason.is_some();
        let (blacklisted, reason) = match overrides.get(&name) {
            Some(value) => (
                *value,
                if *value {
                    "explicit".to_string()
                } else {
                    "allowed".to_string()
                },
            ),
            None => (
                default_blacklisted,
                default_reason.unwrap_or("allowed").to_string(),
            ),
        };
        tools.push(ToolSecurityView {
            name,
            requires_approval: spec.requires_approval,
            blacklisted,
            default_blacklisted,
            reason,
        });
    }
    tools.sort_by(|left, right| left.name.cmp(&right.name));

    Ok(ApprovalsView {
        approvals,
        tools,
        always_allow: always_allow_enabled(state),
        trust_mode: trust_mode_enabled(state),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_llm::ToolDefinition;
    use glm_memory::Db;
    use serde_json::json;

    fn spec(name: &str, requires_approval: bool) -> ToolSpec {
        ToolSpec {
            definition: ToolDefinition {
                name: name.into(),
                description: String::new(),
                parameters: json!({ "type": "object", "properties": {} }),
            },
            requires_approval,
            mcp: None,
            connection: None,
        }
    }

    fn mcp_spec(name: &str) -> ToolSpec {
        ToolSpec {
            definition: ToolDefinition {
                name: name.into(),
                description: String::new(),
                parameters: json!({ "type": "object", "properties": {} }),
            },
            requires_approval: true,
            mcp: Some(("playwright".into(), "browser_navigate".into())),
            connection: None,
        }
    }

    fn state() -> AppState {
        AppState::new(Db::open_in_memory().expect("base"))
    }

    #[test]
    fn classifies_safe_and_sensitive_tools() {
        assert_eq!(default_blacklist_reason(&spec("web_search", true)), None);
        assert_eq!(default_blacklist_reason(&spec("rag_search", false)), None);
        assert_eq!(
            default_blacklist_reason(&spec("run_shell", true)),
            Some("shell")
        );
        assert_eq!(
            default_blacklist_reason(&spec("run_command", true)),
            Some("shell")
        );
        assert_eq!(
            default_blacklist_reason(&spec("write_file", true)),
            Some("write")
        );
        assert_eq!(
            default_blacklist_reason(&spec("fetch_url", true)),
            Some("outbound")
        );
        assert_eq!(
            default_blacklist_reason(&spec("web_fetch", true)),
            Some("outbound")
        );
        assert_eq!(
            default_blacklist_reason(&spec("skill__review", false)),
            None
        );
        assert_eq!(default_blacklist_reason(&spec("plan_mission", false)), None);
        assert_eq!(
            default_blacklist_reason(&spec("verify_mission", false)),
            None
        );
    }

    #[test]
    fn injection_policy_defaults_to_log_and_strict_forces_write_approval() {
        let state = state();
        assert_eq!(injection_policy(&state), "log");
        assert!(!injection_forces_approval(
            &state,
            true,
            "write_file",
            Some("write")
        ));

        state
            .db
            .set_setting(INJECTION_POLICY_KEY, "strict")
            .expect("politique");
        assert!(injection_strict(&state));
        // Seul le prochain outil d'écriture est concerné.
        assert!(injection_forces_approval(
            &state,
            true,
            "write_file",
            Some("write")
        ));
        assert!(injection_forces_approval(
            &state,
            true,
            "run_command",
            Some("safe")
        ));
        assert!(!injection_forces_approval(
            &state,
            true,
            "read_file",
            Some("safe")
        ));
        assert!(!injection_forces_approval(
            &state,
            false,
            "write_file",
            Some("write")
        ));
    }

    #[test]
    fn mcp_tools_can_be_remembered() {
        let state = state();
        let mcp = mcp_spec("mcp__playwright__browser_navigate");
        assert_eq!(default_blacklist_reason(&mcp), None);
        assert!(!is_blacklisted(&state, &mcp));
        store_approval(&state, "mcp__playwright__browser_navigate", "persistent")
            .expect("approbation");
        assert_eq!(auto_scope(&state, &mcp), Some("persistent"));
    }

    #[test]
    fn session_and_persistent_approvals_drive_auto_approval() {
        let state = state();
        let web = spec("web_search", true);
        assert_eq!(auto_scope(&state, &web), None);

        store_approval(&state, "web_search", "session").expect("session");
        assert_eq!(auto_scope(&state, &web), Some("session"));
        mark_used(&state, "web_search");
        mark_used(&state, "web_search");
        let view = view(&state).expect("vue");
        assert_eq!(view.approvals.len(), 1);
        assert_eq!(view.approvals[0].times_used, 2);

        revoke(&state, "web_search").expect("révocation");
        assert_eq!(auto_scope(&state, &web), None);

        store_approval(&state, "web_search", "persistent").expect("persistant");
        assert_eq!(auto_scope(&state, &web), Some("persistent"));
    }

    #[test]
    fn connection_sends_always_require_explicit_approval() {
        let state = state();
        let mut send = spec("connection_telegram_send_message", true);
        send.connection = Some((
            glm_connect::ConnectorId::Telegram,
            glm_connect::Capability::SendMessage,
        ));
        assert!(is_connection_write(
            &state,
            "connection_telegram_send_message"
        ));
        assert!(!is_connection_write(
            &state,
            "connection_telegram_read_messages"
        ));
        state.db.set_setting(TRUST_MODE_KEY, "true").expect("trust");
        state
            .db
            .set_tool_blacklist("connection_telegram_send_message", false)
            .expect("blacklist");
        store_approval(&state, "connection_telegram_send_message", "persistent")
            .expect("approbation");
        // Ni le mode confiance, ni une approbation persistante, ni une
        // surcharge de liste noire ne contournent l'approbation d'un envoi.
        assert_eq!(auto_scope(&state, &send), None);
    }

    #[test]
    fn blacklist_blocks_approvals_and_can_be_overridden() {
        let state = state();
        let shell = spec("run_shell", true);
        assert!(is_blacklisted(&state, &shell));
        store_approval(&state, "run_shell", "persistent").expect("stockage");
        assert_eq!(auto_scope(&state, &shell), None);

        state
            .db
            .set_tool_blacklist("run_shell", false)
            .expect("surcharge");
        assert!(!is_blacklisted(&state, &shell));
        assert_eq!(auto_scope(&state, &shell), Some("persistent"));
    }

    #[test]
    fn always_allow_toggle_and_trust_mode_are_honoured() {
        let state = state();
        let shell = spec("run_shell", true);
        store_approval(&state, "run_shell", "persistent").expect("stockage");

        state
            .db
            .set_setting(ALWAYS_ALLOW_KEY, "false")
            .expect("réglage");
        assert_eq!(auto_scope(&state, &shell), None);
        state
            .db
            .set_setting(ALWAYS_ALLOW_KEY, "true")
            .expect("réglage");

        state
            .db
            .set_setting(TRUST_MODE_KEY, "true")
            .expect("réglage");
        assert_eq!(auto_scope(&state, &shell), Some("trust"));
    }

    #[test]
    fn explicit_persistent_ignores_session_and_trust_scopes() {
        let state = state();
        let shell = spec("run_command", true);
        store_approval(&state, "run_command", "session").expect("session");
        assert!(!explicit_persistent(&state, &shell));
        assert!(!explicit_persistent_for(&state, "run_command"));

        state
            .db
            .set_setting(TRUST_MODE_KEY, "true")
            .expect("confiance");
        assert!(!explicit_persistent(&state, &shell));

        state
            .db
            .set_tool_blacklist("run_command", false)
            .expect("liste noire");
        store_approval(&state, "run_command", "persistent").expect("persistant");
        assert!(explicit_persistent(&state, &shell));
        assert!(explicit_persistent_for(&state, "run_command"));

        state
            .db
            .set_setting(ALWAYS_ALLOW_KEY, "false")
            .expect("réglage");
        assert!(!explicit_persistent(&state, &shell));
    }

    #[test]
    fn revoking_all_clears_both_scopes() {
        let state = state();
        store_approval(&state, "web_search", "session").expect("session");
        store_approval(&state, "fetch_url", "persistent").expect("persistant");
        assert_eq!(view(&state).expect("vue").approvals.len(), 2);
        revoke_all(&state).expect("tout révoquer");
        assert!(view(&state).expect("vue").approvals.is_empty());
    }
}

#[cfg(test)]
mod workspace_tests {
    use super::*;
    use glm_llm::{ToolCall, ToolDefinition};
    use glm_memory::Db;
    use serde_json::json;

    fn write_spec(name: &str) -> ToolSpec {
        ToolSpec {
            definition: ToolDefinition {
                name: name.into(),
                description: String::new(),
                parameters: json!({ "type": "object" }),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        }
    }

    #[test]
    fn workspace_scope_only_covers_safe_writes_inside_approved_workspace() {
        let workspace = tempfile::tempdir().expect("workspace");
        let outside = tempfile::tempdir().expect("hors workspace");
        let state = AppState::new(Db::open_in_memory().expect("base"));
        state
            .db
            .set_setting(
                crate::commands_settings::WORKING_DIR_KEY,
                &workspace.path().to_string_lossy(),
            )
            .expect("dossier");
        let write = write_spec("write_file");
        let call = |name: &str, arguments: serde_json::Value| ToolCall {
            id: "call-1".into(),
            name: name.into(),
            arguments,
        };
        let inside = call(
            "write_file",
            json!({ "path": "src/notes.txt", "content": "x" }),
        );
        let root = workspace_write_root(&state, &inside, &write, None).expect("éligible");
        let canonical = std::fs::canonicalize(workspace.path()).expect("canonique");
        assert_eq!(root, canonical.to_string_lossy());
        assert_eq!(
            workspace_scope(&state, "session-1", &inside, &write, None),
            None
        );
        store_workspace_approval(&state, "session-1", &root).expect("approbation");
        assert_eq!(
            workspace_scope(&state, "session-1", &inside, &write, None),
            Some("workspace")
        );
        // Une autre session n'est pas couverte.
        assert_eq!(
            workspace_scope(&state, "session-2", &inside, &write, None),
            None
        );
        // Hors dossier, traversée de répertoire et fichiers sensibles exclus.
        let outside_path = outside.path().join("x.txt");
        let escape = call(
            "write_file",
            json!({ "path": outside_path.to_string_lossy(), "content": "x" }),
        );
        assert_eq!(workspace_write_root(&state, &escape, &write, None), None);
        let traversal = call("write_file", json!({ "path": "../x.txt", "content": "x" }));
        assert_eq!(workspace_write_root(&state, &traversal, &write, None), None);
        let secret = call("write_file", json!({ "path": ".env", "content": "x" }));
        assert_eq!(workspace_write_root(&state, &secret, &write, None), None);
        // Shell, suppression et outils MCP/connecteurs ne sont jamais couverts.
        let shell = call("run_command", json!({ "command": "touch x" }));
        assert_eq!(
            workspace_write_root(&state, &shell, &write_spec("run_command"), None),
            None
        );
        let delete = call("delete_file", json!({ "path": "src/notes.txt" }));
        assert_eq!(
            workspace_write_root(&state, &delete, &write_spec("delete_file"), None),
            None
        );
        let mut mcp = write_spec("write_file");
        mcp.mcp = Some(("serveur".into(), "write".into()));
        assert_eq!(workspace_write_root(&state, &inside, &mcp, None), None);
        // Une liste noire explicite neutralise l'approbation de dossier.
        state
            .db
            .set_tool_blacklist("write_file", true)
            .expect("liste noire");
        assert_eq!(workspace_write_root(&state, &inside, &write, None), None);
        revoke_all(&state).expect("révocation");
        assert_eq!(
            workspace_scope(&state, "session-1", &inside, &write, None),
            None
        );
    }
}
