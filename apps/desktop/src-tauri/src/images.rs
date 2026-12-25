//! Génération d'images (ComfyUI, Automatic1111, OpenAI, Gemini/Imagen) et
//! galerie locale.
//!
//! Les images sont écrites en PNG dans `~/.local/share/glm-desktop/images/`.
//! La base ne conserve que les métadonnées (prompt, provider, modèle, taille) :
//! aucun secret n'est stocké, les clés restent dans le Secret Service.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use glm_memory::{Db, GalleryImage, ImageJob, ImageJobItem};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::secrets;

mod providers;
pub use providers::*;

/// Bornes de taille d'image acceptées par l'outil et les réglages.
pub const MIN_SIZE: u32 = 256;
pub const MAX_SIZE: u32 = 2048;
/// Pas de quantification des tailles demandées (multiples « raisonnables »).
pub const SIZE_STEP: u32 = 64;
pub const DEFAULT_WIDTH: u32 = 1024;
pub const DEFAULT_HEIGHT: u32 = 1024;
pub const DEFAULT_STEPS: u32 = 25;
pub const DEFAULT_TIMEOUT_SECS: u64 = 180;
pub const MAX_PROMPT_CHARS: usize = 4_000;

pub const SETTING_PROVIDER: &str = "images.provider";
pub const SETTING_BASE_URL: &str = "images.baseUrl";
pub const SETTING_MODEL: &str = "images.model";
pub const SETTING_WIDTH: &str = "images.width";
pub const SETTING_HEIGHT: &str = "images.height";
pub const SETTING_STEPS: &str = "images.steps";
pub const SETTING_TIMEOUT: &str = "images.timeoutSec";
pub const SETTING_CLOUD_ENABLED: &str = "images.cloudEnabled";
pub const SETTING_PROVIDER_ID: &str = "images.providerId";
pub const SETTING_NEGATIVE: &str = "images.negativePrompt";

/// Événement IPC émis après une génération réussie.
pub const EVENT_IMAGE_GENERATED: &str = "images://generated";
/// Événement IPC émis à chaque progression de job de déclinaison.
pub const EVENT_IMAGE_JOB: &str = "images://job";

/// Configuration de génération résolue depuis les réglages et les providers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageConfig {
    /// `comfyui`, `a1111`, `openai`, `gemini` ou `openrouter`.
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub width: u32,
    pub height: u32,
    pub steps: u32,
    pub timeout_secs: u64,
    /// Opt-in explicite pour les providers cloud (`openai`, `gemini`).
    pub cloud_enabled: bool,
    pub provider_id: Option<String>,
    pub api_key: Option<String>,
    pub negative_prompt: String,
}

/// Retourne vrai si un provider de la table `providers` correspond au provider
/// d'images demandé (OpenAI, OpenRouter et Gemini sont distingués par leur
/// identifiant ou leur hôte, pour ne jamais réutiliser DeepSeek par erreur).
pub fn provider_matches_image_provider(provider: &str, entry: &glm_memory::Provider) -> bool {
    let base = entry.base_url.to_lowercase();
    match provider {
        "openrouter" => {
            entry.protocol == "openai"
                && (entry.id.eq_ignore_ascii_case("openrouter") || base.contains("openrouter.ai"))
        }
        "openai" => {
            entry.protocol == "openai"
                && !entry.id.eq_ignore_ascii_case("openrouter")
                && !base.contains("openrouter.ai")
        }
        "gemini" => entry.protocol == "google",
        _ => false,
    }
}

impl ImageConfig {
    /// Charge les réglages, en résolvant la clé du provider sélectionné.
    pub fn load(db: &Db) -> Self {
        Self::resolve(db, None, None, None)
    }

    /// Résout la configuration avec des surcharges optionnelles (utilisé par
    /// l'écran de réglages pour tester un provider avant/après sauvegarde).
    pub fn resolve(
        db: &Db,
        provider_override: Option<&str>,
        base_url_override: Option<&str>,
        provider_id_override: Option<&str>,
    ) -> Self {
        let provider = provider_override
            .map(|value| value.trim().to_lowercase())
            .filter(|value| is_known(value))
            .or_else(|| {
                db.get_setting(SETTING_PROVIDER)
                    .ok()
                    .flatten()
                    .map(|value| value.trim().to_lowercase())
                    .filter(|value| is_known(value))
            })
            .unwrap_or_else(|| "comfyui".to_string());
        let providers = db.list_providers().unwrap_or_default();
        let requested_provider = provider_id_override
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .or_else(|| {
                db.get_setting(SETTING_PROVIDER_ID)
                    .ok()
                    .flatten()
                    .filter(|value| !value.trim().is_empty())
            });
        let expected = expected_protocol(&provider);
        // La clé et l'URL d'un provider existant ne servent qu'aux providers
        // cloud : un provider OpenAI mémorisé ne doit pas déteindre sur
        // ComfyUI/A1111 après un changement de mode.
        let selected = expected.and_then(|protocol| {
            requested_provider
                .as_deref()
                .and_then(|id| providers.iter().find(|entry| entry.id == id))
                .filter(|entry| {
                    entry.protocol == protocol && provider_matches_image_provider(&provider, entry)
                })
                .or_else(|| {
                    providers.iter().find(|entry| {
                        entry.enabled
                            && entry.protocol == protocol
                            && provider_matches_image_provider(&provider, entry)
                    })
                })
        });

        let base_setting = base_url_override
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .or_else(|| {
                db.get_setting(SETTING_BASE_URL)
                    .ok()
                    .flatten()
                    .filter(|value| !value.trim().is_empty())
            });
        let base_url = base_setting
            .or_else(|| selected.map(|entry| entry.base_url.clone()))
            .unwrap_or_else(|| default_base_url(&provider).to_string());
        let model = db
            .get_setting(SETTING_MODEL)
            .ok()
            .flatten()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| default_model(&provider).to_string());
        let width = read_size(db, SETTING_WIDTH, DEFAULT_WIDTH);
        let height = read_size(db, SETTING_HEIGHT, DEFAULT_HEIGHT);
        let steps = db
            .get_setting(SETTING_STEPS)
            .ok()
            .flatten()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(DEFAULT_STEPS)
            .clamp(1, 80);
        let timeout_secs = db
            .get_setting(SETTING_TIMEOUT)
            .ok()
            .flatten()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(DEFAULT_TIMEOUT_SECS)
            .clamp(5, 600);
        let cloud_enabled = db
            .get_setting(SETTING_CLOUD_ENABLED)
            .ok()
            .flatten()
            .map(|value| value == "true")
            .unwrap_or(false);
        let api_key = selected.and_then(|entry| secrets::load(&entry.id).ok().flatten());
        let negative_prompt = db
            .get_setting(SETTING_NEGATIVE)
            .ok()
            .flatten()
            .unwrap_or_default();

