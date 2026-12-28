//! Bibliothèque de documents : ingestion, chunks, embeddings et recherche
//! hybride (BM25 FTS5 + cosinus, fusion RRF).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use glm_memory::{
    cosine_similarity, local_embedding, normalize_terms, reciprocal_rank_fusion, Db, Document,
    DocumentChunkDraft, DocumentChunkRow, DocumentHit, DocumentStats, RagSource,
    LOCAL_EMBEDDING_MODEL,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

use crate::attachments;
use crate::secrets;

/// Verrous single-flight par (provider, modèle, hash) : deux recherches
/// simultanées sur la même requête (mémoire + auto-RAG) ne calculent qu’un
/// seul embedding réseau, la seconde relit le cache SQLite après le premier.
static EMBED_FLIGHTS: OnceLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> =
    OnceLock::new();

fn embed_flight(key: String) -> Arc<tokio::sync::Mutex<()>> {
    let map = EMBED_FLIGHTS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.len() > 512 {
        guard.retain(|_, lock| Arc::strong_count(lock) > 1);
    }
    guard
        .entry(key)
        .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
        .clone()
}

/// Événement IPC émis pour chaque document de la file d'indexation.
pub const EVENT_DOCUMENT_PROGRESS: &str = "documents://progress";
/// Nombre de résultats renvoyés par défaut par la recherche hybride.
pub const DEFAULT_TOP_K: u32 = 8;
/// Quota par défaut du corpus (Mo).
pub const DEFAULT_QUOTA_MB: u64 = 512;
/// Taille maximale d'un lot d'embeddings envoyé au provider.
pub const EMBED_BATCH: usize = 32;

pub const SETTING_PROVIDER: &str = "documents.embedProvider";
pub const SETTING_MODEL: &str = "documents.embedModel";
pub const SETTING_BASE_URL: &str = "documents.embedBaseUrl";
pub const SETTING_PROVIDER_ID: &str = "documents.embedProviderId";
pub const SETTING_QUOTA_MB: &str = "documents.quotaMb";
pub const SETTING_TOP_K: &str = "documents.topK";
pub const SETTING_INJECT: &str = "documents.inject";
pub const SETTING_AUTO_RAG: &str = "documents.autoRag";
pub const SETTING_AUTO_RAG_THRESHOLD: &str = "documents.autoRagThreshold";
pub const SETTING_AUTO_RAG_COLLECTION: &str = "documents.autoRagCollection";
pub const DEFAULT_AUTO_RAG_THRESHOLD: f32 = 0.010;
pub const AUTO_RAG_TOP_K: u32 = 3;

/// Configuration d'embedding résolue depuis les réglages et les providers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddingConfig {
    /// `ollama`, `openai` ou `local`.
    pub provider: String,
    pub model: String,
    pub base_url: String,
    pub api_key: Option<String>,
}

impl EmbeddingConfig {
    pub fn local() -> Self {
        Self {
            provider: "local".into(),
            model: LOCAL_EMBEDDING_MODEL.into(),
            base_url: String::new(),
            api_key: None,
        }
    }

    /// Résout le provider/modèle : Ollama local par défaut, OpenAI-compatible
    /// avec la clé du provider existant (Secret Service), ou repli local.
    pub fn load(db: &Db) -> Self {
        let provider = db
            .get_setting(SETTING_PROVIDER)
            .ok()
            .flatten()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "ollama".to_string());
        match provider.as_str() {
            "local" => Self::local(),
            "openai" => {
                let providers = db.list_providers().unwrap_or_default();
                let requested = db
                    .get_setting(SETTING_PROVIDER_ID)
                    .ok()
                    .flatten()
                    .filter(|value| !value.trim().is_empty());
                let selected = requested
                    .as_deref()
                    .and_then(|id| providers.iter().find(|provider| provider.id == id))
                    .or_else(|| {
                        providers
                            .iter()
                            .find(|provider| provider.enabled && provider.protocol != "ollama")
                    });
                let model = db
                    .get_setting(SETTING_MODEL)
                    .ok()
                    .flatten()
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or_else(|| "text-embedding-3-small".to_string());
                match selected {
                    Some(provider) => Self {
                        provider: "openai".into(),
                        model,
                        base_url: provider.base_url.clone(),
                        api_key: secrets::load(&provider.id).ok().flatten(),
                    },
                    None => Self {
                        provider: "openai".into(),
                        model,
                        base_url: db
                            .get_setting(SETTING_BASE_URL)
                            .ok()
                            .flatten()
                            .filter(|value| !value.trim().is_empty())
                            .unwrap_or_else(|| "https://api.openai.com".to_string()),
                        api_key: None,
                    },
                }
            }
            _ => {
                let model = db
                    .get_setting(SETTING_MODEL)
                    .ok()
                    .flatten()
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or_else(|| "nomic-embed-text".to_string());
                let base_url = db
                    .get_setting(SETTING_BASE_URL)
                    .ok()
                    .flatten()
                    .filter(|value| !value.trim().is_empty())
                    .or_else(|| {
                        db.get_provider("ollama-local")
                            .ok()
                            .flatten()
                            .map(|provider| provider.base_url)
                    })
                    .or_else(|| std::env::var("OLLAMA_HOST").ok())
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or_else(|| glm_llm::ollama::DEFAULT_BASE_URL.to_string());
                Self {
                    provider: "ollama".into(),
                    model,
                    base_url,
                    api_key: None,
                }
            }
        }
    }
}

/// Résultat d'une passe d'embedding, avec le compte des cache hits.
#[derive(Debug, Clone)]
pub struct EmbedOutcome {
    pub vectors: Vec<Vec<f32>>,
    pub model: String,
    pub cached: usize,
    pub computed: usize,
    pub warning: Option<String>,
}

/// Progression simple par document (un événement IPC par étape).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentProgress {
    pub document_id: String,
    pub name: String,
    /// `indexing`, `ready` ou `failed`.
    pub status: String,
    pub chunks: u64,
    pub done: usize,
    pub total: usize,
    pub error: Option<String>,
    pub warning: Option<String>,
}

fn emit_progress(app: Option<&AppHandle>, payload: &DocumentProgress) {
    if let Some(app) = app {
        let _ = app.emit(EVENT_DOCUMENT_PROGRESS, payload.clone());
    }
}

