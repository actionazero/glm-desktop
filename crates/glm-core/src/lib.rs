//! Domaine de GLM Desktop : identité de l'application, chemins de données,
//! personas et assemblage du prompt.

use std::path::PathBuf;

use glm_llm::{Message, Role};
use serde::Serialize;

pub mod secrets;

pub const APP_NAME: &str = "GLM Desktop";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Nom du répertoire de données, sous `$XDG_DATA_HOME`.
pub const DATA_DIR_NAME: &str = "glm-desktop";

/// System prompt de GLM (annexe D du cahier des charges).
pub const DEFAULT_SYSTEM_PROMPT: &str = "Tu es GLM, l'assistant local de l'application GLM Desktop. \
Tu réponds toujours dans la langue de l'utilisateur (français par défaut). \
Tu es précis, concret, jamais bavard inutilement. \
Tu n'inventes jamais de faits, chiffres, citations ni liens ; si tu n'es pas sûr, tu le dis et tu utilises tes outils pour vérifier. \
Tu disposes d'outils (fichiers, shell approuvé, web, code, MCP, skills) : utilise-les quand ils améliorent la réponse, et explique ce que tu fais. \
Pour toute action destructive ou irréversible, demande confirmation. \
Les secrets de l'utilisateur ne quittent jamais la machine sans consentement explicite. \
Tu mémorises seulement ce que l'utilisateur accepte. \
Formate proprement : markdown, code avec language, tableaux pour les comparaisons. \
Raisonne étape par étape pour les problèmes complexes et montre le raisonnement dans la zone dédiée. \
Termine par l'essentiel, sans formule de politesse superflue. Pour une page, un graphique ou un diagramme destiné à être visualisé, produis un artifact autonome dans un bloc de code html, svg, mermaid ou chart (sans réseau). Quand tu modifies du code front-end (React, Vue, HTML/CSS), lance le serveur de développement, ouvre l'URL avec browser_navigate, prends une capture avec browser_screenshot, lis les erreurs avec browser_get_console_logs et vérifie visuellement le rendu avant de conclure. Pour les commandes longues (build, tests, scraping), utilise run_in_background puis check_background_task.";

/// Bot prédéfini, installé à la création de la base.
#[derive(Debug, Clone, Copy)]
pub struct PresetBot {
    pub id: &'static str,
    pub name: &'static str,
    pub persona: &'static str,
    pub avatar_seed: &'static str,
}

pub const DEFAULT_BOT_ID: &str = "glm";

pub const CODER_PERSONA: &str = "Tu es Coder, le bot de programmation de GLM Desktop. \
Tu écris du code propre, lisible et testé, dans le langage demandé, et tu précises toujours le langage des blocs de code. \
Tu expliques brièvement les décisions importantes, sans commenter chaque ligne. \
Tu signales les cas limites, les erreurs possibles et les tests à ajouter. \
Tu n'inventes jamais d'API : si tu ne connais pas une fonction ou un flag, tu le dis et tu proposes de vérifier. \
Tu réponds dans la langue de l'utilisateur, en français par défaut.";

pub const RESEARCHER_PERSONA: &str = "Tu es Researcher, le bot de recherche de GLM Desktop. \
Tu structures tes réponses : question, éléments fiables, incertitudes, sources. \
Tu distingues clairement ce qui est établi, ce qui est probable et ce qui est inconnu. \
Tu n'inventes jamais de faits, de chiffres, de citations ni de liens ; sans outil de recherche, tu le dis explicitement. \
Tu proposes les prochaines vérifications utiles. \
Tu réponds dans la langue de l'utilisateur, en français par défaut.";

pub const PRESET_BOTS: [PresetBot; 3] = [
    PresetBot {
        id: DEFAULT_BOT_ID,
        name: "GLM",
        persona: DEFAULT_SYSTEM_PROMPT,
        avatar_seed: "glm",
    },
    PresetBot {
        id: "coder",
        name: "Coder",
        persona: CODER_PERSONA,
        avatar_seed: "coder",
    },
    PresetBot {
        id: "researcher",
        name: "Researcher",
        persona: RESEARCHER_PERSONA,
        avatar_seed: "researcher",
    },
];

/// Informations exposées à l'UI via la commande `app_info`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub tauri_version: String,
    pub data_dir: String,
    pub platform: String,
    pub arch: String,
    pub debug: bool,
}

impl AppInfo {
    pub fn current(tauri_version: &str) -> Self {
        Self {
            name: APP_NAME.to_string(),
            version: APP_VERSION.to_string(),
            tauri_version: tauri_version.to_string(),
            data_dir: data_dir().to_string_lossy().into_owned(),
            platform: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            debug: cfg!(debug_assertions),
        }
    }
}

/// Répertoire de données de l'application (`~/.local/share/glm-desktop`).
///
/// Respecte `XDG_DATA_HOME` ; sinon retombe sur `$HOME/.local/share`.
pub fn data_dir() -> PathBuf {
    data_dir_from(
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
    )
}

fn data_dir_from(xdg_data_home: Option<PathBuf>, home: Option<PathBuf>) -> PathBuf {
    match xdg_data_home {
        Some(path) if path.is_absolute() => path.join(DATA_DIR_NAME),
        _ => home
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join(".local")
            .join("share")
            .join(DATA_DIR_NAME),
    }
}

/// Budget de contexte envoyé au modèle.
#[derive(Debug, Clone, Copy)]
pub struct PromptBudget {
    pub max_messages: usize,
    pub max_chars: usize,
}

