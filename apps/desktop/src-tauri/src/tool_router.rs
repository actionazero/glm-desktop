//! Sélection intelligente des outils envoyés au modèle à chaque tour.
//!
//! Le registre complet (outils intégrés, compétences, MCP, connecteurs) reste
//! disponible pour l'exécution et les approbations, mais seuls les outils
//! pertinents pour la demande courante sont exposés au LLM. Le routeur connaît
//! tout le catalogue et le filtre par domaine sans faire relire toutes les
//! définitions au modèle.

use std::collections::{BTreeMap, BTreeSet};

use glm_connect::ConnectorId;

use crate::tools::ToolSpec;

/// Outils intégrés toujours utiles à la conversation et à l'action de base.
const CORE_TOOLS: &[&str] = &[
    "read_file",
    "list_directory",
    "grep_search",
    "write_file",
    "edit_file",
    "run_command",
    "run_shell",
    "web_search",
    "web_fetch",
    "rag_search",
    "save_memory",
    "delegate_to_bot",
    "wait_subagent",
];

struct BuiltinGroup {
    triggers: &'static [&'static str],
    tools: &'static [&'static str],
}

const FILE_EXTRA_TRIGGERS: &[&str] = &[
    "fichier",
    "fichiers",
    "dossier",
    "dossiers",
    "repertoire",
    "repertoires",
    "arborescence",
    "ligne",
    "lignes",
    "plage",
    "append",
    "ajoute",
    "ajouter",
    "compte",
    "compter",
    "nombre de lignes",
    "processus",
    "process",
    "cpu",
    "ram",
    "memoire vive",
    "http",
    "api",
    "endpoint",
    "webhook",
    "requete http",
    "json",
];

const BACKGROUND_TRIGGERS: &[&str] = &[
    "long",
    "longue",
    "arriere plan",
    "background",
    "serveur",
    "build",
    "compilation",
    "compile",
    "installe",
    "installer",
    "test",
    "tests",
    "deploie",
    "deployer",
];

const SUBAGENT_TRIGGERS: &[&str] = &[
    "sous agent",
    "sous agents",
    "subagent",
    "subagents",
    "flotte",
    "mission",
    "missions",
    "parallele",
    "paralleles",
    "delegue",
    "deleguer",
    "delegation",
    "orchestre",
    "orchestrer",
    "decompose",
    "worktree",
    "worktrees",
    "branche",
    "branches",
    "fusionne",
    "fusionner",
    "merge",
    "checkpoint",
    "checkpoints",
    "rollback",
    "restaure",
    "restaurer",
];

const BROWSER_TRIGGERS: &[&str] = &[
    "navigateur",
    "browser",
    "page web",
    "page internet",
    "site web",
    "site internet",
    "site",
    "url",
    "lien",
    "frontend",
    "front end",
    "interface",
    "ui",
    "ux",
    "html",
    "css",
    "react",
    "vue",
    "svelte",
    "angular",
    "tailwind",
    "apercu",
    "preview",
    "console",
    "javascript",
    "formulaire",
    "e2e",
    "navigue",
    "naviguer",
    "inspecte",
    "inspecter",
    "dom",
    "webview",
    "playwright",
];

const IMAGE_TRIGGERS: &[&str] = &[
    "image",
    "images",
    "dessin",
    "dessine",
    "dessiner",
    "logo",
    "illustration",
    "icone",
    "photo",
    "affiche",
    "flyer",
    "banniere",
    "banner",
    "visuel",
    "portrait",
    "paysage",
    "comfyui",
    "a1111",
    "stable diffusion",
    "texturecraft",
    "materialcraft",
    "vectorcraft",
    "photocraft",
    "effectcraft",
];

const OCR_TRIGGERS: &[&str] = &[
    "ocr",
    "reconnaissance de caracteres",
    "texte dans l image",
    "texte de l image",
    "lis l image",
    "lire image",
    "scan",
    "scanne",
    "scanner",
    "extrait le texte",
    "extraction de texte",
];

const COMPUTER_TRIGGERS: &[&str] = &[
    "computer use",
    "ecran",
    "capture d ecran",
    "souris",
    "curseur",
    "clic",
    "clique",
    "cliquer",
    "clavier",
    "tape",
    "taper",
    "saisis",
    "saisir",
    "fenetre active",
    "bureau",
];

