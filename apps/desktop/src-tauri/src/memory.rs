//! Extraction automatique de la mémoire utilisateur après un échange.
//!
//! Appel léger au modèle actif, en arrière-plan, jamais bloquant pour l'UI.
//! Rien n'est écrit sans un JSON valide ; les entrées sont dédupliquées par
//! la couche SQLite.

use std::sync::Arc;
use std::time::Duration;

use glm_llm::provider::Provider;
use glm_llm::{ChatEvent, Message};
use glm_memory::{Db, USER_MEMORY_MAX_CHARS};
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Runtime};
use tokio_util::sync::CancellationToken;

pub const EVENT_MEMORY_UPDATE: &str = "memory://update";

const MAX_EXTRACTION_CHARS: usize = 6_000;

const EXTRACTION_PROMPT: &str = "Tu extrais des souvenirs durables pour un assistant personnel, à partir d'un échange. \
Réponds UNIQUEMENT par un tableau JSON, sans texte autour ni balises de code. \
Chaque élément : {\"content\": \"...\", \"category\": \"preference|fact|project|correction\", \"importance\": 1-5}. \
Règles : uniquement ce qui reste vrai au-delà de la conversation (préférences de l'utilisateur, contexte de projet, corrections explicites) ; \
ignore le bavardage, les questions ponctuelles et les détails éphémères ; \
formule chaque souvenir à la troisième personne, en une phrase autonome de 300 caractères maximum ; \
si rien n'est durable, réponds exactement []. Maximum 5 souvenirs.";

#[derive(Debug, Deserialize)]
struct RawMemory {
    content: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    importance: Option<i64>,
}

/// Lance l'extraction sans bloquer : erreurs silencieuses, événement émis
/// seulement si au moins un souvenir a été ajouté ou fusionné.
pub fn spawn_extraction<R: Runtime>(
    app: AppHandle<R>,
    db: Arc<Db>,
    provider: Arc<dyn Provider>,
    model: String,
    user_text: String,
    assistant_text: String,
) {
    if !crate::commands_memory::auto_extract_enabled(&db) {
        return;
    }
    if user_text.trim().chars().count() < 12 || assistant_text.trim().is_empty() {
        return;
    }

    tauri::async_runtime::spawn(async move {
        let messages = vec![
            Message::system(EXTRACTION_PROMPT),
            Message::user(format!(
                "Utilisateur :\n{}\n\nAssistant :\n{}",
                truncate(&user_text, MAX_EXTRACTION_CHARS),
                truncate(&assistant_text, MAX_EXTRACTION_CHARS)
            )),
        ];
        let Ok(mut receiver) = provider
            .chat(&model, messages, Vec::new(), CancellationToken::new())
            .await
        else {
            return;
        };

        let mut text = String::new();
        let collect = async {
            while let Some(event) = receiver.recv().await {
                match event {
                    ChatEvent::Token { delta } => text.push_str(&delta),
                    ChatEvent::Done { .. } => break,
                    ChatEvent::Error { .. } => return,
                    _ => {}
                }
            }
        };
        let _ = tokio::time::timeout(Duration::from_secs(90), collect).await;

        let candidates = parse_candidates(&text);
        let mut changed = false;
        for (content, category, importance) in candidates {
            if db
                .user_memory_upsert(&content, &category, importance, "auto")
                .is_ok()
            {
                changed = true;
            }
        }
        if changed {
            let _ = app.emit(EVENT_MEMORY_UPDATE, ());
        }
    });
}

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    value.chars().take(max).collect()
}

/// Extrait les souvenirs d'une réponse de modèle, en tolérant les balises
/// Markdown ou un objet `{ "memories": [...] }`.
pub fn parse_candidates(text: &str) -> Vec<(String, String, i64)> {
    let cleaned = text
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    let start = cleaned.find('[');
    let end = cleaned.rfind(']');
    let Some(start) = start else {
        return Vec::new();
    };
    let Some(end) = end else {
        return Vec::new();
    };
    if end < start {
        return Vec::new();
    }
    let payload = &cleaned[start..=end];
    let Ok(raw) = serde_json::from_str::<Vec<RawMemory>>(payload) else {
        return Vec::new();
    };
    raw.into_iter()
        .filter_map(|entry| {
            let content = entry.content.trim();
            if content.is_empty() || content.chars().count() > USER_MEMORY_MAX_CHARS {
                return None;
            }
            let category = match entry.category.trim().to_lowercase().as_str() {
                "preference" => "preference",
                "project" => "project",
                "correction" => "correction",
                _ => "fact",
            };
            Some((
                content.to_string(),
                category.to_string(),
                entry.importance.unwrap_or(3).clamp(1, 5),
            ))
        })
        .take(5)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_plain_json_array() {
        let text = r#"[{"content":"Préfère le français.","category":"preference","importance":4}]"#;
        let items = parse_candidates(text);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].1, "preference");
        assert_eq!(items[0].2, 4);
    }

    #[test]
    fn tolerates_code_fences_and_unknown_categories() {
        let text = "```json\n[{\"content\":\"Projet Aurora.\",\"category\":\"weird\",\"importance\":9}]\n```";
        let items = parse_candidates(text);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].1, "fact");
        assert_eq!(items[0].2, 5);
    }

    #[test]
    fn drops_too_long_entries_and_invalid_json() {
        let long = "a".repeat(USER_MEMORY_MAX_CHARS + 1);
        let text = format!(r#"[{{"content":"{long}","category":"fact","importance":3}}]"#);
        assert!(parse_candidates(&text).is_empty());
        assert!(parse_candidates("aucun souvenir").is_empty());
        assert!(parse_candidates("[]").is_empty());
    }

    #[test]
    fn keeps_at_most_five_entries() {
        let entries: Vec<String> = (0..8)
            .map(|index| {
                format!(r#"{{"content":"Fait {index}","category":"fact","importance":3}}"#)
            })
            .collect();
        let items = parse_candidates(&format!("[{}]", entries.join(",")));
        assert_eq!(items.len(), 5);
    }
}
