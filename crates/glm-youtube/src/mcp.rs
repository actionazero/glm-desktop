//! Serveur MCP stdio `glm-youtube` : outils YouTube pour la boucle d'outils
//! GLM Desktop et tout client MCP externe.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde_json::{json, Value};

use crate::client::{Endpoints, TokenProvider, VideoMetadata, YoutubeClient};
use crate::error::YoutubeError;
use crate::oauth::{load_client, OAuthTokenProvider, SecretServiceStore, SecretStore};
use crate::quota::{DbQuotaStore, QuotaLimits};

/// État d'un upload lancé en arrière-plan.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadJob {
    pub upload_id: String,
    pub status: String,
    pub video_path: String,
    pub title: String,
    pub privacy_status: String,
    pub progress_pct: f64,
    pub uploaded_bytes: u64,
    pub total_bytes: u64,
    pub video_id: Option<String>,
    pub url: Option<String>,
    pub error: Option<String>,
    pub playlist_error: Option<String>,
    pub quota_warning: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

type UploadMap = Arc<Mutex<HashMap<String, UploadJob>>>;

/// Service YouTube partagé par le serveur MCP et ses tâches d'upload.
pub struct YoutubeService {
    db: Arc<glm_memory::Db>,
    store: Arc<dyn SecretStore>,
    endpoints: Endpoints,
    http: reqwest::Client,
    uploads: UploadMap,
}