const MCP_META_TRIGGERS: &[&str] = &[
    "mcp",
    "serveur mcp",
    "serveurs mcp",
    "ressource mcp",
    "ressources mcp",
    "prompt mcp",
    "prompts mcp",
];

const BUILTIN_GROUPS: &[BuiltinGroup] = &[
    BuiltinGroup {
        triggers: FILE_EXTRA_TRIGGERS,
        tools: &[
            "read_file_range",
            "list_files",
            "directory_tree",
            "find_file",
            "count_lines",
            "append_file",
            "list_processes",
            "http_request",
        ],
    },
    BuiltinGroup {
        triggers: BACKGROUND_TRIGGERS,
        tools: &["run_in_background", "check_background_task"],
    },
    BuiltinGroup {
        triggers: SUBAGENT_TRIGGERS,
        tools: &[
            "spawn_subagent",
            "subagent_status",
            "cancel_subagent",
            "create_worktree",
            "merge_worktree",
            "remove_worktree",
            "rollback_to_checkpoint",
        ],
    },
    BuiltinGroup {
        triggers: BROWSER_TRIGGERS,
        tools: &[
            "browser_navigate",
            "browser_click",
            "browser_screenshot",
            "browser_evaluate",
            "browser_get_console_logs",
        ],
    },
    BuiltinGroup {
        triggers: IMAGE_TRIGGERS,
        tools: &["generate_image"],
    },
    BuiltinGroup {
        triggers: OCR_TRIGGERS,
        tools: &["ocr"],
    },
    BuiltinGroup {
        triggers: COMPUTER_TRIGGERS,
        tools: &["screenshot", "cursor_move", "click", "type_text"],
    },
    BuiltinGroup {
        triggers: MCP_META_TRIGGERS,
        tools: &["glm_prompt_list", "glm_resource_read"],
    },
];

const DOCS_TRIGGERS: &[&str] = &[
    "documentation",
    "docs",
    "doc",
    "api",
    "bibliotheque",
    "librairie",
    "framework",
    "package",
    "npm",
    "crate",
    "rust",
    "python",
    "react",
    "vue",
    "angular",
    "svelte",
    "next",
    "node",
    "django",
    "laravel",
    "tailwind",
    "typescript",
    "typescript",
];

const GIT_TRIGGERS: &[&str] = &[
    "git",
    "commit",
    "commits",
    "branche",
    "branches",
    "diff",
    "merge",
    "fusion",
    "pull request",
    "push",
    "log",
    "depot",
    "repo",
    "repository",
    "historique git",
    "statut git",
];

const TIME_TRIGGERS: &[&str] = &[
    "heure",
    "heures",
    "date",
    "fuseau",
    "timezone",
    "aujourd hui",
    "maintenant",
    "quel jour",
    "horloge",
];

const MEMORY_TRIGGERS: &[&str] = &[
    "memoire",
    "memoires",
    "souvenir",
    "souvenirs",
    "rappel",
    "rappelle",
    "retiens",
    "se souvient",
    "entite",
    "entites",
];

const BOT_TRIGGERS: &[&str] = &[
    "bot",
    "bots",
    "compagnon",
    "compagnons",
    "dot",
    "dots",
    "bototheque",
];

const SESSION_TRIGGERS: &[&str] = &[
    "session",
    "sessions",
    "conversation",
    "conversations",
    "historique",
    "chats",
];

const YOUTUBE_TRIGGERS: &[&str] = &[
    "youtube",
    "chaine",
    "chaines",
    "video",
    "videos",
    "playlist",
    "playlists",
    "miniature",
    "miniatures",
    "thumbnail",
    "publie",
    "publier",
    "publication",
    "abonne",
    "abonnes",
    "vues",
];

const STUDIO_TRIGGERS: &[&str] = &[
    "studio",
    "video",
    "videos",
    "storyboard",
    "sous titre",
    "sous titres",
    "voix off",
    "montage",
    "film",
    "films",
    "rendu video",
    "scene",
    "scenes",
];

