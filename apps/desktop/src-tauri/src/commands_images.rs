//! Commandes Tauri : génération d'images et galerie locale.

use glm_memory::{Db, GalleryImage};
use tauri::{AppHandle, Emitter, State};

use crate::images::{self, ImageConfig, ImageModelsResult, EVENT_IMAGE_GENERATED};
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
        &state.db,
        &prompt,
        &preset_id,
        custom_width,
        custom_height,
        &provider_id,
        &model,
    )
    .await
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

/// Exporte un PNG de la galerie vers un chemin choisi (répertoire personnel).
#[tauri::command(async)]
pub fn images_export(
    state: State<'_, AppState>,
    image_id: String,
    path: String,
) -> Result<String, String> {
    images::export(&state.db, &image_id, &path)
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
