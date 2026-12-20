//! Routage sûr des outils : un socle toujours exposé, le reste chargé à la
//! demande par `search_tools`.
//!
//! Contrairement à un filtrage par mots-clés silencieux, le modèle voit
//! toujours les outils essentiels (fichiers, shell, web, RAG, mémoire,
//! sous-agents, missions, worktrees, ArtCraft) et peut demander explicitement
//! n'importe quel autre outil. Le registre complet reste utilisé pour
//! l'exécution, les approbations et la découverte.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::tools::ToolSpec;

pub const SETTING_KEY: &str = "agent.toolRouting";

/// Outils toujours exposés : ils couvrent le travail courant et les
/// fonctionnalités explicitement citées par le prompt système.
pub const CORE_TOOLS: &[&str] = &[
    "search_tools",
    "read_file",
    "read_file_range",
    "list_directory",
    "list_files",
    "directory_tree",
    "find_file",
    "count_lines",
    "grep_search",
    "edit_file",
    "write_file",
    "append_file",
    "run_command",
    "run_shell",
    "run_in_background",
    "check_background_task",
    "web_search",
    "web_fetch",
    "rag_search",
    "save_memory",
    "rollback_to_checkpoint",
    "spawn_subagent",
    "delegate_to_bot",
    "wait_subagent",
    "subagent_status",
    "cancel_subagent",
    "plan_mission",
    "verify_mission",
    "run_mission",
    "mission_status",
    "wait_mission",
    "list_missions",
    "create_worktree",
    "merge_worktree",
    "remove_worktree",
    "mcp__artcraft__craft_list_apps",
    "mcp__artcraft__craft_find_tools",
    "mcp__artcraft__craft_describe_tool",
    "mcp__artcraft__craft_call_tool",
];

const STOPWORDS: &[&str] = &[
    "les", "des", "une", "dans", "pour", "avec", "sur", "par", "pas", "que", "qui", "quoi", "est",
    "sont", "mon", "mes", "ton", "tes", "son", "ses", "nos", "vos", "leur", "leurs", "aux", "du",
    "de", "la", "le", "un", "et", "ou", "en", "au", "ce", "cet", "cette", "ces", "the", "and",
    "for", "with", "from", "this", "that", "your", "you", "please", "peux", "peut", "veux", "veut",
    "fais", "faire", "moi", "toi", "lui", "nous", "vous", "mais", "donc", "car", "comme", "tout",
    "tous", "toute", "toutes", "plus", "moins", "il", "elle", "on", "se", "sa", "ma", "ta", "ne",
    "ni", "si", "me", "te", "tu", "je",
];

fn normalize(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.to_lowercase().chars() {
        let mapped = match character {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'œ' => 'o',
            '’' | '\'' => ' ',
            _ => character,
        };
        if mapped.is_alphanumeric() {
            out.push(mapped);
        } else {
            out.push(' ');
        }
    }
    out
}

fn raw_tokens(value: &str) -> Vec<String> {
    normalize(value)
        .split_whitespace()
        .filter(|word| word.chars().count() >= 2 && !STOPWORDS.contains(word))
        .map(|word| {
            let mut word = word.to_string();
            if word.ends_with('s') && word.chars().count() > 4 {
                word.pop();
            }
            word
        })
        .collect()
}

fn synonyms(token: &str) -> &'static [&'static str] {
    match token {
        "fichier" | "fichiers" => &["file", "files"],
        "dossier" | "dossiers" | "repertoire" | "repertoires" => &["directory", "folder", "dir"],
        "recherche" | "rechercher" | "cherche" | "chercher" => &["search", "find"],
        "image" | "images" => &["image", "picture"],
        "video" | "videos" => &["video"],
        "heure" | "heures" | "date" | "temps" => &["time", "date", "clock"],
        "musique" => &["music", "audio"],
        "mail" | "mails" | "email" | "emails" | "courriel" | "courriels" => &["mail", "email"],
        "calendrier" | "agenda" => &["calendar", "event"],
        "ecran" | "ecrans" => &["screen", "screenshot"],
        "souris" => &["mouse", "pointer", "cursor"],
        "clavier" => &["keyboard", "type", "key"],
        "navigateur" | "navigation" | "naviguer" => &["browser", "navigate", "web"],
        "competence" | "competences" | "skill" | "skills" => &["skill", "competence"],
        "sous" | "agent" | "agents" | "subagent" | "subagents" => {
            &["subagent", "agent", "delegation"]
        }
        "connecteur" | "connecteurs" | "integration" | "integrations" => {
            &["connection", "connector", "integration"]
        }
        "processus" | "process" => &["process"],
        "document" | "documents" => &["document", "file", "doc"],
        "erreur" | "erreurs" | "bug" | "bugs" => &["error", "bug", "fix"],
        "corrige" | "corriger" | "correction" => &["fix", "edit"],
        "test" | "tests" | "tester" => &["test", "browser"],
        _ => &[],
    }
}

