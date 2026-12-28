//! Palette globale Ctrl+K : 12 sources groupées, sans nouvel index.
//!
//! Les requêtes SQLite réutilisent les tables/FTS existantes ; les compétences
//! proviennent du dossier `skills/` déjà lu par l'application.

use std::collections::HashMap;
use std::time::Instant;

use glm_memory::Db;
use serde::Serialize;
use tauri::State;

use crate::state::AppState;

pub const PALETTE_LIMIT: u32 = 8;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaletteItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub group: String,
    pub session_id: Option<String>,
    pub message_id: Option<String>,
    pub target: Option<String>,
    /// Chemin relatif et ligne pour les symboles de code (navigation Studio).
    pub file_path: Option<String>,
    pub line: Option<u32>,
}

impl PaletteItem {
    fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        group: &str,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: subtitle.into(),
            group: group.into(),
            session_id: None,
            message_id: None,
            target: None,
            file_path: None,
            line: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaletteGroup {
    pub kind: String,
    pub items: Vec<PaletteItem>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaletteResponse {
    pub query: String,
    pub groups: Vec<PaletteGroup>,
    pub total: usize,
    pub took_ms: u64,
}

fn normalize(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .map(|character| match character {
            'à' | 'á' | 'â' | 'ã' | 'ä' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            other => other,
        })
        .collect()
}

fn snippet(value: &str, max: usize) -> String {
    let cleaned = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.chars().count() <= max {
        cleaned
    } else {
        let mut result: String = cleaned.chars().take(max).collect();
        result.push('…');
        result
    }
}

fn matches(query: &str, haystack: &[&str]) -> bool {
    if query.is_empty() {
        return true;
    }
    haystack.iter().any(|part| normalize(part).contains(query))
}

fn settings_sections(locale: &str) -> Vec<(&'static str, &'static str)> {
    if locale == "en" {
        vec![
            ("general", "General"),
            ("appearance", "Appearance"),
            ("providers", "Models & Providers"),
            ("voice", "Voice"),
            ("memory", "Memory & data"),
            ("documents", "Documents & RAG"),
            ("images", "Images"),
            ("server", "Local server"),
            ("import", "Import conversations"),
            ("privacy", "Privacy"),
            ("integrations", "Integrations"),
            ("fleet", "Fleet"),
            ("connections", "Connections"),
            ("shortcuts", "Shortcuts"),
            ("updates", "Updates"),
            ("about", "About"),
            ("data", "Data"),
        ]
    } else {
        vec![
            ("general", "Général"),
            ("appearance", "Apparence"),
            ("providers", "Modèles & Providers"),
            ("voice", "Voix"),
            ("memory", "Mémoire & données"),
            ("documents", "Documents & RAG"),
            ("images", "Images"),
            ("server", "Serveur local"),
            ("import", "Importer des conversations"),
            ("privacy", "Confidentialité"),
            ("integrations", "Intégrations"),
            ("fleet", "Flotte"),
            ("connections", "Connexions"),
            ("shortcuts", "Raccourcis"),
            ("updates", "Mises à jour"),
            ("about", "À propos"),
            ("data", "Données"),
        ]
    }
}

/// Construit la réponse de la palette (fonction pure testable sans Tauri).
pub fn build_palette(db: &Db, query: &str, locale: &str) -> Result<PaletteResponse, String> {
    let started = Instant::now();
    let cleaned_query = query.trim().chars().take(200).collect::<String>();
    let needle = normalize(&cleaned_query);
    let limit = PALETTE_LIMIT as usize;

    // 1. Sessions
    let sessions = db.list_sessions().map_err(|error| error.to_string())?;
    let session_items: Vec<PaletteItem> = sessions
        .iter()
        .filter(|session| {
            matches(
                &needle,
                &[&session.title, session.model.as_deref().unwrap_or("")],
            )
        })
        .take(limit)
        .map(|session| {
            let mut item = PaletteItem::new(
                format!("session:{}", session.id),
                &session.title,
                session.model.clone().unwrap_or_else(|| "Session".into()),
                "sessions",
            );
            item.session_id = Some(session.id.clone());
            item.target = Some("chat".into());
            item
        })
        .collect();
    let session_titles: HashMap<String, String> = sessions
        .iter()
        .map(|session| (session.id.clone(), session.title.clone()))
        .collect();

    // 2. Messages (recherche hybride BM25 + vecteurs locaux)
    let messages = if needle.is_empty() {
        db.palette_recent_messages(PALETTE_LIMIT)
            .map_err(|error| error.to_string())?
    } else {
        db.search_messages_hybrid(&cleaned_query, PALETTE_LIMIT)
            .map_err(|error| error.to_string())?
    };
    let message_items: Vec<PaletteItem> = messages
        .iter()
        .take(limit)
        .map(|message| {
            let session_title = session_titles
                .get(&message.session_id)
                .cloned()
                .unwrap_or_else(|| message.session_id.clone());
            let mut item = PaletteItem::new(
                format!("message:{}", message.id),
                snippet(&message.content, 90),
                format!("{} · {}", message.role, session_title),
                "messages",
            );
            item.session_id = Some(message.session_id.clone());
            item.message_id = Some(message.id.clone());
            item.target = Some("chat".into());
            item
        })
        .collect();

    // 3. Documents (FTS sur les extraits)
    let documents = db
        .palette_documents(&cleaned_query, PALETTE_LIMIT)
        .map_err(|error| error.to_string())?;
    let document_items: Vec<PaletteItem> = documents
        .into_iter()
        .take(limit)
        .map(|document| {
            let title = document.title.unwrap_or_else(|| document.name.clone());
            let mut item = PaletteItem::new(
                format!("document:{}", document.id),
                title,
                snippet(&document.name, 80),
                "documents",
            );
            item.target = Some("documents".into());
            item
        })
        .collect();

    // 4. Bots
    let bots = db.list_bots().map_err(|error| error.to_string())?;
    let bot_items: Vec<PaletteItem> = bots
        .iter()
        .filter(|bot| {
            matches(
                &needle,
                &[&bot.name, &bot.persona, bot.model.as_deref().unwrap_or("")],
            )
        })
        .take(limit)
        .map(|bot| {
            let mut item = PaletteItem::new(
                format!("bot:{}", bot.id),
                &bot.name,
                snippet(&bot.persona, 90),
                "bots",
            );
            item.target = Some("bots".into());
            item
        })
        .collect();

    // 5. Compétences (dossier skills/)
    let skills = crate::skills::list_skills().unwrap_or_default();
    let skill_items: Vec<PaletteItem> = skills
        .iter()
        .filter(|skill| {
            matches(
                &needle,
                &[
                    &skill.name,
                    &skill.description,
                    &skill.category,
                    &skill.keywords.join(" "),
                ],
            )
        })
        .take(limit)
        .map(|skill| {
            let mut item = PaletteItem::new(
                format!("skill:{}", skill.id),
                &skill.name,
                snippet(&skill.description, 90),
                "skills",
            );
            item.target = Some("skills".into());
            item
        })
        .collect();

    // 6. Connecteurs
    let connection_states: HashMap<String, String> = db
        .list_connections()
        .unwrap_or_default()
        .into_iter()
        .map(|connection| (connection.id, connection.state))
        .collect();
    let connection_items: Vec<PaletteItem> = glm_connect::ConnectorId::ALL
        .iter()
        .filter(|id| matches(&needle, &[id.label(), id.category().as_str()]))
        .take(12)
        .map(|id| {
            let key = id.as_str();
            let state = connection_states
                .get(key)
                .cloned()
                .unwrap_or_else(|| "needs-auth".into());
            let mut item = PaletteItem::new(
                format!("connection:{key}"),
                id.label(),
                format!("{} · {}", id.category().as_str(), state),
                "connections",
            );
            item.target = Some("connections".into());
            item
        })
        .collect();

    // 7. Automatisations
    let automations = db.list_automations().map_err(|error| error.to_string())?;
    let automation_items: Vec<PaletteItem> = automations
        .iter()
        .filter(|automation| {
            matches(
                &needle,
                &[
                    &automation.name,
                    &automation.description,
                    &automation.prompt,
                ],
            )
        })
        .take(limit)
        .map(|automation| {
            let mut item = PaletteItem::new(
                format!("automation:{}", automation.id),
                &automation.name,
                if automation.description.trim().is_empty() {
                    automation.trigger_kind.clone()
                } else {
                    snippet(&automation.description, 90)
                },
                "automations",
            );
            item.target = Some("automations".into());
            item
        })
        .collect();

    // 8. Prompts
    let prompts = db.list_prompts().map_err(|error| error.to_string())?;
    let prompt_items: Vec<PaletteItem> = prompts
        .iter()
        .filter(|prompt| {
            matches(
                &needle,
                &[
                    &prompt.title,
                    &prompt.content,
                    &prompt.category,
                    &prompt.tags.join(" "),
                ],
            )
        })
        .take(limit)
        .map(|prompt| {
            let mut item = PaletteItem::new(
                format!("prompt:{}", prompt.id),
                &prompt.title,
                if prompt.category.trim().is_empty() {
                    snippet(&prompt.content, 90)
                } else {
                    prompt.category.clone()
                },
                "prompts",
            );
            item.target = Some("chat".into());
            item
        })
        .collect();

    // 9. Symboles de code indexés (recherche par nom/qualifié)
    let symbol_items: Vec<PaletteItem> = if needle.is_empty() {
        Vec::new()
    } else {
        db.code_search_symbols(None, &cleaned_query, None, PALETTE_LIMIT)
            .unwrap_or_default()
            .into_iter()
            .filter(|symbol| {
                matches(
                    &needle,
                    &[
                        &symbol.name,
                        &symbol.qualified_name,
                        &symbol.kind,
                        &symbol.file_path,
                    ],
                )
            })
            .take(limit)
            .map(|symbol| {
                let mut item = PaletteItem::new(
                    format!(
                        "symbol:{}:{}:{}",
                        symbol.file_path, symbol.line, symbol.qualified_name
                    ),
                    &symbol.qualified_name,
                    format!(
                        "{}:{} · {} · {}",
                        symbol.file_path, symbol.line, symbol.kind, symbol.language
                    ),
                    "symbols",
                );
                item.target = Some("studio".into());
                item.file_path = Some(symbol.file_path.clone());
                item.line = Some(symbol.line);
                item
            })
            .collect()
    };

    // 10. Actions Git (raccourcis vers le Studio)
    let git_actions = [
        (
            "git:status",
            "Git : état du dépôt",
            "git status · modifications en cours",
        ),
        (
            "git:diff",
            "Git : diff",
            "git diff · comparer les changements",
        ),
        ("git:log", "Git : historique", "git log · derniers commits"),
        (
            "git:branch",
            "Git : branches",
            "git branch · créer ou changer de branche",
        ),
    ];
    let git_items: Vec<PaletteItem> = git_actions
        .iter()
        .filter(|(id, label, subtitle)| matches(&needle, &[id, label, subtitle, "git"]))
        .take(limit)
        .map(|(id, label, subtitle)| {
            let mut item = PaletteItem::new(*id, *label, *subtitle, "git");
            item.target = Some("studio".into());
            item
        })
        .collect();

    // 11. Sections de réglages
    let setting_items: Vec<PaletteItem> = settings_sections(locale)
        .into_iter()
        .filter(|(id, label)| matches(&needle, &[id, label]))
        .take(limit)
        .map(|(id, label)| {
            let mut item =
                PaletteItem::new(format!("settings:{id}"), label, "settings", "settings");
            item.target = Some(format!("settings:{id}"));
            item
        })
        .collect();

    // 0. Actions rapides (toujours disponibles, même en mode Essentiel)
    let english = locale == "en";
    let quick_actions = [
        (
            "action:new-chat",
            if english {
                "New chat"
            } else {
                "Nouvelle conversation"
            },
            if english {
                "Open an empty conversation"
            } else {
                "Ouvrir une conversation vierge"
            },
            "chat",
            "new chat conversation",
        ),
        (
            "action:run-automation",
            if english {
                "Run an automation"
            } else {
                "Lancer une automatisation"
            },
            if english {
                "Open the Automations view"
            } else {
                "Ouvrir la vue Automatisations"
            },
            "automations",
            "automation run",
        ),
        (
            "action:settings-server",
            if english {
                "Settings: Local server"
            } else {
                "Réglages : Serveur local"
            },
            if english {
                "Open local API server settings"
            } else {
                "Ouvrir les réglages du serveur local"
            },
            "settings:server",
            "settings server api",
        ),
        (
            "action:audit",
            if english {
                "Audit log"
            } else {
                "Journal d'audit"
            },
            if english {
                "Open the audit log"
            } else {
                "Ouvrir le journal d'audit"
            },
            "settings:audit",
            "audit log journal",
        ),
        (
            "action:plan-preview",
            if english {
                "Mission plan preview"
            } else {
                "Aperçu de plan de mission"
            },
            if english {
                "Preview a mission plan without running agents"
            } else {
                "Prévisualiser un plan de mission sans lancer d'agents"
            },
            "missions",
            "mission plan preview",
        ),
        (
            "action:settings-plugins",
            if english {
                "Settings: Plugins"
            } else {
                "Réglages : Plugins"
            },
            if english {
                "Open plugin management"
            } else {
                "Ouvrir la gestion des plugins"
            },
            "settings:plugins",
            "settings plugins",
        ),
        (
            "action:settings-data",
            if english {
                "Settings: Data"
            } else {
                "Réglages : Données"
            },
            if english {
                "Open backup, vault and database tools"
            } else {
                "Ouvrir sauvegardes, coffre et base de données"
            },
            "settings:data",
            "settings data backup vault",
        ),
        (
            "action:toggle-theme",
            if english {
                "Toggle theme"
            } else {
                "Basculer le thème"
            },
            if english {
                "Cycle dark, light and OLED themes"
            } else {
                "Parcourir les thèmes sombre, clair et OLED"
            },
            "theme",
            "theme dark light oled",
        ),
        (
            "action:toggle-interface-mode",
            if english {
                "Toggle Essential / Advanced mode"
            } else {
                "Basculer le mode Essentiel / Avancé"
            },
            if english {
                "Switch between streamlined and full interface"
            } else {
                "Passer de l'interface allégée à l'interface complète"
            },
            "interface-mode",
            "mode essential advanced essentiel avance interface",
        ),
        (
            "action:settings-voice",
            if english {
                "Settings: Voice"
            } else {
                "Réglages : Voix"
            },
            if english {
                "Open voice, dictation and Piper synthesis settings"
            } else {
                "Ouvrir les réglages voix, dictée et synthèse Piper"
            },
            "settings:voice",
            "settings voice voix piper whisper",
        ),
        (
            "action:toggle-locale",
            if english {
                "Toggle language (FR / EN)"
            } else {
                "Basculer la langue (FR / EN)"
            },
            if english {
                "Switch interface and assistant language"
            } else {
                "Passer l'interface et l'assistant en français ou anglais"
            },
            "locale",
            "language langue francais english",
        ),
        (
            "action:compare-models",
            if english {
                "Compare two models"
            } else {
                "Comparer deux modèles"
            },
            if english {
                "Send the same prompt to two models side by side"
            } else {
                "Envoyer le même prompt à deux modèles côte à côte"
            },
            "compare-models",
            "compare models comparateur deux modeles a/b",
        ),
        (
            "action:lock-app",
            if english {
                "Lock the application"
            } else {
                "Verrouiller l'application"
            },
            if english {
                "Require the app passphrase again"
            } else {
                "Redemander la phrase secrète de l'application"
            },
            "lock-app",
            "lock verrouiller securite phrase",
        ),
        (
            "action:clear-documents-history",
            if english {
                "Clear Documents search history"
            } else {
                "Effacer l'historique des recherches Documents"
            },
            if english {
                "Remove recent document searches stored locally"
            } else {
                "Supprimer les recherches récentes de documents stockées localement"
            },
            "clear-documents-history",
            "documents history historique recherches effacer",
        ),
    ];
    let mut action_items: Vec<PaletteItem> = quick_actions
        .iter()
        .filter(|(id, title, subtitle, _, _)| matches(&needle, &[id, title, subtitle]))
        .map(|(id, title, subtitle, target, _)| {
            let mut item = PaletteItem::new(*id, *title, *subtitle, "actions");
            item.target = Some((*target).into());
            item
        })
        .collect();
    let queued_requests = db
        .list_mission_requests(Some("queued"), 200)
        .map(|requests| requests.len())
        .unwrap_or(0);
    let failed_requests = db
        .list_mission_requests(Some("failed"), 200)
        .map(|requests| requests.len())
        .unwrap_or(0);
    let requests_title = if english {
        format!("Headless queue: {queued_requests} queued, {failed_requests} failed")
    } else {
        format!("File headless : {queued_requests} en file, {failed_requests} en échec")
    };
    let requests_subtitle = if english {
        "Open the API requests panel in Missions"
    } else {
        "Ouvrir le panneau Demandes API dans Missions"
    };
    if matches(
        &needle,
        &[
            "action:mission-requests",
            &requests_title,
            requests_subtitle,
            "queue headless file demandes requests",
        ],
    ) {
        let mut item = PaletteItem::new(
            "action:mission-requests",
            requests_title,
            requests_subtitle,
            "actions",
        );
        item.target = Some("missions-requests".into());
        action_items.push(item);
    }

    let groups = vec![
        PaletteGroup {
            kind: "actions".into(),
            items: action_items,
        },
        PaletteGroup {
            kind: "sessions".into(),
            items: session_items,
        },
        PaletteGroup {
            kind: "messages".into(),
            items: message_items,
        },
        PaletteGroup {
            kind: "documents".into(),
            items: document_items,
        },
        PaletteGroup {
            kind: "bots".into(),
            items: bot_items,
        },
        PaletteGroup {
            kind: "skills".into(),
            items: skill_items,
        },
        PaletteGroup {
            kind: "connections".into(),
            items: connection_items,
        },
        PaletteGroup {
            kind: "automations".into(),
            items: automation_items,
        },
        PaletteGroup {
            kind: "prompts".into(),
            items: prompt_items,
        },
        PaletteGroup {
            kind: "symbols".into(),
            items: symbol_items,
        },
        PaletteGroup {
            kind: "git".into(),
            items: git_items,
        },
        PaletteGroup {
            kind: "settings".into(),
            items: setting_items,
        },
    ];
    let total = groups.iter().map(|group| group.items.len()).sum();
    Ok(PaletteResponse {
        query: cleaned_query,
        groups,
        total,
        took_ms: started.elapsed().as_millis() as u64,
    })
}

#[tauri::command(async)]
pub fn palette_search(
    state: State<'_, AppState>,
    query: String,
    locale: Option<String>,
) -> Result<PaletteResponse, String> {
    build_palette(&state.db, &query, locale.as_deref().unwrap_or("fr"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_memory::NewMessage;

    fn seed(db: &Db) {
        let session = db
            .create_session("Recette tarte aux pommes", None, "glm")
            .expect("session");
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "Comment réussir une tarte aux pommes croustillante ?",
            reasoning: None,
            model: None,
        })
        .expect("message");
        let mut input = glm_memory::PromptInput {
            id: None,
            title: "Résumé de réunion".into(),
            content: "Résume les décisions".into(),
            tags: vec![],
            category: "travail".into(),
            favorite: false,
        };
        db.save_prompt(&input).expect("prompt");
        input.title = "Autre".into();
        db.save_prompt(&input).expect("prompt");
        db.save_automation(&glm_memory::AutomationInput {
            id: None,
            name: "Veille quotidienne".into(),
            description: "Résumé du matin".into(),
            prompt: "Résume les actualités".into(),
            profile_id: None,
            trigger_kind: "cron".into(),
            trigger_config: serde_json::json!({"expr": "0 8 * * *"}),
            enabled: true,
            next_run_at: None,
            action_kind: "prompt".into(),
            action_config: serde_json::json!({}),
        })
        .expect("automation");
    }

    #[test]
    fn returns_twelve_grouped_sources_and_recent_first() {
        let db = Db::open_in_memory().expect("db");
        seed(&db);
        let response = build_palette(&db, "", "fr").expect("palette");
        assert_eq!(response.groups.len(), 12);
        assert_eq!(response.groups[0].kind, "actions");
        assert!(response.groups[0]
            .items
            .iter()
            .any(|item| item.id == "action:new-chat"));
        for action in [
            "action:plan-preview",
            "action:settings-plugins",
            "action:settings-data",
            "action:toggle-theme",
            "action:toggle-interface-mode",
            "action:toggle-locale",
            "action:settings-voice",
            "action:settings-server",
            "action:clear-documents-history",
            "action:mission-requests",
        ] {
            assert!(
                response.groups[0]
                    .items
                    .iter()
                    .any(|item| item.id == action),
                "action manquante : {action}"
            );
        }
        assert_eq!(response.groups[1].kind, "sessions");
        assert_eq!(
            response.groups[1].items[0].title,
            "Recette tarte aux pommes"
        );
        assert!(response.groups.iter().all(|group| !group.kind.is_empty()));
        assert!(response.total >= 9);
        assert!(
            response.took_ms < 100,
            "palette trop lente : {} ms",
            response.took_ms
        );
    }

    #[test]
    fn finds_messages_prompts_automations_and_settings() {
        let db = Db::open_in_memory().expect("db");
        seed(&db);
        let response = build_palette(&db, "tarte", "fr").expect("palette");
        let messages = response
            .groups
            .iter()
            .find(|g| g.kind == "messages")
            .expect("messages");
        assert!(!messages.items.is_empty());
        assert!(messages.items[0].session_id.is_some());
        let response = build_palette(&db, "réunion", "fr").expect("palette");
        let prompts = response
            .groups
            .iter()
            .find(|g| g.kind == "prompts")
            .expect("prompts");
        assert_eq!(prompts.items[0].title, "Résumé de réunion");
        let response = build_palette(&db, "veille", "fr").expect("palette");
        let automations = response
            .groups
            .iter()
            .find(|g| g.kind == "automations")
            .expect("automations");
        assert_eq!(automations.items[0].title, "Veille quotidienne");
        let response = build_palette(&db, "données", "fr").expect("palette");
        let settings = response
            .groups
            .iter()
            .find(|g| g.kind == "settings")
            .expect("settings");
        assert!(settings.items.iter().any(|item| item.title == "Données"));
        assert_eq!(settings.items.len(), 2); // Mémoire & données + Données
        let response_en = build_palette(&db, "data", "en").expect("palette");
        let settings_en = response_en
            .groups
            .iter()
            .find(|g| g.kind == "settings")
            .expect("settings");
        assert!(settings_en.items.iter().any(|item| item.title == "Data"));
    }
}