impl YoutubeService {
    pub fn new(
        db: Arc<glm_memory::Db>,
        store: Arc<dyn SecretStore>,
        endpoints: Endpoints,
        http: reqwest::Client,
    ) -> Self {
        Self {
            db,
            store,
            endpoints,
            http,
            uploads: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn from_real(db: glm_memory::Db) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(format!("GLM-Desktop/{} (Linux)", glm_core::APP_VERSION))
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self::new(
            Arc::new(db),
            Arc::new(SecretServiceStore),
            Endpoints::default(),
            http,
        )
    }

    fn build_client(&self) -> Result<YoutubeClient, YoutubeError> {
        let client = load_client(self.store.as_ref())?;
        let provider: Arc<dyn TokenProvider> = Arc::new(OAuthTokenProvider::new(
            self.http.clone(),
            client,
            self.store.clone(),
        ));
        let quota_store = Arc::new(DbQuotaStore::new(self.db.clone()));
        let limits = QuotaLimits::load_from_db(&self.db);
        Ok(YoutubeClient::new(
            self.http.clone(),
            self.endpoints.clone(),
            provider,
            quota_store,
            limits,
        ))
    }

    fn update_upload<F>(&self, upload_id: &str, update: F)
    where
        F: FnOnce(&mut UploadJob),
    {
        if let Ok(mut jobs) = self.uploads.lock() {
            if let Some(job) = jobs.get_mut(upload_id) {
                update(job);
                job.updated_at = glm_memory::now_ms();
            }
        }
    }

    fn upload_snapshot(&self, upload_id: &str) -> Result<UploadJob, YoutubeError> {
        self.uploads
            .lock()
            .map_err(|error| YoutubeError::Upload(error.to_string()))?
            .get(upload_id)
            .cloned()
            .ok_or_else(|| YoutubeError::InvalidInput(format!("upload_id inconnu : {upload_id}")))
    }

    async fn call_tool(
        self: &Arc<Self>,
        name: &str,
        arguments: &Value,
    ) -> Result<String, YoutubeError> {
        match name {
            "youtube_channel_info" => {
                let client = self.build_client()?;
                let response = client.channels_list_mine().await?;
                Ok(format_response(response.data, response.quota_warning))
            }
            "youtube_list_videos" => {
                let max_results = arguments
                    .get("max_results")
                    .and_then(Value::as_u64)
                    .unwrap_or(10)
                    .clamp(1, 50) as u32;
                let client = self.build_client()?;
                let mut warnings: Vec<Option<String>> = Vec::new();
                let channel = client.channels_list_mine().await?;
                warnings.push(channel.quota_warning);
                let uploads = channel
                    .data
                    .pointer("/items/0/contentDetails/relatedPlaylists/uploads")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let mut videos = json!([]);
                if let Some(uploads) = uploads {
                    let items = client.playlist_items_list(&uploads, max_results).await?;
                    warnings.push(items.quota_warning);
                    let ids: Vec<String> = items
                        .data
                        .get("items")
                        .and_then(Value::as_array)
                        .map(|items| {
                            items
                                .iter()
                                .filter_map(|item| {
                                    item.pointer("/snippet/resourceId/videoId")
                                        .and_then(Value::as_str)
                                        .map(str::to_string)
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    if !ids.is_empty() {
                        let details = client.videos_list(&ids).await?;
                        warnings.push(details.quota_warning);
                        videos = details
                            .data
                            .get("items")
                            .cloned()
                            .unwrap_or_else(|| json!([]));
                    }
                }
                let data = json!({ "channel": channel.data, "videos": videos });
                Ok(format_response(data, join_warnings(&warnings)))
            }
            "youtube_search" => {
                let query = required_str(arguments, "query")?;
                let max_results = arguments
                    .get("max_results")
                    .and_then(Value::as_u64)
                    .unwrap_or(10)
                    .clamp(1, 50) as u32;
                let client = self.build_client()?;
                let response = client.search_list(query, max_results).await?;
                Ok(format_response(response.data, response.quota_warning))
            }
            "youtube_upload_video" => self.tool_upload_video(arguments),
            "youtube_upload_status" => {
                let upload_id = required_str(arguments, "upload_id")?;
                let job = self.upload_snapshot(upload_id)?;
                Ok(serde_json::to_string_pretty(&job)?)
            }
            "youtube_update_video" => {
                let video_id = required_str(arguments, "video_id")?;
                let privacy_status = optional_str(arguments, "privacy_status");
                let publish_at = optional_str(arguments, "publish_at");
                guard_publication(privacy_status, publish_at, arguments)?;
                let mut snippet = serde_json::Map::new();
                if let Some(title) = optional_str(arguments, "title") {
                    snippet.insert("title".into(), json!(title));
                }
                if let Some(description) = optional_str(arguments, "description") {
                    snippet.insert("description".into(), json!(description));
                }
                if let Some(tags) = arguments.get("tags") {
                    snippet.insert("tags".into(), json!(string_list(tags)?));
                }
                if let Some(category_id) = optional_str(arguments, "category_id") {
                    snippet.insert("categoryId".into(), json!(category_id));
                }
                if let Some(language) = optional_str(arguments, "language") {
                    snippet.insert("defaultLanguage".into(), json!(language));
                }
                let mut status = serde_json::Map::new();
                if let Some(privacy) = privacy_status {
                    status.insert("privacyStatus".into(), json!(privacy));
                }
                if let Some(publish_at) = publish_at {
                    status.insert("privacyStatus".into(), json!("private"));
                    status.insert("publishAt".into(), json!(publish_at));
                }
                if snippet.is_empty() && status.is_empty() {
                    return Err(YoutubeError::InvalidInput(
                        "youtube_update_video : aucun champ à mettre à jour".to_string(),
                    ));
                }
                let mut body = serde_json::Map::new();
                body.insert("id".into(), json!(video_id));
                if !snippet.is_empty() {
                    body.insert("snippet".into(), Value::Object(snippet));
                }
                if !status.is_empty() {
                    body.insert("status".into(), Value::Object(status));
                }
                let client = self.build_client()?;
                let response = client.videos_update(Value::Object(body)).await?;
                Ok(format_response(response.data, response.quota_warning))
            }
            "youtube_set_thumbnail" => {
                let video_id = required_str(arguments, "video_id")?;
                let image_path = required_str(arguments, "image_path")?;
                ensure_file(image_path, "image_path")?;
                let client = self.build_client()?;
                let response = client
                    .thumbnails_set(video_id, Path::new(image_path))
                    .await?;
                Ok(format_response(response.data, response.quota_warning))
            }
            "youtube_playlist_create" => {
                let title = required_str(arguments, "title")?;
                let description = optional_str(arguments, "description").unwrap_or("");
                let privacy_status = optional_str(arguments, "privacy_status").unwrap_or("private");
                let client = self.build_client()?;
                let response = client
                    .playlists_insert(title, description, privacy_status)
                    .await?;
                Ok(format_response(response.data, response.quota_warning))
            }
            "youtube_playlist_add" => {
                let playlist_id = required_str(arguments, "playlist_id")?;
                let video_id = required_str(arguments, "video_id")?;
                let position = arguments.get("position").and_then(Value::as_u64);
                let client = self.build_client()?;
                let response = client
                    .playlist_items_insert(playlist_id, video_id, position)
                    .await?;
                Ok(format_response(response.data, response.quota_warning))
            }
            "youtube_list_comments" => {
                let video_id = required_str(arguments, "video_id")?;
                let max_results = arguments
                    .get("max_results")
                    .and_then(Value::as_u64)
                    .unwrap_or(20)
                    .clamp(1, 100) as u32;
                let client = self.build_client()?;
                let response = client.comment_threads_list(video_id, max_results).await?;
                Ok(format_response(response.data, response.quota_warning))
            }
            "youtube_delete_comment" => {
                let comment_id = required_str(arguments, "comment_id")?;
                let client = self.build_client()?;
                let response = client.comments_delete(comment_id).await?;
                Ok(format_response(response.data, response.quota_warning))
            }
            "youtube_reply_comment" => {
                let parent_id = required_str(arguments, "parent_id")?;
                let text = required_str(arguments, "text")?;
                let client = self.build_client()?;
                let response = client.comments_insert(parent_id, text).await?;
                Ok(format_response(response.data, response.quota_warning))
            }
            "youtube_moderate_comment" => {
                let comment_id = required_str(arguments, "comment_id")?;
                let moderation_status = required_str(arguments, "moderation_status")?;
                let client = self.build_client()?;
                let response = client
                    .comments_set_moderation_status(&[comment_id.to_string()], moderation_status)
                    .await?;
                Ok(format_response(response.data, response.quota_warning))
            }
            "youtube_analytics_report" => {
                let metrics = required_str(arguments, "metrics")?;
                let dimensions = optional_str(arguments, "dimensions").unwrap_or("");
                let start_date = required_str(arguments, "start_date")?;
                let end_date = required_str(arguments, "end_date")?;
                let video_id = optional_str(arguments, "video_id");
                let client = self.build_client()?;
                let response = client
                    .analytics_report(metrics, dimensions, start_date, end_date, video_id)
                    .await?;
                Ok(format_response(response.data, response.quota_warning))
            }
            "youtube_upload_captions" => {
                let video_id = required_str(arguments, "video_id")?;
                let srt_path = required_str(arguments, "srt_path")?;
                let language = required_str(arguments, "language")?;
                let name = optional_str(arguments, "name").unwrap_or(language);
                ensure_file(srt_path, "srt_path")?;
                let client = self.build_client()?;
                let response = client
                    .captions_insert(video_id, language, name, Path::new(srt_path))
                    .await?;
                Ok(format_response(response.data, response.quota_warning))
            }
            other => Err(YoutubeError::InvalidInput(format!(
                "outil YouTube inconnu : {other}"
            ))),
        }
    }

    fn tool_upload_video(self: &Arc<Self>, arguments: &Value) -> Result<String, YoutubeError> {
        let video_path = required_str(arguments, "video_path")?;
        let total_bytes = ensure_file(video_path, "video_path")?;
        let title = required_str(arguments, "title")?;
        let description = optional_str(arguments, "description").unwrap_or("");
        let tags = arguments
            .get("tags")
            .map(string_list)
            .transpose()?
            .unwrap_or_default();
        let privacy_status = optional_str(arguments, "privacy_status").unwrap_or("private");
        let publish_at = optional_str(arguments, "publish_at");
        guard_publication(Some(privacy_status), publish_at, arguments)?;
        let metadata = VideoMetadata {
            title: title.to_string(),
            description: description.to_string(),
            tags,
            category_id: optional_str(arguments, "category_id")
                .unwrap_or("22")
                .to_string(),
            language: optional_str(arguments, "language").map(str::to_string),
            privacy_status: privacy_status.to_string(),
            publish_at: publish_at.map(str::to_string),
            notify_subscribers: arguments
                .get("notify_subscribers")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        };
        metadata.validate()?;
        let playlist_id = optional_str(arguments, "playlist_id").map(str::to_string);
        let upload_id = uuid::Uuid::new_v4().to_string();
        let now = glm_memory::now_ms();
        let job = UploadJob {
            upload_id: upload_id.clone(),
            status: "queued".to_string(),
            video_path: video_path.to_string(),
            title: metadata.title.clone(),
            privacy_status: metadata.privacy_status.clone(),
            progress_pct: 0.0,
            uploaded_bytes: 0,
            total_bytes,
            video_id: None,
            url: None,
            error: None,
            playlist_error: None,
            quota_warning: None,
            created_at: now,
            updated_at: now,
        };
        self.uploads
            .lock()
            .map_err(|error| YoutubeError::Upload(error.to_string()))?
            .insert(upload_id.clone(), job.clone());
        let service = self.clone();
        let upload_id_for_task = upload_id.clone();
        let path = PathBuf::from(video_path);
        tokio::spawn(async move {
            service.update_upload(&upload_id_for_task, |job| job.status = "uploading".into());
            let result = upload_job_task(
                &service,
                &upload_id_for_task,
                &path,
                &metadata,
                playlist_id.as_deref(),
                total_bytes,
            )
            .await;
            if let Err(error) = result {
                service.update_upload(&upload_id_for_task, |job| {
                    job.status = "failed".into();
                    job.error = Some(error.to_string());
                });
            }
        });
        Ok(serde_json::to_string_pretty(&job)?)
    }
}

async fn upload_job_task(
    service: &Arc<YoutubeService>,
    upload_id: &str,
    path: &Path,
    metadata: &VideoMetadata,
    playlist_id: Option<&str>,
    total_bytes: u64,
) -> Result<(), YoutubeError> {
    let client = service.build_client()?;
    let mime = video_mime(path);
    let uploads = service.uploads.clone();
    let upload_id_owned = upload_id.to_string();
    let response = client
        .upload_file(path, metadata, mime, |done, total| {
            if let Ok(mut jobs) = uploads.lock() {
                if let Some(job) = jobs.get_mut(&upload_id_owned) {
                    job.uploaded_bytes = done;
                    job.total_bytes = total.max(1);
                    job.progress_pct =
                        (done as f64 * 100.0 / total.max(1) as f64).clamp(0.0, 100.0);
                    job.updated_at = glm_memory::now_ms();
                }
            }
        })
        .await?;
    let video_id = response
        .data
        .get("id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| YoutubeError::Upload("réponse YouTube sans identifiant vidéo".into()))?;
    let mut playlist_error = None;
    let mut quota_warning = response.quota_warning;
    if let Some(playlist_id) = playlist_id {
        match client
            .playlist_items_insert(playlist_id, &video_id, None)
            .await
        {
            Ok(playlist) => {
                if let Some(warning) = playlist.quota_warning {
                    quota_warning = join_warnings(&[quota_warning, Some(warning)]);
                }
            }
            Err(error) => playlist_error = Some(error.to_string()),
        }
    }
    let url = format!("https://youtu.be/{video_id}");
    service.update_upload(upload_id, |job| {
        job.status = "done".into();
        job.progress_pct = 100.0;
        job.uploaded_bytes = total_bytes;
        job.video_id = Some(video_id);
        job.url = Some(url);
        job.playlist_error = playlist_error;
        job.quota_warning = quota_warning;
    });
    Ok(())
}

fn video_mime(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .as_deref()
    {
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        _ => "video/mp4",
    }
}

fn required_str<'a>(arguments: &'a Value, key: &str) -> Result<&'a str, YoutubeError> {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| YoutubeError::InvalidInput(format!("paramètre « {key} » manquant")))
}

fn optional_str<'a>(arguments: &'a Value, key: &str) -> Option<&'a str> {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn string_list(value: &Value) -> Result<Vec<String>, YoutubeError> {
    match value {
        Value::Array(items) => Ok(items
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(str::to_string)
            .collect()),
        Value::String(raw) => Ok(raw
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(str::to_string)
            .collect()),
        Value::Null => Ok(Vec::new()),
        _ => Err(YoutubeError::InvalidInput(
            "tags doit être une liste de chaînes".to_string(),
        )),
    }
}

fn ensure_file(path: &str, key: &str) -> Result<u64, YoutubeError> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| YoutubeError::InvalidInput(format!("{key} illisible : {error}")))?;
    if !metadata.is_file() {
        return Err(YoutubeError::InvalidInput(format!(
            "{key} n'est pas un fichier : {path}"
        )));
    }
    if metadata.len() == 0 {
        return Err(YoutubeError::InvalidInput(format!(
            "{key} est vide : {path}"
        )));
    }
    Ok(metadata.len())
}

