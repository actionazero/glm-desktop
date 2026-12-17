//! Erreurs typées du Studio vidéo.

/// Erreur de validation, de rendu, de TTS ou de persistance.
#[derive(Debug, thiserror::Error)]
pub enum StudioError {
    #[error("E/S : {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON invalide : {0}")]
    Json(#[from] serde_json::Error),
    #[error("entrée invalide : {0}")]
    InvalidInput(String),
    #[error("storyboard invalide :\n - {}", .0.join("\n - "))]
    Storyboard(Vec<String>),
    #[error("processus externe : {0}")]
    Process(String),
    #[error("TTS indisponible : {0}")]
    Tts(String),
    #[error("contrôle qualité vidéo : {0}")]
    Probe(String),
    #[error("base de données : {0}")]
    Database(String),
    #[error("job Studio introuvable : {0}")]
    JobNotFound(String),
    #[error("rendu annulé")]
    Canceled,
}

impl From<glm_memory::MemoryError> for StudioError {
    fn from(error: glm_memory::MemoryError) -> Self {
        Self::Database(error.to_string())
    }
}

impl StudioError {
    pub fn is_canceled(&self) -> bool {
        matches!(self, Self::Canceled)
    }
}
