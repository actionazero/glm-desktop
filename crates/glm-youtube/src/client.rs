//! Client HTTP typé pour YouTube Data API v3, Analytics v2 et upload resumable.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use async_trait::async_trait;
use bytes::Bytes;
use reqwest::header::{HeaderMap, CONTENT_TYPE, LOCATION, RANGE};
use reqwest::{Method, Response};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::{retry_delay, YoutubeError};
use crate::quota::{QuotaLimits, QuotaStorage, QuotaTracker};

pub const DEFAULT_DATA_API_BASE: &str = "https://www.googleapis.com/youtube/v3";
pub const DEFAULT_UPLOAD_API_BASE: &str = "https://www.googleapis.com/upload/youtube/v3";
pub const DEFAULT_ANALYTICS_API_BASE: &str = "https://youtubeanalytics.googleapis.com/v2";
/// Taille de chunk recommandée pour l'upload resumable (8 Mio, plage 8–16).
pub const DEFAULT_UPLOAD_CHUNK_SIZE: usize = 8 * 1024 * 1024;
const MAX_ATTEMPTS: usize = 4;

/// Points d'entrée HTTP (surchargeables pour les tests ou un proxy local).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoints {
    pub data_api: String,
    pub upload_api: String,
    pub analytics_api: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            data_api: DEFAULT_DATA_API_BASE.to_string(),
            upload_api: DEFAULT_UPLOAD_API_BASE.to_string(),
            analytics_api: DEFAULT_ANALYTICS_API_BASE.to_string(),
        }
    }
}

/// Fournisseur de jeton d'accès (OAuth en production, statique en test).
#[async_trait]
pub trait TokenProvider: Send + Sync {
    /// Renvoie un jeton valide. `force_refresh` impose un renouvellement.
    async fn token(&self, force_refresh: bool) -> Result<String, YoutubeError>;
}

/// Fournisseur statique simple (tests, aperçus locaux).
pub struct StaticTokenProvider {
    token: String,
}

impl StaticTokenProvider {
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
        }
    }
}

#[async_trait]
impl TokenProvider for StaticTokenProvider {
    async fn token(&self, _force_refresh: bool) -> Result<String, YoutubeError> {
        Ok(self.token.clone())
    }
}

/// Métadonnées d'une vidéo à publier.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct VideoMetadata {
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub category_id: String,
    pub language: Option<String>,
    pub privacy_status: String,
    pub publish_at: Option<String>,
    pub notify_subscribers: bool,
}

impl VideoMetadata {
    pub fn validate(&self) -> Result<(), YoutubeError> {
        let title = self.title.trim();
        if title.is_empty() {
            return Err(YoutubeError::InvalidInput(
                "titre de vidéo vide".to_string(),
            ));
        }
        if title.chars().count() > 100 {
            return Err(YoutubeError::InvalidInput(
                "titre de vidéo supérieur à 100 caractères".to_string(),
            ));
        }
        let privacy = self.privacy_status.trim();
        if !matches!(privacy, "private" | "unlisted" | "public") {
            return Err(YoutubeError::InvalidInput(format!(
                "privacy_status invalide : {privacy} (private, unlisted ou public)"
            )));
        }
        if let Some(publish_at) = self.publish_at.as_deref() {
            if publish_at.trim().is_empty() {
                return Err(YoutubeError::InvalidInput("publish_at vide".to_string()));
            }
            if privacy != "private" {
                return Err(YoutubeError::InvalidInput(
                    "publish_at exige privacy_status=private".to_string(),
                ));
            }
        }
        Ok(())
    }

    fn to_json(&self) -> Value {
        let mut snippet = json!({
            "title": self.title.trim(),
            "description": self.description,
            "tags": self.tags,
            "categoryId": if self.category_id.trim().is_empty() {
                "22"
            } else {
                self.category_id.trim()
            }
        });
        if let Some(language) = self
            .language
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            snippet["defaultLanguage"] = json!(language);
        }
        let mut status = json!({
            "privacyStatus": self.privacy_status.trim(),
            "selfDeclaredMadeForKids": false
        });
        if let Some(publish_at) = self.publish_at.as_deref() {
            status["publishAt"] = json!(publish_at.trim());
        }
        json!({ "snippet": snippet, "status": status })
    }
}

/// Réponse API accompagnée d'un éventuel avertissement de quota.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ApiResponse<T> {
    pub data: T,
    pub quota_warning: Option<String>,
}

impl<T> ApiResponse<T> {
    pub fn with_warning_text(mut self, text: &mut String) {
        if let Some(warning) = self.quota_warning.take() {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&warning);
        }
    }
}

/// Session d'upload resumable persistée en mémoire.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadSession {
    pub location: String,
    pub total_size: u64,
    pub offset: u64,
    pub mime_type: String,
    pub video_id: Option<String>,
    pub quota_warning: Option<String>,
}

impl UploadSession {
    pub fn is_complete(&self) -> bool {
        self.video_id.is_some()
    }
}

/// Résultat d'un chunk d'upload.
#[derive(Debug, Clone)]
pub enum UploadChunkOutcome {
    Incomplete {
        offset: u64,
    },
    Complete {
        video: Value,
        quota_warning: Option<String>,
    },
}