        Self {
            provider,
            base_url,
            model,
            width,
            height,
            steps,
            timeout_secs,
            cloud_enabled,
            provider_id: selected.map(|entry| entry.id.clone()),
            api_key,
            negative_prompt,
        }
    }
}

fn read_size(db: &Db, key: &str, fallback: u32) -> u32 {
    db.get_setting(key)
        .ok()
        .flatten()
        .and_then(|value| value.parse::<u32>().ok())
        .map(normalize_size)
        .unwrap_or(fallback)
}

/// Vrai si le provider est un service cloud (opt-in obligatoire).
pub fn is_cloud(provider: &str) -> bool {
    matches!(provider, "openai" | "gemini" | "openrouter")
}

pub fn is_known(provider: &str) -> bool {
    matches!(
        provider,
        "comfyui" | "a1111" | "openai" | "gemini" | "openrouter"
    )
}

fn expected_protocol(provider: &str) -> Option<&'static str> {
    match provider {
        "openai" | "openrouter" => Some("openai"),
        "gemini" => Some("google"),
        _ => None,
    }
}

pub fn default_base_url(provider: &str) -> &'static str {
    match provider {
        "a1111" => "http://127.0.0.1:7860",
        "openai" => "https://api.openai.com",
        "gemini" => "https://generativelanguage.googleapis.com",
        "openrouter" => "https://openrouter.ai/api/v1",
        _ => "http://127.0.0.1:8188",
    }
}

pub fn default_model(provider: &str) -> &'static str {
    match provider {
        "a1111" => "",
        "openai" => "gpt-image-1",
        "gemini" => "imagen-3.0-generate-002",
        "openrouter" => "google/gemini-nano-banana-3",
        _ => "sd_xl_base_1.0.safetensors",
    }
}

/// Borne une taille dans `256..=2048` et l'arrondit au pas de 64.
pub fn normalize_size(value: u32) -> u32 {
    let clamped = value.clamp(MIN_SIZE, MAX_SIZE);
    let rounded = ((clamped + SIZE_STEP / 2) / SIZE_STEP) * SIZE_STEP;
    rounded.clamp(MIN_SIZE, MAX_SIZE)
}

/// Dossier de la galerie locale.
pub fn image_dir() -> PathBuf {
    glm_core::data_dir().join("images")
}

/// Image écrite sur disque avec ses dimensions réelles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedImage {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

/// Génère les octets PNG auprès du provider configuré.
///
/// Les providers cloud refusent de s'exécuter sans opt-in explicite
/// (`images.cloudEnabled` + cloud global autorisé).
pub async fn generate_bytes(
    db: &Db,
    config: &ImageConfig,
    prompt: &str,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    generate_bytes_inner(db, config, prompt, width, height, true).await
}

pub(crate) async fn generate_bytes_inner(
    db: &Db,
    config: &ImageConfig,
    prompt: &str,
    width: u32,
    height: u32,
    normalize_dimensions: bool,
) -> Result<Vec<u8>, String> {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err("Prompt vide : décrivez l'image à générer.".into());
    }
    if prompt.chars().count() > MAX_PROMPT_CHARS {
        return Err(format!(
            "Prompt trop long ({} caractères maximum).",
            MAX_PROMPT_CHARS
        ));
    }
    let (width, height) = if normalize_dimensions {
        (normalize_size(width), normalize_size(height))
    } else {
        (width.max(1), height.max(1))
    };

    if is_cloud(&config.provider) {
        if !config.cloud_enabled {
            return Err(
                "Génération cloud désactivée : activez « Autoriser la génération cloud » dans Réglages → Images."
                    .into(),
            );
        }
        let cloud_allowed = db
            .get_setting("providers.cloudEnabled")
            .ok()
            .flatten()
            .map(|value| value != "false")
            .unwrap_or(true);
        if !cloud_allowed {
            return Err("Le cloud est désactivé (Réglages → Confidentialité).".into());
        }
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(config.timeout_secs))
        .build()
        .map_err(|error| error.to_string())?;

    let bytes = match config.provider.as_str() {
        "a1111" => a1111_generate(config, &client, prompt, width, height).await?,
        "openai" => openai_generate(config, &client, prompt, width, height).await?,
        "gemini" => gemini_generate(config, &client, prompt, width, height).await?,
        "openrouter" => openrouter_generate(config, &client, prompt, width, height).await?,
        _ => comfyui_generate(config, &client, prompt, width, height).await?,
    };
    ensure_png(&bytes, &config.provider)
}

// ---- Presets réseaux sociaux, recadrage et adaptation ---------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafeArea {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Deserialize)]
struct CustomBounds {
    min: u32,
    max: u32,
}

#[derive(Debug, Clone, Deserialize)]
struct SocialPresetDef {
    id: String,
    platform: String,
    width: u32,
    height: u32,
    #[serde(default)]
    safe_area: Option<SafeArea>,
    #[serde(default)]
    customizable: bool,
    #[serde(default)]
    custom_bounds: Option<CustomBounds>,
}

fn social_preset_defs() -> &'static [SocialPresetDef] {
    static PRESETS: OnceLock<Vec<SocialPresetDef>> = OnceLock::new();
    PRESETS.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../../plugins-ui/gallery/src/lib/socialPresets.json"
        ))
        .unwrap_or_default()
    })
}

/// Identifiants du catalogue unique de presets (exposés au schéma de l'outil).
pub fn preset_ids() -> Vec<String> {
    social_preset_defs()
        .iter()
        .map(|preset| preset.id.clone())
        .collect()
}