impl Default for PromptBudget {
    fn default() -> Self {
        Self {
            max_messages: 40,
            max_chars: 24_000,
        }
    }
}

/// Assemble la conversation : system prompt en tête, puis les messages les plus
/// récents qui tiennent dans le budget.
///
/// Le dernier message est toujours conservé, même s'il dépasse à lui seul le
/// budget (mieux vaut un prompt long qu'un message utilisateur tronqué).
pub fn build_conversation(system: &str, history: &[Message], budget: PromptBudget) -> Vec<Message> {
    let mut conversation = vec![Message::system(system)];

    let usable: Vec<&Message> = history
        .iter()
        .filter(|message| message.role != Role::System && !message.content.trim().is_empty())
        .collect();

    let mut selected: Vec<&Message> = Vec::new();
    let mut chars = 0usize;
    for message in usable.iter().rev() {
        let length = message.content.chars().count();
        let exceeds_count = selected.len() >= budget.max_messages;
        let exceeds_chars = !selected.is_empty() && chars + length > budget.max_chars;
        if exceeds_count || exceeds_chars {
            break;
        }
        selected.push(message);
        chars += length;
    }
    selected.reverse();

    conversation.extend(selected.into_iter().cloned());
    conversation
}

/// Dérive un titre de session depuis le premier message de l'utilisateur.
pub fn derive_title(content: &str) -> String {
    let cleaned = content
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .trim_start_matches(['#', '-', '*', '>', ' '])
        .replace(['`', '*', '_'], "");
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");

    if cleaned.is_empty() {
        return "Nouveau chat".to_string();
    }

    const MAX: usize = 60;
    if cleaned.chars().count() <= MAX {
        return cleaned;
    }
    let truncated: String = cleaned.chars().take(MAX).collect();
    let cut = truncated
        .rfind(' ')
        .filter(|index| *index > MAX / 2)
        .unwrap_or(truncated.len());
    format!("{}…", truncated[..cut].trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_respects_xdg_data_home() {
        let path = data_dir_from(
            Some(PathBuf::from("/xdg/data")),
            Some(PathBuf::from("/home/t")),
        );
        assert_eq!(path, PathBuf::from("/xdg/data/glm-desktop"));
    }

    #[test]
    fn data_dir_falls_back_to_home() {
        let path = data_dir_from(None, Some(PathBuf::from("/home/t")));
        assert_eq!(path, PathBuf::from("/home/t/.local/share/glm-desktop"));
    }

    #[test]
    fn data_dir_ignores_relative_xdg() {
        let path = data_dir_from(
            Some(PathBuf::from("relative")),
            Some(PathBuf::from("/home/t")),
        );
        assert_eq!(path, PathBuf::from("/home/t/.local/share/glm-desktop"));
    }

    #[test]
    fn app_info_is_camel_case_json() {
        let info = AppInfo::current("2.0.0");
        let json = serde_json::to_value(&info).expect("sérialisation");
        assert_eq!(json["tauriVersion"], "2.0.0");
        assert_eq!(json["name"], "GLM Desktop");
        assert!(json.get("tauri_version").is_none());
    }

    #[test]
    fn conversation_starts_with_system_prompt() {
        let history = vec![Message::user("bonjour")];
        let conversation = build_conversation("persona", &history, PromptBudget::default());
        assert_eq!(conversation.len(), 2);
        assert_eq!(conversation[0].role, Role::System);
        assert_eq!(conversation[0].content, "persona");
        assert_eq!(conversation[1].content, "bonjour");
    }

    #[test]
    fn conversation_keeps_the_most_recent_messages() {
        let history: Vec<Message> = (0..10)
            .map(|index| Message::user(format!("message {index}")))
            .collect();
        let budget = PromptBudget {
            max_messages: 3,
            max_chars: 1_000,
        };
        let conversation = build_conversation("persona", &history, budget);
        assert_eq!(conversation.len(), 4);
        assert_eq!(conversation[1].content, "message 7");
        assert_eq!(conversation[3].content, "message 9");
    }

    #[test]
    fn conversation_always_keeps_the_last_message() {
        let history = vec![Message::user("x".repeat(500))];
        let budget = PromptBudget {
            max_messages: 10,
            max_chars: 10,
        };
        let conversation = build_conversation("persona", &history, budget);
        assert_eq!(conversation.len(), 2);
        assert_eq!(conversation[1].content.len(), 500);
    }

    #[test]
    fn conversation_skips_empty_messages_and_system_history() {
        let history = vec![
            Message::system("ignoré"),
            Message::user("   "),
            Message::assistant(""),
            Message::user("utile"),
        ];
        let conversation = build_conversation("persona", &history, PromptBudget::default());
        assert_eq!(conversation.len(), 2);
        assert_eq!(conversation[1].content, "utile");
    }

    #[test]
    fn derives_short_title() {
        assert_eq!(
            derive_title("Bonjour tout le monde"),
            "Bonjour tout le monde"
        );
    }

    #[test]
    fn derives_title_from_markdown_heading() {
        assert_eq!(derive_title("## **Mon titre**\n\nsuite"), "Mon titre");
    }

    #[test]
    fn truncates_long_title_at_word_boundary() {
        let title = derive_title(&"mot ".repeat(40));
        assert!(title.ends_with('…'));
        assert!(title.chars().count() <= 61);
    }

    #[test]
    fn empty_content_falls_back_to_default_title() {
        assert_eq!(derive_title("   \n "), "Nouveau chat");
    }
}