/// Client YouTube authentifié avec compteur de quota.
#[derive(Clone)]
pub struct YoutubeClient {
    http: reqwest::Client,
    endpoints: Endpoints,
    token: std::sync::Arc<dyn TokenProvider>,
    quota: QuotaTracker,
}

impl YoutubeClient {
    pub fn new(
        http: reqwest::Client,
        endpoints: Endpoints,
        token: std::sync::Arc<dyn TokenProvider>,
        quota_store: std::sync::Arc<dyn QuotaStorage>,
        limits: QuotaLimits,
    ) -> Self {
        Self {
            http,
            endpoints,
            token,
            quota: QuotaTracker::new(quota_store, limits),
        }
    }

    pub fn endpoints(&self) -> &Endpoints {
        &self.endpoints
    }

    pub fn quota(&self) -> &QuotaTracker {
        &self.quota
    }

    fn parse_retry_after(headers: &HeaderMap) -> Option<u64> {
        headers
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<u64>().ok())
    }

    async fn send_authed(
        &self,
        method: Method,
        url: &str,
        query: &[(&str, &str)],
        headers: &[(&str, &str)],
        json_body: Option<&Value>,
        body: Option<Bytes>,
    ) -> Result<Response, YoutubeError> {
        let mut attempts = 0usize;
        let mut force_refresh = false;
        let mut auth_retried = false;
        loop {
            let token = self.token.token(force_refresh).await?;
            force_refresh = false;
            let mut request = self.http.request(method.clone(), url).bearer_auth(&token);
            if !query.is_empty() {
                request = request.query(query);
            }
            for (name, value) in headers {
                request = request.header(*name, *value);
            }
            if let Some(body) = json_body {
                request = request.json(body);
            }
            if let Some(bytes) = body.clone() {
                request = request.body(bytes);
            }
            match request.send().await {
                Ok(response) => {
                    let status = response.status().as_u16();
                    if status == 401 && !auth_retried {
                        auth_retried = true;
                        force_refresh = true;
                        continue;
                    }
                    if status == 429 || status >= 500 {
                        let retry_after = Self::parse_retry_after(response.headers());
                        let body_text = response.text().await.unwrap_or_default();
                        if attempts + 1 < MAX_ATTEMPTS {
                            let delay = retry_delay(attempts, retry_after);
                            if !delay.is_zero() {
                                tokio::time::sleep(delay).await;
                            }
                            attempts += 1;
                            continue;
                        }
                        return Err(YoutubeError::api(status, &body_text, retry_after));
                    }
                    if status >= 400 {
                        let body_text = response.text().await.unwrap_or_default();
                        return Err(YoutubeError::api(status, &body_text, None));
                    }
                    return Ok(response);
                }
                Err(error) => {
                    if attempts + 1 < MAX_ATTEMPTS {
                        let delay = retry_delay(attempts, None);
                        tokio::time::sleep(delay).await;
                        attempts += 1;
                        continue;
                    }
                    return Err(YoutubeError::Http(error));
                }
            }
        }
    }

    async fn request_json(
        &self,
        method: Method,
        url: String,
        query: &[(&str, &str)],
        body: Option<&Value>,
        quota_method: &str,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        let quota_warning = self.quota.reserve(quota_method)?;
        let response = self
            .send_authed(method, &url, query, &[], body, None)
            .await?;
        let bytes = response.bytes().await?;
        let data = if bytes.is_empty() {
            json!({})
        } else {
            serde_json::from_slice(&bytes)?
        };
        Ok(ApiResponse {
            data,
            quota_warning,
        })
    }

    async fn get_json(
        &self,
        url: String,
        query: &[(&str, &str)],
        quota_method: &str,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        self.request_json(Method::GET, url, query, None, quota_method)
            .await
    }

    pub async fn channels_list_mine(&self) -> Result<ApiResponse<Value>, YoutubeError> {
        let url = format!("{}/channels", self.endpoints.data_api);
        self.get_json(
            url,
            &[("part", "snippet,contentDetails"), ("mine", "true")],
            "channels.list",
        )
        .await
    }

    pub async fn videos_list(&self, ids: &[String]) -> Result<ApiResponse<Value>, YoutubeError> {
        let joined = ids
            .iter()
            .map(|id| id.trim())
            .filter(|id| !id.is_empty())
            .collect::<Vec<_>>()
            .join(",");
        if joined.is_empty() {
            return Err(YoutubeError::InvalidInput(
                "videos.list exige au moins un identifiant".to_string(),
            ));
        }
        let url = format!("{}/videos", self.endpoints.data_api);
        self.get_json(
            url,
            &[
                ("part", "snippet,status,statistics,contentDetails"),
                ("id", &joined),
            ],
            "videos.list",
        )
        .await
    }

    pub async fn search_list(
        &self,
        query: &str,
        max_results: u32,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        let query = query.trim();
        if query.is_empty() {
            return Err(YoutubeError::InvalidInput(
                "youtube_search exige une requête".to_string(),
            ));
        }
        let max = max_results.clamp(1, 50).to_string();
        let url = format!("{}/search", self.endpoints.data_api);
        self.get_json(
            url,
            &[
                ("part", "snippet"),
                ("type", "video"),
                ("q", query),
                ("maxResults", &max),
            ],
            "search.list",
        )
        .await
    }

    pub async fn playlists_list(
        &self,
        max_results: u32,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        let max = max_results.clamp(1, 50).to_string();
        let url = format!("{}/playlists", self.endpoints.data_api);
        self.get_json(
            url,
            &[
                ("part", "snippet,contentDetails"),
                ("mine", "true"),
                ("maxResults", &max),
            ],
            "playlists.list",
        )
        .await
    }

    pub async fn playlists_insert(
        &self,
        title: &str,
        description: &str,
        privacy_status: &str,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        if title.trim().is_empty() {
            return Err(YoutubeError::InvalidInput(
                "titre de playlist vide".to_string(),
            ));
        }
        let privacy = match privacy_status.trim() {
            "public" => "public",
            "unlisted" => "unlisted",
            _ => "private",
        };
        let body = json!({
            "snippet": { "title": title.trim(), "description": description },
            "status": { "privacyStatus": privacy }
        });
        let url = format!("{}/playlists", self.endpoints.data_api);
        self.request_json(
            Method::POST,
            url,
            &[("part", "snippet,status")],
            Some(&body),
            "playlists.insert",
        )
        .await
    }

    pub async fn playlist_items_insert(
        &self,
        playlist_id: &str,
        video_id: &str,
        position: Option<u64>,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        if playlist_id.trim().is_empty() || video_id.trim().is_empty() {
            return Err(YoutubeError::InvalidInput(
                "playlist_id et video_id sont requis".to_string(),
            ));
        }
        let mut snippet = json!({
            "playlistId": playlist_id.trim(),
            "resourceId": { "kind": "youtube#video", "videoId": video_id.trim() }
        });
        if let Some(position) = position {
            snippet["position"] = json!(position);
        }
        let body = json!({ "snippet": snippet });
        let url = format!("{}/playlistItems", self.endpoints.data_api);
        self.request_json(
            Method::POST,
            url,
            &[("part", "snippet")],
            Some(&body),
            "playlistItems.insert",
        )
        .await
    }

    pub async fn playlist_items_list(
        &self,
        playlist_id: &str,
        max_results: u32,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        if playlist_id.trim().is_empty() {
            return Err(YoutubeError::InvalidInput("playlist_id requis".to_string()));
        }
        let max = max_results.clamp(1, 50).to_string();
        let url = format!("{}/playlistItems", self.endpoints.data_api);
        self.get_json(
            url,
            &[
                ("part", "snippet,contentDetails"),
                ("playlistId", playlist_id.trim()),
                ("maxResults", &max),
            ],
            "playlistItems.list",
        )
        .await
    }

    pub async fn playlist_items_delete(
        &self,
        item_id: &str,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        if item_id.trim().is_empty() {
            return Err(YoutubeError::InvalidInput("item_id requis".to_string()));
        }
        let url = format!("{}/playlistItems", self.endpoints.data_api);
        self.request_json(
            Method::DELETE,
            url,
            &[("id", item_id.trim())],
            None,
            "playlistItems.delete",
        )
        .await
    }

    pub async fn comment_threads_list(
        &self,
        video_id: &str,
        max_results: u32,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        if video_id.trim().is_empty() {
            return Err(YoutubeError::InvalidInput("video_id requis".to_string()));
        }
        let max = max_results.clamp(1, 100).to_string();
        let url = format!("{}/commentThreads", self.endpoints.data_api);
        self.get_json(
            url,
            &[
                ("part", "snippet,replies"),
                ("videoId", video_id.trim()),
                ("maxResults", &max),
                ("textFormat", "plainText"),
            ],
            "commentThreads.list",
        )
        .await
    }

    pub async fn comments_insert(
        &self,
        parent_id: &str,
        text: &str,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        if parent_id.trim().is_empty() || text.trim().is_empty() {
            return Err(YoutubeError::InvalidInput(
                "parent_id et text sont requis".to_string(),
            ));
        }
        let body = json!({
            "snippet": {
                "parentId": parent_id.trim(),
                "textOriginal": text
            }
        });
        let url = format!("{}/comments", self.endpoints.data_api);
        self.request_json(
            Method::POST,
            url,
            &[("part", "snippet")],
            Some(&body),
            "comments.insert",
        )
        .await
    }

    pub async fn comments_delete(
        &self,
        comment_id: &str,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        if comment_id.trim().is_empty() {
            return Err(YoutubeError::InvalidInput("comment_id requis".to_string()));
        }
        let url = format!("{}/comments", self.endpoints.data_api);
        self.request_json(
            Method::DELETE,
            url,
            &[("id", comment_id.trim())],
            None,
            "comments.delete",
        )
        .await
    }

    pub async fn comments_update(
        &self,
        comment_id: &str,
        text: &str,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        if comment_id.trim().is_empty() || text.trim().is_empty() {
            return Err(YoutubeError::InvalidInput(
                "comment_id et text sont requis".to_string(),
            ));
        }
        let body = json!({
            "id": comment_id.trim(),
            "snippet": { "textOriginal": text }
        });
        let url = format!("{}/comments", self.endpoints.data_api);
        self.request_json(
            Method::PUT,
            url,
            &[("part", "snippet")],
            Some(&body),
            "comments.update",
        )
        .await
    }

    pub async fn comments_set_moderation_status(
        &self,
        comment_ids: &[String],
        status: &str,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        if comment_ids.is_empty() {
            return Err(YoutubeError::InvalidInput("comment_ids requis".to_string()));
        }
        let moderation = match status.trim() {
            "heldForReview" | "published" | "rejected" => status.trim(),
            other => {
                return Err(YoutubeError::InvalidInput(format!(
                    "moderation_status invalide : {other}"
                )))
            }
        };
        let joined = comment_ids
            .iter()
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>()
            .join(",");
        let url = format!("{}/comments/setModerationStatus", self.endpoints.data_api);
        self.request_json(
            Method::POST,
            url,
            &[("id", &joined), ("moderationStatus", moderation)],
            None,
            "comments.setModerationStatus",
        )
        .await
    }

    pub async fn videos_update(&self, body: Value) -> Result<ApiResponse<Value>, YoutubeError> {
        let url = format!("{}/videos", self.endpoints.data_api);
        self.request_json(
            Method::PUT,
            url,
            &[("part", "snippet,status")],
            Some(&body),
            "videos.update",
        )
        .await
    }

    pub async fn thumbnails_set(
        &self,
        video_id: &str,
        image_path: &Path,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        if video_id.trim().is_empty() {
            return Err(YoutubeError::InvalidInput("video_id requis".to_string()));
        }
        let bytes = std::fs::read(image_path)?;
        if bytes.is_empty() {
            return Err(YoutubeError::InvalidInput(
                "image de miniature vide".to_string(),
            ));
        }
        let mime = match image_path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.to_ascii_lowercase())
            .as_deref()
        {
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("webp") => "image/webp",
            _ => "image/png",
        };
        let quota_warning = self.quota.reserve("thumbnails.set")?;
        let url = format!("{}/thumbnails/set", self.endpoints.upload_api);
        let response = self
            .send_authed(
                Method::POST,
                &url,
                &[("videoId", video_id.trim())],
                &[(CONTENT_TYPE.as_str(), mime)],
                None,
                Some(Bytes::from(bytes)),
            )
            .await?;
        let bytes = response.bytes().await?;
        let data = if bytes.is_empty() {
            json!({})
        } else {
            serde_json::from_slice(&bytes)?
        };
        Ok(ApiResponse {
            data,
            quota_warning,
        })
    }

    /// Démarre un upload resumable et renvoie l'URL `location`.
    pub async fn start_video_upload(
        &self,
        metadata: &VideoMetadata,
        total_size: u64,
        mime_type: &str,
    ) -> Result<UploadSession, YoutubeError> {
        metadata.validate()?;
        if total_size == 0 {
            return Err(YoutubeError::InvalidInput("fichier vidéo vide".to_string()));
        }
        let quota_warning = self.quota.reserve("videos.insert")?;
        let mut query = vec![("uploadType", "resumable"), ("part", "snippet,status")];
        if metadata.notify_subscribers {
            query.push(("notifySubscribers", "true"));
        }
        let url = format!("{}/videos", self.endpoints.upload_api);
        let body = metadata.to_json();
        let length = total_size.to_string();
        let response = self
            .send_authed(
                Method::POST,
                &url,
                &query,
                &[
                    ("X-Upload-Content-Type", mime_type),
                    ("X-Upload-Content-Length", &length),
                ],
                Some(&body),
                None,
            )
            .await?;
        let location = response
            .headers()
            .get(LOCATION)
            .and_then(|value| value.to_str().ok())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .ok_or_else(|| {
                YoutubeError::Upload("réponse d'initialisation sans en-tête Location".into())
            })?;
        Ok(UploadSession {
            location,
            total_size,
            offset: 0,
            mime_type: mime_type.to_string(),
            video_id: None,
            quota_warning,
        })
    }

    fn range_offset(headers: &HeaderMap, fallback: u64) -> u64 {
        headers
            .get(RANGE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().strip_prefix("bytes="))
            .and_then(|value| value.split('-').nth(1))
            .and_then(|value| value.trim().parse::<u64>().ok())
            .map(|last| last.saturating_add(1))
            .unwrap_or(fallback)
    }

    fn parse_video_response(bytes: &[u8]) -> Result<Value, YoutubeError> {
        if bytes.is_empty() {
            return Ok(json!({}));
        }
        Ok(serde_json::from_slice(bytes)?)
    }

    fn extract_video_id(value: &Value) -> Option<String> {
        value
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    }

    /// Interroge l'offset accepté par le serveur et complète la session si
    /// l'upload est déjà terminé.
    pub async fn sync_upload_offset(
        &self,
        session: &mut UploadSession,
    ) -> Result<Option<Value>, YoutubeError> {
        let content_range = format!("bytes */{}", session.total_size);
        let response = self
            .send_authed(
                Method::PUT,
                &session.location,
                &[],
                &[
                    ("Content-Range", &content_range),
                    (CONTENT_TYPE.as_str(), &session.mime_type),
                ],
                None,
                Some(Bytes::new()),
            )
            .await?;
        let status = response.status().as_u16();
        if status == 200 || status == 201 {
            let bytes = response.bytes().await?;
            let video = Self::parse_video_response(&bytes)?;
            session.offset = session.total_size;
            session.video_id = Self::extract_video_id(&video);
            return Ok(Some(video));
        }
        session.offset = Self::range_offset(response.headers(), session.offset);
        Ok(None)
    }

    /// Reprend une session d'upload à partir de son URL `location`.
    pub async fn resume_video_upload(
        &self,
        location: &str,
        total_size: u64,
        mime_type: &str,
    ) -> Result<UploadSession, YoutubeError> {
        let mut session = UploadSession {
            location: location.to_string(),
            total_size,
            offset: 0,
            mime_type: mime_type.to_string(),
            video_id: None,
            quota_warning: None,
        };
        self.sync_upload_offset(&mut session).await?;
        Ok(session)
    }

    /// Envoie un chunk à l'offset courant (`session.offset`).
    pub async fn upload_chunk(
        &self,
        session: &mut UploadSession,
        chunk: &[u8],
    ) -> Result<UploadChunkOutcome, YoutubeError> {
        if session.video_id.is_some() {
            return Err(YoutubeError::Upload("upload déjà terminé".to_string()));
        }
        if chunk.is_empty() {
            return Err(YoutubeError::Upload("chunk vide".to_string()));
        }
        if session.offset >= session.total_size {
            return Err(YoutubeError::Upload(
                "offset au-delà de la taille du fichier".to_string(),
            ));
        }
        let start = session.offset;
        let end = start.saturating_add(chunk.len() as u64).saturating_sub(1);
        if end >= session.total_size {
            return Err(YoutubeError::Upload(
                "le chunk dépasse la taille totale".to_string(),
            ));
        }
        let content_range = format!("bytes {start}-{end}/{}", session.total_size);
        let response = self
            .send_authed(
                Method::PUT,
                &session.location,
                &[],
                &[
                    ("Content-Range", &content_range),
                    (CONTENT_TYPE.as_str(), &session.mime_type),
                ],
                None,
                Some(Bytes::copy_from_slice(chunk)),
            )
            .await?;
        let status = response.status().as_u16();
        if status == 308 {
            let fallback = end.saturating_add(1);
            session.offset = Self::range_offset(response.headers(), fallback);
            return Ok(UploadChunkOutcome::Incomplete {
                offset: session.offset,
            });
        }
        let bytes = response.bytes().await?;
        let video = Self::parse_video_response(&bytes)?;
        session.offset = session.total_size;
        session.video_id = Self::extract_video_id(&video);
        Ok(UploadChunkOutcome::Complete {
            video,
            quota_warning: session.quota_warning.clone(),
        })
    }

    /// Upload complet d'un fichier avec reprise automatique par chunk.
    pub async fn upload_file_with_chunk_size<F>(
        &self,
        path: &Path,
        metadata: &VideoMetadata,
        mime_type: &str,
        chunk_size: usize,
        mut progress: F,
    ) -> Result<ApiResponse<Value>, YoutubeError>
    where
        F: FnMut(u64, u64),
    {
        let total_size = std::fs::metadata(path)?.len();
        if total_size == 0 {
            return Err(YoutubeError::InvalidInput("fichier vidéo vide".to_string()));
        }
        let chunk_size = chunk_size.max(1);
        let mut session = self
            .start_video_upload(metadata, total_size, mime_type)
            .await?;
        progress(0, total_size);
        let data = std::fs::read(path)?;
        loop {
            if let Some(video_id) = &session.video_id {
                let _ = video_id;
                break;
            }
            if session.offset >= total_size {
                if let Some(video) = self.sync_upload_offset(&mut session).await? {
                    progress(total_size, total_size);
                    return Ok(ApiResponse {
                        data: video,
                        quota_warning: session.quota_warning,
                    });
                }
                if session.offset >= total_size {
                    return Err(YoutubeError::Upload(
                        "upload incomplet sans réponse finale".to_string(),
                    ));
                }
            }
            let start = session.offset as usize;
            let end = (start + chunk_size).min(data.len());
            let chunk = &data[start..end];
            match self.upload_chunk(&mut session, chunk).await {
                Ok(UploadChunkOutcome::Incomplete { offset }) => {
                    session.offset = offset;
                    progress(offset.min(total_size), total_size);
                }
                Ok(UploadChunkOutcome::Complete {
                    video,
                    quota_warning,
                }) => {
                    progress(total_size, total_size);
                    return Ok(ApiResponse {
                        data: video,
                        quota_warning,
                    });
                }
                Err(error) if error.is_retryable() => {
                    let retry_after = error.retry_after();
                    tokio::time::sleep(retry_delay(0, retry_after)).await;
                    if self.sync_upload_offset(&mut session).await?.is_some() {
                        progress(total_size, total_size);
                        return Ok(ApiResponse {
                            data: json!({ "id": session.video_id }),
                            quota_warning: session.quota_warning,
                        });
                    }
                }
                Err(error) => return Err(error),
            }
        }
        // Le dernier chunk a répondu 200 mais sans id exploitable : on
        // interroge l'état final pour récupérer la ressource.
        if let Some(video) = self.sync_upload_offset(&mut session).await? {
            Ok(ApiResponse {
                data: video,
                quota_warning: session.quota_warning,
            })
        } else {
            Err(YoutubeError::Upload(
                "upload terminé sans identifiant vidéo".to_string(),
            ))
        }
    }

    pub async fn upload_file<F>(
        &self,
        path: &Path,
        metadata: &VideoMetadata,
        mime_type: &str,
        progress: F,
    ) -> Result<ApiResponse<Value>, YoutubeError>
    where
        F: FnMut(u64, u64),
    {
        self.upload_file_with_chunk_size(
            path,
            metadata,
            mime_type,
            DEFAULT_UPLOAD_CHUNK_SIZE,
            progress,
        )
        .await
    }

    pub async fn captions_insert(
        &self,
        video_id: &str,
        language: &str,
        name: &str,
        srt_path: &Path,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        if video_id.trim().is_empty() || language.trim().is_empty() {
            return Err(YoutubeError::InvalidInput(
                "video_id et language sont requis".to_string(),
            ));
        }
        let file = std::fs::read(srt_path)?;
        if file.is_empty() {
            return Err(YoutubeError::InvalidInput(
                "fichier de sous-titres vide".to_string(),
            ));
        }
        let quota_warning = self.quota.reserve("captions.insert")?;
        let boundary = format!("glm-studio-{}", uuid::Uuid::new_v4());
        let metadata = json!({
            "snippet": {
                "videoId": video_id.trim(),
                "language": language.trim(),
                "name": if name.trim().is_empty() { language.trim() } else { name.trim() }
            }
        });
        let mut body: Vec<u8> = Vec::new();
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            b"Content-Disposition: form-data; name=\"snippet\"\r\nContent-Type: application/json\r\n\r\n",
        );
        body.extend_from_slice(metadata.to_string().as_bytes());
        body.extend_from_slice(format!("\r\n--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            b"Content-Disposition: form-data; name=\"file\"; filename=\"captions.srt\"\r\nContent-Type: application/octet-stream\r\n\r\n",
        );
        body.extend_from_slice(&file);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let content_type = format!("multipart/form-data; boundary={boundary}");
        let url = format!("{}/captions", self.endpoints.upload_api);
        let response = self
            .send_authed(
                Method::POST,
                &url,
                &[("part", "snippet")],
                &[(CONTENT_TYPE.as_str(), &content_type)],
                None,
                Some(Bytes::from(body)),
            )
            .await?;
        let bytes = response.bytes().await?;
        let data = if bytes.is_empty() {
            json!({})
        } else {
            serde_json::from_slice(&bytes)?
        };
        Ok(ApiResponse {
            data,
            quota_warning,
        })
    }

    pub async fn captions_download(
        &self,
        caption_id: &str,
    ) -> Result<ApiResponse<Vec<u8>>, YoutubeError> {
        if caption_id.trim().is_empty() {
            return Err(YoutubeError::InvalidInput("caption_id requis".to_string()));
        }
        let quota_warning = self.quota.reserve("captions.download")?;
        let url = format!("{}/captions/{}", self.endpoints.data_api, caption_id.trim());
        let response = self
            .send_authed(Method::GET, &url, &[("tfmt", "srt")], &[], None, None)
            .await?;
        let data = response.bytes().await?.to_vec();
        Ok(ApiResponse {
            data,
            quota_warning,
        })
    }

    pub async fn analytics_report(
        &self,
        metrics: &str,
        dimensions: &str,
        start_date: &str,
        end_date: &str,
        video_id: Option<&str>,
    ) -> Result<ApiResponse<Value>, YoutubeError> {
        if metrics.trim().is_empty() || start_date.trim().is_empty() || end_date.trim().is_empty() {
            return Err(YoutubeError::InvalidInput(
                "metrics, start_date et end_date sont requis".to_string(),
            ));
        }
        let mut query = vec![
            ("ids", "channel==MINE"),
            ("metrics", metrics.trim()),
            ("startDate", start_date.trim()),
            ("endDate", end_date.trim()),
        ];
        if !dimensions.trim().is_empty() {
            query.push(("dimensions", dimensions.trim()));
        }
        let filter = video_id
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| format!("video=={value}"));
        if let Some(filter) = filter.as_deref() {
            query.push(("filters", filter));
        }
        let url = format!("{}/reports", self.endpoints.analytics_api);
        self.get_json(url, &query, "reports.query").await
    }

    /// Nombre de tentatives pour les tests de comptage éventuel.
    pub fn max_attempts() -> usize {
        MAX_ATTEMPTS
    }
}

