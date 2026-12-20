//! Commandes Tauri : génération d'images et galerie locale.

use glm_memory::{Db, GalleryImage, ImageJob, ImageJobItem, NewImageJobItem};
use serde::Deserialize;
use tauri::{AppHandle, Emitter, State};
use tokio_util::sync::CancellationToken;

use crate::images::{
    self, ImageConfig, ImageJobPayload, ImageModelsResult, JobGeneration, EVENT_IMAGE_GENERATED,
    EVENT_IMAGE_JOB,
};
use crate::state::AppState;

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn emit_generated(app: Option<&AppHandle>, image: &GalleryImage) {
    if let Some(app) = app {
        let _ = app.emit(EVENT_IMAGE_GENERATED, image.clone());
    }
}

/// Génère une image avec le provider configuré et l'enregistre dans la galerie.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn images_generate(
    app: AppHandle,
    state: State<'_, AppState>,
    prompt: String,
    size: Option<u32>,
    preset_id: Option<String>,
    custom_width: Option<u32>,
    custom_height: Option<u32>,
    anchor: Option<String>,
    prompt_used: Option<String>,
) -> Result<GalleryImage, String> {
    let prompt = prompt.trim().to_string();
    if prompt.is_empty() {
        return Err("Prompt vide : décrivez l'image à générer.".into());
    }
    let config = ImageConfig::load(&state.db);
    let image = if let Some(preset_id) = preset_id.filter(|value| !value.trim().is_empty()) {
        let anchor = images::parse_crop_anchor(anchor.as_deref())?;
        images::generate_and_record_preset(
            &state.db,
            &config,
            &prompt,
            prompt_used.as_deref(),
            preset_id.trim(),
            custom_width,
            custom_height,
            anchor,
            None,
            None,
        )
        .await?
    } else {
        let (width, height) = match size {
            Some(size) => (size, size),
            None => (config.width, config.height),
        };
        images::generate_and_record(&state.db, &config, &prompt, width, height).await?
    };
    emit_generated(Some(&app), &image);
    Ok(image)
}

/// Enrichit un prompt d'image via le provider LLM courant pour l'adapter au
/// format social cible (option « Adapter au réseau »).
#[tauri::command]
pub async fn images_enhance_prompt(
    state: State<'_, AppState>,
    prompt: String,
    preset_id: String,
    custom_width: Option<u32>,
    custom_height: Option<u32>,
    provider_id: String,
    model: String,
) -> Result<String, String> {
    images::enhance_prompt_with_provider(
        state.db.clone(),
        &prompt,
        &preset_id,
        custom_width,
        custom_height,
        &provider_id,
        &model,
    )
    .await
}

/// Entrée UI de déclinaison : un preset cible et sa stratégie.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclinePresetInput {
    pub preset_id: String,
    pub strategy: String,
    #[serde(default)]
    pub anchor: Option<String>,
}

/// Crée un job de déclinaison multi-réseaux et le lance en arrière-plan.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn images_decline(
    app: AppHandle,
    state: State<'_, AppState>,
    source_image_id: Option<String>,
    prompt: Option<String>,
    items: Vec<DeclinePresetInput>,
    chat_provider_id: Option<String>,
    chat_model: Option<String>,
) -> Result<ImageJobPayload, String> {
    if items.is_empty() {
        return Err("Sélectionnez au moins un format à décliner.".into());
    }
    let source = match source_image_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(id) => Some(
            state
                .db
                .get_image(id)
                .map_err(failure)?
                .ok_or_else(|| "Image source introuvable.".to_string())?,
        ),
        None => None,
    };
    let base_prompt = prompt
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| source.as_ref().map(|image| image.prompt.clone()))
        .unwrap_or_default();
    if base_prompt.trim().is_empty() {
        return Err("Prompt vide : décrivez l'image à décliner.".into());
    }
    let mut job_items = Vec::with_capacity(items.len());
    for input in &items {
        let strategy = input.strategy.trim().to_lowercase();
        if !matches!(strategy.as_str(), "derive" | "regenerate") {
            return Err(format!("Stratégie inconnue : {}", input.strategy));
        }
        let (width, height, platform, _safe_area) =
            images::resolve_preset_target(input.preset_id.trim(), None, None)?;
        if strategy == "derive" && source.is_none() {
            return Err(
                "La dérivation exige une image source : choisissez une image de la galerie ou utilisez la régénération."
                    .into(),
            );
        }
        let anchor = images::parse_crop_anchor(input.anchor.as_deref())?
            .as_str()
            .to_string();
        job_items.push(NewImageJobItem {
            preset_id: input.preset_id.trim().to_string(),
            platform,
            strategy,
            width,
            height,
            anchor,
        });
    }
    let chat_provider_id = chat_provider_id
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let chat_model = chat_model
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let (job, saved_items) = state
        .db
        .create_image_job(
            source.as_ref().map(|image| image.id.as_str()),
            &base_prompt,
            chat_provider_id.as_deref(),
            chat_model.as_deref(),
            &job_items,
        )
        .map_err(failure)?;
    let payload = ImageJobPayload {
        job,
        items: saved_items,
    };
    spawn_image_job(&app, state.inner(), &payload.job.id);
    Ok(payload)
}

