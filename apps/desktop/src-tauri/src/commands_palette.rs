//! Palette globale Ctrl+K : 10 sources groupées, sans nouvel index.
//!
//! Les requêtes SQLite réutilisent les tables/FTS existantes ; les compétences
//! proviennent du dossier `skills/` déjà lu par l'application.

use std::collections::HashMap;
use std::time::Instant;

use glm_memory::Db;
use serde::Serialize;
use std::path::Path;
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
            ("artcraft", "ArtCraft"),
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
            ("artcraft", "ArtCraft"),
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

    // 9. ArtCraft (registre des outils et artefacts récents, tables v23)
    let external_tools = db.list_external_tools().unwrap_or_default();
    let app_names: HashMap<String, String> = external_tools
        .iter()
        .map(|tool| (tool.id.clone(), tool.name.clone()))
        .collect();
    let mut artcraft_items: Vec<PaletteItem> = external_tools
        .iter()
        .filter(|tool| {
            matches(
                &needle,
                &[
                    &tool.name,
                    &tool.id,
                    tool.version.as_deref().unwrap_or(""),
                    &tool.interface,
                    &tool.status,
                ],
            )
        })
        .map(|tool| {
            let subtitle = if tool.status == "installed" {
                format!(
                    "v{} · ArtCraft · MCP",
                    tool.version.as_deref().unwrap_or("?")
                )
            } else {
                format!("ArtCraft · {}", tool.status)
            };
            let mut item = PaletteItem::new(
                format!("artcraft:{}", tool.id),
                &tool.name,
                subtitle,
                "artcraft",
            );
            item.target = Some(format!("artcraft:{}", tool.id));
            item
        })
        .collect();
    for artifact in db
        .list_artcraft_artifacts(PALETTE_LIMIT)
        .unwrap_or_default()
    {
        let app_name = app_names
            .get(&artifact.app_id)
            .cloned()
            .unwrap_or_else(|| artifact.app_id.clone());
        let filename = Path::new(&artifact.path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&artifact.path)
            .to_string();
        if matches(
            &needle,
            &[&filename, &app_name, &artifact.action, &artifact.path],
        ) {
            let mut item = PaletteItem::new(
                format!("artcraft-artifact:{}", artifact.id),
                filename,
                format!("{app_name} · {}", artifact.action),
                "artcraft",
            );
            item.target = Some(format!("artcraft-artifact:{}", artifact.id));
            artcraft_items.push(item);
        }
    }
    artcraft_items.truncate(24);

    // 10. Sections de réglages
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

    let groups = vec![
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
            kind: "artcraft".into(),
            items: artcraft_items,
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
        })
        .expect("automation");
        db.upsert_external_tool(&glm_memory::ExternalTool {
            id: "photocraft".into(),
            name: "PhotoCraft".into(),
            kind: "craft".into(),
            app_path: Some("/usr/bin/photocraft".into()),
            cli_path: Some("/usr/bin/photocraft-cli".into()),
            desktop_path: None,
            version: Some("0.24.6".into()),
            interface: "mcp".into(),
            status: "installed".into(),
            roots_required: true,
            last_error: None,
            tools_json: None,
            last_checked: 1,
            updated_at: 1,
        })
        .expect("artcraft tool");
        db.record_artcraft_artifact("photocraft", "doc_save", "/tmp/photo.png", None)
            .expect("artcraft artifact");
    }

    #[test]
    fn returns_ten_grouped_sources_and_recent_first() {
        let db = Db::open_in_memory().expect("db");
        seed(&db);
        let response = build_palette(&db, "", "fr").expect("palette");
        assert_eq!(response.groups.len(), 10);
        assert_eq!(response.groups[0].kind, "sessions");
        assert_eq!(
            response.groups[0].items[0].title,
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

        // 10ᵉ source : app ArtCraft et artefact récent.
        let response_all = build_palette(&db, "", "fr").expect("palette");
        let artcraft = response_all
            .groups
            .iter()
            .find(|g| g.kind == "artcraft")
            .expect("artcraft");
        assert!(artcraft.items.iter().any(|item| item.title == "PhotoCraft"));
        assert!(artcraft.items.iter().any(|item| item.title == "photo.png"));
        let photo = build_palette(&db, "photocraft", "fr").expect("palette artcraft");
        let found = photo
            .groups
            .iter()
            .find(|g| g.kind == "artcraft")
            .expect("artcraft");
        assert!(found
            .items
            .iter()
            .any(|item| item.target.as_deref() == Some("artcraft:photocraft")));
        let artifact = build_palette(&db, "photo.png", "fr").expect("palette artefact");
        let found = artifact
            .groups
            .iter()
            .find(|g| g.kind == "artcraft")
            .expect("artcraft");
        assert!(found.items.iter().any(|item| item
            .target
            .as_deref()
            .is_some_and(|t| t.starts_with("artcraft-artifact:"))));
    }
}