const ARTCRAFT_TRIGGERS: &[&str] = &[
    "artcraft",
    "vectorcraft",
    "wordcraft",
    "pdfcraft",
    "photocraft",
    "filmcraft",
    "soundcraft",
    "deckcraft",
    "gridcraft",
    "designcraft",
    "figcraft",
    "cadcraft",
    "lightcraft",
    "materialcraft",
    "texturecraft",
    "solidcraft",
    "notecraft",
    "anicraft",
    "effectcraft",
    "craft anything",
    "logo",
    "dessin",
    "illustration",
    "icone",
    "affiche",
    "flyer",
    "presentation",
    "powerpoint",
    "tableur",
    "spreadsheet",
    "cv",
    "lettre",
    "document word",
    "pdf",
    "retouche",
    "maquette",
    "3d",
    "cad",
    "partition",
    "musique",
    "audio",
    "podcast",
    "animation",
    "diagramme",
    "plan",
    "croquis",
];

const PLUGIN_TRIGGERS: &[&str] = &["plugin", "plugins", "hello", "extension", "extensions"];

const THINKING_TRIGGERS: &[&str] = &[
    "raisonnement",
    "complexe",
    "complexes",
    "etape par etape",
    "planifie",
    "planifier",
    "analyse approfondie",
    "reflechis",
    "reflechir",
];

const URL_TRIGGERS: &[&str] = &[
    "url",
    "http",
    "https",
    "page web",
    "site web",
    "recupere",
    "recuperer",
    "telecharge",
    "telecharger",
    "fetch",
    "article",
    "lire en ligne",
];

const SEQUENTIAL_THINKING_SERVER: &str = "sequential-thinking";
const MEMORY_SERVER: &str = "memory";
const FETCH_SERVER: &str = "fetch";
const GIT_SERVER: &str = "git";
const TIME_SERVER: &str = "time";
const YOUTUBE_SERVER: &str = "glm-youtube";
const STUDIO_SERVER: &str = "glm-studio";
const ARTCRAFT_SERVER: &str = "artcraft";
const PLUGIN_SERVER: &str = "plugin-hello";
const CONTEXT7_SERVER: &str = "context7";
const GLM_BUILTIN_SERVER: &str = "glm-builtin";
const PLAYWRIGHT_SERVER: &str = "playwright";
const FILESYSTEM_SERVER: &str = "filesystem";

const STOPWORDS: &[&str] = &[
    "les", "des", "une", "dans", "pour", "avec", "sur", "par", "pas", "que", "qui", "quoi", "est",
    "sont", "mon", "mes", "ton", "tes", "son", "ses", "nos", "vos", "leur", "leurs", "aux", "du",
    "de", "la", "le", "un", "et", "ou", "en", "au", "ce", "cet", "cette", "ces", "the", "and",
    "for", "with", "from", "this", "that", "your", "you", "please", "peux", "peut", "veux", "veut",
    "fais", "faire", "moi", "toi", "lui", "nous", "vous", "mais", "donc", "car", "comme", "tout",
    "tous", "toute", "toutes", "plus", "moins", "il", "elle", "on", "se", "sa", "ma", "ta", "ne",
    "ni", "si", "me", "te", "tu", "je",
];

struct Query {
    tokens: BTreeSet<String>,
    expanded: BTreeSet<String>,
}