fn guard_publication(
    privacy_status: Option<&str>,
    publish_at: Option<&str>,
    arguments: &Value,
) -> Result<(), YoutubeError> {
    let confirmed = arguments
        .get("confirmed_by_user")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let wants_public = privacy_status == Some("public");
    let scheduled = publish_at.is_some();
    if (wants_public || scheduled) && !confirmed {
        return Err(YoutubeError::InvalidInput(
            "publication publique ou planifiée refusée sans confirmation : demandez d'abord confirmation explicite à l'utilisateur dans le chat, puis rappelez l'outil avec confirmed_by_user=true"
                .to_string(),
        ));
    }
    Ok(())
}

fn join_warnings(warnings: &[Option<String>]) -> Option<String> {
    let joined = warnings
        .iter()
        .flatten()
        .cloned()
        .collect::<Vec<_>>()
        .join(" ; ");
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

fn format_response(data: Value, quota_warning: Option<String>) -> String {
    let mut text = serde_json::to_string_pretty(&data).unwrap_or_else(|_| data.to_string());
    if let Some(warning) = quota_warning {
        text.push('\n');
        text.push_str(&warning);
    }
    text
}

/// Définitions `tools/list` du serveur MCP YouTube.
pub fn tool_definitions() -> Value {
    json!([
        {
            "name": "youtube_channel_info",
            "description": "Renvoie la chaîne YouTube connectée (identifiant, titre, uploads). Lecture seule.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "youtube_list_videos",
            "description": "Liste les vidéos de la chaîne connectée (playlist uploads + détails).",
            "inputSchema": {
                "type": "object",
                "properties": { "max_results": { "type": "integer", "minimum": 1, "maximum": 50 } }
            }
        },
        {
            "name": "youtube_search",
            "description": "Recherche des vidéos YouTube. Coûte 100 unités et utilise le bucket séparé de 100 appels/jour : à utiliser avec parcimonie.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "max_results": { "type": "integer", "minimum": 1, "maximum": 50 }
                },
                "required": ["query"]
            }
        },
        {
            "name": "youtube_upload_video",
            "description": "Démarre un upload resumable en arrière-plan et renvoie immédiatement upload_id. Défaut private ; public ou publish_at exigent confirmed_by_user=true après confirmation explicite dans le chat.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "video_path": { "type": "string" },
                    "title": { "type": "string" },
                    "description": { "type": "string" },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "category_id": { "type": "string" },
                    "language": { "type": "string" },
                    "privacy_status": { "type": "string", "enum": ["private", "unlisted", "public"] },
                    "publish_at": { "type": "string", "description": "RFC 3339, exige private et confirmed_by_user" },
                    "playlist_id": { "type": "string" },
                    "notify_subscribers": { "type": "boolean" },
                    "confirmed_by_user": { "type": "boolean" }
                },
                "required": ["video_path", "title"]
            }
        },
        {
            "name": "youtube_upload_status",
            "description": "Renvoie la progression et le résultat d'un upload lancé par youtube_upload_video.",
            "inputSchema": {
                "type": "object",
                "properties": { "upload_id": { "type": "string" } },
                "required": ["upload_id"]
            }
        },
        {
            "name": "youtube_update_video",
            "description": "Met à jour titre, description, tags, catégorie, langue ou statut d'une vidéo. public/publish_at exigent confirmed_by_user=true.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "video_id": { "type": "string" },
                    "title": { "type": "string" },
                    "description": { "type": "string" },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "category_id": { "type": "string" },
                    "language": { "type": "string" },
                    "privacy_status": { "type": "string", "enum": ["private", "unlisted", "public"] },
                    "publish_at": { "type": "string" },
                    "confirmed_by_user": { "type": "boolean" }
                },
                "required": ["video_id"]
            }
        },
        {
            "name": "youtube_set_thumbnail",
            "description": "Définit la miniature d'une vidéo à partir d'une image PNG/JPEG locale.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "video_id": { "type": "string" },
                    "image_path": { "type": "string" }
                },
                "required": ["video_id", "image_path"]
            }
        },
        {
            "name": "youtube_playlist_create",
            "description": "Crée une playlist sur la chaîne connectée (privée par défaut).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "description": { "type": "string" },
                    "privacy_status": { "type": "string", "enum": ["private", "unlisted", "public"] }
                },
                "required": ["title"]
            }
        },
        {
            "name": "youtube_playlist_add",
            "description": "Ajoute une vidéo à une playlist.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "playlist_id": { "type": "string" },
                    "video_id": { "type": "string" },
                    "position": { "type": "integer", "minimum": 0 }
                },
                "required": ["playlist_id", "video_id"]
            }
        },
        {
            "name": "youtube_list_comments",
            "description": "Liste les fils de commentaires d'une vidéo.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "video_id": { "type": "string" },
                    "max_results": { "type": "integer", "minimum": 1, "maximum": 100 }
                },
                "required": ["video_id"]
            }
        },
        {
            "name": "youtube_delete_comment",
            "description": "Supprime un commentaire ou une réponse (commentaires.delete).",
            "inputSchema": {
                "type": "object",
                "properties": { "comment_id": { "type": "string" } },
                "required": ["comment_id"]
            }
        },
        {
            "name": "youtube_reply_comment",
            "description": "Répond à un commentaire ou à un fil de commentaires.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "parent_id": { "type": "string" },
                    "text": { "type": "string" }
                },
                "required": ["parent_id", "text"]
            }
        },
        {
            "name": "youtube_moderate_comment",
            "description": "Modère un commentaire : heldForReview, published ou rejected.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "comment_id": { "type": "string" },
                    "moderation_status": { "type": "string", "enum": ["heldForReview", "published", "rejected"] }
                },
                "required": ["comment_id", "moderation_status"]
            }
        },
        {
            "name": "youtube_analytics_report",
            "description": "Interroge YouTube Analytics (ids=channel==MINE) : métriques, dimensions, dates et filtre vidéo optionnel.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "metrics": { "type": "string" },
                    "dimensions": { "type": "string" },
                    "start_date": { "type": "string" },
                    "end_date": { "type": "string" },
                    "video_id": { "type": "string" }
                },
                "required": ["metrics", "start_date", "end_date"]
            }
        },
        {
            "name": "youtube_upload_captions",
            "description": "Envoie des sous-titres SRT pour une vidéo (scope upload).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "video_id": { "type": "string" },
                    "srt_path": { "type": "string" },
                    "language": { "type": "string" },
                    "name": { "type": "string" }
                },
                "required": ["video_id", "srt_path", "language"]
            }
        }
    ])
}

