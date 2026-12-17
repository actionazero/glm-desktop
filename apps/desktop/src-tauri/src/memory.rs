//! Extraction automatique de la mémoire utilisateur après un échange.
//!
//! Appel léger au modèle actif, en arrière-plan, jamais bloquant pour l'UI.
//! Rien n'est écrit sans un JSON valide ; les entrées sont dédupliquées par
//! la couche SQLite.

use std::sync::Arc;
use std::time::Duration;

use glm_llm::provider::Provider;
use glm_llm::{ChatEvent, Message};
use glm_memory::{
    cosine_similarity, local_embedding, reciprocal_rank_fusion, Db, UserMemory,
    LOCAL_EMBEDDING_MODEL, USER_MEMORY_MAX_CHARS,
};
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Runtime};
use tokio_util::sync::CancellationToken;

use crate::documents::{self, EmbeddingConfig};

pub const EVENT_MEMORY_UPDATE: &str = "memory://update";
pub const SETTING_SEMANTIC_RECALL: &str = "memory.semanticRecall";
pub const SETTING_SEMANTIC_THRESHOLD: &str = "memory.semanticThreshold";
pub const DEFAULT_SEMANTIC_THRESHOLD: f32 = 0.35;
pub const SEMANTIC_RECALL_LIMIT: usize = 5;
const SEMANTIC_PROMPT_BUDGET_CHARS: usize = 4_000;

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
            if let Ok(item) = db.user_memory_upsert(&content, &category, importance, "auto") {
                spawn_embedding(db.clone(), item.id, item.content);
                changed = true;
            }
        }
        if changed {
            let _ = app.emit(EVENT_MEMORY_UPDATE, ());
        }
    });
}

/// Vrai si le rappel sémantique est activé (ON par défaut).
pub fn semantic_recall_enabled(db: &Db) -> bool {
    db.get_setting(SETTING_SEMANTIC_RECALL)
        .ok()
        .flatten()
        .map(|value| value != "false")
        .unwrap_or(true)
}

/// Seuil de cosinus minimal pour le rappel vectoriel (défaut 0,35).
pub fn semantic_threshold(db: &Db) -> f32 {
    db.get_setting(SETTING_SEMANTIC_THRESHOLD)
        .ok()
        .flatten()
        .and_then(|value| value.trim().replace(',', ".").parse::<f32>().ok())
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, 1.0))
        .unwrap_or(DEFAULT_SEMANTIC_THRESHOLD)
}

/// Calcule et stocke l'embedding d'un souvenir utilisateur avec le backend
/// configuré (Ollama → OpenAI-compatible → repli local).
pub async fn embed_user_memory_with(
    db: &Db,
    config: &EmbeddingConfig,
    memory_id: &str,
    content: &str,
) -> Result<String, String> {
    let hash = documents::content_hash(content);
    let outcome = documents::embed_hashed(db, config, &[(hash, content.to_string())]).await;
    let Some(vector) = outcome.vectors.first() else {
        return Err("Aucun vecteur d'embedding produit.".into());
    };
    db.user_memory_set_embedding(memory_id, &outcome.model, vector)
        .map_err(|error| error.to_string())?;
    Ok(outcome.model)
}

/// Indexe un souvenir en arrière-plan, sans jamais bloquer l'appelant.
pub fn spawn_embedding(db: Arc<Db>, memory_id: String, content: String) {
    tauri::async_runtime::spawn(async move {
        let config = EmbeddingConfig::load(&db);
        let _ = embed_user_memory_with(&db, &config, &memory_id, &content).await;
    });
}

/// Rattrape les souvenirs sans embedding (démarrage ou changement de modèle).
/// Le repli local garantit qu'aucune mémoire ne reste durablement non indexée.
pub fn spawn_backfill(db: Arc<Db>) {
    tauri::async_runtime::spawn(async move {
        let config = EmbeddingConfig::load(&db);
        let requested = documents::cache_model(&config).to_string();
        let items = db
            .user_memory_ids_needing_embedding(&requested)
            .unwrap_or_default();
        for (memory_id, content) in items {
            if embed_user_memory_with(&db, &config, &memory_id, &content)
                .await
                .is_err()
            {
                break;
            }
        }
    });
}