/// Résout les dimensions cibles d'un preset (ou les bornes Personnalisé).
pub fn resolve_preset_target(
    preset_id: &str,
    custom_width: Option<u32>,
    custom_height: Option<u32>,
) -> Result<(u32, u32, String, Option<SafeArea>), String> {
    let preset = social_preset_defs()
        .iter()
        .find(|preset| preset.id == preset_id)
        .ok_or_else(|| format!("Preset inconnu : {preset_id}"))?;
    let (width, height) = if preset.customizable {
        let bounds = preset
            .custom_bounds
            .as_ref()
            .map(|bounds| (bounds.min, bounds.max))
            .unwrap_or((128, 4096));
        let width = custom_width.unwrap_or(preset.width);
        let height = custom_height.unwrap_or(preset.height);
        if width < bounds.0 || width > bounds.1 || height < bounds.0 || height > bounds.1 {
            return Err(format!(
                "Dimensions personnalisées hors bornes ({}–{} px) : {width}×{height}",
                bounds.0, bounds.1
            ));
        }
        (width, height)
    } else {
        (preset.width, preset.height)
    };
    Ok((
        width,
        height,
        preset.platform.clone(),
        preset.safe_area.clone(),
    ))
}

/// Ancrage vertical du recadrage couverture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CropAnchor {
    #[default]
    Center,
    Top,
    Bottom,
}

impl CropAnchor {
    pub fn as_str(self) -> &'static str {
        match self {
            CropAnchor::Center => "center",
            CropAnchor::Top => "top",
            CropAnchor::Bottom => "bottom",
        }
    }
}

pub fn parse_crop_anchor(value: Option<&str>) -> Result<CropAnchor, String> {
    match value.unwrap_or("center").trim().to_lowercase().as_str() {
        "" | "center" | "centre" => Ok(CropAnchor::Center),
        "top" | "haut" => Ok(CropAnchor::Top),
        "bottom" | "bas" => Ok(CropAnchor::Bottom),
        other => Err(format!(
            "Ancrage de recadrage inconnu : {other} (center, top ou bottom)"
        )),
    }
}

/// Upscale maximal autorisé par le recadrage (110 %).
pub const MAX_CROP_UPSCALE: f64 = 1.10;

/// Recadre l'image en couverture aux dimensions exactes, sans déformation ni
/// upscale au-delà de 110 %.
pub fn crop_cover_png(
    bytes: &[u8],
    target_width: u32,
    target_height: u32,
    anchor: CropAnchor,
) -> Result<Vec<u8>, String> {
    if target_width == 0 || target_height == 0 || target_width > 8192 || target_height > 8192 {
        return Err(format!(
            "Dimensions cibles invalides : {target_width}×{target_height}"
        ));
    }
    if bytes.is_empty() || bytes.len() > 64 * 1024 * 1024 {
        return Err("Image source invalide.".into());
    }
    let source = image::load_from_memory(bytes)
        .map_err(|error| format!("Image source illisible ({error})"))?;
    let (source_width, source_height) = (source.width(), source.height());
    if source_width == 0 || source_height == 0 {
        return Err("Image source vide.".into());
    }
    if source_width == target_width && source_height == target_height {
        return ensure_png(bytes, "preset");
    }
    let scale = f64::max(
        target_width as f64 / source_width as f64,
        target_height as f64 / source_height as f64,
    );
    if scale > MAX_CROP_UPSCALE + 1e-6 {
        return Err(format!(
            "Recadrage impossible : upscale {:.0} % dépasse 110 % (source {}×{} → cible {}×{}) — régénérez dans un format plus grand.",
            (scale - 1.0) * 100.0,
            source_width,
            source_height,
            target_width,
            target_height
        ));
    }
    let resized_width = ((source_width as f64 * scale).ceil() as u32).max(target_width);
    let resized_height = ((source_height as f64 * scale).ceil() as u32).max(target_height);
    let resized = image::imageops::resize(
        &source,
        resized_width,
        resized_height,
        image::imageops::FilterType::Lanczos3,
    );
    let offset_x = (resized.width().saturating_sub(target_width)) / 2;
    let offset_y = match anchor {
        CropAnchor::Top => 0,
        CropAnchor::Bottom => resized.height().saturating_sub(target_height),
        CropAnchor::Center => resized.height().saturating_sub(target_height) / 2,
    };
    let cropped =
        image::imageops::crop_imm(&resized, offset_x, offset_y, target_width, target_height)
            .to_image();
    let mut cursor = std::io::Cursor::new(Vec::new());
    cropped
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|error| format!("Encodage PNG du recadrage impossible ({error})"))?;
    ensure_png(&cursor.into_inner(), "preset")
}

fn round_multiple_8(value: u32) -> u32 {
    let rounded = ((value + 4) / 8) * 8;
    rounded.clamp(64, 4096)
}

/// Taille demandée au provider : dims bornées/multiples de 8 en local,
/// dimensions cibles pour les providers cloud qui adaptent eux-mêmes.
pub(crate) fn preset_provider_size_for(
    config: &ImageConfig,
    width: u32,
    height: u32,
) -> (u32, u32) {
    preset_provider_size(config, width, height)
}

fn preset_provider_size(config: &ImageConfig, width: u32, height: u32) -> (u32, u32) {
    match config.provider.as_str() {
        "comfyui" | "a1111" => {
            let max_side = 2048u32;
            let max_dim = width.max(height);
            let (width, height) = if max_dim > max_side {
                let scale = max_side as f64 / max_dim as f64;
                (
                    (width as f64 * scale).round() as u32,
                    (height as f64 * scale).round() as u32,
                )
            } else {
                (width, height)
            };
            (round_multiple_8(width), round_multiple_8(height))
        }
        _ => (width.max(1), height.max(1)),
    }
}

