//! Politique d'exposition des outils à l'API locale.
//!
//! Le serveur **n'exécute jamais** un outil : il relaie les définitions au
//! provider et renvoie les `tool_calls` au client. Ce module centralise les
//! deux garde-fous appliqués avant tout relais :
//!
//! 1. une **allowlist** persistée dans la table `settings` sous la clé
//!    [`TOOL_ALLOWLIST_KEY`] (JSON) ; sans entrée, toute requête `tools` est
//!    refusée avec `tools_not_enabled` ;
//! 2. une **liste noire statique, prioritaire et non contournable** : shell,
//!    écritures, worktrees, captures, sous-agents et connecteurs/MCP ne sont
//!    jamais exposés, même si l'allowlist les contient.

use std::collections::HashSet;

use serde_json::Value;

/// Clé de la table `settings` contenant l'allowlist (tableau JSON de noms).
pub const TOOL_ALLOWLIST_KEY: &str = "server.toolAllowlist";
/// Nombre maximal d'outils par requête.
pub const MAX_TOOLS: usize = 32;
/// Taille maximale (octets JSON) du tableau `tools` d'une requête.
pub const MAX_TOOLS_BYTES: usize = 64 * 1024;
/// Longueur maximale d'un nom d'outil (norme OpenAI).
pub const MAX_TOOL_NAME_CHARS: usize = 64;
/// Longueur maximale d'une description d'outil.
pub const MAX_TOOL_DESCRIPTION_CHARS: usize = 4 * 1024;

/// Outils toujours refusés : exécution de commandes, écriture, worktrees,
/// captures, sous-agents, interactions sortantes et génération de fichiers.
pub const BLOCKED_TOOLS: &[&str] = &[
    // Shell / exécution
    "run_shell",
    "run_command",
    "run_in_background",
    "browser_evaluate",
    "spawn_subagent",
    // Écriture / Git
    "write_file",
    "edit_file",
    "remove_worktree",
    "rollback_to_checkpoint",
    "merge_worktree",
    "create_worktree",
    // Captures et fichiers générés
    "screenshot",
    "generate_image",
    // Effets locaux ou interactions sortantes
    "save_memory",
    "browser_click",
];

/// Préfixes bloqués : connecteurs (envoi, calendrier, dépôt…) et outils MCP
/// (effets arbitraires côté serveur MCP).
pub const BLOCKED_PREFIXES: &[&str] = &["connection_", "mcp__", "artcraft__"];

/// Vrai si l'outil ne doit **jamais** être exposé par l'API locale.
pub fn is_tool_blocked(name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() {
        return false;
    }
    BLOCKED_TOOLS.contains(&name)
        || BLOCKED_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

/// Vrai si le nom respecte la grammaire OpenAI (`[a-zA-Z0-9_-]{1,64}`).
pub fn is_valid_tool_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_TOOL_NAME_CHARS
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

/// Lit l'allowlist persistée. Une valeur absente, illisible ou corrompue est
/// traitée comme une liste vide ; les entrées bloquées ou invalides sont
/// retirées (la liste noire reste prioritaire même si la base est modifiée à
/// la main).
pub fn parse_tool_allowlist(raw: Option<&str>) -> Vec<String> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    items
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|name| is_valid_tool_name(name) && !is_tool_blocked(name))
        .filter(|name| seen.insert((*name).to_string()))
        .map(str::to_string)
        .collect()
}

/// Sérialise une allowlist pour la table `settings`, en retirant une dernière
/// fois les outils bloqués ou invalides.
pub fn serialize_tool_allowlist(names: &[String]) -> String {
    let mut seen = HashSet::new();
    let filtered: Vec<String> = names
        .iter()
        .map(|name| name.trim())
        .filter(|name| is_valid_tool_name(name) && !is_tool_blocked(name))
        .filter(|name| seen.insert((*name).to_string()))
        .map(str::to_string)
        .collect();
    serde_json::to_string(&filtered).unwrap_or_else(|_| "[]".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_shell_write_git_and_connector_tools() {
        for name in [
            "run_shell",
            "run_command",
            "run_in_background",
            "write_file",
            "edit_file",
            "remove_worktree",
            "rollback_to_checkpoint",
            "merge_worktree",
            "connection_mail_send",
            "mcp__filesystem__write",
            "artcraft__photocraft__doc_save",
            "save_memory",
            "browser_click",
        ] {
            assert!(is_tool_blocked(name), "{name} doit être bloqué");
        }
        for name in [
            "read_file",
            "list_files",
            "grep_search",
            "rag_search",
            "web_search",
            "web_fetch",
            "skill__audit",
        ] {
            assert!(!is_tool_blocked(name), "{name} doit rester éligible");
        }
    }

    #[test]
    fn web_tools_can_be_exposed_via_the_allowlist() {
        let json = serialize_tool_allowlist(&[
            "web_search".into(),
            "web_fetch".into(),
            "run_shell".into(),
        ]);
        assert_eq!(json, r#"["web_search","web_fetch"]"#);
        assert_eq!(
            parse_tool_allowlist(Some(&json)),
            vec!["web_search".to_string(), "web_fetch".to_string()]
        );
    }

    #[test]
    fn parses_and_filters_the_persisted_allowlist() {
        let raw = r#"["read_file","run_shell","mcp__x__y","read_file","bad name",""]"#;
        assert_eq!(
            parse_tool_allowlist(Some(raw)),
            vec!["read_file".to_string()]
        );
        assert!(parse_tool_allowlist(None).is_empty());
        assert!(parse_tool_allowlist(Some("pas du json")).is_empty());
        assert!(parse_tool_allowlist(Some(r#"{"read_file":true}"#)).is_empty());
    }

    #[test]
    fn serializes_only_eligible_names() {
        let json = serialize_tool_allowlist(&[
            "list_files".into(),
            "write_file".into(),
            "list_files".into(),
            " ".into(),
        ]);
        assert_eq!(json, r#"["list_files"]"#);
    }

    #[test]
    fn validates_openai_tool_names() {
        assert!(is_valid_tool_name("read_file"));
        assert!(is_valid_tool_name("skill__audit-2"));
        assert!(!is_valid_tool_name(""));
        assert!(!is_valid_tool_name("read file"));
        assert!(!is_valid_tool_name(&"a".repeat(65)));
    }
}
