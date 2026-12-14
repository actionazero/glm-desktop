//! Bibliothèque de documents : ingestion, chunks, embeddings et recherche
//! hybride (BM25 FTS5 + cosinus, fusion RRF).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use glm_memory::{
    cosine_similarity, local_embedding, reciprocal_rank_fusion, Db, Document, DocumentChunkDraft,
    DocumentChunkRow, DocumentHit, DocumentStats, LOCAL_EMBEDDING_MODEL,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

use crate::attachments;
use crate::secrets;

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
pub const SETTING_DIM: &str = "documents.embedDim";
pub const SETTING_QUOTA_MB: &str = "documents.quotaMb";
pub const SETTING_TOP_K: &str = "documents.topK";
pub const SETTING_INJECT: &str = "documents.inject";
/// Modèle d'embeddings Unsloth par défaut (384 dimensions).
pub const DEFAULT_UNSLOTH_EMBED_MODEL: &str = glm_llm::unsloth::DEFAULT_EMBEDDING_MODEL;
/// Dimension native du modèle Unsloth par défaut.
pub const DEFAULT_UNSLOTH_EMBED_DIM: usize = glm_llm::unsloth::DEFAULT_EMBEDDING_DIM;
/// Identifiant stable du provider Unsloth créé par l'UI.
pub const UNSLOTH_PROVIDER_ID: &str = "unsloth-local";

/// Configuration d'embedding résolue depuis les réglages et les providers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddingConfig {
    /// `ollama`, `openai`, `unsloth` ou `local`.
    pub provider: String,
    pub model: String,
    pub base_url: String,
    pub api_key: Option<String>,
    /// Provider SQLite associé (clé du trousseau, URL, nom).
    pub provider_id: Option<String>,
    /// Dimension annoncée par le modèle (384 pour Unsloth par défaut).
    pub dimensions: Option<usize>,
}

impl EmbeddingConfig {
    pub fn local() -> Self {
        Self {
            provider: "local".into(),
            model: LOCAL_EMBEDDING_MODEL.into(),
            base_url: String::new(),
            api_key: None,
            provider_id: None,
            dimensions: Some(glm_memory::LOCAL_EMBEDDING_DIM),
        }
    }

    /// Résout le provider/modèle : Unsloth Studio si un provider local
    /// Unsloth existe, sinon Ollama local, OpenAI-compatible avec la clé du
    /// provider (Secret Service), ou repli local explicite.
    pub fn load(db: &Db) -> Self {
        let configured = db
            .get_setting(SETTING_PROVIDER)
            .ok()
            .flatten()
            .filter(|value| !value.trim().is_empty());
        let explicit = configured.clone().unwrap_or_else(|| {
            let has_unsloth = db
                .list_providers()
                .unwrap_or_default()
                .iter()
                .any(|provider| provider.protocol == "unsloth" && provider.enabled);
            if has_unsloth {
                "unsloth".to_string()
            } else {
                "ollama".to_string()
            }
        });
        let model = db
            .get_setting(SETTING_MODEL)
            .ok()
            .flatten()
            .filter(|value| !value.trim().is_empty());
        let dimensions = db
            .get_setting(SETTING_DIM)
            .ok()
            .flatten()
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|value| *value > 0);
        let base_override = db
            .get_setting(SETTING_BASE_URL)
            .ok()
            .flatten()
            .filter(|value| !value.trim().is_empty());
        match explicit.as_str() {
            "local" => Self::local(),
            "unsloth" => Self::unsloth(db, model, dimensions, base_override),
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
                        providers.iter().find(|provider| {
                            provider.enabled
                                && provider.protocol != "ollama"
                                && provider.protocol != "unsloth"
                        })
                    });
                let model = model.unwrap_or_else(|| "text-embedding-3-small".to_string());
                match selected {
                    Some(provider) => Self {
                        provider: "openai".into(),
                        model,
                        base_url: provider.base_url.clone(),
                        api_key: secrets::load(&provider.id).ok().flatten(),
                        provider_id: Some(provider.id.clone()),
                        dimensions,
                    },
                    None => Self {
                        provider: "openai".into(),
                        model,
                        base_url: base_override
                            .unwrap_or_else(|| "https://api.openai.com".to_string()),
                        api_key: None,
                        provider_id: None,
                        dimensions,
                    },
                }
            }
            _ => {
                let model = model.unwrap_or_else(|| "nomic-embed-text".to_string());
                let base_url = base_override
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
                    provider_id: Some("ollama-local".into()),
                    dimensions,
                }
            }
        }
    }

    /// Résolution Unsloth : provider SQLite (`unsloth-local` ou le premier
    /// provider au protocole `unsloth`), sinon configuration virtuelle avec la
    /// clé du trousseau `unsloth-local`.
    fn unsloth(
        db: &Db,
        model: Option<String>,
        dimensions: Option<usize>,
        base_override: Option<String>,
    ) -> Self {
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
                    .find(|provider| provider.id == UNSLOTH_PROVIDER_ID)
            })
            .or_else(|| {
                providers
                    .iter()
                    .find(|provider| provider.protocol == "unsloth")
            });
        let provider_id = selected
            .map(|provider| provider.id.clone())
            .unwrap_or_else(|| UNSLOTH_PROVIDER_ID.to_string());
        let base_url = base_override
            .or_else(|| selected.map(|provider| provider.base_url.clone()))
            .unwrap_or_else(|| glm_llm::unsloth::DEFAULT_BASE_URL.to_string());
        Self {
            provider: "unsloth".into(),
            model: model.unwrap_or_else(|| DEFAULT_UNSLOTH_EMBED_MODEL.to_string()),
            base_url,
            api_key: secrets::load(&provider_id).ok().flatten(),
            provider_id: Some(provider_id),
            dimensions: Some(dimensions.unwrap_or(DEFAULT_UNSLOTH_EMBED_DIM)),
        }
    }
}