/// Génère une image pour un preset puis la recadre aux dimensions exactes et
/// enregistre toutes les métadonnées sociales.
#[allow(clippy::too_many_arguments)]
pub async fn generate_and_record_preset(
    db: &Db,
    config: &ImageConfig,
    prompt: &str,
    prompt_used: Option<&str>,
    preset_id: &str,
    custom_width: Option<u32>,
    custom_height: Option<u32>,
    anchor: CropAnchor,
    source_image_id: Option<&str>,
    group_id: Option<&str>,
) -> Result<GalleryImage, String> {
    generate_and_record_preset_in(
        &image_dir(),
        db,
        config,
        prompt,
        prompt_used,
        preset_id,
        custom_width,
        custom_height,
        anchor,
        source_image_id,
        group_id,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn generate_and_record_preset_in(
    directory: &Path,
    db: &Db,
    config: &ImageConfig,
    prompt: &str,
    prompt_used: Option<&str>,
    preset_id: &str,
    custom_width: Option<u32>,
    custom_height: Option<u32>,
    anchor: CropAnchor,
    source_image_id: Option<&str>,
    group_id: Option<&str>,
) -> Result<GalleryImage, String> {
    let prompt = prompt.trim();
    let used = prompt_used
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(prompt);
    let (target_width, target_height, platform, _safe_area) =
        resolve_preset_target(preset_id, custom_width, custom_height)?;
    let (request_width, request_height) = preset_provider_size(config, target_width, target_height);
    let bytes =
        generate_bytes_inner(db, config, used, request_width, request_height, false).await?;
    let cropped = crop_cover_png(&bytes, target_width, target_height, anchor)?;
    let saved = save_png_in(directory, &cropped, used, &config.provider)?;
    record_with_metadata(
        db,
        &saved,
        prompt,
        used,
        &config.provider,
        &config.model,
        Some(preset_id),
        Some(&platform),
        source_image_id,
        group_id,
    )
}

/// Enrichit un prompt via le provider LLM courant pour l'adapter au format.
#[allow(clippy::too_many_arguments)]
pub async fn enhance_prompt_with_provider(
    db: Arc<Db>,
    prompt: &str,
    preset_id: &str,
    custom_width: Option<u32>,
    custom_height: Option<u32>,
    provider_id: &str,
    model: &str,
) -> Result<String, String> {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err("Prompt vide : décrivez l'image à générer.".into());
    }
    let model = model.trim();
    if model.is_empty() {
        return Err("Aucun modèle de chat sélectionné pour adapter le prompt.".into());
    }
    let (width, height, platform, safe_area) =
        resolve_preset_target(preset_id, custom_width, custom_height)?;
    let safe_hint = safe_area
        .map(|area| {
            format!(
                " Zone sûre importante : {}×{} centrée en ({}, {}).",
                area.width, area.height, area.x, area.y
            )
        })
        .unwrap_or_default();
    let system = format!(
        "Tu es directeur artistique. Reformule le prompt de l'utilisateur en un prompt d'image professionnel adapté au réseau {platform}, format {width}×{height} ({preset_id}).{safe_hint} Précise cadrage, composition, éclairage et style si utile, sans inventer de marque ni de texte illisible. Réponds uniquement par le prompt reformulé, en une seule phrase ou un court paragraphe, sans guillemets ni explication."
    );
    let provider = crate::commands::resolve_provider(&db, provider_id)?;
    let provider = crate::llm_meter::metered_provider(
        provider,
        db.clone(),
        "image_prompt",
        None,
        None,
        provider_id.to_string(),
    );
    let mut receiver = provider
        .chat(
            model,
            vec![
                glm_llm::Message::system(system),
                glm_llm::Message::user(prompt),
            ],
            Vec::new(),
            tokio_util::sync::CancellationToken::new(),
        )
        .await
        .map_err(|error| format!("Enrichissement du prompt impossible : {error}"))?;
    let collect = async {
        let mut text = String::new();
        while let Some(event) = receiver.recv().await {
            match event {
                glm_llm::ChatEvent::Token { delta } => text.push_str(&delta),
                glm_llm::ChatEvent::Done { .. } => break,
                glm_llm::ChatEvent::Error { message } => return Err(message),
                _ => {}
            }
        }
        Ok::<String, String>(text)
    };
    let text = tokio::time::timeout(Duration::from_secs(45), collect)
        .await
        .map_err(|_| "Enrichissement du prompt : délai dépassé.".to_string())?
        .map_err(|error| format!("Enrichissement du prompt impossible : {error}"))?;
    let trimmed = text.trim().trim_matches('"').trim().to_string();
    if trimmed.is_empty() {
        return Err("Le modèle n'a renvoyé aucun prompt enrichi.".into());
    }
    Ok(trimmed)
}

/// Décode l'image reçue (PNG, JPEG, WebP ou GIF) et la convertit en PNG si
/// nécessaire : la galerie et les exports sont toujours des PNG.
pub fn ensure_png(bytes: &[u8], label: &str) -> Result<Vec<u8>, String> {
    if png_size(bytes).is_some() {
        return Ok(bytes.to_vec());
    }
    if bytes.is_empty() || bytes.len() > 64 * 1024 * 1024 {
        return Err(format!("{label} : taille d'image invalide."));
    }
    let image = image::load_from_memory(bytes)
        .map_err(|error| format!("{label} : image reçue illisible ({error})"))?;
    let (width, height) = (image.width(), image.height());
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err(format!(
            "{label} : dimensions d'image invalides ({width}×{height})."
        ));
    }
    let mut cursor = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|error| format!("{label} : conversion PNG impossible ({error})"))?;
    let converted = cursor.into_inner();
    if png_size(&converted).is_none() {
        return Err(format!("{label} : conversion PNG invalide."));
    }
    Ok(converted)
}

/// Option de modèle d'image exposée à l'UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageModelOption {
    pub id: String,
    pub name: String,
}

/// Résultat de la découverte de modèles pour un provider d'images.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageModelsResult {
    pub provider: String,
    pub models: Vec<ImageModelOption>,
    pub error: Option<String>,
    pub default_model: String,
}

/// Interroge le provider configuré pour lister ses modèles/checkpoints réels.
pub async fn discover_models(config: &ImageConfig) -> ImageModelsResult {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(config.timeout_secs.clamp(5, 30)))
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            return ImageModelsResult {
                provider: config.provider.clone(),
                models: Vec::new(),
                error: Some(error.to_string()),
                default_model: default_model(&config.provider).to_string(),
            };
        }
    };
    let result = match config.provider.as_str() {
        "a1111" => discover_a1111_models(config, &client).await,
        "openai" => discover_openai_models(config, &client).await,
        "gemini" => discover_gemini_models(config, &client).await,
        "openrouter" => discover_openrouter_models(config, &client).await,
        _ => discover_comfyui_models(config, &client).await,
    };
    match result {
        Ok(models) => ImageModelsResult {
            provider: config.provider.clone(),
            models,
            error: None,
            default_model: default_model(&config.provider).to_string(),
        },
        Err(error) => ImageModelsResult {
            provider: config.provider.clone(),
            models: Vec::new(),
            error: Some(error),
            default_model: default_model(&config.provider).to_string(),
        },
    }
}

