//! Jobs Studio persistés en SQLite, exécution en arrière-plan, annulation,
//! reprise des jobs interrompus et miniatures.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use glm_memory::{Db, StudioAsset, StudioJob};
use tokio_util::sync::CancellationToken;

use crate::error::StudioError;
use crate::render::{render_storyboard, PipelineOptions};
use crate::storyboard::slugify_title;
use crate::svg::render_thumbnail_png;
use crate::tts::{detect_tts, DetectedTts, TtsBackend};

/// Service de rendu Studio (clonable, partagé par le serveur MCP).
#[derive(Clone)]
pub struct StudioService {
    db: Arc<Db>,
    tts: Option<Arc<dyn TtsBackend>>,
    active: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

impl StudioService {
    pub fn new(db: Arc<Db>, tts: Option<Arc<dyn TtsBackend>>) -> Self {
        let _ = db.mark_running_studio_jobs_interrupted();
        Self {
            db,
            tts,
            active: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn from_real(db: Db) -> Self {
        let tts: Option<Arc<dyn TtsBackend>> =
            detect_tts().map(|detected| Arc::new(detected) as Arc<dyn TtsBackend>);
        Self::new(Arc::new(db), tts)
    }

    pub fn with_detected_tts(db: Arc<Db>, detected: DetectedTts) -> Self {
        Self::new(db, Some(Arc::new(detected)))
    }

    pub fn db(&self) -> &Arc<Db> {
        &self.db
    }

    pub fn tts_label(&self) -> Option<String> {
        self.tts.as_ref().map(|tts| tts.name())
    }

    fn output_dir(&self, title: &str, work_dir: Option<&Path>) -> PathBuf {
        match work_dir {
            Some(path) => path.to_path_buf(),
            None => {
                let home = std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."));
                home.join("Videos")
                    .join("glm-studio")
                    .join(slugify_title(title))
            }
        }
    }

    fn has_active_token(&self, job_id: &str) -> bool {
        self.active
            .lock()
            .map(|active| active.contains_key(job_id))
            .unwrap_or(false)
    }

    fn spawn_render(
        &self,
        job_id: String,
        storyboard: crate::storyboard::Storyboard,
        work_dir: PathBuf,
    ) {
        let token = CancellationToken::new();
        if let Ok(mut active) = self.active.lock() {
            active.insert(job_id.clone(), token.clone());
        }
        let service = self.clone();
        let id = job_id.clone();
        tokio::spawn(async move {
            let db = service.db.clone();
            if db.set_studio_job_status(&id, "running", None).is_err() {
                service.finish_active(&id);
                return;
            }
            let Some(tts) = service.tts.clone() else {
                let _ = db.set_studio_job_status(
                    &id,
                    "failed",
                    Some("aucun moteur TTS détecté (Piper + voix .onnx ou edge-tts)"),
                );
                service.finish_active(&id);
                return;
            };
            let options = PipelineOptions::new(work_dir, tts);
            let progress_db = db.clone();
            let progress_id = id.clone();
            let result = render_storyboard(&storyboard, &options, &token, |pct| {
                let _ = progress_db.set_studio_job_progress(&progress_id, pct);
            })
            .await;
            match result {
                Ok(pipeline) => {
                    let _ = db.clear_studio_job_assets(&id);
                    for asset in &pipeline.assets {
                        let _ = db.add_studio_asset(
                            &id,
                            &asset.kind,
                            asset.scene_index,
                            &asset.path,
                            asset.duration_s,
                        );
                    }
                    let _ = db.set_studio_job_paths(
                        &id,
                        None,
                        Some(&pipeline.video_path.to_string_lossy()),
                    );
                    let _ = db.set_studio_job_status(&id, "done", None);
                }
                Err(error) if error.is_canceled() || token.is_cancelled() => {
                    let _ = db.set_studio_job_status(&id, "canceled", Some("rendu annulé"));
                }
                Err(error) => {
                    let _ = db.set_studio_job_status(&id, "failed", Some(&error.to_string()));
                }
            }
            service.finish_active(&id);
        });
    }

    fn finish_active(&self, job_id: &str) {
        if let Ok(mut active) = self.active.lock() {
            active.remove(job_id);
        }
    }

    /// Crée et lance un job de rendu vidéo en arrière-plan.
    pub async fn create_job(
        &self,
        storyboard: crate::storyboard::Storyboard,
        storyboard_source: Option<PathBuf>,
        work_dir: Option<PathBuf>,
    ) -> Result<StudioJob, StudioError> {
        storyboard.validate()?;
        if self.tts.is_none() {
            return Err(StudioError::Tts(
                "aucun moteur TTS détecté — installez Piper avec une voix .onnx ou edge-tts".into(),
            ));
        }
        let work_dir = self.output_dir(&storyboard.title, work_dir.as_deref());
        std::fs::create_dir_all(work_dir.join("assets"))?;
        let storyboard_path = work_dir.join("storyboard.json");
        let raw = serde_json::to_string_pretty(&storyboard)?;
        if let Some(source) = storyboard_source {
            if source != storyboard_path && source.is_file() {
                // Copie conservée dans le dossier du job pour permettre la reprise.
                std::fs::write(&storyboard_path, raw)?;
            } else {
                std::fs::write(&storyboard_path, raw)?;
            }
        } else {
            std::fs::write(&storyboard_path, raw)?;
        }
        let job = self.db.create_studio_job(
            "render",
            &storyboard.title,
            Some(&storyboard_path.to_string_lossy()),
            None,
        )?;
        self.spawn_render(job.id.clone(), storyboard, work_dir);
        Ok(job)
    }

    /// Crée et lance un job de miniature en arrière-plan.
    pub async fn render_thumbnail(
        &self,
        storyboard: crate::storyboard::Storyboard,
        output_path: Option<PathBuf>,
        work_dir: Option<PathBuf>,
    ) -> Result<StudioJob, StudioError> {
        storyboard.validate()?;
        let fallback_dir = self.output_dir(&storyboard.title, work_dir.as_deref());
        let (work_dir, storyboard_path) = match work_dir {
            Some(path) => {
                let sb = path.join("storyboard.json");
                (path, sb)
            }
            None => {
                let sb = fallback_dir.join("storyboard.json");
                (fallback_dir, sb)
            }
        };
        std::fs::create_dir_all(&work_dir)?;
        std::fs::write(&storyboard_path, serde_json::to_string_pretty(&storyboard)?)?;
        let png_path = output_path.unwrap_or_else(|| work_dir.join("thumbnail.png"));
        if let Some(parent) = png_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let job = self.db.create_studio_job(
            "thumbnail",
            &storyboard.title,
            Some(&storyboard_path.to_string_lossy()),
            None,
        )?;
        let db = self.db.clone();
        let id = job.id.clone();
        let svg_path = png_path.with_extension("svg");
        tokio::spawn(async move {
            let _ = db.set_studio_job_status(&id, "running", None);
            let png_for_task = png_path.clone();
            let result = tokio::task::spawn_blocking(move || {
                render_thumbnail_png(&storyboard, &svg_path, &png_for_task)
            })
            .await
            .map_err(|error| StudioError::Process(error.to_string()))
            .and_then(|inner| inner);
            match result {
                Ok(()) => {
                    let _ = db.add_studio_asset(
                        &id,
                        "thumbnail",
                        None,
                        &png_path.to_string_lossy(),
                        None,
                    );
                    let _ = db.set_studio_job_paths(&id, None, Some(&png_path.to_string_lossy()));
                    let _ = db.set_studio_job_status(&id, "done", None);
                }
                Err(error) => {
                    let _ = db.set_studio_job_status(&id, "failed", Some(&error.to_string()));
                }
            }
        });
        Ok(job)
    }

    pub fn job(&self, job_id: &str) -> Result<StudioJob, StudioError> {
        self.db
            .get_studio_job(job_id)?
            .ok_or_else(|| StudioError::JobNotFound(job_id.to_string()))
    }

    pub fn list_jobs(&self) -> Result<Vec<StudioJob>, StudioError> {
        Ok(self.db.list_studio_jobs()?)
    }

    pub fn job_assets(&self, job_id: &str) -> Result<Vec<StudioAsset>, StudioError> {
        Ok(self.db.list_studio_assets(job_id)?)
    }

    /// Annule un job actif (ou déjà marqué interrompu).
    pub fn cancel_job(&self, job_id: &str) -> Result<StudioJob, StudioError> {
        let job = self.job(job_id)?;
        if matches!(job.status.as_str(), "done" | "failed" | "canceled") {
            return Err(StudioError::InvalidInput(format!(
                "le job {job_id} est déjà terminé ({})",
                job.status
            )));
        }
        if let Ok(active) = self.active.lock() {
            if let Some(token) = active.get(job_id) {
                token.cancel();
            }
        }
        self.db
            .set_studio_job_status(job_id, "canceled", Some("annulé par l'utilisateur"))?;
        self.job(job_id)
    }

    /// Relance un job interrompu, échoué ou annulé à partir du storyboard
    /// conservé dans son dossier.
    pub fn retry_job(&self, job_id: &str) -> Result<StudioJob, StudioError> {
        let job = self.job(job_id)?;
        if !matches!(job.status.as_str(), "interrupted" | "failed" | "canceled") {
            return Err(StudioError::InvalidInput(format!(
                "le job {job_id} n'est pas relançable (statut {})",
                job.status
            )));
        }
        if self.has_active_token(job_id) {
            return Err(StudioError::InvalidInput(format!(
                "le job {job_id} est déjà en cours"
            )));
        }
        if self.tts.is_none() {
            return Err(StudioError::Tts(
                "aucun moteur TTS détecté pour relancer le job".into(),
            ));
        }
        let Some(storyboard_path) = job.storyboard_path.as_deref() else {
            return Err(StudioError::InvalidInput(
                "storyboard_path absent : job non relançable".into(),
            ));
        };
        let storyboard = crate::storyboard::load_storyboard(Path::new(storyboard_path))?;
        storyboard.validate()?;
        let work_dir = Path::new(storyboard_path)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        self.db.clear_studio_job_assets(job_id)?;
        self.db.set_studio_job_status(job_id, "queued", None)?;
        self.db.set_studio_job_progress(job_id, 0.0)?;
        self.spawn_render(job_id.to_string(), storyboard, work_dir);
        self.job(job_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::binary_available;
    use crate::storyboard::parse_storyboard;
    use crate::tts::MockTts;
    use serde_json::json;

    fn board() -> crate::storyboard::Storyboard {
        parse_storyboard(
            &json!({
                "version": 1,
                "title": "Job Studio",
                "language": "fr",
                "fps": 24,
                "scenes": [
                    {"id": "intro", "layout": "title", "title": "Job court", "narration": "Un job court pour tester la persistance."}
                ]
            })
            .to_string(),
        )
        .expect("storyboard")
    }

    #[tokio::test]
    async fn interrupted_job_is_marked_and_can_be_retried_to_done() {
        if !binary_available("ffmpeg")
            || !binary_available("ffprobe")
            || !binary_available("rsvg-convert")
        {
            eprintln!("ffmpeg/rsvg absents : test de job réel ignoré");
            return;
        }
        let directory = tempfile::tempdir().expect("tempdir");
        let db = Arc::new(Db::open_in_memory().expect("db"));
        let storyboard_path = directory.path().join("storyboard.json");
        std::fs::write(
            &storyboard_path,
            serde_json::to_string_pretty(&board()).expect("json"),
        )
        .expect("write");
        let stale = db
            .create_studio_job(
                "render",
                "Job interrompu",
                Some(&storyboard_path.to_string_lossy()),
                None,
            )
            .expect("job");
        db.set_studio_job_status(&stale.id, "running", None)
            .expect("running");
        let service = StudioService::new(db.clone(), Some(Arc::new(MockTts::new(1.0))));
        let recovered = service.job(&stale.id).expect("job");
        assert_eq!(recovered.status, "interrupted");

        let retried = service.retry_job(&stale.id).expect("retry");
        assert_eq!(retried.status, "queued");
        let mut final_job = retried;
        for _ in 0..400 {
            final_job = service.job(&stale.id).expect("job");
            if matches!(final_job.status.as_str(), "done" | "failed" | "canceled") {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert_eq!(final_job.status, "done", "{final_job:?}");
        assert_eq!(final_job.progress_pct, 100.0);
        assert!(final_job
            .output_path
            .as_deref()
            .map(Path::new)
            .map(Path::is_file)
            .unwrap_or(false));
        let assets = service.job_assets(&stale.id).expect("assets");
        assert!(assets.iter().any(|asset| asset.kind == "voiceover"));
        assert!(assets.iter().any(|asset| asset.kind == "slide"));
        assert!(assets.iter().any(|asset| asset.kind == "subtitle"));
        assert!(assets.iter().any(|asset| asset.kind == "thumbnail"));
    }

    #[tokio::test]
    async fn cancel_marks_queued_job_canceled() {
        let db = Arc::new(Db::open_in_memory().expect("db"));
        let job = db
            .create_studio_job("render", "À annuler", None, None)
            .expect("job");
        let service = StudioService::new(db.clone(), Some(Arc::new(MockTts::new(1.0))));
        let canceled = service.cancel_job(&job.id).expect("cancel");
        assert_eq!(canceled.status, "canceled");
        assert!(service.cancel_job(&job.id).is_err());
        assert!(service.retry_job(&job.id).is_err());
    }

    #[tokio::test]
    async fn missing_tts_returns_clear_error() {
        let db = Arc::new(Db::open_in_memory().expect("db"));
        let service = StudioService::new(db, None);
        let error = service
            .create_job(board(), None, Some(PathBuf::from("/tmp/inutil")))
            .await
            .expect_err("sans TTS");
        assert!(error.to_string().contains("TTS"));
    }
}