fn expanded_tokens(query: &str) -> BTreeSet<String> {
    let mut expanded = BTreeSet::new();
    for token in raw_tokens(query) {
        expanded.insert(token.clone());
        for synonym in synonyms(&token) {
            expanded.insert((*synonym).to_string());
        }
    }
    expanded
}

fn score_tool(spec: &ToolSpec, query: &str, expanded: &BTreeSet<String>) -> usize {
    let normalized_query = normalize(query);
    let normalized_name = normalize(&spec.definition.name);
    if normalized_query.is_empty() {
        return 0;
    }
    let mut score = 0usize;
    if normalized_name == normalized_query {
        score += 10_000;
    } else if normalized_name.contains(&normalized_query) {
        score += 5_000;
    }
    let name_tokens: BTreeSet<String> = raw_tokens(&spec.definition.name).into_iter().collect();
    let description_tokens: BTreeSet<String> = raw_tokens(&spec.definition.description)
        .into_iter()
        .collect();
    for token in expanded {
        if token.chars().count() < 2 {
            continue;
        }
        if name_tokens.contains(token) {
            score += 25;
        }
        if description_tokens.contains(token) {
            score += 8;
        }
        if token.chars().count() >= 4 {
            for candidate in &name_tokens {
                if candidate.starts_with(token) || token.starts_with(candidate) {
                    score += 4;
                    break;
                }
            }
            for candidate in &description_tokens {
                if candidate.starts_with(token) || token.starts_with(candidate) {
                    score += 2;
                    break;
                }
            }
        }
    }
    score
}

fn normalize_limit(limit: Option<u64>) -> usize {
    (limit.unwrap_or(6) as usize).clamp(1, 12)
}

/// Recherche les outils du registre correspondant à une requête.
pub fn search_tools(registry: &[ToolSpec], query: &str, limit: usize) -> Vec<ToolSpec> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let expanded = expanded_tokens(query);
    let mut scored: Vec<(usize, &ToolSpec)> = registry
        .iter()
        .filter_map(|spec| {
            let score = score_tool(spec, query, &expanded);
            (score > 0).then_some((score, spec))
        })
        .collect();
    scored.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| left.1.definition.name.cmp(&right.1.definition.name))
    });
    scored
        .into_iter()
        .take(limit.clamp(1, 12))
        .map(|(_, spec)| spec.clone())
        .collect()
}

pub fn routing_enabled(db: &glm_memory::Db) -> bool {
    let env_disabled = std::env::var("GLM_DISABLE_TOOL_ROUTER")
        .ok()
        .is_some_and(|value| matches!(value.trim(), "1" | "true" | "yes"));
    if env_disabled {
        return false;
    }
    db.get_setting(SETTING_KEY)
        .ok()
        .flatten()
        .map(|value| {
            !matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "false" | "0" | "off"
            )
        })
        .unwrap_or(true)
}

/// Outils exposés au premier tour : le socle, ou tout le registre si le
/// routage est désactivé.
pub fn initial_names(registry: &[ToolSpec], routing: bool) -> BTreeSet<String> {
    if !routing {
        return registry
            .iter()
            .map(|spec| spec.definition.name.clone())
            .collect();
    }
    registry
        .iter()
        .filter(|spec| CORE_TOOLS.contains(&spec.definition.name.as_str()))
        .map(|spec| spec.definition.name.clone())
        .collect()
}

/// Noms à ajouter après des appels `search_tools` réussis.
pub fn discovered_names(registry: &[ToolSpec], query: &str, limit: Option<u64>) -> Vec<String> {
    search_tools(registry, query, normalize_limit(limit))
        .into_iter()
        .map(|spec| spec.definition.name)
        .collect()
}

/// Outils à exposer après un appel `search_tools` réussi.
pub fn discovered_from_calls(registry: &[ToolSpec], calls: &[glm_llm::ToolCall]) -> Vec<String> {
    let mut names = BTreeSet::new();
    for call in calls {
        if call.name != "search_tools" {
            continue;
        }
        let query = call
            .arguments
            .get("query")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if query.is_empty() {
            continue;
        }
        let limit = call.arguments.get("limit").and_then(Value::as_u64);
        for name in discovered_names(registry, query, limit) {
            names.insert(name);
        }
    }
    names.into_iter().collect()
}

fn truncate_chars(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    value.chars().take(max).collect::<String>() + "…"
}