/// Classe les souvenirs par cosinus décroissant au-dessus du seuil.
fn vector_ranking(
    db: &Db,
    query_vector: &[f32],
    model: &str,
    threshold: f32,
    limit: usize,
) -> Vec<String> {
    let mut scored: Vec<(String, f32)> = db
        .user_memory_vectors(Some(model))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|row| {
            let score = cosine_similarity(query_vector, &row.embedding);
            (score >= threshold).then_some((row.memory.id, score))
        })
        .collect();
    scored.sort_by(|left, right| {
        right
            .1
            .partial_cmp(&left.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.0.cmp(&right.0))
    });
    scored.truncate(limit);
    scored.into_iter().map(|(id, _)| id).collect()
}

/// Fusion RRF des identifiants FTS5 et vectoriels, dans cet ordre de listes.
fn fused_ids(
    db: &Db,
    query: &str,
    query_vector: &[f32],
    model: &str,
    threshold: f32,
    limit: usize,
) -> Vec<String> {
    let candidates = (limit.saturating_mul(2)).max(8);
    let fts = db
        .user_memory_search_fts(query, candidates as u32)
        .unwrap_or_default();
    let mut vectors = vector_ranking(db, query_vector, model, threshold, candidates);
    if vectors.is_empty() && model != LOCAL_EMBEDDING_MODEL {
        let local = local_embedding(query);
        vectors = vector_ranking(db, &local, LOCAL_EMBEDDING_MODEL, threshold, candidates);
    }
    if fts.is_empty() && vectors.is_empty() {
        return Vec::new();
    }
    reciprocal_rank_fusion(&[fts, vectors], limit)
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

/// Repli hors correspondance : souvenirs épinglés/importants sous budget.
fn fallback_memories(db: &Db, limit: usize) -> Vec<UserMemory> {
    db.user_memories_for_prompt(SEMANTIC_PROMPT_BUDGET_CHARS)
        .unwrap_or_default()
        .into_iter()
        .take(limit)
        .collect()
}

/// Rappel sémantique et lexical fusionné (RRF), avec embeddings fournis par le
/// backend configuré. Retourne un repli prioritaire si aucune correspondance.
pub async fn recall_user_memories_with(
    db: &Db,
    query: &str,
    limit: usize,
    threshold: f32,
    config: &EmbeddingConfig,
) -> Vec<UserMemory> {
    let limit = limit.max(1);
    let query = query.trim();
    if query.is_empty() {
        return fallback_memories(db, limit);
    }
    let hash = documents::content_hash(query);
    let outcome = documents::embed_hashed(db, config, &[(hash, query.to_string())]).await;
    let (query_vector, model) = match outcome.vectors.into_iter().next() {
        Some(vector) => (vector, outcome.model),
        None => (local_embedding(query), LOCAL_EMBEDDING_MODEL.to_string()),
    };
    let ids = fused_ids(db, query, &query_vector, &model, threshold, limit);
    if ids.is_empty() {
        return fallback_memories(db, limit);
    }
    db.user_memory_by_ids(&ids).unwrap_or_default()
}

/// Variante de production : charge le backend et le seuil depuis les réglages.
pub async fn recall_user_memories(db: &Db, query: &str, limit: usize) -> Vec<UserMemory> {
    let config = EmbeddingConfig::load(db);
    let threshold = semantic_threshold(db);
    recall_user_memories_with(db, query, limit, threshold, &config).await
}

/// Variante synchrone (tests/prompt hors réseau) : n'utilise que les vecteurs
/// locaux déjà stockés et l'index FTS5.
#[cfg(test)]
pub fn recall_user_memories_sync(db: &Db, query: &str, limit: usize) -> Vec<UserMemory> {
    let limit = limit.max(1);
    let query = query.trim();
    if query.is_empty() {
        return fallback_memories(db, limit);
    }
    let query_vector = local_embedding(query);
    let threshold = semantic_threshold(db);
    let ids = fused_ids(
        db,
        query,
        &query_vector,
        LOCAL_EMBEDDING_MODEL,
        threshold,
        limit,
    );
    if ids.is_empty() {
        return fallback_memories(db, limit);
    }
    db.user_memory_by_ids(&ids).unwrap_or_default()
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
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    fn fake_embedding_server() -> (String, Arc<AtomicBool>, std::thread::JoinHandle<()>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.set_nonblocking(true).expect("nonblocking");
        let address = listener.local_addr().expect("addr");
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = stop.clone();
        let handle = std::thread::spawn(move || {
            while !stop_flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let mut request = Vec::new();
                        let mut buffer = [0u8; 4096];
                        let mut expected = None;
                        loop {
                            match stream.read(&mut buffer) {
                                Ok(0) => break,
                                Ok(read) => {
                                    request.extend_from_slice(&buffer[..read]);
                                    if let Some(header_end) =
                                        request.windows(4).position(|window| window == b"\r\n\r\n")
                                    {
                                        if expected.is_none() {
                                            let headers =
                                                String::from_utf8_lossy(&request[..header_end]);
                                            expected = headers.lines().find_map(|line| {
                                                let lower = line.to_ascii_lowercase();
                                                lower.strip_prefix("content-length:").and_then(
                                                    |value| value.trim().parse::<usize>().ok(),
                                                )
                                            });
                                        }
                                        if let Some(length) = expected {
                                            if request.len() >= header_end + 4 + length {
                                                break;
                                            }
                                        }
                                    }
                                }
                                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                                    std::thread::sleep(Duration::from_millis(5));
                                }
                                Err(_) => break,
                            }
                        }
                        let body_text = request
                            .windows(4)
                            .position(|window| window == b"\r\n\r\n")
                            .map(|index| {
                                String::from_utf8_lossy(&request[index + 4..]).into_owned()
                            })
                            .unwrap_or_default();
                        let parsed: serde_json::Value =
                            serde_json::from_str(&body_text).unwrap_or(serde_json::Value::Null);
                        let inputs: Vec<String> = parsed
                            .get("input")
                            .and_then(|value| value.as_array())
                            .map(|items| {
                                items
                                    .iter()
                                    .filter_map(|item| item.as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default();
                        let embeddings: Vec<Vec<f32>> = inputs
                            .iter()
                            .map(|input| {
                                let lower = input.to_lowercase();
                                let animal =
                                    ["capybara", "rongeur", "mammif", "amphibie", "aquatique"]
                                        .iter()
                                        .any(|word| lower.contains(word));
                                let coffee = ["cafe", "café", "expresso", "boisson"]
                                    .iter()
                                    .any(|word| lower.contains(word));
                                if animal {
                                    vec![1.0, 0.0, 0.0]
                                } else if coffee {
                                    vec![0.0, 1.0, 0.0]
                                } else {
                                    vec![0.0, 0.0, 1.0]
                                }
                            })
                            .collect();
                        let payload = serde_json::json!({ "embeddings": embeddings }).to_string();
                        let response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            payload.len(),
                            payload
                        );
                        let _ = stream.write_all(response.as_bytes());
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        (format!("http://{address}"), stop, handle)
    }

    fn fake_config(base_url: String) -> EmbeddingConfig {
        EmbeddingConfig {
            provider: "ollama".into(),
            model: "fake-embed".into(),
            base_url,
            api_key: None,
        }
    }

    #[tokio::test]
    async fn semantic_recall_finds_paraphrase_without_common_word() {
        let (base_url, stop, handle) = fake_embedding_server();
        let config = fake_config(base_url);
        let db = Db::open_in_memory().expect("db");
        let capybara = db
            .user_memory_upsert(
                "Le capybara est le plus grand rongeur semi-aquatique.",
                "fact",
                4,
                "manual",
            )
            .expect("capybara");
        let coffee = db
            .user_memory_upsert(
                "L'utilisateur boit un expresso chaque matin.",
                "preference",
                3,
                "manual",
            )
            .expect("café");
        for item in [&capybara, &coffee] {
            embed_user_memory_with(&db, &config, &item.id, &item.content)
                .await
                .expect("embedding");
        }
        assert_eq!(db.user_memory_index_stats().expect("stats"), (2, 2));

        // Aucun mot commun avec le souvenir capybara ; le backend factice
        // place les deux textes dans la même direction sémantique.
        let query = "mammifère amphibie des tropiques";
        assert!(db.user_memory_search_fts(query, 5).expect("fts").is_empty());
        let recalled = recall_user_memories_with(&db, query, 5, 0.35, &config).await;
        assert_eq!(recalled.len(), 1);
        assert_eq!(recalled[0].id, capybara.id);
        assert!(!recalled[0].content.contains("mammifère"));

        // Seuil respecté : la similarité cosinus 1.0 passe à 0.99 mais pas à
        // 1.01 ; le café (cosinus 0) n'est jamais retenu.
        let ranked = vector_ranking(&db, &[1.0, 0.0, 0.0], "fake-embed", 0.99, 5);
        assert_eq!(ranked, vec![capybara.id.clone()]);
        assert!(vector_ranking(&db, &[1.0, 0.0, 0.0], "fake-embed", 1.01, 5).is_empty());
        let ranked_cafe = vector_ranking(&db, &[0.0, 1.0, 0.0], "fake-embed", 0.35, 5);
        assert_eq!(ranked_cafe, vec![coffee.id.clone()]);

        stop.store(true, Ordering::SeqCst);
        let _ = handle.join();
    }

    #[tokio::test]
    async fn semantic_recall_merges_fts_and_vectors_with_rrf_order() {
        let (base_url, stop, handle) = fake_embedding_server();
        let config = fake_config(base_url);
        let db = Db::open_in_memory().expect("db");
        // A : meilleur FTS (mot exact "rongeur"), vecteur faible.
        let fts_only = db
            .user_memory_upsert("Le rongeur du jardin.", "fact", 3, "manual")
            .expect("A");
        // C : présent dans les deux listes.
        let both = db
            .user_memory_upsert("Le capybara rongeur aquatique.", "fact", 5, "manual")
            .expect("C");
        // B : vecteur seulement, avec un texte sans le mot requête FTS.
        let vector_only = db
            .user_memory_upsert("Un amphibie tropical.", "fact", 4, "manual")
            .expect("B");
        for (item, vector) in [
            (&fts_only, vec![0.0f32, 0.1, 0.0]),
            (&both, vec![1.0, 0.0, 0.0]),
            (&vector_only, vec![0.8, 0.6, 0.0]),
        ] {
            db.user_memory_set_embedding(&item.id, "fake-embed", &vector)
                .expect("embedding");
        }
        // Requête FTS "rongeur" : A puis C ; vecteur : C (cos 1) puis B (cos 0.8, [0.8,0.6,0]).
        let fts = db.user_memory_search_fts("rongeur", 8).expect("fts");
        assert_eq!(fts.len(), 2);
        assert_eq!(fts[0], fts_only.id);
        let vectors = db
            .user_memory_vectors(Some("fake-embed"))
            .expect("vecteurs");
        assert_eq!(vectors.len(), 3);

        let recalled = recall_user_memories_with(&db, "rongeur", 3, 0.5, &config).await;
        // La requête "rongeur" est classée animal par le backend factice
        // (vecteur [1,0,0]) : C et B passent le seuil, A non (cos 0.1).
        // RRF : C présent dans FTS + vecteur, puis A (FTS) / B (vecteur)
        // ordonnés par score RRF (A : rang 2 FTS, B : rang 3 vecteur).
        assert_eq!(recalled.len(), 3);
        assert_eq!(recalled[0].id, both.id);
        assert_eq!(recalled[1].id, fts_only.id);
        assert_eq!(recalled[2].id, vector_only.id);

        stop.store(true, Ordering::SeqCst);
        let _ = handle.join();
    }

    #[test]
    fn semantic_recall_setting_defaults_and_disable() {
        let db = Db::open_in_memory().expect("db");
        assert!(semantic_recall_enabled(&db));
        assert!((semantic_threshold(&db) - 0.35).abs() < f32::EPSILON);
        db.set_setting(SETTING_SEMANTIC_RECALL, "false")
            .expect("réglage");
        assert!(!semantic_recall_enabled(&db));
        db.set_setting(SETTING_SEMANTIC_THRESHOLD, "0,7")
            .expect("seuil");
        assert!((semantic_threshold(&db) - 0.7).abs() < f32::EPSILON);
        db.set_setting(SETTING_SEMANTIC_THRESHOLD, "3")
            .expect("borne");
        assert!((semantic_threshold(&db) - 1.0).abs() < f32::EPSILON);
    }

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