/// Hash SHA-256 hexadécimal du contenu d'un extrait (clé du cache).
pub fn content_hash(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

pub(crate) fn cache_model(config: &EmbeddingConfig) -> &str {
    if config.provider == "local" {
        LOCAL_EMBEDDING_MODEL
    } else {
        config.model.as_str()
    }
}

/// Provider OpenAI-compatible configuré, utilisé en repli quand Ollama échoue.
fn openai_fallback_config(db: &Db) -> Option<EmbeddingConfig> {
    let providers = db.list_providers().ok()?;
    let provider = providers
        .into_iter()
        .find(|provider| provider.enabled && provider.protocol != "ollama")?;
    Some(EmbeddingConfig {
        provider: "openai".into(),
        model: "text-embedding-3-small".into(),
        base_url: provider.base_url.clone(),
        api_key: secrets::load(&provider.id).ok().flatten(),
    })
}

async fn fetch_missing_vectors(
    config: &EmbeddingConfig,
    items: &[(String, String)],
    missing: &[usize],
) -> Result<Vec<Vec<f32>>, String> {
    let mut vectors = Vec::with_capacity(missing.len());
    for batch in missing.chunks(EMBED_BATCH) {
        let texts: Vec<String> = batch.iter().map(|index| items[*index].1.clone()).collect();
        match provider_embed(config, &texts).await {
            Ok(batch_vectors) if batch_vectors.len() == texts.len() => {
                vectors.extend(batch_vectors);
            }
            Ok(_) => {
                return Err("Le provider a renvoyé un nombre de vecteurs inattendu.".to_string());
            }
            Err(error) => return Err(error),
        }
    }
    Ok(vectors)
}

/// Calcule les embeddings avec cache et batching.
///
/// En cas d'échec du provider (Ollama/OpenAI), bascule intégralement sur le
/// repli local déterministe et l'indique dans `warning` et `model`.
pub async fn embed_hashed(
    db: &Db,
    config: &EmbeddingConfig,
    items: &[(String, String)],
) -> EmbedOutcome {
    if items.is_empty() {
        return EmbedOutcome {
            vectors: Vec::new(),
            model: cache_model(config).to_string(),
            cached: 0,
            computed: 0,
            warning: None,
        };
    }

    let requested_model = cache_model(config).to_string();
    let cache_provider = config.provider.as_str();
    let mut vectors: Vec<Option<Vec<f32>>> = vec![None; items.len()];
    let mut cached = 0usize;
    let mut missing: Vec<usize> = Vec::new();
    for (index, (hash, _)) in items.iter().enumerate() {
        match db.embedding_cache_get_scoped(hash, cache_provider, &requested_model) {
            Ok(Some(vector)) => {
                vectors[index] = Some(vector);
                cached += 1;
            }
            _ => missing.push(index),
        }
    }

    if missing.is_empty() {
        return EmbedOutcome {
            vectors: vectors
                .into_iter()
                .map(|value| value.unwrap_or_default())
                .collect(),
            model: requested_model,
            cached,
            computed: 0,
            warning: None,
        };
    }

    if config.provider != "local" {
        // Single-flight : sérialise les calculs concurrents du même embedding
        // et relit le cache SQLite une fois le verrou obtenu.
        let mut pending_missing: Vec<usize> = Vec::new();
        let mut _flight_guards = Vec::new();
        for index in missing {
            let key = format!("{}:{}:{}", cache_provider, requested_model, items[index].0);
            let flight = embed_flight(key);
            let guard = flight.lock_owned().await;
            match db.embedding_cache_get_scoped(&items[index].0, cache_provider, &requested_model) {
                Ok(Some(vector)) => {
                    vectors[index] = Some(vector);
                    cached += 1;
                }
                _ => pending_missing.push(index),
            }
            _flight_guards.push(guard);
        }
        let missing = pending_missing;
        if missing.is_empty() {
            return EmbedOutcome {
                vectors: vectors
                    .into_iter()
                    .map(|value| value.unwrap_or_default())
                    .collect(),
                model: requested_model,
                cached,
                computed: 0,
                warning: None,
            };
        }
        let failure = match fetch_missing_vectors(config, items, &missing).await {
            Ok(provider_vectors) => {
                for (index, vector) in missing.iter().zip(provider_vectors) {
                    let _ = db.embedding_cache_put_scoped(
                        &items[*index].0,
                        cache_provider,
                        &requested_model,
                        &vector,
                    );
                    vectors[*index] = Some(vector);
                }
                return EmbedOutcome {
                    vectors: vectors
                        .into_iter()
                        .map(|value| value.unwrap_or_default())
                        .collect(),
                    model: requested_model,
                    cached,
                    computed: missing.len(),
                    warning: None,
                };
            }
            Err(error) => error,
        };

        // Priorité Ollama → provider OpenAI-compatible configuré → repli local.
        if config.provider == "ollama" {
            if let Some(fallback) = openai_fallback_config(db) {
                if let Ok(fallback_vectors) =
                    fetch_missing_vectors(&fallback, items, &missing).await
                {
                    for (index, vector) in missing.iter().zip(fallback_vectors) {
                        let _ = db.embedding_cache_put_scoped(
                            &items[*index].0,
                            &fallback.provider,
                            &fallback.model,
                            &vector,
                        );
                        vectors[*index] = Some(vector);
                    }
                    return EmbedOutcome {
                        vectors: vectors
                            .into_iter()
                            .map(|value| value.unwrap_or_default())
                            .collect(),
                        model: fallback.model.clone(),
                        cached,
                        computed: missing.len(),
                        warning: Some(format!(
                            "Embeddings « {} » indisponibles ({failure}) : repli sur « {} ».",
                            config.model, fallback.model
                        )),
                    };
                }
            }
        }

        // Repli local complet : on recalcule le lot manquant avec le modèle
        // déterministe, en réutilisant son propre cache si présent.
        let warning = format!(
            "Embeddings « {} » indisponibles ({failure}) : repli local « {LOCAL_EMBEDDING_MODEL} ».",
            config.model,
        );
        let mut computed = 0usize;
        for index in missing {
            let (hash, text) = &items[index];
            let vector = match db.embedding_cache_get_scoped(hash, "local", LOCAL_EMBEDDING_MODEL) {
                Ok(Some(vector)) => {
                    cached += 1;
                    vector
                }
                _ => {
                    let vector = local_embedding(text);
                    let _ = db.embedding_cache_put_scoped(
                        hash,
                        "local",
                        LOCAL_EMBEDDING_MODEL,
                        &vector,
                    );
                    computed += 1;
                    vector
                }
            };
            vectors[index] = Some(vector);
        }
        return EmbedOutcome {
            vectors: vectors
                .into_iter()
                .map(|value| value.unwrap_or_default())
                .collect(),
            model: LOCAL_EMBEDDING_MODEL.to_string(),
            cached,
            computed,
            warning: Some(warning),
        };
    }

    let mut computed = 0usize;
    for index in missing {
        let (hash, text) = &items[index];
        let vector = local_embedding(text);
        let _ = db.embedding_cache_put_scoped(hash, "local", LOCAL_EMBEDDING_MODEL, &vector);
        computed += 1;
        vectors[index] = Some(vector);
    }
    EmbedOutcome {
        vectors: vectors
            .into_iter()
            .map(|value| value.unwrap_or_default())
            .collect(),
        model: LOCAL_EMBEDDING_MODEL.to_string(),
        cached,
        computed,
        warning: None,
    }
}

/// Réindexe tout le corpus en arrière-plan après un changement du modèle ou
/// du provider d'embeddings (debounce par génération, verrou documents_lock).
pub fn schedule_reindex_on_config_change(app: AppHandle, state: crate::state::AppState) {
    use std::sync::atomic::Ordering;
    let generation = state
        .documents_reindex_generation
        .fetch_add(1, Ordering::SeqCst)
        + 1;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        if state.documents_reindex_generation.load(Ordering::SeqCst) != generation {
            return;
        }
        let guard = state.documents_lock.lock().await;
        if state.documents_reindex_generation.load(Ordering::SeqCst) != generation {
            return;
        }
        let Ok(documents) = state.db.list_documents() else {
            return;
        };
        if documents.is_empty() {
            return;
        }
        let config = EmbeddingConfig::load(&state.db);
        let total = documents.len();
        for (index, document) in documents.iter().enumerate() {
            if state.documents_reindex_generation.load(Ordering::SeqCst) != generation {
                break;
            }
            match ingest_path(
                &state.db,
                Path::new(&document.path),
                &config,
                Some(&app),
                index,
                total,
            )
            .await
            {
                Ok(_) => {}
                Err(error) => {
                    let _ = state.db.fail_document(&document.id, &error);
                    mark_failed(Some(&app), &document.name, &error, index, total);
                }
            }
        }
        drop(guard);
    });
}