fn tool_schema(spec: &ToolSpec) -> String {
    match serde_json::to_string(&spec.definition.parameters) {
        Ok(value) => truncate_chars(&value, 2_500),
        Err(_) => "{}".to_string(),
    }
}

fn catalog(registry: &[ToolSpec]) -> String {
    let core = CORE_TOOLS.iter().copied().collect::<BTreeSet<_>>();
    let mut builtins = Vec::new();
    let mut skills = Vec::new();
    let mut mcp: BTreeMap<String, usize> = BTreeMap::new();
    let mut connections: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0usize;
    for spec in registry {
        total += 1;
        let name = spec.definition.name.as_str();
        if core.contains(name) {
            continue;
        }
        if let Some(server_tool) = name.strip_prefix("mcp__") {
            let server = server_tool.split("__").next().unwrap_or("mcp");
            if server == "artcraft" {
                continue;
            }
            *mcp.entry(server.to_string()).or_default() += 1;
        } else if name.starts_with("skill__") {
            skills.push(name.to_string());
        } else if name.starts_with("connection_") {
            let connector = name
                .trim_start_matches("connection_")
                .split('_')
                .next()
                .unwrap_or(name);
            *connections.entry(connector.to_string()).or_default() += 1;
        } else if !name.starts_with("mcp__") {
            builtins.push(name.to_string());
        }
    }
    let mut out = format!(
        "Catalogue des outils ({} au total, dont {} dans le socle toujours exposé).\n",
        total,
        core.iter()
            .filter(|name| registry.iter().any(|spec| spec.definition.name == **name))
            .count()
    );
    if !builtins.is_empty() {
        out.push_str(&format!(
            "\nIntégrés hors socle : {}\n",
            builtins.join(", ")
        ));
    }
    if !skills.is_empty() {
        out.push_str(&format!(
            "\nCompétences ({}), chargeables par `skill__<id>` : {}\n",
            skills.len(),
            skills.join(", ")
        ));
    }
    if !mcp.is_empty() {
        out.push_str("\nServeurs MCP hors socle : ");
        out.push_str(
            &mcp.iter()
                .map(|(server, count)| format!("{server} ({count})"))
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push('\n');
    }
    if !connections.is_empty() {
        out.push_str("\nConnecteurs : ");
        out.push_str(
            &connections
                .iter()
                .map(|(connector, count)| format!("{connector} ({count})"))
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push('\n');
    }
    out.push_str(
        "\nUtilise `search_tools` avec des mots-clés ou un nom exact pour charger un outil, \
         puis appelle-le au tour suivant. Une requête vide affiche ce catalogue.\n",
    );
    out
}

/// Exécution de l'outil `search_tools`. Le registre passé est celui de la
/// session (déjà filtré par bot et effort).
pub fn search_result(registry: &[ToolSpec], arguments: &Value) -> String {
    let query = arguments
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let limit = normalize_limit(arguments.get("limit").and_then(Value::as_u64));
    if query.is_empty() {
        return catalog(registry);
    }
    let matches = search_tools(registry, query, limit);
    if matches.is_empty() {
        return format!(
            "Aucun outil ne correspond à « {query} ». Essaie un mot-clé plus large \
             (ex. browser, navigateur, image, ocr, memory, gmail, skill, mission, artcraft) \
             ou une requête vide pour afficher le catalogue."
        );
    }
    let core = CORE_TOOLS.iter().copied().collect::<BTreeSet<_>>();
    let mut out = format!(
        "Outils trouvés pour « {query} » ({}). Ceux qui ne sont pas déjà dans le socle \
         sont ajoutés aux tours suivants :\n",
        matches.len()
    );
    for spec in &matches {
        let name = spec.definition.name.as_str();
        let core_label = if core.contains(name) {
            " (déjà dans le socle)"
        } else {
            ""
        };
        out.push_str(&format!(
            "\n- `{name}`{core_label} — {}\n",
            truncate_chars(&spec.definition.description, 400)
        ));
        if !core.contains(name) {
            out.push_str(&format!("  Schéma JSON : {}\n", tool_schema(spec)));
        }
    }
    while out.chars().count() > 18_000 {
        out.pop();
    }
    out
}

/// Résumé de diagnostic pour les journaux.
pub fn selection_summary(names: &BTreeSet<String>) -> String {
    let mut groups: BTreeMap<&str, usize> = BTreeMap::new();
    for name in names {
        let group = if name.starts_with("mcp__") {
            "mcp"
        } else if name.starts_with("skill__") {
            "skill"
        } else if name.starts_with("connection_") {
            "connection"
        } else {
            "builtin"
        };
        *groups.entry(group).or_default() += 1;
    }
    groups
        .into_iter()
        .map(|(group, count)| format!("{group}={count}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn tool(name: &str, description: &str) -> ToolSpec {
        ToolSpec {
            definition: glm_llm::ToolDefinition {
                name: name.into(),
                description: description.into(),
                parameters: serde_json::json!({ "type": "object", "properties": {} }),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        }
    }

    fn mcp_tool(server: &str, name: &str, description: &str) -> ToolSpec {
        ToolSpec {
            definition: glm_llm::ToolDefinition {
                name: format!("mcp__{server}__{name}"),
                description: description.into(),
                parameters: serde_json::json!({ "type": "object", "properties": {} }),
            },
            requires_approval: false,
            mcp: Some((server.into(), name.into())),
            connection: None,
        }
    }

    fn names(registry: &[ToolSpec], query: &str, limit: usize) -> BTreeSet<String> {
        search_tools(registry, query, limit)
            .into_iter()
            .map(|spec| spec.definition.name)
            .collect()
    }

    fn registry() -> Vec<ToolSpec> {
        vec![
            tool("search_tools", "Recherche les outils"),
            tool("spawn_subagent", "Lance un sous-agent"),
            tool("delegate_to_bot", "Délègue à un bot compagnon"),
            tool("save_memory", "Enregistre une mémoire"),
            tool("wait_subagent", "Attend un sous-agent"),
            tool("run_mission", "Lance une mission"),
            tool("browser_navigate", "Navigateur Playwright"),
            tool("generate_image", "Génère une image"),
            tool("ocr", "OCR image"),
            tool("screenshot", "Capture d'écran Computer Use"),
            mcp_tool("memory", "search", "Recherche dans la mémoire MCP"),
            mcp_tool("git", "status", "Statut Git"),
            mcp_tool("artcraft", "craft_find_tools", "Trouve les outils ArtCraft"),
            tool("skill__sql", "Compétence SQL : optimisation de requêtes"),
            tool(
                "connection_gmail_search",
                "Connecteur Gmail : recherche de messages",
            ),
        ]
    }

    #[test]
    fn core_never_hides_critical_capabilities() {
        let state = crate::state::AppState::new(glm_memory::Db::open_in_memory().expect("db"));
        let registry = crate::tools::definitions(&state);
        let initial = initial_names(&registry, true);
        for name in [
            "search_tools",
            "spawn_subagent",
            "delegate_to_bot",
            "wait_subagent",
            "save_memory",
            "plan_mission",
            "verify_mission",
            "run_mission",
            "mission_status",
            "wait_mission",
            "list_missions",
        ] {
            assert!(initial.contains(name), "outil critique masqué : {name}");
        }
    }

    #[test]
    fn search_finds_every_tool_by_exact_name() {
        let registry = registry();
        for spec in &registry {
            let found = names(&registry, &spec.definition.name, 1);
            assert!(
                found.contains(&spec.definition.name),
                "introuvable par nom exact : {}",
                spec.definition.name
            );
        }
    }

    #[test]
    fn search_finds_categories_without_hiding_core() {
        let registry = registry();
        assert!(names(&registry, "gmail", 4).contains("connection_gmail_search"));
        assert!(names(&registry, "mémoire", 8).contains("mcp__memory__search"));
        assert!(names(&registry, "navigateur", 4).contains("browser_navigate"));
        assert!(names(&registry, "image", 4).contains("generate_image"));
        assert!(names(&registry, "ocr", 4).contains("ocr"));
        assert!(names(&registry, "sous-agent", 4).contains("spawn_subagent"));
        assert!(names(&registry, "skill", 8).contains("skill__sql"));
        assert!(names(&registry, "artcraft", 4).contains("mcp__artcraft__craft_find_tools"));
    }

    #[test]
    fn routing_can_be_disabled_to_expose_everything() {
        let registry = registry();
        let initial = initial_names(&registry, true);
        assert!(!initial.contains("ocr"));
        assert!(!initial.contains("connection_gmail_search"));
        let all = initial_names(&registry, false);
        assert_eq!(all.len(), registry.len());
        assert!(all.contains("ocr"));
    }

    #[test]
    fn catalog_lists_non_core_tools_and_search_result_limits() {
        let registry = registry();
        let text = search_result(&registry, &serde_json::json!({}));
        assert!(text.contains("gmail"));
        assert!(text.contains("Compétences"));
        assert!(text.contains("MCP"));
        let found = search_result(
            &registry,
            &serde_json::json!({ "query": "navigateur", "limit": 1 }),
        );
        assert!(found.contains("browser_navigate"));
    }
}
