//! Erreurs typées de la crate `glm-youtube`.

use std::time::Duration;

/// Erreur YouTube ou de stockage associé.
#[derive(Debug, thiserror::Error)]
pub enum YoutubeError {
    #[error("requête YouTube : {0}")]
    Http(#[from] reqwest::Error),
    #[error("réponse YouTube illisible : {0}")]
    Json(#[from] serde_json::Error),
    #[error("entrée invalide : {0}")]
    InvalidInput(String),
    #[error("authentification YouTube : {0}")]
    Auth(String),
    #[error("YouTube n'est pas connecté : {0}")]
    NotConnected(String),
    #[error("quota YouTube dépassé ({scope}) : {used}/{limit} — réinitialisation le {reset_date} (minuit PT)")]
    QuotaExceeded {
        scope: &'static str,
        used: u64,
        limit: u64,
        reset_date: String,
    },
    #[error("API YouTube {status} ({code}) : {message}")]
    Api {
        status: u16,
        code: String,
        message: String,
        retry_after: Option<u64>,
    },
    #[error("stockage des secrets : {0}")]
    Secret(String),
    #[error("upload YouTube : {0}")]
    Upload(String),
    #[error("E/S : {0}")]
    Io(#[from] std::io::Error),
}

impl YoutubeError {
    /// Construit une erreur API à partir du code HTTP et du corps JSON/text.
    pub fn api(status: u16, body: &str, retry_after: Option<u64>) -> Self {
        let parsed: Option<serde_json::Value> = serde_json::from_str(body).ok();
        let error = parsed.as_ref().and_then(|value| value.get("error"));
        let message = error
            .and_then(|value| value.get("message"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| {
                let trimmed = body.trim();
                if trimmed.is_empty() {
                    format!("HTTP {status}")
                } else {
                    trimmed.chars().take(240).collect()
                }
            });
        let code = error
            .and_then(|value| value.get("errors"))
            .and_then(serde_json::Value::as_array)
            .and_then(|errors| errors.first())
            .and_then(|entry| entry.get("reason"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                error
                    .and_then(|value| value.get("status"))
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| format!("http_{status}"));
        Self::Api {
            status,
            code,
            message,
            retry_after,
        }
    }

    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Http(_) | Self::Io(_) => true,
            Self::Api { status, .. } => *status == 429 || *status >= 500,
            _ => false,
        }
    }

    pub fn retry_after(&self) -> Option<u64> {
        match self {
            Self::Api { retry_after, .. } => *retry_after,
            _ => None,
        }
    }
}

/// Délai avant un nouvel essai (backoff exponentiel, `Retry-After` prioritaire
/// pour les limites de débit).
pub fn retry_delay(attempt: usize, retry_after: Option<u64>) -> Duration {
    if let Some(seconds) = retry_after {
        return Duration::from_secs(seconds.min(60));
    }
    Duration::from_millis(200u64.saturating_mul(1u64 << attempt.min(6)))
}