/// Traite un message JSON-RPC MCP ; `None` pour une notification.
pub async fn handle_request(service: &Arc<YoutubeService>, request: &Value) -> Option<Value> {
    let id = request.get("id")?.clone();
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
    let outcome: Result<Value, (i64, String)> = match method {
        "initialize" => {
            let requested = params.get("protocolVersion").and_then(Value::as_str);
            Ok(json!({
                "protocolVersion": glm_mcp::negotiate_protocol_version(requested),
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false },
                    "prompts": { "listChanged": false }
                },
                "serverInfo": { "name": "glm-youtube", "version": glm_core::APP_VERSION },
                "instructions": "Outils YouTube GLM Desktop : lecture chaîne/vidéos/analytics, publication privée par défaut avec confirmation explicite requise pour public/publish_at, upload resumable non bloquant."
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "resources/list" => Ok(json!({ "resources": [] })),
        "prompts/list" => Ok(json!({ "prompts": [] })),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(json!({
                    "jsonrpc": "2.0", "id": id,
                    "error": { "code": -32602, "message": "nom d'outil manquant" }
                }));
            };
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match service.call_tool(name, &arguments).await {
                Ok(text) => Ok(json!({
                    "content": [{ "type": "text", "text": text }],
                    "isError": false
                })),
                Err(error) => Ok(json!({
                    "content": [{ "type": "text", "text": error.to_string() }],
                    "isError": true
                })),
            }
        }
        other => Err((-32601, format!("méthode inconnue : {other}"))),
    };
    Some(match outcome {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => json!({
            "jsonrpc": "2.0", "id": id,
            "error": { "code": code, "message": message }
        }),
    })
}