/// État de la configuration d'embeddings, exposé au doctor et aux réglages.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddingStatus {
    pub provider: String,
    pub model: String,
    pub base_url: String,
    pub provider_id: Option<String>,
    pub dimensions: Option<usize>,
    pub has_key: bool,
    /// Prêt pour un appel réel (configuration complète).
    pub ready: bool,
    pub error: Option<String>,
}

impl EmbeddingStatus {
    pub fn load(db: &Db) -> Self {
        let config = EmbeddingConfig::load(db);
        let mut error = None;
        if config.provider == "unsloth" {
            if config.api_key.is_none() {
                error = Some(format!(
                    "Clé API Unsloth absente : enregistrez-la dans Réglages → Connexions \
                     (compte « {} »).",
                    config.provider_id.as_deref().unwrap_or(UNSLOTH_PROVIDER_ID)
                ));
            } else if config.model.trim().is_empty() {
                error = Some("Modèle d'embeddings Unsloth non configuré.".into());
            }
        }
        Self {
            provider: config.provider.clone(),
            model: config.model.clone(),
            base_url: config.base_url.clone(),
            provider_id: config.provider_id.clone(),
            dimensions: config.dimensions,
            has_key: config.api_key.is_some(),
            ready: error.is_none(),
            error,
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
    /// Erreur bloquante (Unsloth : aucun repli silencieux).
    pub error: Option<String>,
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

fn cache_model(config: &EmbeddingConfig) -> &str {
    if config.provider == "local" {
        LOCAL_EMBEDDING_MODEL
    } else {
        config.model.as_str()
    }
}

/// Calcule les embeddings avec cache et batching.
///
/// - Unsloth : aucune bascule silencieuse. Un échec renvoie `error` et
///   l'ingestion/la recherche échouent avec un message actionnable.
/// - Ollama/OpenAI : l'ancien repli local déterministe reste disponible, mais
///   il est toujours signalé dans `warning` et `model`.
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
            error: None,
        };
    }

    let requested_model = cache_model(config).to_string();
    let mut vectors: Vec<Option<Vec<f32>>> = vec![None; items.len()];
    let mut cached = 0usize;
    let mut missing: Vec<usize> = Vec::new();
    for (index, (hash, _)) in items.iter().enumerate() {
        match db.embedding_cache_get(hash, &requested_model) {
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
            error: None,
        };
    }