fn normalize(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.to_lowercase().chars() {
        let mapped = match character {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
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
        "rendez" | "rendezvous" => &["event", "calendar"],
        "ecran" | "ecrans" => &["screen", "screenshot"],
        "souris" => &["mouse", "pointer", "cursor"],
        "clavier" => &["keyboard", "type"],
        "code" | "coder" | "programme" | "programmer" => &["code", "file", "script"],
        "document" | "documents" => &["document", "file", "doc"],
        "erreur" | "erreurs" | "bug" | "bugs" => &["error", "bug", "fix"],
        "corrige" | "corriger" | "correction" => &["fix", "edit"],
        "test" | "tests" | "tester" => &["test", "browser"],
        "tradui" | "traduire" | "traduction" => &["translate", "translation"],
        "resume" | "resumer" => &["summary", "summarize"],
        "processus" | "process" => &["process"],
        _ => &[],
    }
}

fn build_query(query: &str) -> Query {
    let mut tokens = BTreeSet::new();
    for token in raw_tokens(query) {
        tokens.insert(token);
    }
    let mut expanded = tokens.clone();
    for token in &tokens {
        for synonym in synonyms(token) {
            expanded.insert((*synonym).to_string());
        }
    }
    Query { tokens, expanded }
}

fn word_matches(query: &Query, trigger: &str) -> bool {
    let trigger = normalize(trigger);
    if trigger.trim().is_empty() {
        return false;
    }
    if trigger.contains(' ') {
        let parts: Vec<&str> = trigger
            .split_whitespace()
            .filter(|part| !STOPWORDS.contains(part))
            .collect();
        return !parts.is_empty() && parts.iter().all(|part| word_matches(query, part));
    }
    query.tokens.iter().any(|token| {
        token == &trigger
            || (trigger.chars().count() >= 4 && token.starts_with(&trigger))
            || (token.chars().count() >= 5 && trigger.starts_with(token))
    })
}

fn any_trigger(query: &Query, triggers: &[&str]) -> bool {
    triggers.iter().any(|trigger| word_matches(query, trigger))
}

fn mcp_server_triggers(server: &str) -> Option<&'static [&'static str]> {
    match server {
        CONTEXT7_SERVER => Some(DOCS_TRIGGERS),
        SEQUENTIAL_THINKING_SERVER => Some(THINKING_TRIGGERS),
        MEMORY_SERVER => Some(MEMORY_TRIGGERS),
        FETCH_SERVER => Some(URL_TRIGGERS),
        GIT_SERVER => Some(GIT_TRIGGERS),
        TIME_SERVER => Some(TIME_TRIGGERS),
        YOUTUBE_SERVER => Some(YOUTUBE_TRIGGERS),
        STUDIO_SERVER => Some(STUDIO_TRIGGERS),
        ARTCRAFT_SERVER => Some(ARTCRAFT_TRIGGERS),
        PLUGIN_SERVER => Some(PLUGIN_TRIGGERS),
        // Le serveur MCP Playwright expose de nombreux schémas redondants avec
        // les outils intégrés browser_* (qui le proxifient déjà) : on ne
        // l'expose que sur demande explicite.
        PLAYWRIGHT_SERVER => Some(&["playwright", "mcp playwright"]),
        // Les outils fichiers intégrés couvrent le cas courant ; le serveur
        // MCP filesystem reste disponible sur demande explicite.
        FILESYSTEM_SERVER => Some(&["filesystem", "systeme de fichiers", "mcp filesystem"]),
        _ => None,
    }
}

fn glm_builtin_tool_triggers(tool: &str) -> Option<&'static [&'static str]> {
    match tool {
        "current_time" => Some(TIME_TRIGGERS),
        "search_memory" => Some(MEMORY_TRIGGERS),
        "list_bots" => Some(BOT_TRIGGERS),
        "list_sessions" => Some(SESSION_TRIGGERS),
        // Doublons des outils intégrés web_search / web_fetch.
        "web_search" | "web_fetch" => Some(&[]),
        _ => None,
    }
}

fn generic_mcp_match(server: &str, tool_name: &str, description: &str, query: &Query) -> bool {
    let server_tokens = raw_tokens(server);
    if server_tokens.iter().any(|token| {
        query.expanded.contains(token)
            || (token.chars().count() >= 4
                && query
                    .tokens
                    .iter()
                    .any(|candidate| candidate.starts_with(token)))
    }) {
        return true;
    }
    let haystack: BTreeSet<String> = raw_tokens(&format!("{server} {tool_name} {description}"))
        .into_iter()
        .collect();
    let hits = query
        .expanded
        .iter()
        .filter(|token| token.chars().count() >= 4 && haystack.contains(*token))
        .count();
    hits >= 2
}

fn connector_triggers(id: ConnectorId) -> &'static [&'static str] {
    match id {
        ConnectorId::Telegram => &["telegram"],
        ConnectorId::Whatsapp => &["whatsapp", "whats app"],
        ConnectorId::Discord => &["discord"],
        ConnectorId::Matrix => &["matrix"],
        ConnectorId::Gmail => &["gmail", "mail", "email", "courriel", "boite mail"],
        ConnectorId::GoogleCalendar => &[
            "agenda",
            "calendrier",
            "rendez vous",
            "evenement",
            "event",
            "google calendar",
        ],
        ConnectorId::Imap => &["imap", "smtp", "mail", "email", "courriel"],
        ConnectorId::Outlook => &["outlook", "m365", "microsoft", "mail", "email", "courriel"],
        ConnectorId::Notion => &["notion"],
        ConnectorId::Github => &["github", "pull request", "issue", "depot github"],
        ConnectorId::Slack => &["slack"],
    }
}