/// Sert le protocole MCP sur stdin/stdout jusqu'à la fermeture du flux.
pub fn serve_stdio(db: glm_memory::Db) -> Result<(), YoutubeError> {
    let service = Arc::new(YoutubeService::from_real(db));
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|error| YoutubeError::InvalidInput(format!("runtime MCP : {error}")))?;
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(request) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(response) = runtime.block_on(handle_request(&service, &request)) {
            writeln!(stdout, "{}", serde_json::to_string(&response)?)?;
            stdout.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oauth::{
        MemorySecretStore, OAuthClient, StoredAccessToken, ACCOUNT_ACCESS, ACCOUNT_CLIENT,
        ACCOUNT_REFRESH, DEFAULT_SCOPES,
    };
    use crate::quota::MemoryQuotaStore; // pour compléter les imports via Arc<Db>
    use serde_json::json;
    use wiremock::matchers::{body_string_contains, header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn setup_service(server: &MockServer) -> (Arc<YoutubeService>, Arc<MemorySecretStore>) {
        let store = Arc::new(MemorySecretStore::new());
        let client = OAuthClient {
            client_id: "cid-test".into(),
            client_secret: Some("secret-test".into()),
            auth_uri: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_uri: "https://oauth2.googleapis.com/token".into(),
        };
        store
            .set(
                ACCOUNT_CLIENT,
                &serde_json::to_string(&client).expect("client json"),
            )
            .expect("client");
        store.set(ACCOUNT_REFRESH, "refresh-test").expect("refresh");
        store
            .set(
                ACCOUNT_ACCESS,
                &serde_json::to_string(&StoredAccessToken {
                    access_token: "access-test".into(),
                    expires_at_ms: glm_memory::now_ms() + 3_600_000,
                    scopes: DEFAULT_SCOPES.iter().map(|s| s.to_string()).collect(),
                })
                .expect("access json"),
            )
            .expect("access");
        let db = Arc::new(glm_memory::Db::open_in_memory().expect("db"));
        let endpoints = Endpoints {
            data_api: format!("{}/youtube/v3", server.uri()),
            upload_api: format!("{}/upload/youtube/v3", server.uri()),
            analytics_api: format!("{}/v2", server.uri()),
        };
        let service = Arc::new(YoutubeService::new(
            db,
            store.clone(),
            endpoints,
            reqwest::Client::new(),
        ));
        (service, store)
    }

    fn call_response(response: &Value) -> (String, bool) {
        let text = response
            .pointer("/result/content/0/text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let is_error = response
            .pointer("/result/isError")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        (text, is_error)
    }

    #[tokio::test]
    async fn initializes_and_lists_tools() {
        let server = MockServer::start().await;
        let (service, _) = setup_service(&server);
        let init = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
        )
        .await
        .expect("init");
        assert_eq!(init["result"]["serverInfo"]["name"], "glm-youtube");
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        let tools = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        )
        .await
        .expect("tools");
        let names: Vec<&str> = tools["result"]["tools"]
            .as_array()
            .expect("array")
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        for expected in [
            "youtube_channel_info",
            "youtube_list_videos",
            "youtube_search",
            "youtube_upload_video",
            "youtube_upload_status",
            "youtube_update_video",
            "youtube_set_thumbnail",
            "youtube_playlist_create",
            "youtube_playlist_add",
            "youtube_list_comments",
            "youtube_delete_comment",
            "youtube_reply_comment",
            "youtube_moderate_comment",
            "youtube_analytics_report",
            "youtube_upload_captions",
        ] {
            assert!(names.contains(&expected), "outil manquant : {expected}");
        }
    }

    #[tokio::test]
    async fn channel_list_search_and_analytics_hit_mocked_api() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/youtube/v3/channels"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "items": [{"id":"UC1","snippet":{"title":"Chaîne"},"contentDetails":{"relatedPlaylists":{"uploads":"UU1"}}}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/youtube/v3/playlistItems"))
            .and(query_param("playlistId", "UU1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "items": [{"snippet":{"resourceId":{"videoId":"v1"}}}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/youtube/v3/videos"))
            .and(query_param("id", "v1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "items": [{"id":"v1","snippet":{"title":"Vidéo 1"}}]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/youtube/v3/search"))
            .and(query_param("q", "rust"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"items":[{"id":{"videoId":"v2"}}]})),
            )
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/v2/reports"))
            .and(query_param("metrics", "views"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"rows":[[42]]})))
            .mount(&server)
            .await;
        let (service, _) = setup_service(&server);
        for (tool, args, expected) in [
            ("youtube_channel_info", json!({}), "UC1"),
            ("youtube_list_videos", json!({"max_results": 5}), "Vidéo 1"),
            ("youtube_search", json!({"query":"rust"}), "v2"),
            (
                "youtube_analytics_report",
                json!({"metrics":"views","dimensions":"day","start_date":"2026-12-01","end_date":"2026-12-17"}),
                "42",
            ),
        ] {
            let response = handle_request(
                &service,
                &json!({"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":tool,"arguments":args}}),
            )
            .await
            .expect("response");
            let (text, is_error) = call_response(&response);
            assert!(!is_error, "{tool}: {text}");
            assert!(text.contains(expected), "{tool}: {text}");
        }
    }

    #[tokio::test]
    async fn publication_tools_and_guards_work_against_mocked_api() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/youtube/v3/videos"))
            .and(body_string_contains("vid-1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"vid-1"})))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/upload/youtube/v3/thumbnails/set"))
            .and(query_param("videoId", "vid-1"))
            .and(header("content-type", "image/png"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"items":[{"default":{}}]})),
            )
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/youtube/v3/playlists"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"PL1"})))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/youtube/v3/playlistItems"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"PLI1"})))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/youtube/v3/commentThreads"))
            .and(query_param("videoId", "vid-1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items":[{"id":"C1"}]})))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/youtube/v3/comments"))
            .and(body_string_contains("parentId"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"reply-1"})))
            .mount(&server)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/youtube/v3/comments"))
            .and(query_param("id", "C1"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/youtube/v3/comments/setModerationStatus"))
            .and(query_param("moderationStatus", "heldForReview"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/upload/youtube/v3/captions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"cap-1"})))
            .mount(&server)
            .await;
        let (service, _) = setup_service(&server);
        let temp = tempfile::tempdir().expect("tempdir");
        let image = temp.path().join("thumb.png");
        std::fs::write(&image, b"\x89PNG\r\n\x1a\n").expect("image");
        let srt = temp.path().join("subs.srt");
        std::fs::write(&srt, "1\n00:00:00,000 --> 00:00:01,000\nBonjour\n").expect("srt");

        let blocked = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"youtube_update_video","arguments":{"video_id":"vid-1","privacy_status":"public"}}}),
        )
        .await
        .expect("blocked");
        let (text, is_error) = call_response(&blocked);
        assert!(is_error);
        assert!(text.contains("confirmed_by_user"));

        let calls = vec![
            (
                "youtube_update_video",
                json!({"video_id":"vid-1","title":"Nouveau titre","privacy_status":"public","confirmed_by_user":true}),
                "vid-1",
            ),
            (
                "youtube_set_thumbnail",
                json!({"video_id":"vid-1","image_path":image}),
                "default",
            ),
            (
                "youtube_playlist_create",
                json!({"title":"Playlist test"}),
                "PL1",
            ),
            (
                "youtube_playlist_add",
                json!({"playlist_id":"PL1","video_id":"vid-1"}),
                "PLI1",
            ),
            ("youtube_list_comments", json!({"video_id":"vid-1"}), "C1"),
            ("youtube_delete_comment", json!({"comment_id":"C1"}), "{}"),
            (
                "youtube_reply_comment",
                json!({"parent_id":"C1","text":"Merci !"}),
                "reply-1",
            ),
            (
                "youtube_moderate_comment",
                json!({"comment_id":"C1","moderation_status":"heldForReview"}),
                "{}",
            ),
            (
                "youtube_upload_captions",
                json!({"video_id":"vid-1","srt_path":srt,"language":"fr"}),
                "cap-1",
            ),
        ];
        for (index, (tool, args, expected)) in calls.into_iter().enumerate() {
            let response = handle_request(
                &service,
                &json!({"jsonrpc":"2.0","id":100+index,"method":"tools/call","params":{"name":tool,"arguments":args}}),
            )
            .await
            .expect("response");
            let (text, is_error) = call_response(&response);
            assert!(!is_error, "{tool}: {text}");
            assert!(text.contains(expected), "{tool}: {text}");
        }
    }

    #[tokio::test]
    async fn upload_video_is_non_blocking_and_guard_blocks_public_without_confirmation() {
        let server = MockServer::start().await;
        let location = format!("{}/upload/session/up1", server.uri());
        let location_value = location.clone();
        Mock::given(method("POST"))
            .and(path("/upload/youtube/v3/videos"))
            .and(query_param("uploadType", "resumable"))
            .respond_with(
                ResponseTemplate::new(200).insert_header("location", location_value.as_str()),
            )
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path("/upload/session/up1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"new-video"})))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/youtube/v3/playlistItems"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"PLI2"})))
            .mount(&server)
            .await;
        let (service, _) = setup_service(&server);
        let temp = tempfile::tempdir().expect("tempdir");
        let video = temp.path().join("clip.mp4");
        std::fs::write(&video, b"0123456789abcdef").expect("video");

        let blocked = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"youtube_upload_video","arguments":{"video_path":video,"title":"Test","privacy_status":"public"}}}),
        )
        .await
        .expect("blocked");
        let (text, is_error) = call_response(&blocked);
        assert!(is_error);
        assert!(text.contains("confirmation"));

        let scheduled = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"youtube_upload_video","arguments":{"video_path":video,"title":"Test","publish_at":"2026-12-18T10:00:00Z"}}}),
        )
        .await
        .expect("scheduled");
        let (text, is_error) = call_response(&scheduled);
        assert!(is_error);
        assert!(text.contains("confirmation"));

        let start = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"youtube_upload_video","arguments":{"video_path":video,"title":"Test privé","privacy_status":"private","playlist_id":"PL1"}}}),
        )
        .await
        .expect("start");
        let (text, is_error) = call_response(&start);
        assert!(!is_error, "{text}");
        let started: Value = serde_json::from_str(&text).expect("json");
        let upload_id = started["uploadId"].as_str().expect("uploadId").to_string();
        assert_eq!(started["status"], "queued");

        let mut job = started;
        for _ in 0..100 {
            let status = handle_request(
                &service,
                &json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"youtube_upload_status","arguments":{"upload_id":upload_id}}}),
            )
            .await
            .expect("status");
            let (status_text, status_error) = call_response(&status);
            assert!(!status_error, "{status_text}");
            job = serde_json::from_str(&status_text).expect("job json");
            if job["status"] == "done" || job["status"] == "failed" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(job["status"], "done", "{job}");
        assert_eq!(job["videoId"], "new-video");
        assert_eq!(job["url"], "https://youtu.be/new-video");
        assert_eq!(job["progressPct"], 100.0);
        assert!(!job["playlistError"].is_string(), "{job}");
    }

    #[tokio::test]
    async fn status_unknown_upload_returns_tool_error() {
        let server = MockServer::start().await;
        let (service, _) = setup_service(&server);
        let response = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"youtube_upload_status","arguments":{"upload_id":"absent"}}}),
        )
        .await
        .expect("response");
        let (text, is_error) = call_response(&response);
        assert!(is_error);
        assert!(text.contains("inconnu"));
        // Le compteur de quota reste sur le stockage SQLite du service.
        let _ = MemoryQuotaStore::new();
    }
}