/// Liste les jobs de déclinaison récents avec leurs éléments.
#[tauri::command(async)]
pub fn images_jobs_list(state: State<'_, AppState>) -> Result<Vec<ImageJobPayload>, String> {
    let jobs = state.db.list_image_jobs().map_err(failure)?;
    let mut payloads = Vec::with_capacity(jobs.len());
    for job in jobs {
        let items = state.db.list_image_job_items(&job.id).map_err(failure)?;
        payloads.push(ImageJobPayload { job, items });
    }
    Ok(payloads)
}

/// Annule globalement un job de déclinaison en cours.
#[tauri::command(async)]
pub fn images_job_cancel(state: State<'_, AppState>, job_id: String) -> Result<(), String> {
    if let Ok(map) = state.image_jobs.lock() {
        if let Some(token) = map.get(&job_id) {
            token.cancel();
        }
    }
    state.db.cancel_image_job(&job_id).map_err(failure)
}

/// Démarre (ou reprend) l'exécution en arrière-plan d'un job.
pub fn spawn_image_job(app: &AppHandle, state: &AppState, job_id: &str) {
    let token = CancellationToken::new();
    {
        let Ok(mut map) = state.image_jobs.lock() else {
            return;
        };
        if map.contains_key(job_id) {
            return;
        }
        map.insert(job_id.to_string(), token.clone());
    }
    let db = state.db.clone();
    let app = app.clone();
    let state_clone = state.clone();
    let job_id = job_id.to_string();
    tauri::async_runtime::spawn(async move {
        let config = ImageConfig::load(&db);
        let chat = db
            .get_image_job(&job_id)
            .ok()
            .flatten()
            .map(|job| (job.chat_provider_id, job.chat_model))
            .unwrap_or((None, None));
        let generate_db = db.clone();
        let generate_config = config.clone();
        let generate_provider = chat.0.clone();
        let generate_model = chat.1.clone();
        let generate =
            move |preset: &str, prompt: &str, _platform: &str, width: u32, height: u32| {
                let db = generate_db.clone();
                let config = generate_config.clone();
                let preset = preset.to_string();
                let prompt = prompt.to_string();
                let provider_id = generate_provider.clone();
                let model = generate_model.clone();
                async move {
                    let prompt_used = match (provider_id.as_deref(), model.as_deref()) {
                        (Some(provider_id), Some(model))
                            if !provider_id.trim().is_empty() && !model.trim().is_empty() =>
                        {
                            images::enhance_prompt_with_provider(
                                db.clone(),
                                &prompt,
                                &preset,
                                None,
                                None,
                                provider_id,
                                model,
                            )
                            .await
                            .unwrap_or_else(|_| prompt.clone())
                        }
                        _ => prompt.clone(),
                    };
                    let (request_width, request_height) =
                        images::preset_provider_size_for(&config, width, height);
                    let bytes = images::generate_bytes_inner(
                        &db,
                        &config,
                        &prompt_used,
                        request_width,
                        request_height,
                        false,
                    )
                    .await?;
                    Ok(JobGeneration {
                        bytes,
                        prompt_used,
                        provider: config.provider.clone(),
                        model: config.model.clone(),
                    })
                }
            };
        let progress_app = app.clone();
        let progress = move |job: &ImageJob, items: &[ImageJobItem]| {
            let payload = ImageJobPayload {
                job: job.clone(),
                items: items.to_vec(),
            };
            let _ = progress_app.emit(EVENT_IMAGE_JOB, payload);
        };
        let image_app = app.clone();
        let on_image = move |image: &GalleryImage| {
            let _ = image_app.emit(EVENT_IMAGE_GENERATED, image.clone());
        };
        let directory = images::image_dir();
        let _ = images::run_image_job(
            &db, &job_id, &directory, token, generate, progress, on_image,
        )
        .await;
        if let Ok(mut map) = state_clone.image_jobs.lock() {
            map.remove(&job_id);
        }
    });
}