fn mcp_spec_selected(server: &str, tool_name: &str, spec: &ToolSpec, query: &Query) -> bool {
    if server == GLM_BUILTIN_SERVER {
        if let Some(triggers) = glm_builtin_tool_triggers(tool_name) {
            return !triggers.is_empty() && any_trigger(query, triggers);
        }
    }
    if let Some(triggers) = mcp_server_triggers(server) {
        return any_trigger(query, triggers);
    }
    generic_mcp_match(server, tool_name, &spec.definition.description, query)
}

/// Sélectionne les outils à exposer au modèle pour une requête donnée.
///
/// Le routeur garde toujours le socle `CORE_TOOLS`, ajoute les groupes
/// d'outils intégrés dont les déclencheurs apparaissent dans la requête, et
/// n'active les serveurs/outils MCP et connecteurs que s'ils sont pertinents.
pub fn select_for_query(registry: &[ToolSpec], query: &str) -> Vec<ToolSpec> {
    let query = build_query(query);
    let empty = query.tokens.is_empty();

    // Compétences : on garde au maximum trois outils `skill__*` dont la
    // description correspond à la demande (les corps des compétences les plus
    // pertinentes sont déjà injectés dans le prompt système).
    let mut skill_scores: Vec<(usize, String)> = registry
        .iter()
        .filter(|spec| spec.definition.name.starts_with("skill__"))
        .filter_map(|spec| {
            let haystack: BTreeSet<String> = raw_tokens(&spec.definition.description)
                .into_iter()
                .collect();
            let score = query
                .expanded
                .iter()
                .filter(|token| token.chars().count() >= 4 && haystack.contains(*token))
                .count();
            (score > 0).then_some((score, spec.definition.name.clone()))
        })
        .collect();
    skill_scores.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
    let selected_skills: BTreeSet<String> = skill_scores
        .into_iter()
        .take(3)
        .map(|(_, name)| name)
        .collect();

    registry
        .iter()
        .filter(|spec| {
            let name = spec.definition.name.as_str();
            if name.starts_with("skill__") {
                return selected_skills.contains(name);
            }
            if let Some((server, tool_name)) = &spec.mcp {
                if empty {
                    return false;
                }
                return mcp_spec_selected(server, tool_name, spec, &query);
            }
            if let Some((connector, _)) = &spec.connection {
                if empty {
                    return false;
                }
                return any_trigger(&query, connector_triggers(*connector));
            }
            if CORE_TOOLS.contains(&name) {
                return true;
            }
            if name == "fetch_url" {
                // Alias déprécié de web_fetch : inutile de l'exposer.
                return false;
            }
            if let Some(group) = BUILTIN_GROUPS
                .iter()
                .find(|group| group.tools.contains(&name))
            {
                return !empty && any_trigger(&query, group.triggers);
            }
            // Outil intégré inconnu du routeur : ne pas l'exposer par défaut.
            false
        })
        .cloned()
        .collect()
}