/// Génère puis enregistre l'image dans la galerie et en base.
pub async fn generate_and_record(
    db: &Db,
    config: &ImageConfig,
    prompt: &str,
    width: u32,
    height: u32,
) -> Result<GalleryImage, String> {
    let bytes = generate_bytes(db, config, prompt, width, height).await?;
    let saved = save_png(&bytes, prompt, &config.provider)?;
    record(db, &saved, prompt, &config.provider, &config.model)
}

/// Écrit le PNG dans la galerie avec un nom horodaté et haché.
pub fn save_png(bytes: &[u8], prompt: &str, provider: &str) -> Result<SavedImage, String> {
    save_png_in(&image_dir(), bytes, prompt, provider)
}

/// Variante testable : écrit dans un dossier explicite.
pub fn save_png_in(
    directory: &Path,
    bytes: &[u8],
    prompt: &str,
    provider: &str,
) -> Result<SavedImage, String> {
    let (width, height) =
        png_size(bytes).ok_or_else(|| "L'image reçue n'est pas un PNG valide.".to_string())?;
    std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let path = unique_path(directory.join(image_file_name(prompt, provider)));
    std::fs::write(&path, bytes).map_err(|error| error.to_string())?;
    Ok(SavedImage {
        path: path.to_string_lossy().into_owned(),
        width,
        height,
        bytes: bytes.len() as u64,
    })
}

/// Enregistre les métadonnées de l'image en base.
pub fn record(
    db: &Db,
    saved: &SavedImage,
    prompt: &str,
    provider: &str,
    model: &str,
) -> Result<GalleryImage, String> {
    db.insert_image(
        &saved.path,
        prompt.trim(),
        provider,
        model,
        saved.width,
        saved.height,
        saved.bytes,
    )
    .map_err(|error| error.to_string())
}

#[allow(clippy::too_many_arguments)]
pub fn record_with_metadata(
    db: &Db,
    saved: &SavedImage,
    prompt: &str,
    prompt_used: &str,
    provider: &str,
    model: &str,
    preset_id: Option<&str>,
    platform: Option<&str>,
    source_image_id: Option<&str>,
    group_id: Option<&str>,
) -> Result<GalleryImage, String> {
    db.insert_image_with_metadata(
        &saved.path,
        prompt.trim(),
        provider,
        model,
        saved.width,
        saved.height,
        saved.bytes,
        preset_id,
        platform,
        Some(prompt_used.trim()),
        source_image_id,
        group_id,
    )
    .map_err(|error| error.to_string())
}

fn unique_path(candidate: PathBuf) -> PathBuf {
    if !candidate.exists() {
        return candidate;
    }
    let stem = candidate
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".to_string());
    let parent = candidate.parent().unwrap_or_else(|| Path::new("."));
    for index in 1..1000 {
        let path = parent.join(format!("{stem}-{index}.png"));
        if !path.exists() {
            return path;
        }
    }
    candidate
}

/// Nom de fichier : date lisible + empreinte du prompt et d'un aléa.
pub fn image_file_name(prompt: &str, provider: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(prompt.as_bytes());
    hasher.update(provider.as_bytes());
    hasher.update(glm_memory::now_ms().to_le_bytes());
    hasher.update(uuid::Uuid::new_v4().as_bytes());
    let hash = format!("{:x}", hasher.finalize());
    format!(
        "{}-{}.png",
        chrono::Local::now().format("%Y%m%d-%H%M%S"),
        &hash[..10]
    )
}

/// Dimensions lues dans l'en-tête PNG (IHDR).
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    if width == 0 || height == 0 {
        None
    } else {
        Some((width, height))
    }
}

/// Lit uniquement les 24 premiers octets d'un PNG (dimensions).
pub fn png_size_from_file(path: &Path) -> Option<(u32, u32)> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut header = [0u8; 24];
    file.read_exact(&mut header).ok()?;
    png_size(&header)
}

/// Décode une chaîne base64 (avec ou sans préfixe `data:`).
pub fn decode_image_base64(encoded: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;

    let cleaned = encoded.trim();
    let payload = cleaned
        .split_once("base64,")
        .map(|(_, rest)| rest)
        .unwrap_or(cleaned);
    let compact: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() {
        return Err("Réponse base64 vide.".into());
    }
    base64::engine::general_purpose::STANDARD
        .decode(compact.as_bytes())
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(compact.as_bytes()))
        .map_err(|error| format!("Base64 invalide : {error}"))
}

// ---- File de déclinaison multi-réseaux ------------------------------------

/// Résultat d'un appel de génération pour une régénération de job.
pub struct JobGeneration {
    pub bytes: Vec<u8>,
    pub prompt_used: String,
    pub provider: String,
    pub model: String,
}

/// Instantané d'un job et de ses éléments, émis vers l'UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageJobPayload {
    pub job: ImageJob,
    pub items: Vec<ImageJobItem>,
}

pub fn job_payload(db: &Db, job_id: &str) -> Result<Option<ImageJobPayload>, String> {
    let job = db
        .get_image_job(job_id)
        .map_err(|error| error.to_string())?;
    let Some(job) = job else {
        return Ok(None);
    };
    let items = db
        .list_image_job_items(job_id)
        .map_err(|error| error.to_string())?;
    Ok(Some(ImageJobPayload { job, items }))
}