/// Reprend silencieusement les jobs interrompus ou en attente au démarrage.
pub fn resume_image_jobs(app: &AppHandle, state: &AppState) {
    let (_, active) = match images::recover_interrupted_jobs(&state.db) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("Reprise des jobs d'images impossible : {error}");
            return;
        }
    };
    for job_id in active {
        spawn_image_job(app, state, &job_id);
    }
}

/// Découvre les modèles/checkpoints réels du provider configuré (ou des
/// valeurs surchargées par l'écran de réglages avant sauvegarde).
#[tauri::command]
pub async fn images_models(
    state: State<'_, AppState>,
    provider: Option<String>,
    base_url: Option<String>,
    provider_id: Option<String>,
) -> Result<ImageModelsResult, String> {
    let config = ImageConfig::resolve(
        &state.db,
        provider.as_deref(),
        base_url.as_deref(),
        provider_id.as_deref(),
    );
    Ok(images::discover_models(&config).await)
}

/// Liste la galerie, avec filtre optionnel par provider.
#[tauri::command(async)]
pub fn images_list(
    state: State<'_, AppState>,
    provider: Option<String>,
) -> Result<Vec<GalleryImage>, String> {
    images::list(&state.db, provider.as_deref())
}

/// Providers présents dans la galerie (pour construire le filtre).
#[tauri::command(async)]
pub fn images_providers(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    Ok(images::providers(&state.db))
}

/// Supprime une image de la galerie et son fichier.
#[tauri::command(async)]
pub fn images_delete(state: State<'_, AppState>, image_id: String) -> Result<(), String> {
    images::delete(&state.db, &image_id)
}

/// Marque ou démarque une image comme favorite.
#[tauri::command(async)]
pub fn images_favorite(
    state: State<'_, AppState>,
    image_id: String,
    favorite: bool,
) -> Result<(), String> {
    if state.db.get_image(&image_id).map_err(failure)?.is_none() {
        return Err("Image introuvable.".into());
    }
    state
        .db
        .set_image_favorite(&image_id, favorite)
        .map_err(failure)
}

/// Exporte une image de la galerie en PNG/JPEG (guides optionnels) vers un
/// chemin choisi (répertoire personnel).
#[tauri::command(async)]
pub fn images_export(
    state: State<'_, AppState>,
    image_id: String,
    path: String,
    format: Option<String>,
    quality: Option<u8>,
    guides: Option<bool>,
) -> Result<String, String> {
    images::export(
        &state.db,
        &image_id,
        &path,
        format.as_deref(),
        quality,
        guides.unwrap_or(false),
    )
}

/// Exporte toutes les images d'une déclinaison dans un ZIP local.
#[tauri::command(async)]
pub fn images_export_zip(
    state: State<'_, AppState>,
    group_id: String,
    path: String,
    format: Option<String>,
    quality: Option<u8>,
    guides: Option<bool>,
) -> Result<String, String> {
    images::export_zip(
        &state.db,
        &group_id,
        &path,
        format.as_deref(),
        quality,
        guides.unwrap_or(false),
    )
}

/// Ouvre une image de la galerie avec la visionneuse du bureau.
#[tauri::command(async)]
pub fn images_open(state: State<'_, AppState>, image_id: String) -> Result<(), String> {
    let path = gallery_path_for(&state.db, &image_id)?;
    std::process::Command::new("xdg-open")
        .arg(&path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| format!("Ouverture impossible : {error}"))?;
    Ok(())
}

fn gallery_path_for(db: &Db, image_id: &str) -> Result<std::path::PathBuf, String> {
    let image = db
        .get_image(image_id)
        .map_err(failure)?
        .ok_or_else(|| "Image introuvable.".to_string())?;
    images::gallery_path(&image.path)
}