    if config.provider != "local" {
        let mut provider_vectors: Vec<Option<Vec<f32>>> = vec![None; missing.len()];
        let mut failure = None;
        for (batch_number, batch) in missing.chunks(EMBED_BATCH).enumerate() {
            let texts: Vec<String> = batch.iter().map(|index| items[*index].1.clone()).collect();
            match provider_embed(config, &texts).await {
                Ok(batch_vectors) if batch_vectors.len() == texts.len() => {
                    for (position, vector) in batch_vectors.into_iter().enumerate() {
                        provider_vectors[batch_number * EMBED_BATCH + position] = Some(vector);
                    }
                }
                Ok(_) => {
                    failure =
                        Some("Le provider a renvoyé un nombre de vecteurs inattendu.".to_string());
                    break;
                }
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            }
        }
        if failure.is_none() {
            for (position, index) in missing.iter().enumerate() {
                let vector = provider_vectors[position].take().unwrap_or_default();
                let _ = db.embedding_cache_put(&items[*index].0, &requested_model, &vector);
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
                error: None,
            };
        }

        let failure = failure.unwrap_or_else(|| "erreur inconnue".to_string());
        if config.provider == "unsloth" {
            return EmbedOutcome {
                vectors: Vec::new(),
                model: requested_model,
                cached,
                computed: 0,
                warning: None,
                error: Some(format!(
                    "Embeddings Unsloth indisponibles (modèle « {} ») : {failure}",
                    config.model
                )),
            };
        }

        // Repli local complet (Ollama/OpenAI) : on recalcule le lot manquant
        // avec le modèle déterministe, en réutilisant son propre cache.
        let warning = format!(
            "Embeddings « {} » indisponibles ({failure}) : repli local « {LOCAL_EMBEDDING_MODEL} ».",
            config.model
        );
        let mut computed = 0usize;
        for index in missing {
            let (hash, text) = &items[index];
            let vector = match db.embedding_cache_get(hash, LOCAL_EMBEDDING_MODEL) {
                Ok(Some(vector)) => {
                    cached += 1;
                    vector
                }
                _ => {
                    let vector = local_embedding(text);
                    let _ = db.embedding_cache_put(hash, LOCAL_EMBEDDING_MODEL, &vector);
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
            error: None,
        };
    }

    let mut computed = 0usize;
    for index in missing {
        let (hash, text) = &items[index];
        let vector = local_embedding(text);
        let _ = db.embedding_cache_put(hash, LOCAL_EMBEDDING_MODEL, &vector);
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
        error: None,
    }
}

/// Appelle le provider d'embeddings (Unsloth, Ollama puis repli legacy, ou
/// OpenAI-compatible).
pub(crate) async fn provider_embed(
    config: &EmbeddingConfig,
    texts: &[String],
) -> Result<Vec<Vec<f32>>, String> {
    if config.provider == "local" {
        return Ok(texts.iter().map(|text| local_embedding(text)).collect());
    }
    if config.provider == "unsloth" {
        let provider =
            glm_llm::unsloth::UnslothProvider::new(&config.base_url, config.api_key.clone());
        return provider
            .embed_texts(&config.model, texts.to_vec())
            .await
            .map_err(|error| error.to_string());
    }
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

/// Vérifie réellement le moteur d'embeddings configuré et renvoie sa
/// dimension native. Utilisé par le doctor (CLI et UI).
pub async fn probe_embedding(db: &Db) -> Result<usize, String> {
    let config = EmbeddingConfig::load(db);
    if config.provider == "unsloth" && config.api_key.is_none() {
        return Err(format!(
            "Clé API Unsloth absente : enregistrez-la dans Réglages → Connexions              (compte « {} »).",
            config
                .provider_id
                .as_deref()
                .unwrap_or(UNSLOTH_PROVIDER_ID)
        ));
    }
    let vectors = provider_embed(&config, &["Vérification des embeddings.".to_string()]).await?;
    vectors
        .first()
        .map(Vec::len)
        .filter(|dimension| *dimension > 0)
        .ok_or_else(|| "Le provider n'a renvoyé aucun vecteur.".to_string())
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
    if let Some(error) = embeddings.error.as_deref() {
        db.fail_document(&document.id, error)
            .map_err(|failure| failure.to_string())?;
        return Err(error.to_string());
    }
    if embeddings.vectors.len() != chunks.len() {
        db.fail_document(&document.id, "Embeddings incomplets.")
            .map_err(|error| error.to_string())?;
        return Err("Embeddings incomplets : réessayez.".into());
    }
    if let Some(dimension) = embeddings.vectors.first().map(Vec::len) {
        if dimension > 0 {
            let _ = db.set_setting(SETTING_DIM, &dimension.to_string());
        }
    }

    let drafts: Vec<DocumentChunkDraft> = chunks
        .iter()
        .zip(embeddings.vectors.iter())
        .enumerate()
        .map(|(index, (chunk, vector))| DocumentChunkDraft {
            content: chunk.content.clone(),
            section: chunk.section.clone(),
            page: chunk.page,
            chars: chunk.content.chars().count() as u64,
            content_hash: items[index].0.clone(),
            embedding: Some(vector.clone()),
            embed_model: Some(embeddings.model.clone()),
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
pub async fn search(
    db: &Db,
    query: &str,
    top_k: u32,
    config: &EmbeddingConfig,
) -> Result<Vec<DocumentHit>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let hash = content_hash(query);
    let embedding = embed_hashed(db, config, &[(hash.clone(), query.to_string())]).await;
    if let Some(error) = embedding.error.as_deref() {
        return Err(format!(
            "Recherche sémantique indisponible : {error} La recherche lexicale seule \
             n'est pas utilisée pour ne pas masquer la panne ; corrigez le moteur \
             d'embeddings puis réessayez."
        ));
    }
    let mut query_vector = embedding
        .vectors
        .first()
        .cloned()
        .unwrap_or_else(|| local_embedding(query));
    let mut vector_model = embedding.model.clone();

    let candidates = (top_k.saturating_mul(4)).max(24);
    let fts = db
        .search_document_chunks_fts(query, candidates)
        .map_err(|error| error.to_string())?;
    let mut vectors = db
        .document_chunk_vectors(Some(&vector_model))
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
                .document_chunk_vectors(Some(&vector_model))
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
    Ok(hits)
}

/// Injecte les meilleurs passages dans le prompt système (option
/// `documents.inject`). Utilise BM25 pour rester synchrone et sans appel réseau
/// au moment de l'envoi du message.
pub fn prompt_passages(db: &Db, query: &str, limit: u32) -> Vec<DocumentChunkRow> {
    if !injection_enabled(db) {
        return Vec::new();
    }
    db.search_document_chunks_fts(query, limit)
        .unwrap_or_default()
}

pub fn injection_enabled(db: &Db) -> bool {
    db.get_setting(SETTING_INJECT)
        .ok()
        .flatten()
        .map(|value| value != "false")
        .unwrap_or(false)
}

/// Bloc de prompt citant fichier, page et section.
pub fn prompt_block(hits: &[DocumentChunkRow]) -> String {
    if hits.is_empty() {
        return String::new();
    }
    let mut block = String::from(
        "\n\nPassages de la bibliothèque de documents (cite le fichier et la page ou la section entre crochets quand tu t'appuies dessus) :\n",
    );
    for hit in hits {
        let location = location_label(hit.page, hit.section.as_deref());
        let excerpt: String = hit.content.replace('\n', " ").chars().take(700).collect();
        block.push_str(&format!("- [{} · {}] {}\n", hit.name, location, excerpt));
    }
    block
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

    #[test]
    fn unsloth_becomes_the_default_embedding_engine_when_configured() {
        let db = Db::open_in_memory().expect("db");
        db.save_provider(
            Some("unsloth-local"),
            "Unsloth Studio (local)",
            "unsloth",
            glm_llm::unsloth::DEFAULT_BASE_URL,
            true,
        )
        .expect("provider");
        let config = EmbeddingConfig::load(&db);
        assert_eq!(config.provider, "unsloth");
        assert_eq!(config.model, DEFAULT_UNSLOTH_EMBED_MODEL);
        assert_eq!(config.dimensions, Some(384));
        assert_eq!(config.provider_id.as_deref(), Some("unsloth-local"));
        assert_eq!(config.base_url, glm_llm::unsloth::DEFAULT_BASE_URL);
        assert_eq!(cache_model(&config), DEFAULT_UNSLOTH_EMBED_MODEL);
    }

    #[test]
    fn explicit_settings_override_the_detection() {
        let db = Db::open_in_memory().expect("db");
        db.save_provider(
            Some("unsloth-local"),
            "Unsloth Studio (local)",
            "unsloth",
            glm_llm::unsloth::DEFAULT_BASE_URL,
            true,
        )
        .expect("provider");
        db.set_setting(SETTING_PROVIDER, "local").expect("setting");
        assert_eq!(EmbeddingConfig::load(&db).provider, "local");

        db.set_setting(SETTING_PROVIDER, "unsloth")
            .expect("setting");
        db.set_setting(SETTING_MODEL, "sentence-transformers:unsloth/bge-m3")
            .expect("modèle");
        db.set_setting(SETTING_DIM, "1024").expect("dimension");
        let config = EmbeddingConfig::load(&db);
        assert_eq!(config.provider, "unsloth");
        assert_eq!(config.model, "sentence-transformers:unsloth/bge-m3");
        assert_eq!(config.dimensions, Some(1024));
    }

    #[test]
    fn unsloth_status_never_contains_a_secret() {
        let db = Db::open_in_memory().expect("db");
        let account = format!("unsloth-test-{}", uuid::Uuid::new_v4());
        db.save_provider(
            Some(&account),
            "Unsloth test",
            "unsloth",
            glm_llm::unsloth::DEFAULT_BASE_URL,
            true,
        )
        .expect("provider");
        db.set_setting(SETTING_PROVIDER, "unsloth")
            .expect("setting");
        let status = EmbeddingStatus::load(&db);
        assert_eq!(status.provider, "unsloth");
        assert_eq!(status.model, DEFAULT_UNSLOTH_EMBED_MODEL);
        assert_eq!(status.dimensions, Some(384));
        if !status.has_key {
            assert!(!status.ready);
            let text = serde_json::to_string(&status).expect("json");
            assert!(text.contains("Clé API Unsloth absente"));
            assert!(!text.contains("sk-"));
        }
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

    /// Test manuel réel des embeddings Unsloth sur une **copie** de base :
    ///
    /// ```text
    /// GLM_TEST_UNSLOTH=1 GLM_TEST_DB=/tmp/opencode/glm23/glm.db \
    ///   cargo test -p glm-desktop manual_unsloth_rag_roundtrip -- --ignored --nocapture
    /// ```
    ///
    /// La clé est lue dans le trousseau via `EmbeddingConfig::load` ; elle
    /// n'est jamais passée en argument ni affichée. Le document temporaire et
    /// ses vecteurs sont supprimés à la fin.
    #[tokio::test]
    #[ignore = "test manuel : GLM_TEST_UNSLOTH=1 et GLM_TEST_DB=<copie de base>"]
    async fn manual_unsloth_rag_roundtrip() {
        if std::env::var("GLM_TEST_UNSLOTH").as_deref() != Ok("1") {
            eprintln!("GLM_TEST_UNSLOTH absent : test ignoré.");
            return;
        }
        let db_path = std::env::var("GLM_TEST_DB").expect("GLM_TEST_DB");
        let db = Db::open(Path::new(&db_path)).expect("base de test");
        let config = EmbeddingConfig::load(&db);
        assert_eq!(config.provider, "unsloth", "moteur d'embeddings");
        assert!(
            config.api_key.is_some(),
            "clé API Unsloth absente du trousseau"
        );
        assert_eq!(
            config.model,
            "sentence-transformers:unsloth/bge-small-en-v1.5"
        );
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("quokka.txt");
        std::fs::write(
            &path,
            "# Quokka\n\nThe quokka is a small macropod from Rottnest Island, \
             Australia. It is often called the happiest animal in the world \
             because of its smiling face.\n\n# Ocelot\n\nThe ocelot is a wild \
             cat found in South America.",
        )
        .expect("écriture");
        let document = ingest_path(&db, &path, &config, None, 0, 1)
            .await
            .expect("ingestion Unsloth");
        eprintln!(
            "Document indexé : {} · {} extraits · modèle {:?}",
            document.name, document.chunk_count, document.embed_model
        );
        assert!(document.chunk_count >= 1);
        let hits = search(
            &db,
            "Which Australian marsupial is famous for smiling?",
            3,
            &config,
        )
        .await
        .expect("recherche sémantique");
        for hit in &hits {
            eprintln!(
                "→ {} · {:?} · score {:.3} · {}",
                hit.name, hit.section, hit.score, hit.origin
            );
        }
        assert!(
            hits.iter().any(|hit| hit.name == "quokka.txt"),
            "le document n'est pas retrouvé par la recherche sémantique"
        );
        db.delete_document(&document.id)
            .expect("nettoyage document");
    }
}