/// Appelle le provider d'embeddings (Ollama puis repli legacy, ou OpenAI).
async fn provider_embed(
    config: &EmbeddingConfig,
    texts: &[String],
) -> Result<Vec<Vec<f32>>, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|error| error.to_string())?;
    match config.provider.as_str() {
        "openai" => {
            let url = embedding_url(&config.base_url, "openai");
            let mut request = client.post(&url).json(&serde_json::json!({
                "model": config.model,
                "input": texts,
            }));
            if let Some(key) = config.api_key.as_deref() {
                request = request.bearer_auth(key);
            }
            let response = request.send().await.map_err(|error| error.to_string())?;
            let status = response.status();
            let body: serde_json::Value =
                response.json().await.map_err(|error| error.to_string())?;
            if !status.is_success() {
                return Err(format!(
                    "HTTP {} : {}",
                    status.as_u16(),
                    body.get("error")
                        .and_then(|error| error.get("message"))
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("requête refusée")
                ));
            }
            parse_embeddings(&body, "embeddings")
        }
        _ => {
            let url = embedding_url(&config.base_url, "ollama");
            let response = client
                .post(&url)
                .json(&serde_json::json!({
                    "model": config.model,
                    "input": texts,
                }))
                .send()
                .await;
            if let Ok(response) = response {
                if response.status().is_success() {
                    if let Ok(body) = response.json::<serde_json::Value>().await {
                        if let Ok(vectors) = parse_embeddings(&body, "embeddings") {
                            if vectors.len() == texts.len() {
                                return Ok(vectors);
                            }
                        }
                    }
                }
            }
            // Ancien endpoint Ollama, un texte à la fois.
            let mut vectors = Vec::with_capacity(texts.len());
            for text in texts {
                let legacy_url = embedding_url(&config.base_url, "ollama-legacy");
                let response = client
                    .post(&legacy_url)
                    .json(&serde_json::json!({ "model": config.model, "prompt": text }))
                    .send()
                    .await
                    .map_err(|error| error.to_string())?;
                let status = response.status();
                let body: serde_json::Value =
                    response.json().await.map_err(|error| error.to_string())?;
                if !status.is_success() {
                    return Err(format!("HTTP {}", status.as_u16()));
                }
                vectors.push(
                    parse_embeddings(&body, "embedding")?
                        .into_iter()
                        .next()
                        .ok_or("Réponse Ollama sans vecteur".to_string())?,
                );
            }
            Ok(vectors)
        }
    }
}

fn parse_embeddings(body: &serde_json::Value, key: &str) -> Result<Vec<Vec<f32>>, String> {
    let raw = body
        .get(key)
        .ok_or_else(|| format!("Champ « {key} » absent de la réponse"))?;
    let as_vector = |value: &serde_json::Value| -> Option<Vec<f32>> {
        value
            .as_array()?
            .iter()
            .map(|item| item.as_f64().map(|number| number as f32))
            .collect()
    };
    match raw {
        serde_json::Value::Array(items) => {
            if items.iter().all(|item| item.is_number()) {
                as_vector(raw)
                    .map(|vector| vec![vector])
                    .ok_or_else(|| "Vecteur invalide".to_string())
            } else {
                items
                    .iter()
                    .map(|item| as_vector(item).ok_or_else(|| "Vecteur invalide".to_string()))
                    .collect()
            }
        }
        _ => Err("Format de réponse d'embedding inconnu".into()),
    }
}

fn embedding_url(base_url: &str, kind: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    match kind {
        "ollama" => format!("{base}/api/embed"),
        "ollama-legacy" => format!("{base}/api/embeddings"),
        _ if base.ends_with("/v1") => format!("{base}/embeddings"),
        _ => format!("{base}/v1/embeddings"),
    }
}

/// Vérifie le quota du corpus avant d'ingérer un fichier.
pub fn quota_bytes(db: &Db) -> u64 {
    db.get_setting(SETTING_QUOTA_MB)
        .ok()
        .flatten()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(DEFAULT_QUOTA_MB)
        .clamp(16, 8_192)
        .saturating_mul(1_000_000)
}

pub fn top_k(db: &Db) -> u32 {
    db.get_setting(SETTING_TOP_K)
        .ok()
        .flatten()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(DEFAULT_TOP_K)
        .clamp(1, 50)
}