/// Résumé compact de la sélection pour les journaux de diagnostic.
pub fn selection_summary(selected: &[ToolSpec]) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for spec in selected {
        let name = spec.definition.name.as_str();
        let group = if name.starts_with("mcp__") {
            "mcp"
        } else if name.starts_with("skill__") {
            "skill"
        } else if name.starts_with("connection_") {
            "connection"
        } else {
            "builtin"
        };
        *counts.entry(group).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|(group, count)| format!("{group}={count}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn names(selected: &[ToolSpec]) -> BTreeSet<String> {
        selected
            .iter()
            .map(|spec| spec.definition.name.clone())
            .collect()
    }

    #[test]
    fn keeps_core_tools_and_excludes_unrelated_groups_for_a_simple_search() {
        let registry = vec![
            tool("web_search", "Cherche sur le web"),
            tool("read_file", "Lit un fichier"),
            tool("run_command", "Execute une commande"),
            tool("ocr", "OCR image"),
            tool("generate_image", "Genere une image"),
            tool("browser_navigate", "Ouvre une URL"),
            mcp_tool("context7", "query-docs", "Documentation API"),
            mcp_tool("git", "git_status", "Statut git"),
            mcp_tool("time", "get_time", "Heure actuelle"),
            mcp_tool("playwright", "browser_click", "Click page"),
        ];
        let selected = names(&select_for_query(
            &registry,
            "tu peux me faire une recherche sur la capitale du Maroc ?",
        ));
        assert!(selected.contains("web_search"));
        assert!(selected.contains("read_file"));
        for excluded in [
            "ocr",
            "generate_image",
            "browser_navigate",
            "mcp__context7__query-docs",
            "mcp__git__git_status",
            "mcp__time__get_time",
            "mcp__playwright__browser_click",
        ] {
            assert!(!selected.contains(excluded), "exclu attendu : {excluded}");
        }
    }

    #[test]
    fn selects_only_relevant_mcp_servers_and_builtin_groups() {
        let registry = vec![
            tool("web_search", "Cherche sur le web"),
            tool("browser_navigate", "Ouvre une URL"),
            tool("browser_click", "Clique"),
            tool("generate_image", "Genere une image"),
            tool("ocr", "OCR image"),
            mcp_tool("git", "git_status", "Statut git"),
            mcp_tool("time", "get_time", "Heure actuelle"),
            mcp_tool("context7", "query-docs", "Documentation API"),
            mcp_tool("artcraft", "craft_find_tools", "Trouve les outils ArtCraft"),
        ];
        let time = names(&select_for_query(&registry, "quelle heure est-il ?"));
        assert!(time.contains("mcp__time__get_time"));
        assert!(!time.contains("mcp__git__git_status"));

        let git = names(&select_for_query(
            &registry,
            "fais un commit git et un diff",
        ));
        assert!(git.contains("mcp__git__git_status"));
        assert!(!git.contains("mcp__time__get_time"));

        let logo = names(&select_for_query(&registry, "cree un logo vectoriel"));
        assert!(logo.contains("generate_image"));
        assert!(logo.contains("mcp__artcraft__craft_find_tools"));

        let ui = names(&select_for_query(
            &registry,
            "teste l'interface web et le frontend",
        ));
        assert!(ui.contains("browser_navigate"));
        assert!(ui.contains("browser_click"));
    }

    #[test]
    fn keeps_skill_tools_only_when_relevant_and_capped() {
        let registry = vec![
            tool(
                "skill__recherche-profonde",
                "Competence Recherche profonde : methodologie de recherche web",
            ),
            tool(
                "skill__sql-optimisation",
                "Competence SQL : optimisation de requetes",
            ),
            tool(
                "skill__regex-maitre",
                "Competence regex : expressions regulieres",
            ),
            tool("skill__seo-audit", "Competence SEO : audit referencement"),
            tool("skill__docker", "Competence Docker : conteneurs"),
        ];
        let selected = names(&select_for_query(&registry, "optimise ma requete SQL"));
        assert!(selected.contains("skill__sql-optimisation"));
        assert!(!selected.contains("skill__regex-maitre"));
        assert!(!selected.contains("skill__docker"));
    }

    #[test]
    fn real_registry_selection_shrinks_the_prompt_for_a_simple_query() {
        let state = crate::state::AppState::new(glm_memory::Db::open_in_memory().expect("base"));
        let registry = crate::tools::definitions(&state);
        let full: usize = serde_json::to_string(
            &registry
                .iter()
                .map(|spec| spec.definition.clone())
                .collect::<Vec<_>>(),
        )
        .map(|value| value.len())
        .unwrap_or(0);
        let selected = select_for_query(
            &registry,
            "tu peux me faire une recherche sur la capitale du Maroc et le nombre d'habitants ?",
        );
        let selected_json: usize = serde_json::to_string(
            &selected
                .iter()
                .map(|spec| spec.definition.clone())
                .collect::<Vec<_>>(),
        )
        .map(|value| value.len())
        .unwrap_or(0);
        assert!(
            selected_json * 3 < full,
            "selection trop large : {selected_json} octets sur {full} ({})",
            selection_summary(&selected)
        );
        assert!(selected
            .iter()
            .any(|spec| spec.definition.name == "web_search"));
        assert!(selected
            .iter()
            .any(|spec| spec.definition.name == "web_fetch"));
        assert!(!selected
            .iter()
            .any(|spec| spec.definition.name.starts_with("mcp__playwright__")));
    }
}