/// Fournisseur de test qui compte les rafraîchissements.
pub struct CountingTokenProvider {
    current: Mutex<String>,
    refreshed: String,
    refreshes: AtomicUsize,
}

impl CountingTokenProvider {
    pub fn new(initial: &str, refreshed: &str) -> Self {
        Self {
            current: Mutex::new(initial.to_string()),
            refreshed: refreshed.to_string(),
            refreshes: AtomicUsize::new(0),
        }
    }

    pub fn refreshes(&self) -> usize {
        self.refreshes.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl TokenProvider for CountingTokenProvider {
    async fn token(&self, force_refresh: bool) -> Result<String, YoutubeError> {
        if force_refresh {
            self.refreshes.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut guard) = self.current.lock() {
                *guard = self.refreshed.clone();
            }
        }
        self.current
            .lock()
            .map(|guard| guard.clone())
            .map_err(|error| YoutubeError::Auth(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quota::{MemoryQuotaStore, QuotaLimits};
    use std::sync::Arc;
    use wiremock::matchers::{header, method, path, query_param};
    use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

    fn client(
        server: &MockServer,
        token: Arc<dyn TokenProvider>,
        quota: Arc<MemoryQuotaStore>,
        limits: QuotaLimits,
    ) -> YoutubeClient {
        let endpoints = Endpoints {
            data_api: format!("{}/youtube/v3", server.uri()),
            upload_api: format!("{}/upload/youtube/v3", server.uri()),
            analytics_api: format!("{}/v2", server.uri()),
        };
        YoutubeClient::new(
            reqwest::Client::new(),
            endpoints,
            token,
            quota,
            QuotaLimits {
                daily_units: 1_000_000,
                ..limits
            },
        )
    }

    fn video_metadata() -> VideoMetadata {
        VideoMetadata {
            title: "Vidéo test".into(),
            description: "Description".into(),
            tags: vec!["test".into()],
            category_id: "22".into(),
            language: Some("fr".into()),
            privacy_status: "private".into(),
            publish_at: None,
            notify_subscribers: false,
        }
    }

    #[tokio::test]
    async fn channels_list_uses_mine_and_returns_items() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/youtube/v3/channels"))
            .and(query_param("mine", "true"))
            .and(query_param("part", "snippet,contentDetails"))
            .and(header("authorization", "Bearer token-test"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "items": [{ "id": "UC123", "snippet": { "title": "Ma chaîne" } }]
            })))
            .expect(1)
            .mount(&server)
            .await;
        let quota = Arc::new(MemoryQuotaStore::new());
        let client = client(
            &server,
            Arc::new(StaticTokenProvider::new("token-test")),
            quota.clone(),
            QuotaLimits::default(),
        );
        let response = client.channels_list_mine().await.expect("channels");
        assert_eq!(response.data["items"][0]["id"], "UC123");
        assert_eq!(
            quota
                .method_usage(&crate::quota::current_quota_date(), "channels.list")
                .expect("usage"),
            (1, 1)
        );
    }

    #[tokio::test]
    async fn refreshes_token_on_401_and_retries_request() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/youtube/v3/channels"))
            .and(header("authorization", "Bearer old-token"))
            .respond_with(ResponseTemplate::new(401).set_body_json(json!({
                "error": { "code": 401, "message": "Invalid Credentials" }
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/youtube/v3/channels"))
            .and(header("authorization", "Bearer new-token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": []})))
            .expect(1)
            .mount(&server)
            .await;
        let provider = Arc::new(CountingTokenProvider::new("old-token", "new-token"));
        let quota = Arc::new(MemoryQuotaStore::new());
        let client = client(&server, provider.clone(), quota, QuotaLimits::default());
        let response = client.channels_list_mine().await.expect("refresh");
        assert_eq!(response.data["items"], json!([]));
        assert_eq!(provider.refreshes(), 1);
    }

    struct SequentialResponder {
        calls: AtomicUsize,
        first: ResponseTemplate,
        second: ResponseTemplate,
    }

    impl Respond for SequentialResponder {
        fn respond(&self, _request: &Request) -> ResponseTemplate {
            if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
                self.first.clone()
            } else {
                self.second.clone()
            }
        }
    }

    #[tokio::test]
    async fn retries_429_with_retry_after_then_succeeds() {
        let server = MockServer::start().await;
        let responder = SequentialResponder {
            calls: AtomicUsize::new(0),
            first: ResponseTemplate::new(429)
                .insert_header("retry-after", "0")
                .set_body_json(json!({"error": {"message": "quota"}})),
            second: ResponseTemplate::new(200).set_body_json(json!({"items": []})),
        };
        Mock::given(method("GET"))
            .and(path("/youtube/v3/channels"))
            .respond_with(responder)
            .expect(2)
            .mount(&server)
            .await;
        let quota = Arc::new(MemoryQuotaStore::new());
        let client = client(
            &server,
            Arc::new(StaticTokenProvider::new("tok")),
            quota,
            QuotaLimits::default(),
        );
        let response = client.channels_list_mine().await.expect("retry");
        assert_eq!(response.data["items"], json!([]));
    }

    #[tokio::test]
    async fn uploads_resumable_video_with_pause_and_resume() {
        let server = MockServer::start().await;
        let location = format!("{}/upload/session/1", server.uri());
        let local_location = location.clone();
        Mock::given(method("POST"))
            .and(path("/upload/youtube/v3/videos"))
            .and(query_param("uploadType", "resumable"))
            .and(query_param("part", "snippet,status"))
            .and(header("X-Upload-Content-Length", "8"))
            .respond_with(ResponseTemplate::new(200).insert_header("location", location.as_str()))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path("/upload/session/1"))
            .and(header("content-range", "bytes 0-3/8"))
            .respond_with(ResponseTemplate::new(308).insert_header("range", "bytes=0-3"))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path("/upload/session/1"))
            .and(header("content-range", "bytes */8"))
            .respond_with(ResponseTemplate::new(308).insert_header("range", "bytes=0-3"))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path("/upload/session/1"))
            .and(header("content-range", "bytes 4-7/8"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "vid-42"})))
            .expect(1)
            .mount(&server)
            .await;
        let quota = Arc::new(MemoryQuotaStore::new());
        let limits = QuotaLimits::default();
        let client = client(
            &server,
            Arc::new(StaticTokenProvider::new("tok")),
            quota.clone(),
            limits,
        );
        let metadata = video_metadata();
        let mut session = client
            .start_video_upload(&metadata, 8, "video/mp4")
            .await
            .expect("init");
        assert_eq!(session.location, local_location);
        let outcome = client
            .upload_chunk(&mut session, b"abcd")
            .await
            .expect("chunk 1");
        assert!(matches!(
            outcome,
            UploadChunkOutcome::Incomplete { offset: 4 }
        ));
        assert_eq!(session.offset, 4);

        // Pause : nouvelle session reconstruite depuis l'URL location.
        let mut resumed = client
            .resume_video_upload(&session.location, 8, "video/mp4")
            .await
            .expect("resume");
        assert_eq!(resumed.offset, 4);
        let outcome = client
            .upload_chunk(&mut resumed, b"efgh")
            .await
            .expect("chunk 2");
        match outcome {
            UploadChunkOutcome::Complete { video, .. } => {
                assert_eq!(video["id"], "vid-42");
            }
            other => panic!("upload incomplet : {other:?}"),
        }
        assert_eq!(resumed.video_id.as_deref(), Some("vid-42"));
        let (calls, units) = quota
            .method_usage(&crate::quota::current_quota_date(), "videos.insert")
            .expect("usage");
        assert_eq!((calls, units), (1, 1600));
    }

    #[tokio::test]
    async fn uploads_file_with_small_chunks_and_progress() {
        let server = MockServer::start().await;
        let temp = tempfile::tempdir().expect("tempdir");
        let file = temp.path().join("video.mp4");
        std::fs::write(&file, b"01234567").expect("write");
        let location = format!("{}/upload/session/file", server.uri());
        let location_value = location.clone();
        Mock::given(method("POST"))
            .and(path("/upload/youtube/v3/videos"))
            .respond_with(
                ResponseTemplate::new(200).insert_header("location", location_value.as_str()),
            )
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path("/upload/session/file"))
            .and(header("content-range", "bytes 0-2/8"))
            .respond_with(ResponseTemplate::new(308).insert_header("range", "bytes=0-2"))
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path("/upload/session/file"))
            .and(header("content-range", "bytes 3-5/8"))
            .respond_with(ResponseTemplate::new(308).insert_header("range", "bytes=0-5"))
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path("/upload/session/file"))
            .and(header("content-range", "bytes 6-7/8"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "vid-file"})))
            .mount(&server)
            .await;
        let quota = Arc::new(MemoryQuotaStore::new());
        let client = client(
            &server,
            Arc::new(StaticTokenProvider::new("tok")),
            quota,
            QuotaLimits::default(),
        );
        let mut seen = Vec::new();
        let response = client
            .upload_file_with_chunk_size(&file, &video_metadata(), "video/mp4", 3, |done, total| {
                seen.push((done, total));
            })
            .await
            .expect("upload");
        assert_eq!(response.data["id"], "vid-file");
        assert_eq!(seen, vec![(0, 8), (3, 8), (6, 8), (8, 8)]);
    }

    #[tokio::test]
    async fn analytics_report_queries_channel_mine() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v2/reports"))
            .and(query_param("ids", "channel==MINE"))
            .and(query_param("metrics", "views,estimatedMinutesWatched"))
            .and(query_param("dimensions", "day"))
            .and(query_param("startDate", "2026-11-20"))
            .and(query_param("endDate", "2026-12-17"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"rows": [[1, 2]]})))
            .expect(1)
            .mount(&server)
            .await;
        let quota = Arc::new(MemoryQuotaStore::new());
        let client = client(
            &server,
            Arc::new(StaticTokenProvider::new("tok")),
            quota,
            QuotaLimits::default(),
        );
        let report = client
            .analytics_report(
                "views,estimatedMinutesWatched",
                "day",
                "2026-11-20",
                "2026-12-17",
                None,
            )
            .await
            .expect("report");
        assert_eq!(report.data["rows"][0][0], 1);
    }

    #[tokio::test]
    async fn metadata_validation_rejects_invalid_publication_settings() {
        let mut metadata = video_metadata();
        metadata.privacy_status = "public".into();
        metadata.publish_at = Some("2026-12-18T10:00:00Z".into());
        let error = metadata.validate().expect_err("invalide");
        assert!(error.to_string().contains("private"));
        metadata.title = String::new();
        metadata.publish_at = None;
        assert!(metadata.validate().is_err());
    }
}