/// Ingère un fichier : extraction, fiche document, chunks, embeddings, cache.
pub async fn ingest_path(
    db: &Db,
    path: &Path,
    config: &EmbeddingConfig,
    app: Option<&AppHandle>,
    done: usize,
    total: usize,
) -> Result<Document, String> {
    let canonical = std::fs::canonicalize(path)
        .map_err(|error| format!("Fichier introuvable : {} ({error})", path.display()))?;
    if !canonical.is_file() {
        return Err(format!("Ce n'est pas un fichier : {}", canonical.display()));
    }
    let metadata = std::fs::metadata(&canonical).map_err(|error| error.to_string())?;
    let kind = canonical
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let detected = attachments::kind_for(&kind);
    if detected == "unknown" || detected == "image" {
        return Err(format!(
            "Format « .{kind} » non pris en charge dans la bibliothèque."
        ));
    }

    let stats = db
        .document_stats(quota_bytes(db))
        .map_err(|error| error.to_string())?;
    let existing_size = db
        .document_by_path(&canonical.to_string_lossy())
        .map_err(|error| error.to_string())?
        .map(|document| document.size)
        .unwrap_or(0);
    if stats.corpus_bytes.saturating_sub(existing_size) + metadata.len() > stats.quota_bytes {
        return Err(format!(
            "Quota du corpus dépassé ({} Mo utilisés sur {} Mo). Supprimez des documents ou augmentez le quota.",
            stats.corpus_bytes / 1_000_000,
            stats.quota_bytes / 1_000_000
        ));
    }

    let name = canonical
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document".to_string());
    let mut extracted = attachments::extract_with_meta(&canonical)?;
    if extracted.kind == "pdf" && extracted.text.trim().is_empty() {
        // PDF scanné : aucun texte natif. On tente l'OCR page par page via
        // poppler + tesseract avant d'abandonner.
        let (text, pages) =
            attachments::ocr_pdf_pages(&canonical, "fra+eng", 60).map_err(|error| {
                format!(
                    "Aucun texte natif dans « {name} » (PDF scanné ?) et OCR page par page \
                     impossible : {error}"
                )
            })?;
        extracted.text = text.chars().take(400_000).collect();
        extracted.pages = Some(pages);
    }
    if extracted.text.trim().is_empty() {
        return Err(format!("Aucun texte exploitable dans « {name} »."));
    }
    let document = db
        .upsert_document(
            &canonical.to_string_lossy(),
            &name,
            &extracted.kind,
            metadata.len(),
            extracted.text.chars().count() as u64,
            extracted.pages,
            extracted.title.as_deref(),
        )
        .map_err(|error| error.to_string())?;

    let indexing = DocumentProgress {
        document_id: document.id.clone(),
        name: name.clone(),
        status: "indexing".into(),
        chunks: 0,
        done,
        total,
        error: None,
        warning: None,
    };
    emit_progress(app, &indexing);

    let chunks = glm_memory::chunk_document(&extracted.text);
    if chunks.is_empty() {
        db.fail_document(&document.id, "Aucun extrait produit.")
            .map_err(|error| error.to_string())?;
        return Err(format!("Aucun extrait produit pour « {name} »."));
    }
    let items: Vec<(String, String)> = chunks
        .iter()
        .map(|chunk| (content_hash(&chunk.content), chunk.content.clone()))
        .collect();
    let embeddings = embed_hashed(db, config, &items).await;
    if embeddings.vectors.len() != chunks.len() {
        db.fail_document(&document.id, "Embeddings incomplets.")
            .map_err(|error| error.to_string())?;
        return Err("Embeddings incomplets : réessayez.".into());
    }

    let is_code_document = crate::code_index::language_for_path(&canonical).is_some();
    let line_at = |char_offset: usize| -> u32 {
        extracted
            .text
            .chars()
            .take(char_offset)
            .filter(|character| *character == '\n')
            .count() as u32
            + 1
    };
    let drafts: Vec<DocumentChunkDraft> = chunks
        .iter()
        .zip(embeddings.vectors.iter())
        .enumerate()
        .map(|(index, (chunk, vector))| {
            let section = if is_code_document {
                let start_line = line_at(chunk.start_char);
                let end_line = line_at(chunk.start_char + chunk.content.chars().count());
                let range = if start_line == end_line {
                    format!("ligne {start_line}")
                } else {
                    format!("lignes {start_line}-{end_line}")
                };
                Some(match chunk.section.as_deref().map(str::trim) {
                    Some(existing) if !existing.is_empty() => format!("{existing} · {range}"),
                    _ => range,
                })
            } else {
                chunk.section.clone()
            };
            DocumentChunkDraft {
                content: chunk.content.clone(),
                section,
                page: chunk.page,
                chars: chunk.content.chars().count() as u64,
                content_hash: items[index].0.clone(),
                embedding: Some(vector.clone()),
                embed_model: Some(embeddings.model.clone()),
            }
        })
        .collect();
    db.replace_document_chunks(&document.id, &drafts, Some(&embeddings.model))
        .map_err(|error| error.to_string())?;

    let ready = DocumentProgress {
        document_id: document.id.clone(),
        name: name.clone(),
        status: "ready".into(),
        chunks: drafts.len() as u64,
        done,
        total,
        error: None,
        warning: embeddings.warning.clone().or_else(|| {
            (embeddings.cached > 0 && embeddings.computed == 0).then(|| {
                format!(
                    "{} extrait(s) réutilisé(s) depuis le cache d'embeddings.",
                    embeddings.cached
                )
            })
        }),
    };
    emit_progress(app, &ready);
    db.get_document(&document.id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Document introuvable après indexation.".to_string())
}

/// Marque un échec d'ingestion et émet l'événement correspondant.
pub fn mark_failed(app: Option<&AppHandle>, name: &str, error: &str, done: usize, total: usize) {
    emit_progress(
        app,
        &DocumentProgress {
            document_id: String::new(),
            name: name.to_string(),
            status: "failed".into(),
            chunks: 0,
            done,
            total,
            error: Some(error.to_string()),
            warning: None,
        },
    );
}

/// Recherche hybride : BM25 FTS5 + cosinus des vecteurs stockés, fusion RRF.
#[cfg(test)]
pub async fn search(
    db: &Db,
    query: &str,
    top_k: u32,
    config: &EmbeddingConfig,
) -> Result<Vec<DocumentHit>, String> {
    search_filtered(db, query, top_k, config, None, None).await
}

/// Recherche hybride, limitée à un document (`document_id`) et/ou un type (`kind`).
#[cfg(test)]
pub async fn search_filtered(
    db: &Db,
    query: &str,
    top_k: u32,
    config: &EmbeddingConfig,
    document_id: Option<&str>,
    kind: Option<&str>,
) -> Result<Vec<DocumentHit>, String> {
    search_filtered_collection(db, query, top_k, config, document_id, kind, None).await
}

/// Recherche hybride, limitée à un document, un type et/ou une collection.
pub async fn search_filtered_collection(
    db: &Db,
    query: &str,
    top_k: u32,
    config: &EmbeddingConfig,
    document_id: Option<&str>,
    kind: Option<&str>,
    tag: Option<&str>,
) -> Result<Vec<DocumentHit>, String> {
    let tag = tag
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_lowercase);
    let tag = tag.as_deref();
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let hash = content_hash(query);
    let embedding = embed_hashed(db, config, &[(hash.clone(), query.to_string())]).await;
    let mut query_vector = embedding
        .vectors
        .first()
        .cloned()
        .unwrap_or_else(|| local_embedding(query));
    let mut vector_model = embedding.model.clone();

    let candidates = (top_k.saturating_mul(4)).max(24);
    let fts = db
        .search_document_chunks_fts_collection(query, candidates, document_id, kind, tag)
        .map_err(|error| error.to_string())?;
    let mut vectors = db
        .document_chunk_vectors_collection(Some(&vector_model), document_id, kind, tag)
        .map_err(|error| error.to_string())?;
    // Le corpus peut avoir été indexé avec un autre modèle (repli local après
    // une panne, ou provider nouvellement disponible). On retente avec le
    // modèle local pour conserver une recherche vectorielle.
    if vectors.is_empty() && vector_model != glm_memory::LOCAL_EMBEDDING_MODEL {
        let local = embed_hashed(db, &EmbeddingConfig::local(), &[(hash, query.to_string())]).await;
        if let Some(vector) = local.vectors.first() {
            query_vector = vector.clone();
            vector_model = local.model.clone();
            vectors = db
                .document_chunk_vectors_collection(Some(&vector_model), document_id, kind, tag)
                .map_err(|error| error.to_string())?;
        }
    }

    let mut cosine_rows: Vec<(String, f32)> = vectors
        .iter()
        .map(|row| {
            (
                row.chunk_id.clone(),
                cosine_similarity(&query_vector, &row.embedding),
            )
        })
        .collect();
    cosine_rows.sort_by(|left, right| {
        right
            .1
            .partial_cmp(&left.1)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    cosine_rows.truncate(candidates as usize);

    let fts_ids: Vec<String> = fts.iter().map(|row| row.chunk_id.clone()).collect();
    let vector_ids: Vec<String> = cosine_rows.iter().map(|(id, _)| id.clone()).collect();
    let fused = reciprocal_rank_fusion(&[fts_ids.clone(), vector_ids.clone()], top_k as usize);
    if fused.is_empty() {
        return Ok(Vec::new());
    }

    let mut metadata: HashMap<String, DocumentChunkRow> = HashMap::new();
    for row in fts {
        metadata.insert(row.chunk_id.clone(), row);
    }
    for row in vectors {
        metadata
            .entry(row.chunk_id.clone())
            .or_insert(DocumentChunkRow {
                chunk_id: row.chunk_id,
                document_id: row.document_id,
                name: row.name,
                path: row.path,
                seq: row.seq,
                content: row.content,
                section: row.section,
                page: row.page,
                bm25: 0.0,
            });
    }
    let cosine_map: HashMap<&str, f32> = cosine_rows
        .iter()
        .map(|(id, score)| (id.as_str(), *score))
        .collect();
    let fts_set: std::collections::HashSet<&str> = fts_ids.iter().map(String::as_str).collect();
    let vector_set: std::collections::HashSet<&str> =
        vector_ids.iter().map(String::as_str).collect();

    let mut hits = Vec::new();
    for (chunk_id, score) in fused {
        let Some(row) = metadata.remove(&chunk_id) else {
            continue;
        };
        let origin = match (
            fts_set.contains(chunk_id.as_str()),
            vector_set.contains(chunk_id.as_str()),
        ) {
            (true, true) => "hybride",
            (true, false) => "plein-texte",
            _ => "vecteur",
        };
        hits.push(DocumentHit {
            chunk_id,
            document_id: row.document_id,
            name: row.name,
            path: row.path,
            seq: row.seq,
            content: row.content,
            section: row.section,
            page: row.page,
            score,
            cosine: cosine_map.get(row.chunk_id.as_str()).copied(),
            origin: origin.to_string(),
        });
    }
    rerank_document_hits(query, &mut hits);
    hits.truncate(top_k as usize);
    Ok(hits)
}

/// Reranker local déterministe : privilégie les passages qui couvrent le plus
/// de termes de la requête et contiennent la phrase exacte, sans réseau.
pub(crate) fn rerank_document_hits(query: &str, hits: &mut [DocumentHit]) {
    let query_terms: Vec<String> = normalize_terms(query)
        .into_iter()
        .filter(|term| term.chars().count() >= 2)
        .collect();
    if query_terms.is_empty() {
        return;
    }
    let unique_terms: std::collections::HashSet<&str> =
        query_terms.iter().map(String::as_str).collect();
    let needle = query.trim().to_lowercase();
    for hit in hits.iter_mut() {
        let content_terms: std::collections::HashSet<String> = normalize_terms(&format!(
            "{} {} {}",
            hit.name,
            hit.section.as_deref().unwrap_or(""),
            hit.content
        ))
        .into_iter()
        .collect();
        let coverage = unique_terms
            .iter()
            .filter(|term| content_terms.contains(**term))
            .count() as f32
            / unique_terms.len() as f32;
        let title_terms: std::collections::HashSet<String> = normalize_terms(&format!(
            "{} {}",
            hit.name,
            hit.section.as_deref().unwrap_or("")
        ))
        .into_iter()
        .collect();
        let title_coverage = unique_terms
            .iter()
            .filter(|term| title_terms.contains(**term))
            .count() as f32
            / unique_terms.len() as f32;
        let exact_bonus = if !needle.is_empty() && hit.content.to_lowercase().contains(&needle) {
            0.03
        } else {
            0.0
        };
        hit.score += 0.02 * coverage + 0.01 * title_coverage + exact_bonus;
    }
    hits.sort_by(|left, right| {
        right
            .score
            .partial_cmp(&left.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

/// Injecte les meilleurs passages dans le prompt système (option
/// `documents.inject`). Utilise BM25 pour rester synchrone et sans appel réseau
/// au moment de l'envoi du message.
pub fn auto_rag_collection(db: &Db) -> Option<String> {
    db.get_setting(SETTING_AUTO_RAG_COLLECTION)
        .ok()
        .flatten()
        .map(|value| value.trim().to_lowercase())
        .filter(|value| !value.is_empty())
}

pub fn prompt_passages(db: &Db, query: &str, limit: u32) -> Vec<DocumentChunkRow> {
    if !injection_enabled(db) {
        return Vec::new();
    }
    let collection = auto_rag_collection(db);
    db.search_document_chunks_fts_collection(query, limit, None, None, collection.as_deref())
        .unwrap_or_default()
}

pub fn injection_enabled(db: &Db) -> bool {
    db.get_setting(SETTING_INJECT)
        .ok()
        .flatten()
        .map(|value| value != "false")
        .unwrap_or(false)
}

/// Auto-RAG en conversation : désactivé par défaut (comportement inchangé).
pub fn auto_rag_enabled(db: &Db) -> bool {
    db.get_setting(SETTING_AUTO_RAG)
        .ok()
        .flatten()
        .map(|value| value.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Seuil minimal de score RRF pour retenir un passage auto-RAG.
pub fn auto_rag_threshold(db: &Db) -> f32 {
    db.get_setting(SETTING_AUTO_RAG_THRESHOLD)
        .ok()
        .flatten()
        .and_then(|value| value.trim().replace(',', ".").parse::<f32>().ok())
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, 1.0))
        .unwrap_or(DEFAULT_AUTO_RAG_THRESHOLD)
}

pub fn auto_rag_sources(hits: &[DocumentHit]) -> Vec<RagSource> {
    hits.iter()
        .map(|hit| RagSource {
            document_id: hit.document_id.clone(),
            name: hit.name.clone(),
            path: hit.path.clone(),
            chunk_id: hit.chunk_id.clone(),
            seq: hit.seq,
            page: hit.page,
            section: hit.section.clone(),
            score: hit.score as f64,
        })
        .collect()
}

/// Bloc de prompt auto-RAG (contenu externe encapsulé comme non fiable).
pub fn auto_rag_prompt_block(hits: &[DocumentHit]) -> String {
    if hits.is_empty() {
        return String::new();
    }
    let mut block = String::from(
        "Passages de la bibliothèque de documents trouvés automatiquement pour cette demande (auto-RAG ; cite le fichier et la page ou la section entre crochets quand tu t'appuies dessus) :\n",
    );
    for hit in hits {
        let location = location_label(hit.page, hit.section.as_deref());
        let excerpt: String = hit.content.replace('\n', " ").chars().take(700).collect();
        block.push_str(&format!("- [{} · {}] {}\n", hit.name, location, excerpt));
    }
    format!(
        "\n\n{}",
        glm_tools::injection::wrap_untrusted("bibliothèque de documents (auto-RAG)", &block)
    )
}

/// Recherche auto-RAG silencieuse (top-3, seuil de score). Désactivée ou sans
/// passage au-dessus du seuil = aucun bloc et aucune source.
pub async fn auto_rag_lookup(db: &Db, query: &str) -> (String, Vec<RagSource>) {
    if !auto_rag_enabled(db) {
        return (String::new(), Vec::new());
    }
    let query = query.trim();
    if query.is_empty() {
        return (String::new(), Vec::new());
    }
    let config = EmbeddingConfig::load(db);
    let threshold = auto_rag_threshold(db);
    let collection = auto_rag_collection(db);
    let Ok(hits) = search_filtered_collection(
        db,
        query,
        AUTO_RAG_TOP_K,
        &config,
        None,
        None,
        collection.as_deref(),
    )
    .await
    else {
        return (String::new(), Vec::new());
    };
    let filtered: Vec<DocumentHit> = hits
        .into_iter()
        .filter(|hit| hit.score >= threshold)
        .take(AUTO_RAG_TOP_K as usize)
        .collect();
    if filtered.is_empty() {
        return (String::new(), Vec::new());
    }
    let block = auto_rag_prompt_block(&filtered);
    (block, auto_rag_sources(&filtered))
}

/// Bloc de prompt citant fichier, page et section, encapsulé comme contenu
/// externe non fiable (défense anti-injection).
pub fn prompt_block(hits: &[DocumentChunkRow]) -> String {
    if hits.is_empty() {
        return String::new();
    }
    let mut block = String::from(
        "Passages de la bibliothèque de documents (cite le fichier et la page ou la section entre crochets quand tu t'appuies dessus) :\n",
    );
    for hit in hits {
        let location = location_label(hit.page, hit.section.as_deref());
        let excerpt: String = hit.content.replace('\n', " ").chars().take(700).collect();
        block.push_str(&format!("- [{} · {}] {}\n", hit.name, location, excerpt));
    }
    format!(
        "\n\n{}",
        glm_tools::injection::wrap_untrusted("bibliothèque de documents", &block)
    )
}

fn location_label(page: Option<u32>, section: Option<&str>) -> String {
    let mut parts = Vec::new();
    if let Some(page) = page {
        parts.push(format!("page {page}"));
    }
    if let Some(section) = section.filter(|value| !value.trim().is_empty()) {
        parts.push(section.trim().to_string());
    }
    if parts.is_empty() {
        "document".to_string()
    } else {
        parts.join(" · ")
    }
}

/// Formate les résultats de `rag_search` avec leurs sources cliquables.
pub fn format_hits(query: &str, hits: &[DocumentHit]) -> String {
    if hits.is_empty() {
        return format!(
            "Aucun passage trouvé dans la bibliothèque pour « {query} ». Vérifiez que les documents sont indexés dans la vue Documents."
        );
    }
    let mut output = format!("Passages pertinents pour « {query} » :\n");
    for (index, hit) in hits.iter().enumerate() {
        let location = location_label(hit.page, hit.section.as_deref());
        let excerpt: String = hit.content.replace('\n', " ").chars().take(700).collect();
        output.push_str(&format!(
            "\n{}. [{} · {}] — score {:.3} ({})\n   {}\n   Fichier : {}\n",
            index + 1,
            hit.name,
            location,
            hit.score,
            hit.origin,
            excerpt,
            hit.path
        ));
    }
    output
}

/// Valide une URL de page web à capturer dans la bibliothèque.
pub fn validate_web_url(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("URL vide.".into());
    }
    if raw.len() > 2048 {
        return Err("URL trop longue (2048 caractères maximum).".into());
    }
    let parsed = url::Url::parse(raw).map_err(|error| format!("URL invalide : {error}"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Seules les URL http et https peuvent être capturées.".into());
    }
    if parsed.host_str().unwrap_or("").is_empty() {
        return Err("URL sans hôte.".into());
    }
    Ok(parsed.to_string())
}

/// Chemin local du snapshot Markdown d'une page web (nom déterministe par URL).
pub fn web_snapshot_path(data_dir: &Path, url: &str) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    let hash = format!("{:x}", hasher.finalize());
    data_dir
        .join("web-documents")
        .join(format!("{}.md", &hash[..24]))
}

/// Supprime le snapshot local d'un document capturé depuis le web.
pub fn remove_web_snapshot(document: &glm_memory::Document) {
    if document.source_url.is_none() {
        return;
    }
    let directory = glm_core::data_dir().join("web-documents");
    let Ok(directory) = std::fs::canonicalize(&directory) else {
        return;
    };
    let Ok(path) = std::fs::canonicalize(&document.path) else {
        return;
    };
    if path.starts_with(&directory) {
        let _ = std::fs::remove_file(path);
    }
}

pub fn stats(db: &Db) -> Result<DocumentStats, String> {
    let mut stats = db
        .document_stats(quota_bytes(db))
        .map_err(|error| error.to_string())?;
    stats.database_bytes = std::fs::metadata(glm_core::data_dir().join(glm_memory::DATABASE_FILE))
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    Ok(stats)
}

/// Vérifie qu'un chemin appartient bien au corpus avant de l'ouvrir.
pub fn open_document(db: &Db, path: &str) -> Result<PathBuf, String> {
    let canonical = std::fs::canonicalize(path)
        .map_err(|error| format!("Fichier introuvable : {path} ({error})"))?;
    let canonical_text = canonical.to_string_lossy().into_owned();
    if db
        .document_by_path(&canonical_text)
        .map_err(|error| error.to_string())?
        .is_none()
    {
        return Err("Ce fichier n'appartient pas à la bibliothèque de documents.".into());
    }
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_file(path: &Path) -> String {
        std::fs::read_to_string(path).expect("lecture")
    }

    #[test]
    fn builds_provider_urls() {
        assert_eq!(
            embedding_url("http://127.0.0.1:11434", "ollama"),
            "http://127.0.0.1:11434/api/embed"
        );
        assert_eq!(
            embedding_url("http://127.0.0.1:11434/", "ollama-legacy"),
            "http://127.0.0.1:11434/api/embeddings"
        );
        assert_eq!(
            embedding_url("https://api.openai.com/v1", "openai"),
            "https://api.openai.com/v1/embeddings"
        );
        assert_eq!(
            embedding_url("https://example.test", "openai"),
            "https://example.test/v1/embeddings"
        );
    }

    #[test]
    fn parses_openai_and_ollama_payloads() {
        let body = serde_json::json!({ "embeddings": [[0.1, 0.2], [0.3, 0.4]] });
        let vectors = parse_embeddings(&body, "embeddings").expect("vecteurs");
        assert_eq!(vectors, vec![vec![0.1, 0.2], vec![0.3, 0.4]]);
        let legacy = serde_json::json!({ "embedding": [0.5, 0.6] });
        let vectors = parse_embeddings(&legacy, "embedding").expect("vecteur");
        assert_eq!(vectors, vec![vec![0.5, 0.6]]);
    }

    #[tokio::test]
    async fn caches_local_embeddings_and_reuses_them() {
        let db = Db::open_in_memory().expect("db");
        let config = EmbeddingConfig::local();
        let items = vec![
            (
                content_hash("premier extrait"),
                "premier extrait".to_string(),
            ),
            (content_hash("second extrait"), "second extrait".to_string()),
        ];
        let first = embed_hashed(&db, &config, &items).await;
        assert_eq!(first.computed, 2);
        assert_eq!(first.cached, 0);
        let second = embed_hashed(&db, &config, &items).await;
        assert_eq!(second.computed, 0);
        assert_eq!(second.cached, 2);
        assert_eq!(first.vectors, second.vectors);
    }

    #[tokio::test]
    async fn indexes_text_and_finds_the_right_chunk() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("marsupiaux.txt");
        std::fs::write(
            &path,
            "# Marsupiaux\n\nLe kangourou est un marsupial d'Australie.\n\n\
             # Oiseaux\n\nLe manchot empereur vit en Antarctique.",
        )
        .expect("écriture");
        let db = Db::open_in_memory().expect("db");
        let config = EmbeddingConfig::local();
        let document = ingest_path(&db, &path, &config, None, 0, 1)
            .await
            .expect("ingestion");
        assert_eq!(document.status, "ready");
        assert!(document.chunk_count >= 1);
        assert_eq!(document.title.as_deref(), Some("Marsupiaux"));

        let hits = search(&db, "kangourou marsupial", 4, &config)
            .await
            .expect("recherche");
        assert!(!hits.is_empty());
        assert_eq!(hits[0].name, "marsupiaux.txt");
        assert!(hits[0].content.contains("kangourou"));
        assert_eq!(hits[0].section.as_deref(), Some("Marsupiaux"));
        assert_eq!(hits[0].path, path.canonicalize().unwrap().to_string_lossy());

        let stored = read_file(&path);
        assert!(stored.contains("manchot"));
    }

    fn fake_ollama_embedding_server() -> (
        String,
        std::sync::Arc<std::sync::atomic::AtomicBool>,
        std::thread::JoinHandle<()>,
    ) {
        use std::io::{Read, Write};
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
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
                                            expected = headers
                                                .lines()
                                                .find_map(|line| {
                                                    let lower = line.to_ascii_lowercase();
                                                    lower.strip_prefix("content-length:").and_then(
                                                        |value| value.trim().parse::<usize>().ok(),
                                                    )
                                                })
                                                .or(Some(0));
                                        }
                                        if let Some(length) = expected {
                                            if request.len() >= header_end + 4 + length {
                                                break;
                                            }
                                        }
                                    }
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
                                if lower.contains("kangourou")
                                    || lower.contains("marsupial")
                                    || lower.contains("bondissant")
                                {
                                    vec![1.0, 0.0]
                                } else {
                                    vec![0.0, 1.0]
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

    #[tokio::test]
    async fn remote_ollama_embeddings_find_paraphrase_and_cache_provider_dim() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("faune.txt");
        std::fs::write(
            &path,
            "# Faune\n\nLe kangourou est un marsupial d'Australie.\n\n\
             # Oiseaux\n\nLe manchot empereur vit en Antarctique.",
        )
        .expect("écriture");
        let (base_url, stop, handle) = fake_ollama_embedding_server();
        let db = Db::open_in_memory().expect("db");
        let config = EmbeddingConfig {
            provider: "ollama".into(),
            model: "fake-embed".into(),
            base_url,
            api_key: None,
        };
        let document = ingest_path(&db, &path, &config, None, 0, 1)
            .await
            .expect("ingestion distante");
        assert_eq!(document.embed_model.as_deref(), Some("fake-embed"));
        let (provider, dim) = db
            .embedding_cache_meta_for_model("ollama", "fake-embed")
            .expect("cache provider/dim")
            .expect("entrée en cache");
        assert_eq!(provider, "ollama");
        assert_eq!(dim, 2);
        // La requête n'a aucune correspondance littérale (FTS) mais le
        // vecteur renvoyé par le backend la rapproche du kangourou.
        let hits = search(&db, "animal bondissant", 4, &config)
            .await
            .expect("recherche paraphrasée");
        assert!(!hits.is_empty());
        assert_eq!(hits[0].name, "faune.txt");
        assert!(hits[0].content.contains("kangourou"));
        assert_eq!(hits[0].origin, "vecteur");
        assert!(hits[0].cosine.unwrap_or(0.0) > 0.99);
        stop.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = handle.join();
    }

    #[tokio::test]
    async fn reindex_reuses_chunk_cache() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("cache.md");
        std::fs::write(&path, "# Cache\n\nUn texte stable pour le cache.").expect("écriture");
        let db = Db::open_in_memory().expect("db");
        let config = EmbeddingConfig::local();
        ingest_path(&db, &path, &config, None, 0, 1)
            .await
            .expect("première ingestion");
        let stats = db.document_stats(quota_bytes(&db)).expect("stats");
        assert_eq!(stats.chunks, 1);
        assert_eq!(stats.embedded_chunks, 1);
        ingest_path(&db, &path, &config, None, 0, 1)
            .await
            .expect("réindexation");
        let stats = db.document_stats(quota_bytes(&db)).expect("stats");
        assert_eq!(stats.chunks, 1);
    }

    #[tokio::test]
    async fn auto_rag_is_disabled_by_default_and_respects_threshold() {
        let directory = tempfile::tempdir().expect("tempdir");
        let db = Db::open_in_memory().expect("db");
        db.set_setting(SETTING_PROVIDER, "local").expect("local");
        let config = EmbeddingConfig::local();
        for (index, title) in ["Alpha un", "Alpha deux", "Alpha trois", "Alpha quatre"]
            .iter()
            .enumerate()
        {
            let path = directory.path().join(format!("doc-{index}.md"));
            std::fs::write(
                &path,
                format!("# {title}\n\nPassage sur le mot alpha numéro {index}."),
            )
            .expect("écriture");
            ingest_path(&db, &path, &config, None, index, 4)
                .await
                .expect("ingestion");
        }
        // Désactivé par défaut : aucune recherche, aucun bloc, aucune source.
        let (block, sources) = auto_rag_lookup(&db, "alpha").await;
        assert!(block.is_empty());
        assert!(sources.is_empty());

        db.set_setting(SETTING_AUTO_RAG, "true").expect("activer");
        let (block, sources) = auto_rag_lookup(&db, "alpha").await;
        assert!(block.contains("CONTENU NON FIABLE"));
        assert!(block.contains("auto-RAG"));
        assert!(!sources.is_empty());
        assert!(sources.len() <= AUTO_RAG_TOP_K as usize);
        assert!(sources.iter().all(|source| source.score >= 0.01));
        assert!(sources.iter().all(|source| !source.chunk_id.is_empty()));
        assert!(sources.iter().any(|source| source.name.starts_with("doc-")));

        // Seuil de score configurable : au-dessus des scores RRF, rien n'est injecté.
        db.set_setting(SETTING_AUTO_RAG_THRESHOLD, "1.0")
            .expect("seuil");
        let (block, sources) = auto_rag_lookup(&db, "alpha").await;
        assert!(block.is_empty());
        assert!(sources.is_empty());

        // Désactivé de nouveau : comportement strictement inchangé.
        db.set_setting(SETTING_AUTO_RAG_THRESHOLD, "0.010")
            .expect("seuil");
        db.set_setting(SETTING_AUTO_RAG, "false")
            .expect("désactiver");
        assert!(auto_rag_lookup(&db, "alpha").await.0.is_empty());
    }

    #[test]
    fn local_reranker_boosts_exact_phrase_and_term_coverage() {
        let mut hits = vec![
            DocumentHit {
                chunk_id: "generic".into(),
                document_id: "d1".into(),
                name: "notes".into(),
                path: "/tmp/notes.md".into(),
                seq: 0,
                content: "Un document général sur les oiseaux.".into(),
                section: None,
                page: None,
                score: 0.030,
                cosine: Some(0.2),
                origin: "hybride".into(),
            },
            DocumentHit {
                chunk_id: "target".into(),
                document_id: "d2".into(),
                name: "kiwi".into(),
                path: "/tmp/kiwi.md".into(),
                seq: 0,
                content: "Le kiwi est un oiseau nocturne de Nouvelle-Zélande.".into(),
                section: Some("Oiseaux".into()),
                page: None,
                score: 0.020,
                cosine: Some(0.4),
                origin: "hybride".into(),
            },
        ];
        rerank_document_hits("kiwi oiseau", &mut hits);
        assert_eq!(hits[0].chunk_id, "target");
        assert!(hits[0].score > hits[1].score);
    }

    /// Test manuel d'un vrai PDF :
    /// `GLM_TEST_PDF=/tmp/essai.pdf GLM_TEST_QUERY="kiwi oiseau" cargo test -p glm-desktop manual_pdf_roundtrip -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "test manuel : fournir GLM_TEST_PDF (et GLM_TEST_QUERY)"]
    async fn manual_pdf_roundtrip() {
        let Ok(path) = std::env::var("GLM_TEST_PDF") else {
            eprintln!("GLM_TEST_PDF absent : test ignoré.");
            return;
        };
        let query = std::env::var("GLM_TEST_QUERY").unwrap_or_else(|_| "kiwi oiseau".to_string());
        let db = Db::open_in_memory().expect("db");
        let config = EmbeddingConfig::local();
        let document = ingest_path(&db, Path::new(&path), &config, None, 0, 1)
            .await
            .expect("ingestion PDF");
        eprintln!(
            "PDF indexé : {} · {} extraits · {} page(s) · titre {:?}",
            document.name,
            document.chunk_count,
            document.pages.unwrap_or(0),
            document.title
        );
        assert_eq!(document.kind, "pdf");
        assert!(document.chunk_count >= 1);
        let hits = search(&db, &query, 5, &config).await.expect("recherche");
        for hit in &hits {
            eprintln!(
                "→ {} · page {:?} · {:?} · score {:.3} · {}",
                hit.name, hit.page, hit.section, hit.score, hit.origin
            );
        }
        assert!(!hits.is_empty(), "aucun passage pour « {query} »");
        assert!(hits.iter().any(|hit| hit.path == path));
    }
    #[test]
    fn validates_web_capture_urls_and_snapshot_paths() {
        assert_eq!(
            validate_web_url(" https://example.test/article?x=1 ").expect("url"),
            "https://example.test/article?x=1"
        );
        assert!(validate_web_url("file:///etc/passwd").is_err());
        assert!(validate_web_url("javascript:alert(1)").is_err());
        assert!(validate_web_url("").is_err());
        let first = web_snapshot_path(Path::new("/tmp/glm"), "https://example.test/a");
        let second = web_snapshot_path(Path::new("/tmp/glm"), "https://example.test/a");
        let other = web_snapshot_path(Path::new("/tmp/glm"), "https://example.test/b");
        assert_eq!(first, second);
        assert_ne!(first, other);
        assert!(first.starts_with("/tmp/glm/web-documents"));
        assert_eq!(first.extension().and_then(|v| v.to_str()), Some("md"));
    }

    #[test]
    fn embedding_single_flight_shares_lock_per_provider_model_hash() {
        let first = embed_flight("ollama:model-a:hash-1".into());
        let same = embed_flight("ollama:model-a:hash-1".into());
        let other = embed_flight("ollama:model-a:hash-2".into());
        assert!(Arc::ptr_eq(&first, &same));
        assert!(!Arc::ptr_eq(&first, &other));
    }
}