/// Traite un job de déclinaison dans l'ordre des presets : dérivation par
/// recadrage de l'image source ou régénération via le provider d'images.
///
/// Le générateur est injecté pour être testable avec un provider mocké.
#[allow(clippy::too_many_arguments)]
pub async fn run_image_job<G, Fut, P, I>(
    db: &Db,
    job_id: &str,
    image_dir: &Path,
    cancel: tokio_util::sync::CancellationToken,
    generate: G,
    on_progress: P,
    on_image: I,
) -> Result<ImageJob, String>
where
    G: Fn(&str, &str, &str, u32, u32) -> Fut + Send + Sync,
    Fut: std::future::Future<Output = Result<JobGeneration, String>> + Send,
    P: Fn(&ImageJob, &[ImageJobItem]) + Send + Sync,
    I: Fn(&GalleryImage) + Send + Sync,
{
    let job = db
        .get_image_job(job_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Job d'images introuvable.".to_string())?;
    if matches!(job.status.as_str(), "done" | "failed" | "canceled") {
        return Ok(job);
    }
    db.set_image_job_status(job_id, "running", None)
        .map_err(|error| error.to_string())?;
    let progress = |db: &Db| {
        if let Ok(Some(payload)) = job_payload(db, job_id) {
            on_progress(&payload.job, &payload.items);
        }
    };
    progress(db);

    let items = db
        .list_image_job_items(job_id)
        .map_err(|error| error.to_string())?;
    for item in items {
        if cancel.is_cancelled() {
            break;
        }
        if item.status == "done" {
            continue;
        }
        db.set_image_job_item_status(&item.id, "running", None, None, None)
            .map_err(|error| error.to_string())?;
        progress(db);

        let result: Result<GalleryImage, String> = match item.strategy.as_str() {
            "derive" => run_derive_item(db, image_dir, &job, &item),
            "regenerate" => {
                match generate(
                    &item.preset_id,
                    &job.prompt,
                    &item.platform,
                    item.width,
                    item.height,
                )
                .await
                {
                    Ok(generation) => {
                        if cancel.is_cancelled() {
                            break;
                        }
                        (|| -> Result<GalleryImage, String> {
                            let anchor = parse_crop_anchor(Some(&item.anchor))?;
                            let cropped =
                                crop_cover_png(&generation.bytes, item.width, item.height, anchor)?;
                            let saved = save_png_in(
                                image_dir,
                                &cropped,
                                &generation.prompt_used,
                                &generation.provider,
                            )?;
                            record_with_metadata(
                                db,
                                &saved,
                                &job.prompt,
                                &generation.prompt_used,
                                &generation.provider,
                                &generation.model,
                                Some(&item.preset_id),
                                Some(&item.platform),
                                job.source_image_id.as_deref(),
                                Some(&job.group_id),
                            )
                        })()
                    }
                    Err(error) => Err(error),
                }
            }
            other => Err(format!("Stratégie de déclinaison inconnue : {other}")),
        };

        if cancel.is_cancelled() {
            break;
        }
        match result {
            Ok(image) => {
                db.set_image_job_item_status(
                    &item.id,
                    "done",
                    Some(&image.id),
                    None,
                    image.prompt_used.as_deref(),
                )
                .map_err(|error| error.to_string())?;
                on_image(&image);
            }
            Err(error) => {
                db.set_image_job_item_status(&item.id, "failed", None, Some(&error), None)
                    .map_err(|error| error.to_string())?;
            }
        }
        progress(db);
    }

    let current = db
        .get_image_job(job_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Job d'images introuvable.".to_string())?;
    if cancel.is_cancelled() || current.status == "canceled" {
        let _ = db.cancel_image_job(job_id);
        progress(db);
        return db
            .get_image_job(job_id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "Job d'images introuvable.".to_string());
    }
    let items = db
        .list_image_job_items(job_id)
        .map_err(|error| error.to_string())?;
    let done = items.iter().filter(|item| item.status == "done").count();
    let failed = items.iter().filter(|item| item.status == "failed").count();
    if done == 0 && failed > 0 {
        let first_error = items
            .iter()
            .find_map(|item| item.error.clone())
            .unwrap_or_else(|| "Tous les éléments du job ont échoué.".to_string());
        db.set_image_job_status(job_id, "failed", Some(&first_error))
            .map_err(|error| error.to_string())?;
    } else {
        let job_error = if failed > 0 {
            Some(format!("{failed} élément(s) en échec"))
        } else {
            None
        };
        db.set_image_job_status(job_id, "done", job_error.as_deref())
            .map_err(|error| error.to_string())?;
    }
    progress(db);
    db.get_image_job(job_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Job d'images introuvable.".to_string())
}

fn run_derive_item(
    db: &Db,
    image_dir: &Path,
    job: &ImageJob,
    item: &ImageJobItem,
) -> Result<GalleryImage, String> {
    let source_id = job
        .source_image_id
        .as_deref()
        .ok_or_else(|| "Dérivation impossible : aucune image source.".to_string())?;
    let source = db
        .get_image(source_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Image source introuvable dans la galerie.".to_string())?;
    let source_path = PathBuf::from(&source.path);
    if !source_path.is_file() {
        return Err(format!("Fichier source introuvable : {}", source.path));
    }
    let bytes = std::fs::read(&source_path)
        .map_err(|error| format!("Lecture de l'image source impossible : {error}"))?;
    let anchor = parse_crop_anchor(Some(&item.anchor))?;
    let cropped = crop_cover_png(&bytes, item.width, item.height, anchor)?;
    let prompt_used = source
        .prompt_used
        .clone()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| (!source.prompt.trim().is_empty()).then(|| source.prompt.clone()))
        .unwrap_or_else(|| job.prompt.clone());
    let saved = save_png_in(image_dir, &cropped, &prompt_used, &source.provider)?;
    let prompt = if job.prompt.trim().is_empty() {
        source.prompt.as_str()
    } else {
        job.prompt.as_str()
    };
    record_with_metadata(
        db,
        &saved,
        prompt,
        &prompt_used,
        &source.provider,
        &source.model,
        Some(&item.preset_id),
        Some(&item.platform),
        Some(&source.id),
        Some(&job.group_id),
    )
}

/// Restaure les jobs au démarrage : marque les jobs `running` comme
/// `interrupted`, puis renvoie les identifiants actifs à reprendre.
pub fn recover_interrupted_jobs(db: &Db) -> Result<(usize, Vec<String>), String> {
    let interrupted = db
        .mark_running_image_jobs_interrupted()
        .map_err(|error| error.to_string())?;
    let active = db
        .list_active_image_job_ids()
        .map_err(|error| error.to_string())?;
    Ok((interrupted, active))
}

// ---- Galerie ---------------------------------------------------------------

/// Liste la galerie, filtre optionnel par provider, et importe les PNG
/// déposés manuellement dans le dossier.
pub fn list(db: &Db, provider: Option<&str>) -> Result<Vec<GalleryImage>, String> {
    sync_orphans(db);
    let provider = provider
        .map(str::trim)
        .filter(|value| !value.is_empty() && *value != "all");
    let mut images = db
        .list_images(provider)
        .map_err(|error| error.to_string())?;
    images.retain(|image| {
        let exists = Path::new(&image.path).is_file();
        if !exists {
            // Fiche orpheline (fichier supprimé à la main) : on la retire.
            let _ = db.delete_image(&image.id);
        }
        exists
    });
    Ok(images)
}

/// Providers distincts présents dans la galerie (pour le filtre).
pub fn providers(db: &Db) -> Vec<String> {
    let mut providers: Vec<String> = db
        .list_images(None)
        .unwrap_or_default()
        .into_iter()
        .map(|image| image.provider)
        .filter(|provider| !provider.trim().is_empty())
        .collect();
    providers.sort();
    providers.dedup();
    providers
}

/// Ajoute à la base les PNG présents dans le dossier mais non enregistrés.
pub fn sync_orphans(db: &Db) -> usize {
    let directory = image_dir();
    let Ok(entries) = std::fs::read_dir(&directory) else {
        return 0;
    };
    let mut imported = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().map(|value| value != "png").unwrap_or(true) {
            continue;
        }
        let text = path.to_string_lossy().into_owned();
        if db.image_by_path(&text).ok().flatten().is_some() {
            continue;
        }
        let Some((width, height)) = png_size_from_file(&path) else {
            continue;
        };
        let bytes = entry.metadata().map(|metadata| metadata.len()).unwrap_or(0);
        if db
            .insert_image(&text, "", "imported", "", width, height, bytes)
            .is_ok()
        {
            imported += 1;
        }
    }
    imported
}

/// Vérifie qu'un chemin appartient bien au dossier de la galerie.
pub fn gallery_path(path: &str) -> Result<PathBuf, String> {
    let canonical = std::fs::canonicalize(path)
        .map_err(|error| format!("Image introuvable : {path} ({error})"))?;
    let directory = std::fs::canonicalize(image_dir()).map_err(|error| error.to_string())?;
    if !canonical.starts_with(&directory) {
        return Err("Cette image n'appartient pas à la galerie.".into());
    }
    Ok(canonical)
}

/// Supprime le fichier et sa fiche.
pub fn delete(db: &Db, id: &str) -> Result<(), String> {
    let image = db
        .get_image(id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Image introuvable.".to_string())?;
    if let Ok(path) = gallery_path(&image.path) {
        std::fs::remove_file(&path).map_err(|error| format!("Suppression impossible : {error}"))?;
    }
    db.delete_image(id).map_err(|error| error.to_string())
}

/// Zone sûre déclarée par le catalogue pour un preset donné.
pub fn safe_area_for_preset(preset_id: &str) -> Option<SafeArea> {
    social_preset_defs()
        .iter()
        .find(|preset| preset.id == preset_id)
        .and_then(|preset| preset.safe_area.clone())
}

/// Dessine les guides de zone sûre sur une copie (assombrit l'extérieur et
/// trace un cadre accentué), sans changer les dimensions.
pub fn overlay_safe_area(bytes: &[u8], safe: &SafeArea) -> Result<Vec<u8>, String> {
    if bytes.is_empty() || bytes.len() > 64 * 1024 * 1024 {
        return Err("Image source invalide.".into());
    }
    let source = image::load_from_memory(bytes)
        .map_err(|error| format!("Image source illisible ({error})"))?;
    let mut rgba = source.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err(format!("Dimensions d'image invalides ({width}×{height})."));
    }
    let x0 = safe.x.min(width);
    let y0 = safe.y.min(height);
    let x1 = safe.x.saturating_add(safe.width).min(width);
    let y1 = safe.y.saturating_add(safe.height).min(height);
    if safe.width == 0 || safe.height == 0 || x1 <= x0 || y1 <= y0 {
        return Err("Zone sûre hors de l'image.".into());
    }
    let border = 4u32.min((x1 - x0) / 2).min((y1 - y0) / 2).max(1);
    for y in 0..height {
        for x in 0..width {
            let inside = x >= x0 && x < x1 && y >= y0 && y < y1;
            if inside {
                let on_border = x < x0 + border
                    || x >= x1.saturating_sub(border)
                    || y < y0 + border
                    || y >= y1.saturating_sub(border);
                if on_border {
                    rgba.put_pixel(x, y, image::Rgba([56, 189, 248, 255]));
                }
            } else {
                let pixel = rgba.get_pixel_mut(x, y);
                pixel.0[0] = (pixel.0[0] as f32 * 0.55) as u8;
                pixel.0[1] = (pixel.0[1] as f32 * 0.55) as u8;
                pixel.0[2] = (pixel.0[2] as f32 * 0.55) as u8;
            }
        }
    }
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(rgba)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|error| format!("Encodage PNG des guides impossible ({error})"))?;
    Ok(cursor.into_inner())
}

/// Normalise le format d'export (`png` ou `jpeg`).
pub fn normalize_export_format(format: Option<&str>) -> Result<&'static str, String> {
    match format.unwrap_or("png").trim().to_lowercase().as_str() {
        "" | "png" => Ok("png"),
        "jpeg" | "jpg" => Ok("jpeg"),
        other => Err(format!("Format d'export inconnu : {other} (png ou jpeg)")),
    }
}

/// Produit les octets exportés : conversion PNG/JPEG avec qualité réglable et
/// superposition optionnelle des guides de zone sûre.
pub fn render_export(
    source: &[u8],
    preset_id: Option<&str>,
    format: Option<&str>,
    quality: Option<u8>,
    guides: bool,
) -> Result<Vec<u8>, String> {
    let format = normalize_export_format(format)?;
    if !guides && format == "png" {
        return ensure_png(source, "export");
    }
    let working = if guides {
        let preset_id =
            preset_id.ok_or_else(|| "Aucun format associé : guides indisponibles.".to_string())?;
        let safe = safe_area_for_preset(preset_id)
            .ok_or_else(|| "Ce format n'a pas de zone sûre définie.".to_string())?;
        overlay_safe_area(source, &safe)?
    } else {
        source.to_vec()
    };
    if format == "png" {
        return Ok(working);
    }
    let decoded = image::load_from_memory(&working)
        .map_err(|error| format!("Image source illisible ({error})"))?;
    let rgb = decoded.to_rgb8();
    let quality = quality.unwrap_or(90).clamp(1, 100);
    let mut cursor = std::io::Cursor::new(Vec::new());
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, quality);
    encoder
        .encode_image(&image::DynamicImage::ImageRgb8(rgb))
        .map_err(|error| format!("Encodage JPEG impossible ({error})"))?;
    Ok(cursor.into_inner())
}

fn fold_latin(character: char) -> char {
    match character.to_lowercase().next().unwrap_or(character) {
        'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' | 'ì' => 'i',
        'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        'ÿ' => 'y',
        other => other,
    }
}

fn slug_component(value: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut previous_dash = false;
    for character in value.chars() {
        let folded = fold_latin(character);
        if folded.is_ascii_alphanumeric() {
            out.push(folded.to_ascii_lowercase());
            previous_dash = false;
        } else if !previous_dash && !out.is_empty() {
            out.push('-');
            previous_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    let limited: String = trimmed.chars().take(48).collect();
    let limited = limited.trim_end_matches('-').to_string();
    if limited.is_empty() {
        fallback.to_string()
    } else {
        limited
    }
}

/// Slug lisible dérivé du prompt pour les noms de fichiers exportés.
pub fn export_slug(prompt: &str) -> String {
    slug_component(prompt, "image")
}

/// Nom de fichier normalisé `<plateforme>-<preset>-<slug>.<ext>`.
pub fn default_export_name(
    image: &GalleryImage,
    format: Option<&str>,
    guides: bool,
) -> Result<String, String> {
    let format = normalize_export_format(format)?;
    let extension = if format == "jpeg" { "jpg" } else { "png" };
    let platform = slug_component(image.platform.as_deref().unwrap_or("generic"), "generic");
    let preset = slug_component(image.preset_id.as_deref().unwrap_or("generic"), "generic");
    let slug_source = if image.prompt.trim().is_empty() {
        image.prompt_used.as_deref().unwrap_or("")
    } else {
        image.prompt.as_str()
    };
    let slug = export_slug(slug_source);
    let suffix = if guides { "-guides" } else { "" };
    Ok(format!("{platform}-{preset}-{slug}{suffix}.{extension}"))
}

fn export_destination(target: &str, extension: &str) -> Result<PathBuf, String> {
    let requested = PathBuf::from(target);
    let parent = requested
        .parent()
        .ok_or_else(|| "Dossier de destination invalide.".to_string())?;
    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let parent = std::fs::canonicalize(parent).map_err(|error| error.to_string())?;
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        let home = std::fs::canonicalize(home).unwrap_or_else(|_| PathBuf::from("/"));
        if !parent.starts_with(&home) {
            return Err("Export autorisé uniquement dans votre répertoire personnel.".into());
        }
    }
    let mut name = requested
        .file_name()
        .map(|value| value.to_os_string())
        .ok_or_else(|| "Nom de fichier invalide.".to_string())?;
    let suffix = format!(".{extension}");
    if !name.to_string_lossy().to_lowercase().ends_with(&suffix) {
        name.push(&suffix);
    }
    Ok(parent.join(name))
}

/// Exporte une image de la galerie en PNG ou JPEG (avec guides optionnels)
/// vers un chemin choisi par l'utilisateur (répertoire personnel uniquement).
pub fn export(
    db: &Db,
    id: &str,
    target: &str,
    format: Option<&str>,
    quality: Option<u8>,
    guides: bool,
) -> Result<String, String> {
    let image = db
        .get_image(id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "Image introuvable.".to_string())?;
    let source_path = gallery_path(&image.path)?;
    let source = std::fs::read(&source_path)
        .map_err(|error| format!("Lecture de l'image impossible : {error}"))?;
    let format = normalize_export_format(format)?;
    let extension = if format == "jpeg" { "jpg" } else { "png" };
    let destination = export_destination(target, extension)?;
    let bytes = render_export(
        &source,
        image.preset_id.as_deref(),
        Some(format),
        quality,
        guides,
    )?;
    std::fs::write(&destination, bytes).map_err(|error| format!("Export impossible : {error}"))?;
    Ok(destination.to_string_lossy().into_owned())
}

/// Construit en mémoire le ZIP de toutes les images d'une déclinaison.
pub fn build_export_zip(
    db: &Db,
    group_id: &str,
    format: Option<&str>,
    quality: Option<u8>,
    guides: bool,
) -> Result<Vec<u8>, String> {
    let images: Vec<GalleryImage> = db
        .list_images(None)
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|image| image.group_id.as_deref() == Some(group_id))
        .collect();
    if images.is_empty() {
        return Err("Aucune image dans cette déclinaison.".into());
    }
    let format = normalize_export_format(format)?;
    let mut buffer = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buffer);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut used_names = std::collections::HashSet::new();
        for image in &images {
            let source_path = PathBuf::from(&image.path);
            if !source_path.is_file() {
                return Err(format!("Fichier image introuvable : {}", image.path));
            }
            let source = std::fs::read(&source_path)
                .map_err(|error| format!("Lecture de l'image impossible : {error}"))?;
            let bytes = render_export(
                &source,
                image.preset_id.as_deref(),
                Some(format),
                quality,
                guides,
            )?;
            let base = default_export_name(image, Some(format), guides)?;
            let mut name = base.clone();
            let mut counter = 2;
            while !used_names.insert(name.clone()) {
                let (stem, extension) = base.rsplit_once('.').unwrap_or((base.as_str(), "bin"));
                name = format!("{stem}-{counter}.{extension}");
                counter += 1;
            }
            writer
                .start_file(name, options)
                .map_err(|error| format!("Écriture ZIP impossible : {error}"))?;
            writer
                .write_all(&bytes)
                .map_err(|error| format!("Écriture ZIP impossible : {error}"))?;
        }
        writer
            .finish()
            .map_err(|error| format!("Finalisation ZIP impossible : {error}"))?;
    }
    Ok(buffer.into_inner())
}

/// Exporte toutes les images d'une déclinaison (même `group_id`) dans un ZIP.
pub fn export_zip(
    db: &Db,
    group_id: &str,
    target: &str,
    format: Option<&str>,
    quality: Option<u8>,
    guides: bool,
) -> Result<String, String> {
    let format = normalize_export_format(format)?;
    let images = db
        .list_images(None)
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|image| image.group_id.as_deref() == Some(group_id));
    let mut found = false;
    for image in images {
        found = true;
        gallery_path(&image.path)?;
    }
    if !found {
        return Err("Aucune image dans cette déclinaison.".into());
    }
    let destination = export_destination(target, "zip")?;
    let bytes = build_export_zip(db, group_id, Some(format), quality, guides)?;
    std::fs::write(&destination, bytes)
        .map_err(|error| format!("Export ZIP impossible : {error}"))?;
    Ok(destination.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests;
