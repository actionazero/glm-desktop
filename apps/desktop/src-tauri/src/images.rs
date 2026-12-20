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
        serde_json::from_str(include_str!("../../src/lib/socialPresets.json")).unwrap_or_default()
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

// ---- ComfyUI ---------------------------------------------------------------

/// Résultat du polling `/history/<id>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComfyOutcome {
    Pending,
    Done(Vec<ComfyImage>),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComfyImage {
    pub filename: String,
    pub subfolder: String,
    pub kind: String,
    /// Certains nœuds renvoient directement l'image encodée.
    pub data: Option<String>,
}

/// Construit un workflow txt2img minimal au format API ComfyUI.
pub fn comfy_workflow(
    prompt: &str,
    negative: &str,
    width: u32,
    height: u32,
    steps: u32,
    checkpoint: &str,
) -> Value {
    json!({
        "3": {
            "class_type": "KSampler",
            "inputs": {
                "seed": glm_memory::now_ms() as u64,
                "steps": steps,
                "cfg": 7.0,
                "sampler_name": "euler",
                "scheduler": "normal",
                "denoise": 1.0,
                "model": ["4", 0],
                "positive": ["6", 0],
                "negative": ["7", 0],
                "latent_image": ["5", 0]
            }
        },
        "4": {
            "class_type": "CheckpointLoaderSimple",
            "inputs": { "ckpt_name": checkpoint }
        },
        "5": {
            "class_type": "EmptyLatentImage",
            "inputs": { "width": width, "height": height, "batch_size": 1 }
        },
        "6": {
            "class_type": "CLIPTextEncode",
            "inputs": { "text": prompt, "clip": ["4", 1] }
        },
        "7": {
            "class_type": "CLIPTextEncode",
            "inputs": { "text": negative, "clip": ["4", 1] }
        },
        "8": {
            "class_type": "VAEDecode",
            "inputs": { "samples": ["3", 0], "vae": ["4", 2] }
        },
        "9": {
            "class_type": "SaveImage",
            "inputs": { "filename_prefix": "glm-desktop", "images": ["8", 0] }
        }
    })
}

/// Extrait l'identifiant de prompt de la réponse `POST /prompt`.
pub fn parse_comfy_prompt_id(body: &Value) -> Result<String, String> {
    if let Some(errors) = body.get("node_errors") {
        if errors
            .as_object()
            .map(|map| !map.is_empty())
            .unwrap_or(false)
        {
            return Err(format!("ComfyUI : workflow refusé ({errors})"));
        }
    }
    body.get("prompt_id")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| "ComfyUI : réponse sans prompt_id.".to_string())
}

/// Interprète la réponse `/history/<prompt_id>`.
pub fn parse_comfy_history(body: &Value, prompt_id: &str) -> ComfyOutcome {
    let Some(entry) = body.get(prompt_id) else {
        return ComfyOutcome::Pending;
    };

    let status = entry.get("status");
    let status_str = status
        .and_then(|value| value.get("status_str"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    if status_str == "error" {
        return ComfyOutcome::Failed(comfy_error(status));
    }

    let mut images = Vec::new();
    if let Some(outputs) = entry.get("outputs").and_then(Value::as_object) {
        for node in outputs.values() {
            let Some(list) = node.get("images").and_then(Value::as_array) else {
                continue;
            };
            for image in list {
                let filename = image
                    .get("filename")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let data = image
                    .get("data")
                    .or_else(|| image.get("image"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                if filename.is_empty() && data.is_none() {
                    continue;
                }
                images.push(ComfyImage {
                    filename,
                    subfolder: image
                        .get("subfolder")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    kind: image
                        .get("type")
                        .and_then(Value::as_str)
                        .unwrap_or("output")
                        .to_string(),
                    data,
                });
            }
        }
    }

    let completed = status
        .and_then(|value| value.get("completed"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if images.is_empty() && !completed && status_str != "success" {
        return ComfyOutcome::Pending;
    }
    // Préfère les sorties finales aux aperçus temporaires.
    images.sort_by_key(|image| image.kind != "output");
    ComfyOutcome::Done(images)
}

fn comfy_error(status: Option<&Value>) -> String {
    let Some(status) = status else {
        return "échec d'exécution.".to_string();
    };
    if let Some(messages) = status.get("messages").and_then(Value::as_array) {
        for message in messages {
            let Some(payload) = message.get(1) else {
                continue;
            };
            for key in ["exception_message", "message", "node_errors"] {
                if let Some(value) = payload.get(key) {
                    let text = value
                        .as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| value.to_string());
                    if !text.trim().is_empty() {
                        return text;
                    }
                }
            }
        }
    }
    "échec d'exécution (voir la console ComfyUI).".to_string()
}

async fn comfyui_generate(
    config: &ImageConfig,
    client: &reqwest::Client,
    prompt: &str,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let base = config.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("URL ComfyUI vide.".into());
    }
    let checkpoint = if config.model.trim().is_empty() {
        default_model("comfyui")
    } else {
        config.model.trim()
    };
    let workflow = comfy_workflow(
        prompt,
        &config.negative_prompt,
        width,
        height,
        config.steps,
        checkpoint,
    );

    let response = client
        .post(format!("{base}/prompt"))
        .json(&json!({
            "prompt": workflow,
            "client_id": format!("glm-desktop-{}", uuid::Uuid::new_v4())
        }))
        .send()
        .await
        .map_err(|error| format!("ComfyUI injoignable ({base}) : {error}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("ComfyUI : réponse illisible ({error})"))?;
    if !status.is_success() {
        return Err(format!(
            "ComfyUI HTTP {} : {}",
            status.as_u16(),
            body.get("error")
                .and_then(|value| value.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("requête refusée")
        ));
    }
    let prompt_id = parse_comfy_prompt_id(&body)?;

    let deadline = Instant::now() + Duration::from_secs(config.timeout_secs);
    loop {
        if Instant::now() >= deadline {
            return Err(format!(
                "ComfyUI : délai de {} s dépassé (prompt {prompt_id}). Vérifiez le GPU et la file d'attente.",
                config.timeout_secs
            ));
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
        let response = match client
            .get(format!("{base}/history/{prompt_id}"))
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => return Err(format!("ComfyUI : polling impossible ({error})")),
        };
        if !response.status().is_success() {
            continue;
        }
        let body: Value = match response.json().await {
            Ok(body) => body,
            Err(_) => continue,
        };
        match parse_comfy_history(&body, &prompt_id) {
            ComfyOutcome::Pending => continue,
            ComfyOutcome::Failed(message) => return Err(format!("ComfyUI : {message}")),
            ComfyOutcome::Done(images) => {
                let image = images
                    .into_iter()
                    .find(|image| image.data.is_some() || !image.filename.is_empty())
                    .ok_or_else(|| "ComfyUI : aucune image dans la sortie.".to_string())?;
                if let Some(data) = image.data {
                    return decode_image_base64(&data);
                }
                let url = format!(
                    "{base}/view?filename={}&subfolder={}&type={}",
                    percent_encode(&image.filename),
                    percent_encode(&image.subfolder),
                    percent_encode(&image.kind)
                );
                let response = client.get(url).send().await.map_err(|error| {
                    format!("ComfyUI : récupération de l'image impossible ({error})")
                })?;
                if !response.status().is_success() {
                    return Err(format!(
                        "ComfyUI : image indisponible (HTTP {}).",
                        response.status().as_u16()
                    ));
                }
                let bytes = response.bytes().await.map_err(|error| {
                    format!("ComfyUI : lecture de l'image impossible ({error})")
                })?;
                return Ok(bytes.to_vec());
            }
        }
    }
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            other => encoded.push_str(&format!("%{other:02X}")),
        }
    }
    encoded
}

// ---- Automatic1111 ---------------------------------------------------------

/// Extrait les images base64 de la réponse `POST /sdapi/v1/txt2img`.
pub fn parse_a1111_images(body: &Value) -> Result<Vec<String>, String> {
    let images = body
        .get("images")
        .and_then(Value::as_array)
        .ok_or_else(|| "A1111 : champ « images » absent.".to_string())?;
    let encoded: Vec<String> = images
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    if encoded.is_empty() {
        return Err("A1111 : aucune image renvoyée.".to_string());
    }
    Ok(encoded)
}

async fn a1111_generate(
    config: &ImageConfig,
    client: &reqwest::Client,
    prompt: &str,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let base = config.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("URL Automatic1111 vide.".into());
    }
    let mut payload = json!({
        "prompt": prompt,
        "negative_prompt": config.negative_prompt,
        "width": width,
        "height": height,
        "steps": config.steps,
        "batch_size": 1,
        "n_iter": 1,
    });
    if !config.model.trim().is_empty() {
        payload["override_settings"] = json!({ "sd_model_checkpoint": config.model.trim() });
        payload["override_settings_restore_afterwards"] = json!(true);
    }
    let response = client
        .post(format!("{base}/sdapi/v1/txt2img"))
        .json(&payload)
        .send()
        .await
        .map_err(|error| format!("Automatic1111 injoignable ({base}) : {error}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("A1111 : réponse illisible ({error})"))?;
    if !status.is_success() {
        return Err(format!(
            "A1111 HTTP {} : {}",
            status.as_u16(),
            body.get("detail")
                .or_else(|| body.get("error"))
                .and_then(Value::as_str)
                .unwrap_or("requête refusée")
        ));
    }
    let encoded = parse_a1111_images(&body)?
        .into_iter()
        .next()
        .ok_or_else(|| "A1111 : aucune image renvoyée.".to_string())?;
    decode_image_base64(&encoded)
}

// ---- Cloud : OpenAI et Gemini/Imagen ---------------------------------------

/// Image cloud soit encodée en base64, soit derrière une URL temporaire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloudImage {
    Base64(String),
    Url(String),
}

fn parse_data_images(body: &Value, label: &str) -> Result<Vec<CloudImage>, String> {
    let data = body.get("data").and_then(Value::as_array).ok_or_else(|| {
        format!(
            "{label} : réponse inattendue ({})",
            body.get("error")
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("champ « data » absent")
        )
    })?;
    let mut images = Vec::new();
    for entry in data {
        if let Some(encoded) = entry.get("b64_json").and_then(Value::as_str) {
            images.push(CloudImage::Base64(encoded.to_string()));
        } else if let Some(url) = entry.get("url").and_then(Value::as_str) {
            images.push(CloudImage::Url(url.to_string()));
        }
    }
    if images.is_empty() {
        return Err(format!("{label} : aucune image renvoyée."));
    }
    Ok(images)
}

/// Extrait les images de `POST /v1/images/generations`.
pub fn parse_openai_images(body: &Value) -> Result<Vec<CloudImage>, String> {
    parse_data_images(body, "OpenAI")
}

/// Extrait les images de `POST /api/v1/images` OpenRouter.
pub fn parse_openrouter_images(body: &Value) -> Result<Vec<CloudImage>, String> {
    parse_data_images(body, "OpenRouter")
}

/// Extrait les images base64 d'une réponse Imagen `:predict`.
pub fn parse_imagen_images(body: &Value) -> Result<Vec<String>, String> {
    let mut images = Vec::new();
    if let Some(predictions) = body.get("predictions").and_then(Value::as_array) {
        for prediction in predictions {
            if let Some(encoded) = prediction
                .get("bytesBase64Encoded")
                .or_else(|| prediction.get("bytes_base64_encoded"))
                .and_then(Value::as_str)
            {
                images.push(encoded.to_string());
            }
        }
    }
    if let Some(generated) = body.get("generatedImages").and_then(Value::as_array) {
        for entry in generated {
            if let Some(encoded) = entry
                .get("image")
                .and_then(|image| image.get("imageBytes"))
                .and_then(Value::as_str)
            {
                images.push(encoded.to_string());
            }
        }
    }
    if images.is_empty() {
        return Err(format!(
            "Gemini : aucune image renvoyée ({})",
            body.get("error")
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("réponse sans prédiction")
        ));
    }
    Ok(images)
}

/// Taille acceptée par l'API OpenAI (liste fermée), la plus proche demandée.
///
/// `gpt-image-1` n'accepte que 1024×1024, 1536×1024 et 1024×1536 ; DALL·E 2/3
/// acceptent les formats 256/512/1024 et 1792×1024.
pub fn openai_size(width: u32, height: u32, model: &str) -> &'static str {
    let gpt_image = model.starts_with("gpt-image");
    if width > height.saturating_add(height / 4) {
        if gpt_image {
            "1536x1024"
        } else {
            "1792x1024"
        }
    } else if height > width.saturating_add(width / 4) {
        if gpt_image {
            "1024x1536"
        } else {
            "1024x1792"
        }
    } else if gpt_image || width >= 768 {
        "1024x1024"
    } else if width >= 384 {
        "512x512"
    } else {
        "256x256"
    }
}

fn aspect_ratio(width: u32, height: u32) -> &'static str {
    if width == 0 || height == 0 {
        return "1:1";
    }
    let ratio = width as f64 / height as f64;
    if ratio >= 1.6 {
        "16:9"
    } else if ratio >= 1.45 {
        "3:2"
    } else if ratio >= 1.2 {
        "4:3"
    } else if ratio <= 0.625 {
        "9:16"
    } else if ratio <= 0.69 {
        "2:3"
    } else if ratio <= 0.83 {
        "3:4"
    } else {
        "1:1"
    }
}

async fn fetch_cloud_image(client: &reqwest::Client, image: CloudImage) -> Result<Vec<u8>, String> {
    match image {
        CloudImage::Base64(encoded) => decode_image_base64(&encoded),
        CloudImage::Url(url) => {
            let response = client
                .get(&url)
                .send()
                .await
                .map_err(|error| format!("Téléchargement de l'image impossible : {error}"))?;
            if !response.status().is_success() {
                return Err(format!(
                    "Téléchargement de l'image refusé (HTTP {}).",
                    response.status().as_u16()
                ));
            }
            let bytes = response
                .bytes()
                .await
                .map_err(|error| format!("Lecture de l'image impossible : {error}"))?;
            Ok(bytes.to_vec())
        }
    }
}

fn require_key<'a>(config: &'a ImageConfig, label: &str) -> Result<&'a str, String> {
    config.api_key.as_deref().filter(|key| !key.trim().is_empty()).ok_or_else(|| {
        format!(
            "{label} : aucune clé API. Ajoutez un provider {label} et sa clé dans Réglages → Modèles & Providers, puis sélectionnez-le dans Réglages → Images."
        )
    })
}

async fn openai_generate(
    config: &ImageConfig,
    client: &reqwest::Client,
    prompt: &str,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let key = require_key(config, "OpenAI")?;
    let base = config.base_url.trim().trim_end_matches('/');
    let base = if base.is_empty() {
        default_base_url("openai")
    } else {
        base
    };
    let url = if base.ends_with("/v1") {
        format!("{base}/images/generations")
    } else {
        format!("{base}/v1/images/generations")
    };
    let model = if config.model.trim().is_empty() {
        default_model("openai")
    } else {
        config.model.trim()
    };
    let mut payload = json!({
        "model": model,
        "prompt": prompt,
        "n": 1,
        "size": openai_size(width, height, model),
    });
    // DALL·E accepte response_format ; gpt-image-1 renvoie toujours du base64.
    if model.starts_with("dall-e") {
        payload["response_format"] = json!("b64_json");
    }
    let response = client
        .post(&url)
        .bearer_auth(key)
        .json(&payload)
        .send()
        .await
        .map_err(|error| format!("OpenAI injoignable : {error}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("OpenAI : réponse illisible ({error})"))?;
    if !status.is_success() {
        return Err(format!(
            "OpenAI HTTP {} : {}",
            status.as_u16(),
            body.get("error")
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("requête refusée")
        ));
    }
    let image = parse_openai_images(&body)?
        .into_iter()
        .next()
        .ok_or_else(|| "OpenAI : aucune image renvoyée.".to_string())?;
    fetch_cloud_image(client, image).await
}

async fn gemini_generate(
    config: &ImageConfig,
    client: &reqwest::Client,
    prompt: &str,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let key = require_key(config, "Gemini")?;
    let base = config.base_url.trim().trim_end_matches('/');
    let base = if base.is_empty() {
        default_base_url("gemini")
    } else {
        base
    };
    let model = if config.model.trim().is_empty() {
        default_model("gemini")
    } else {
        config.model.trim()
    };
    let url = format!("{base}/v1beta/models/{model}:predict");
    let payload = json!({
        "instances": [{ "prompt": prompt }],
        "parameters": {
            "sampleCount": 1,
            "aspectRatio": aspect_ratio(width, height)
        }
    });
    let response = client
        .post(&url)
        .header("x-goog-api-key", key)
        .json(&payload)
        .send()
        .await
        .map_err(|error| format!("Gemini injoignable : {error}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("Gemini : réponse illisible ({error})"))?;
    if !status.is_success() {
        return Err(format!(
            "Gemini HTTP {} : {}",
            status.as_u16(),
            body.get("error")
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("requête refusée")
        ));
    }
    let encoded = parse_imagen_images(&body)?
        .into_iter()
        .next()
        .ok_or_else(|| "Gemini : aucune image renvoyée.".to_string())?;
    decode_image_base64(&encoded)
}

// ---- Découverte des modèles ------------------------------------------------

fn provider_base(config: &ImageConfig, provider: &str) -> String {
    let base = config.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        default_base_url(provider).to_string()
    } else {
        base.to_string()
    }
}

fn cloud_error(status: reqwest::StatusCode, body: &Value, label: &str) -> String {
    format!(
        "{label} HTTP {} : {}",
        status.as_u16(),
        body.get("error")
            .and_then(|error| error.get("message"))
            .and_then(Value::as_str)
            .or_else(|| body.get("detail").and_then(Value::as_str))
            .unwrap_or("requête refusée")
    )
}

async fn discover_comfyui_models(
    config: &ImageConfig,
    client: &reqwest::Client,
) -> Result<Vec<ImageModelOption>, String> {
    let base = provider_base(config, "comfyui");
    let url = format!("{base}/object_info/CheckpointLoaderSimple");
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| format!("ComfyUI injoignable ({base}) : {error}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("ComfyUI : réponse illisible ({error})"))?;
    if !status.is_success() {
        return Err(cloud_error(status, &body, "ComfyUI"));
    }
    let values = body
        .pointer("/CheckpointLoaderSimple/input/required/ckpt_name/0")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            "ComfyUI : aucun checkpoint trouvé (vérifiez les modèles installés).".to_string()
        })?;
    let models: Vec<ImageModelOption> = values
        .iter()
        .filter_map(Value::as_str)
        .map(|id| ImageModelOption {
            id: id.to_string(),
            name: id.to_string(),
        })
        .collect();
    if models.is_empty() {
        return Err("ComfyUI : aucun checkpoint installé.".into());
    }
    Ok(models)
}

async fn discover_a1111_models(
    config: &ImageConfig,
    client: &reqwest::Client,
) -> Result<Vec<ImageModelOption>, String> {
    let base = provider_base(config, "a1111");
    let url = format!("{base}/sdapi/v1/sd-models");
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| format!("Automatic1111 injoignable ({base}) : {error}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("A1111 : réponse illisible ({error})"))?;
    if !status.is_success() {
        return Err(cloud_error(status, &body, "A1111"));
    }
    let entries = body
        .as_array()
        .ok_or_else(|| "A1111 : réponse inattendue pour sd-models.".to_string())?;
    let mut models = Vec::new();
    for entry in entries {
        let title = entry
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let name = entry
            .get("model_name")
            .and_then(Value::as_str)
            .unwrap_or(title);
        if !title.is_empty() {
            models.push(ImageModelOption {
                id: title.to_string(),
                name: name.to_string(),
            });
        }
    }
    if models.is_empty() {
        return Err("A1111 : aucun modèle Stable Diffusion disponible.".into());
    }
    Ok(models)
}

fn openai_models_url(base: &str) -> String {
    if base.ends_with("/v1") {
        format!("{base}/models")
    } else {
        format!("{base}/v1/models")
    }
}

async fn discover_openai_models(
    config: &ImageConfig,
    client: &reqwest::Client,
) -> Result<Vec<ImageModelOption>, String> {
    let key = require_key(config, "OpenAI")?;
    let base = provider_base(config, "openai");
    let url = openai_models_url(&base);
    let response = client
        .get(&url)
        .bearer_auth(key)
        .send()
        .await
        .map_err(|error| format!("OpenAI injoignable : {error}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("OpenAI : réponse illisible ({error})"))?;
    if !status.is_success() {
        return Err(cloud_error(status, &body, "OpenAI"));
    }
    let mut ids: Vec<String> = body
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get("id").and_then(Value::as_str))
        .filter(|id| {
            let lower = id.to_ascii_lowercase();
            lower.contains("gpt-image") || lower.contains("dall-e") || lower.contains("image")
        })
        .map(str::to_string)
        .collect();
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return Err(
            "OpenAI : aucun modèle d'image détecté sur ce provider (vérifiez la clé et l'URL)."
                .into(),
        );
    }
    Ok(ids
        .into_iter()
        .map(|id| ImageModelOption {
            name: id.clone(),
            id,
        })
        .collect())
}

async fn discover_gemini_models(
    config: &ImageConfig,
    client: &reqwest::Client,
) -> Result<Vec<ImageModelOption>, String> {
    let key = require_key(config, "Gemini")?;
    let base = provider_base(config, "gemini");
    let url = format!("{base}/v1beta/models");
    let response = client
        .get(&url)
        .header("x-goog-api-key", key)
        .send()
        .await
        .map_err(|error| format!("Gemini injoignable : {error}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("Gemini : réponse illisible ({error})"))?;
    if !status.is_success() {
        return Err(cloud_error(status, &body, "Gemini"));
    }
    let mut ids: Vec<String> = body
        .get("models")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get("name").and_then(Value::as_str))
        .map(|name| name.strip_prefix("models/").unwrap_or(name).to_string())
        .filter(|id| id.to_ascii_lowercase().contains("imagen"))
        .collect();
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return Err(
            "Gemini : aucun modèle Imagen détecté (activez l'API Gemini et vérifiez la clé)."
                .into(),
        );
    }
    Ok(ids
        .into_iter()
        .map(|id| ImageModelOption {
            name: id.clone(),
            id,
        })
        .collect())
}

/// Base API OpenRouter normalisée (`.../api/v1` ou `.../v1`).
fn openrouter_api_base(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return default_base_url("openrouter").to_string();
    }
    if base.ends_with("/api/v1") || base.ends_with("/v1") {
        base.to_string()
    } else if base.ends_with("/api") {
        format!("{base}/v1")
    } else {
        format!("{base}/api/v1")
    }
}

async fn fetch_openrouter_models_json(
    config: &ImageConfig,
    client: &reqwest::Client,
    key: &str,
) -> Result<Value, String> {
    let api_base = openrouter_api_base(&config.base_url);
    let url = format!("{api_base}/images/models");
    let response = client
        .get(&url)
        .bearer_auth(key)
        .send()
        .await
        .map_err(|error| format!("OpenRouter injoignable ({api_base}) : {error}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("OpenRouter : réponse illisible ({error})"))?;
    if !status.is_success() {
        return Err(cloud_error(status, &body, "OpenRouter"));
    }
    Ok(body)
}

async fn discover_openrouter_models(
    config: &ImageConfig,
    client: &reqwest::Client,
) -> Result<Vec<ImageModelOption>, String> {
    let key = require_key(config, "OpenRouter")?;
    let body = fetch_openrouter_models_json(config, client, key).await?;
    let models: Vec<ImageModelOption> = body
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = entry.get("id").and_then(Value::as_str)?;
            let name = entry
                .get("name")
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty())
                .unwrap_or(id);
            Some(ImageModelOption {
                id: id.to_string(),
                name: name.to_string(),
            })
        })
        .collect();
    if models.is_empty() {
        return Err("OpenRouter : aucun modèle d'image disponible.".into());
    }
    Ok(models)
}

#[derive(Debug, Clone, Default)]
struct OpenRouterModelCaps {
    aspect_ratio: Option<Vec<String>>,
    resolution: Option<Vec<String>>,
    output_format_png: bool,
}

fn param_enum_values(entry: &Value, key: &str) -> Option<Vec<String>> {
    let param = entry.get("supported_parameters")?.get(key)?;
    let values = param.get("values")?.as_array()?;
    let list: Vec<String> = values
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    (!list.is_empty()).then_some(list)
}

fn openrouter_caps_for(body: &Value, model: &str) -> OpenRouterModelCaps {
    let Some(entry) = body
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|entry| entry.get("id").and_then(Value::as_str) == Some(model))
    else {
        return OpenRouterModelCaps {
            aspect_ratio: Some(vec!["1:1".into(), "16:9".into(), "9:16".into()]),
            resolution: Some(vec!["1K".into()]),
            output_format_png: false,
        };
    };
    let aspect_ratio = param_enum_values(entry, "aspect_ratio").or_else(|| {
        entry
            .get("supported_parameters")
            .and_then(|params| params.get("aspect_ratio"))
            .map(|_| vec!["1:1".into(), "16:9".into(), "9:16".into()])
    });
    let resolution = param_enum_values(entry, "resolution");
    let output_format_png = param_enum_values(entry, "output_format")
        .map(|values| values.iter().any(|value| value.eq_ignore_ascii_case("png")))
        .unwrap_or(false);
    OpenRouterModelCaps {
        aspect_ratio,
        resolution,
        output_format_png,
    }
}

fn choose_openrouter_resolution(
    supported: Option<&[String]>,
    width: u32,
    height: u32,
) -> Option<String> {
    let values = supported?;
    if values.is_empty() {
        return None;
    }
    let max_dim = width.max(height);
    let preferred = if max_dim > 2048 {
        "4K"
    } else if max_dim > 1126 {
        "2K"
    } else {
        "1K"
    };
    if values.iter().any(|value| value == preferred) {
        return Some(preferred.to_string());
    }
    let order: &[&str] = if preferred == "4K" {
        &["4K", "2K", "1K", "1.5K", "768", "512"]
    } else if preferred == "2K" {
        &["2K", "1K", "4K", "1.5K", "768", "512"]
    } else {
        &["1K", "2K", "1.5K", "768", "512", "4K"]
    };
    for candidate in order {
        if values.iter().any(|value| value == *candidate) {
            return Some((*candidate).to_string());
        }
    }
    values.first().cloned()
}

async fn openrouter_generate(
    config: &ImageConfig,
    client: &reqwest::Client,
    prompt: &str,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let key = require_key(config, "OpenRouter")?;
    let api_base = openrouter_api_base(&config.base_url);
    let model = if config.model.trim().is_empty() {
        default_model("openrouter")
    } else {
        config.model.trim()
    };
    let caps = fetch_openrouter_models_json(config, client, key)
        .await
        .ok()
        .map(|body| openrouter_caps_for(&body, model))
        .unwrap_or_default();
    let mut payload = json!({
        "model": model,
        "prompt": prompt,
        "response_format": "b64_json",
    });
    if let Some(ratios) = caps.aspect_ratio.as_deref() {
        let wanted = aspect_ratio(width, height);
        if ratios.is_empty() || ratios.iter().any(|value| value == wanted) {
            payload["aspect_ratio"] = json!(wanted);
        } else if let Some(fallback) = ratios.first() {
            payload["aspect_ratio"] = json!(fallback);
        }
    }
    if let Some(resolution) =
        choose_openrouter_resolution(caps.resolution.as_deref(), width, height)
    {
        payload["resolution"] = json!(resolution);
    }
    if caps.output_format_png {
        payload["output_format"] = json!("png");
    }
    let url = format!("{api_base}/images");
    let response = client
        .post(&url)
        .bearer_auth(key)
        .json(&payload)
        .send()
        .await
        .map_err(|error| format!("OpenRouter injoignable ({api_base}) : {error}"))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|error| format!("OpenRouter : réponse illisible ({error})"))?;
    if !status.is_success() {
        return Err(cloud_error(status, &body, "OpenRouter"));
    }
    let image = parse_openrouter_images(&body)?
        .into_iter()
        .next()
        .ok_or_else(|| "OpenRouter : aucune image renvoyée.".to_string())?;
    fetch_cloud_image(client, image).await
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
mod tests {
    use super::*;
    use glm_memory::NewImageJobItem;
    use std::io::Write;
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    /// PNG 1×1 valide, suffisant pour lire l'en-tête IHDR.
    const PNG_1X1: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

    fn png_bytes() -> Vec<u8> {
        decode_image_base64(PNG_1X1).expect("png")
    }

    struct MockServer {
        base: String,
        handle: Option<JoinHandle<()>>,
    }

    impl Drop for MockServer {
        fn drop(&mut self) {
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn http_response(status: &str, content_type: &str, body: &[u8]) -> Vec<u8> {
        let mut response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        response.extend_from_slice(body);
        response
    }

    fn start_mock(responses: Vec<Vec<u8>>) -> MockServer {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.set_nonblocking(true).expect("mode non bloquant");
        let address = listener.local_addr().expect("addr");
        let handle = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(10);
            let mut index = 0usize;
            while index < responses.len() && Instant::now() < deadline {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let mut buffer = [0u8; 16 * 1024];
                        let _ = stream.read(&mut buffer);
                        let _ = stream.write_all(&responses[index]);
                        let _ = stream.flush();
                        index += 1;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => return,
                }
            }
        });
        MockServer {
            base: format!("http://{address}"),
            handle: Some(handle),
        }
    }

    fn test_config(provider: &str, base: &str) -> ImageConfig {
        ImageConfig {
            provider: provider.into(),
            base_url: base.into(),
            model: String::new(),
            width: 512,
            height: 512,
            steps: 4,
            timeout_secs: 10,
            cloud_enabled: true,
            provider_id: None,
            api_key: Some("test-key".into()),
            negative_prompt: String::new(),
        }
    }

    #[test]
    fn n_utilise_pas_le_provider_cloud_pour_les_locaux() {
        let db = Db::open_in_memory().expect("db");
        db.save_provider(
            Some("openai-x"),
            "OpenAI X",
            "openai",
            "https://proxy.test",
            true,
        )
        .expect("provider");
        db.set_setting("images.providerId", "openai-x")
            .expect("réglage");

        db.set_setting("images.provider", "comfyui")
            .expect("réglage");
        let local = ImageConfig::load(&db);
        assert_eq!(local.base_url, "http://127.0.0.1:8188");
        assert!(local.api_key.is_none());

        db.set_setting("images.provider", "openai")
            .expect("réglage");
        let cloud = ImageConfig::load(&db);
        assert_eq!(cloud.base_url, "https://proxy.test");
        assert_eq!(cloud.provider_id.as_deref(), Some("openai-x"));
    }

    #[test]
    fn normalise_les_tailles_par_pas_de_64() {
        assert_eq!(normalize_size(0), MIN_SIZE);
        assert_eq!(normalize_size(100), MIN_SIZE);
        assert_eq!(normalize_size(300), 320);
        assert_eq!(normalize_size(1000), 1024);
        assert_eq!(normalize_size(4000), MAX_SIZE);
        assert_eq!(normalize_size(257) % SIZE_STEP, 0);
    }

    #[test]
    fn nomme_les_fichiers_par_date_et_empreinte() {
        let name = image_file_name("un chat", "comfyui");
        assert!(name.ends_with(".png"));
        assert!(name.starts_with("20"));
        let second = image_file_name("un chat", "comfyui");
        assert_ne!(name, second, "deux générations ne doivent pas s'écraser");
    }

    #[test]
    fn decode_base64_avec_prefixe_data() {
        let bytes =
            decode_image_base64(&format!("data:image/png;base64,{PNG_1X1}")).expect("décodage");
        assert_eq!(png_size(&bytes), Some((1, 1)));
        assert!(decode_image_base64("").is_err());
    }

    #[test]
    fn lit_les_dimensions_png() {
        let mut bytes = png_bytes();
        bytes[16..20].copy_from_slice(&1024u32.to_be_bytes());
        bytes[20..24].copy_from_slice(&768u32.to_be_bytes());
        assert_eq!(png_size(&bytes), Some((1024, 768)));
        assert_eq!(png_size(b"pas un png"), None);
    }

    #[test]
    fn workflow_comfyui_contient_les_parametres() {
        let workflow = comfy_workflow("un renard", "flou", 512, 768, 20, "sd.safetensors");
        assert_eq!(workflow["5"]["inputs"]["width"], 512);
        assert_eq!(workflow["5"]["inputs"]["height"], 768);
        assert_eq!(workflow["3"]["inputs"]["steps"], 20);
        assert_eq!(workflow["4"]["inputs"]["ckpt_name"], "sd.safetensors");
        assert_eq!(workflow["6"]["inputs"]["text"], "un renard");
        assert_eq!(workflow["9"]["class_type"], "SaveImage");
    }

    #[test]
    fn parse_les_reponses_des_providers() {
        let a1111 = json!({ "images": [PNG_1X1] });
        assert_eq!(parse_a1111_images(&a1111).expect("a1111").len(), 1);

        let openai = json!({ "data": [{ "b64_json": PNG_1X1 }] });
        assert_eq!(
            parse_openai_images(&openai).expect("openai"),
            vec![CloudImage::Base64(PNG_1X1.to_string())]
        );

        let imagen = json!({ "predictions": [{ "bytesBase64Encoded": PNG_1X1 }] });
        assert_eq!(parse_imagen_images(&imagen).expect("imagen").len(), 1);

        let prompt = json!({ "prompt_id": "abc", "node_errors": {} });
        assert_eq!(parse_comfy_prompt_id(&prompt).expect("id"), "abc");
    }

    #[test]
    fn parse_l_historique_comfyui() {
        let pending = json!({});
        assert_eq!(parse_comfy_history(&pending, "abc"), ComfyOutcome::Pending);

        let done = json!({
            "abc": {
                "status": { "completed": true, "status_str": "success" },
                "outputs": {
                    "9": { "images": [{ "filename": "glm_0001.png", "subfolder": "", "type": "output" }] }
                }
            }
        });
        match parse_comfy_history(&done, "abc") {
            ComfyOutcome::Done(images) => {
                assert_eq!(images.len(), 1);
                assert_eq!(images[0].filename, "glm_0001.png");
            }
            other => panic!("attendu Done, reçu {other:?}"),
        }

        let failed = json!({
            "abc": {
                "status": {
                    "completed": false,
                    "status_str": "error",
                    "messages": [["execution_error", { "exception_message": "CUDA out of memory" }]]
                }
            }
        });
        match parse_comfy_history(&failed, "abc") {
            ComfyOutcome::Failed(message) => assert!(message.contains("CUDA")),
            other => panic!("attendu Failed, reçu {other:?}"),
        }
    }

    #[test]
    fn calcule_les_tailles_cloud() {
        assert_eq!(openai_size(1024, 1024, "gpt-image-1"), "1024x1024");
        assert_eq!(openai_size(2048, 1024, "gpt-image-1"), "1536x1024");
        assert_eq!(openai_size(1024, 2048, "gpt-image-1"), "1024x1536");
        assert_eq!(openai_size(300, 300, "gpt-image-1"), "1024x1024");
        assert_eq!(openai_size(2048, 1024, "dall-e-3"), "1792x1024");
        assert_eq!(openai_size(1024, 2048, "dall-e-3"), "1024x1792");
        assert_eq!(openai_size(300, 300, "dall-e-2"), "256x256");
        assert_eq!(aspect_ratio(1600, 900), "16:9");
        assert_eq!(aspect_ratio(900, 1600), "9:16");
        assert_eq!(aspect_ratio(1024, 1024), "1:1");
    }

    #[test]
    fn refuse_le_cloud_sans_opt_in() {
        let db = Db::open_in_memory().expect("db");
        let mut config = test_config("openai", "http://127.0.0.1:1");
        config.cloud_enabled = false;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let error = runtime
            .block_on(generate_bytes(&db, &config, "un chat", 512, 512))
            .expect_err("opt-in manquant");
        assert!(error.contains("cloud"));
    }

    #[test]
    fn enregistre_et_supprime_une_image_de_la_galerie() {
        let directory = tempfile::tempdir().expect("dossier");
        let db = Db::open_in_memory().expect("db");
        let saved =
            save_png_in(directory.path(), &png_bytes(), "un chat", "comfyui").expect("écriture");
        let image =
            record(&db, &saved, "un chat", "comfyui", "sd.safetensors").expect("enregistrement");
        assert_eq!(image.width, 1);
        assert_eq!(image.provider, "comfyui");
        assert_eq!(db.list_images(None).expect("liste").len(), 1);
        db.set_image_favorite(&image.id, true).expect("favori");
        assert!(db.get_image(&image.id).expect("fiche").unwrap().favorite);
    }

    #[tokio::test]
    async fn genere_via_un_mock_comfyui() {
        let prompt = http_response(
            "200 OK",
            "application/json",
            br#"{"prompt_id":"abc","number":1,"node_errors":{}}"#,
        );
        let pending = http_response("200 OK", "application/json", b"{}");
        let done = http_response(
            "200 OK",
            "application/json",
            br#"{"abc":{"status":{"completed":true,"status_str":"success"},"outputs":{"9":{"images":[{"filename":"image.png","subfolder":"","type":"output"}]}}}}"#,
        );
        let view = http_response("200 OK", "image/png", &png_bytes());
        let server = start_mock(vec![prompt, pending, done, view]);
        let db = Db::open_in_memory().expect("db");
        let config = test_config("comfyui", &server.base);
        let bytes = generate_bytes(&db, &config, "un renard", 512, 512)
            .await
            .expect("génération");
        assert_eq!(png_size(&bytes), Some((1, 1)));

        let directory = tempfile::tempdir().expect("dossier");
        let saved =
            save_png_in(directory.path(), &bytes, "un renard", "comfyui").expect("écriture");
        assert_eq!(saved.width, 1);
    }

    #[tokio::test]
    async fn signale_une_erreur_comfyui() {
        let prompt = http_response(
            "200 OK",
            "application/json",
            br#"{"prompt_id":"erreur","number":1,"node_errors":{}}"#,
        );
        let failed = http_response(
            "200 OK",
            "application/json",
            br#"{"erreur":{"status":{"completed":false,"status_str":"error","messages":[["execution_error",{"exception_message":"Checkpoint introuvable"}]]}}}"#,
        );
        let server = start_mock(vec![prompt, failed]);
        let db = Db::open_in_memory().expect("db");
        let mut config = test_config("comfyui", &server.base);
        config.timeout_secs = 5;
        let error = generate_bytes(&db, &config, "un renard", 512, 512)
            .await
            .expect_err("échec ComfyUI");
        assert!(error.contains("Checkpoint introuvable"), "erreur : {error}");
    }

    #[tokio::test]
    async fn genere_via_un_mock_a1111_et_signale_les_erreurs() {
        let ok = http_response(
            "200 OK",
            "application/json",
            format!(r#"{{"images":["{PNG_1X1}"]}}"#).as_bytes(),
        );
        let server = start_mock(vec![ok]);
        let db = Db::open_in_memory().expect("db");
        let config = test_config("a1111", &server.base);
        let bytes = generate_bytes(&db, &config, "un chat", 512, 512)
            .await
            .expect("génération");
        assert!(png_size(&bytes).is_some());

        let error_response = http_response(
            "500 Internal Server Error",
            "application/json",
            br#"{"error":"model not found"}"#,
        );
        let server = start_mock(vec![error_response]);
        let config = test_config("a1111", &server.base);
        let error = generate_bytes(&db, &config, "un chat", 512, 512)
            .await
            .expect_err("erreur serveur");
        assert!(error.contains("500"));
        assert!(error.contains("model not found"));
    }

    #[tokio::test]
    async fn genere_via_un_mock_openai() {
        let response = http_response(
            "200 OK",
            "application/json",
            format!(r#"{{"data":[{{"b64_json":"{PNG_1X1}"}}]}}"#).as_bytes(),
        );
        let server = start_mock(vec![response]);
        let db = Db::open_in_memory().expect("db");
        let config = test_config("openai", &server.base);
        let bytes = generate_bytes(&db, &config, "un chat", 1024, 1024)
            .await
            .expect("génération");
        assert_eq!(png_size(&bytes), Some((1, 1)));
    }

    #[tokio::test]
    async fn genere_via_un_mock_gemini() {
        let response = http_response(
            "200 OK",
            "application/json",
            format!(r#"{{"predictions":[{{"bytesBase64Encoded":"{PNG_1X1}"}}]}}"#).as_bytes(),
        );
        let server = start_mock(vec![response]);
        let db = Db::open_in_memory().expect("db");
        let config = test_config("gemini", &server.base);
        let bytes = generate_bytes(&db, &config, "un chat", 1024, 1024)
            .await
            .expect("génération");
        assert_eq!(png_size(&bytes), Some((1, 1)));
    }

    #[test]
    fn selectionne_openrouter_et_non_deepseek_pour_le_provider_openrouter() {
        let db = Db::open_in_memory().expect("db");
        db.save_provider(
            Some("deepseek"),
            "DeepSeek",
            "openai",
            "https://api.deepseek.com/v1",
            true,
        )
        .expect("deepseek");
        db.save_provider(
            Some("openrouter"),
            "OpenRouter",
            "openai",
            "https://openrouter.ai/api/v1",
            true,
        )
        .expect("openrouter");
        db.set_setting("images.provider", "openrouter")
            .expect("provider");
        let config = ImageConfig::load(&db);
        assert_eq!(config.provider_id.as_deref(), Some("openrouter"));
        assert_eq!(config.base_url, "https://openrouter.ai/api/v1");
        assert_eq!(config.model, "google/gemini-nano-banana-3");
        assert!(is_cloud("openrouter"));
    }

    #[test]
    fn convertit_une_image_jpeg_en_png_pour_la_galerie() {
        use image::ImageFormat;
        let mut cursor = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(2, 2)
            .write_to(&mut cursor, ImageFormat::Jpeg)
            .expect("jpeg");
        let jpeg = cursor.into_inner();
        assert!(png_size(&jpeg).is_none());
        let png = ensure_png(&jpeg, "openrouter").expect("conversion png");
        assert_eq!(png_size(&png), Some((2, 2)));
        assert!(ensure_png(b"pas une image", "openrouter").is_err());
    }

    #[tokio::test]
    async fn decouvre_les_modeles_comfyui_et_a1111() {
        let comfy = http_response(
            "200 OK",
            "application/json",
            br#"{"CheckpointLoaderSimple":{"input":{"required":{"ckpt_name":[["sd_xl_base_1.0.safetensors","flux.safetensors"]]}}}}"#,
        );
        let server = start_mock(vec![comfy]);
        let config = test_config("comfyui", &server.base);
        let result = discover_models(&config).await;
        assert!(result.error.is_none(), "{result:?}");
        let ids: Vec<&str> = result
            .models
            .iter()
            .map(|model| model.id.as_str())
            .collect();
        assert_eq!(ids, vec!["sd_xl_base_1.0.safetensors", "flux.safetensors"]);

        let a1111 = http_response(
            "200 OK",
            "application/json",
            br#"[{"title":"model-a [abc]","model_name":"model-a"},{"title":"model-b [def]","model_name":"model-b"}]"#,
        );
        let server = start_mock(vec![a1111]);
        let config = test_config("a1111", &server.base);
        let result = discover_models(&config).await;
        assert!(result.error.is_none(), "{result:?}");
        assert_eq!(result.models[0].id, "model-a [abc]");
        assert_eq!(result.models[1].name, "model-b");
    }

    #[tokio::test]
    async fn decouvre_les_modeles_cloud_openai_gemini_openrouter() {
        let openai = http_response(
            "200 OK",
            "application/json",
            br#"{"data":[{"id":"gpt-image-1"},{"id":"gpt-4o"},{"id":"dall-e-3"}]}"#,
        );
        let server = start_mock(vec![openai]);
        let config = test_config("openai", &server.base);
        let result = discover_models(&config).await;
        assert!(result.error.is_none(), "{result:?}");
        assert_eq!(
            result
                .models
                .iter()
                .map(|model| model.id.as_str())
                .collect::<Vec<_>>(),
            vec!["dall-e-3", "gpt-image-1"]
        );

        let gemini = http_response(
            "200 OK",
            "application/json",
            br#"{"models":[{"name":"models/imagen-3.0-generate-002"},{"name":"models/gemini-2.5-flash"}]}"#,
        );
        let server = start_mock(vec![gemini]);
        let config = test_config("gemini", &server.base);
        let result = discover_models(&config).await;
        assert!(result.error.is_none(), "{result:?}");
        assert_eq!(result.models.len(), 1);
        assert_eq!(result.models[0].id, "imagen-3.0-generate-002");

        let openrouter = http_response(
            "200 OK",
            "application/json",
            br#"{"data":[{"id":"google/gemini-nano-banana-3","name":"Gemini Nano Banana 3"},{"id":"bytedance-seed/seedream-5-0-flash","name":"Seedream 5 Flash"}]}"#,
        );
        let server = start_mock(vec![openrouter]);
        let config = test_config("openrouter", &format!("{}/api/v1", server.base));
        let result = discover_models(&config).await;
        assert!(result.error.is_none(), "{result:?}");
        assert_eq!(result.models.len(), 2);
        assert_eq!(result.models[0].id, "google/gemini-nano-banana-3");
    }

    #[tokio::test]
    async fn genere_via_openrouter_et_normalise_le_jpeg_en_png() {
        use base64::Engine as _;
        use image::ImageFormat;
        let mut cursor = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(3, 2)
            .write_to(&mut cursor, ImageFormat::Jpeg)
            .expect("jpeg");
        let jpeg_b64 = base64::engine::general_purpose::STANDARD.encode(cursor.into_inner());
        let models = http_response(
            "200 OK",
            "application/json",
            br#"{"data":[{"id":"test/image","name":"Test","supported_parameters":{"aspect_ratio":{"type":"enum","values":["1:1","16:9"]},"resolution":{"type":"enum","values":["1K","2K"]}}}]}"#,
        );
        let generated = http_response(
            "200 OK",
            "application/json",
            format!(r#"{{"data":[{{"b64_json":"{jpeg_b64}","media_type":"image/jpeg"}}]}}"#)
                .as_bytes(),
        );
        let server = start_mock(vec![models, generated]);
        let db = Db::open_in_memory().expect("db");
        let mut config = test_config("openrouter", &format!("{}/api/v1", server.base));
        config.model = "test/image".into();
        config.cloud_enabled = true;
        let bytes = generate_bytes(&db, &config, "un chat", 1024, 1024)
            .await
            .expect("génération openrouter");
        assert_eq!(png_size(&bytes), Some((3, 2)));
    }
    fn solid_png(width: u32, height: u32, top: [u8; 3], bottom: [u8; 3]) -> Vec<u8> {
        let image = image::RgbImage::from_fn(width, height, |_, y| {
            image::Rgb(if y < height / 2 { top } else { bottom })
        });
        let mut cursor = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(image)
            .write_to(&mut cursor, image::ImageFormat::Png)
            .expect("png");
        cursor.into_inner()
    }

    #[test]
    fn resout_les_presets_et_valide_les_bornes_personnalisees() {
        let (w, h, platform, safe) =
            resolve_preset_target("youtube-banner", None, None).expect("banner");
        assert_eq!((w, h), (2560, 1440));
        assert_eq!(platform, "youtube");
        assert_eq!(safe.map(|area| area.width), Some(1546));
        let (w, h, _, _) = resolve_preset_target("custom", Some(1500), Some(500)).expect("custom");
        assert_eq!((w, h), (1500, 500));
        assert!(resolve_preset_target("custom", Some(64), Some(500)).is_err());
        assert!(resolve_preset_target("custom", Some(1500), Some(5000)).is_err());
        assert!(resolve_preset_target("inconnu", None, None).is_err());
        assert_eq!(
            parse_crop_anchor(Some("top")).expect("top"),
            CropAnchor::Top
        );
        assert_eq!(
            parse_crop_anchor(Some("bas")).expect("bas"),
            CropAnchor::Bottom
        );
        assert!(parse_crop_anchor(Some("diagonal")).is_err());
    }

    #[test]
    fn recadre_en_couverture_sans_deformation_avec_ancrages() {
        let source = solid_png(400, 400, [255, 0, 0], [0, 0, 255]);
        let top = crop_cover_png(&source, 400, 200, CropAnchor::Top).expect("top");
        let top_img = image::load_from_memory(&top).expect("img");
        assert_eq!((top_img.width(), top_img.height()), (400, 200));
        assert_eq!(top_img.to_rgb8().get_pixel(10, 10).0, [255, 0, 0]);
        assert_eq!(top_img.to_rgb8().get_pixel(10, 190).0, [255, 0, 0]);

        let bottom = crop_cover_png(&source, 400, 200, CropAnchor::Bottom).expect("bottom");
        let bottom_img = image::load_from_memory(&bottom).expect("img");
        assert_eq!(bottom_img.to_rgb8().get_pixel(10, 10).0, [0, 0, 255]);

        let center = crop_cover_png(&source, 400, 200, CropAnchor::Center).expect("center");
        let center_img = image::load_from_memory(&center).expect("img");
        assert_eq!(center_img.to_rgb8().get_pixel(10, 10).0, [255, 0, 0]);
        assert_eq!(center_img.to_rgb8().get_pixel(10, 190).0, [0, 0, 255]);

        let wide_source = solid_png(1600, 1600, [10, 20, 30], [10, 20, 30]);
        let cropped = crop_cover_png(&wide_source, 1280, 720, CropAnchor::Center).expect("16:9");
        assert_eq!(png_size(&cropped), Some((1280, 720)));
    }

    #[test]
    fn refuse_un_upscale_superieur_a_110_pourcent() {
        let source = solid_png(400, 400, [1, 2, 3], [1, 2, 3]);
        let error =
            crop_cover_png(&source, 800, 450, CropAnchor::Center).expect_err("upscale refusé");
        assert!(error.contains("110"), "{error}");
        let allowed = crop_cover_png(&source, 416, 416, CropAnchor::Center).expect("104 %");
        assert_eq!(png_size(&allowed), Some((416, 416)));
    }

    #[test]
    fn enregistre_les_metadonnees_sociales_en_base() {
        let directory = tempfile::tempdir().expect("tempdir");
        let db = Db::open_in_memory().expect("db");
        let source = solid_png(120, 120, [200, 100, 50], [20, 30, 40]);
        let saved = save_png_in(directory.path(), &source, "prompt original", "openrouter")
            .expect("sauvegarde");
        let image = record_with_metadata(
            &db,
            &saved,
            "prompt original",
            "prompt enrichi",
            "openrouter",
            "google/gemini-nano-banana-3",
            Some("instagram-story"),
            Some("instagram"),
            Some("source-id"),
            Some("group-id"),
        )
        .expect("record");
        assert_eq!(image.preset_id.as_deref(), Some("instagram-story"));
        assert_eq!(image.platform.as_deref(), Some("instagram"));
        assert_eq!(image.prompt_used.as_deref(), Some("prompt enrichi"));
        assert_eq!(image.source_image_id.as_deref(), Some("source-id"));
        assert_eq!(image.group_id.as_deref(), Some("group-id"));
        let loaded = db.get_image(&image.id).expect("get").expect("présent");
        assert_eq!(loaded.preset_id.as_deref(), Some("instagram-story"));
        assert_eq!(loaded.prompt_used.as_deref(), Some("prompt enrichi"));
    }
    #[tokio::test]
    async fn decline_trois_presets_deux_derives_une_regeneree_avec_provider_mocke() {
        let directory = tempfile::tempdir().expect("tempdir");
        let db = Db::open_in_memory().expect("db");
        let source_bytes = solid_png(1600, 1600, [180, 60, 40], [20, 40, 180]);
        let saved =
            save_png_in(directory.path(), &source_bytes, "un renard", "openrouter").expect("save");
        let source = record_with_metadata(
            &db,
            &saved,
            "un renard",
            "un renard original",
            "openrouter",
            "source-model",
            Some("square-1024"),
            Some("generic"),
            None,
            None,
        )
        .expect("source");
        let items = vec![
            NewImageJobItem {
                preset_id: "instagram-post".into(),
                platform: "instagram".into(),
                strategy: "derive".into(),
                width: 1080,
                height: 1080,
                anchor: "center".into(),
            },
            NewImageJobItem {
                preset_id: "x-post".into(),
                platform: "x".into(),
                strategy: "derive".into(),
                width: 1600,
                height: 900,
                anchor: "center".into(),
            },
            NewImageJobItem {
                preset_id: "instagram-story".into(),
                platform: "instagram".into(),
                strategy: "regenerate".into(),
                width: 1080,
                height: 1920,
                anchor: "top".into(),
            },
        ];
        let (job, _) = db
            .create_image_job(
                Some(&source.id),
                "un renard",
                Some("chat-provider"),
                Some("chat-model"),
                &items,
            )
            .expect("job");
        assert_eq!(
            db.list_image_job_items(&job.id)
                .expect("items")
                .iter()
                .map(|item| item.preset_id.clone())
                .collect::<Vec<_>>(),
            vec!["instagram-post", "x-post", "instagram-story"]
        );
        let calls = std::sync::Arc::new(std::sync::Mutex::new(
            Vec::<(String, String, u32, u32)>::new(),
        ));
        let calls_clone = calls.clone();
        let generate =
            move |preset: &str, prompt: &str, _platform: &str, width: u32, height: u32| {
                let calls_clone = calls_clone.clone();
                let preset = preset.to_string();
                let prompt = prompt.to_string();
                async move {
                    calls_clone.lock().expect("calls").push((
                        preset.clone(),
                        prompt.clone(),
                        width,
                        height,
                    ));
                    let bytes = solid_png(width, height, [5, 10, 15], [50, 60, 70]);
                    Ok(JobGeneration {
                        bytes,
                        prompt_used: format!("{prompt} ({preset})"),
                        provider: "mock".into(),
                        model: "mock-model".into(),
                    })
                }
            };
        let finished = run_image_job(
            &db,
            &job.id,
            directory.path(),
            tokio_util::sync::CancellationToken::new(),
            generate,
            |_, _| {},
            |_| {},
        )
        .await
        .expect("run");
        assert_eq!(finished.status, "done");
        assert_eq!(finished.completed, 3);
        assert_eq!(finished.total, 3);
        let recorded_calls = calls.lock().expect("calls").clone();
        assert_eq!(recorded_calls.len(), 1);
        assert_eq!(recorded_calls[0].0, "instagram-story");
        assert_eq!(recorded_calls[0].1, "un renard");
        assert_eq!((recorded_calls[0].2, recorded_calls[0].3), (1080, 1920));

        let images = db.list_images(None).expect("images");
        assert_eq!(images.len(), 4);
        let generated: Vec<_> = images
            .iter()
            .filter(|image| image.id != source.id)
            .collect();
        assert_eq!(generated.len(), 3);
        for image in &generated {
            assert_eq!(image.group_id.as_deref(), Some(job.group_id.as_str()));
            assert_eq!(image.source_image_id.as_deref(), Some(source.id.as_str()));
        }
        let post = generated
            .iter()
            .find(|image| image.preset_id.as_deref() == Some("instagram-post"))
            .expect("instagram-post");
        assert_eq!((post.width, post.height), (1080, 1080));
        assert_eq!(post.platform.as_deref(), Some("instagram"));
        assert_eq!(post.provider, "openrouter");
        assert_eq!(post.model, "source-model");
        assert_eq!(post.prompt_used.as_deref(), Some("un renard original"));

        let x_post = generated
            .iter()
            .find(|image| image.preset_id.as_deref() == Some("x-post"))
            .expect("x-post");
        assert_eq!((x_post.width, x_post.height), (1600, 900));

        let story = generated
            .iter()
            .find(|image| image.preset_id.as_deref() == Some("instagram-story"))
            .expect("story");
        assert_eq!((story.width, story.height), (1080, 1920));
        assert_eq!(story.provider, "mock");
        assert_eq!(story.model, "mock-model");
        assert_eq!(
            story.prompt_used.as_deref(),
            Some("un renard (instagram-story)")
        );
        assert!(directory
            .path()
            .join(std::path::Path::new(&story.path).file_name().expect("nom"))
            .is_file());
    }

    #[tokio::test]
    async fn annule_un_job_globalement_et_reprend_les_jobs_interrompus() {
        let directory = tempfile::tempdir().expect("tempdir");
        let db = Db::open_in_memory().expect("db");
        let source_bytes = solid_png(1600, 1600, [40, 80, 120], [120, 80, 40]);
        let saved =
            save_png_in(directory.path(), &source_bytes, "paysage", "openrouter").expect("save");
        let source = record_with_metadata(
            &db,
            &saved,
            "paysage",
            "paysage",
            "openrouter",
            "source-model",
            None,
            None,
            None,
            None,
        )
        .expect("source");
        let items = vec![
            NewImageJobItem {
                preset_id: "instagram-post".into(),
                platform: "instagram".into(),
                strategy: "derive".into(),
                width: 1080,
                height: 1080,
                anchor: "center".into(),
            },
            NewImageJobItem {
                preset_id: "x-post".into(),
                platform: "x".into(),
                strategy: "derive".into(),
                width: 1600,
                height: 900,
                anchor: "center".into(),
            },
        ];
        let (job, _) = db
            .create_image_job(Some(&source.id), "paysage", None, None, &items)
            .expect("job");
        db.set_image_job_status(&job.id, "running", None)
            .expect("running");
        let first = db.list_image_job_items(&job.id).expect("items")[0].clone();
        db.set_image_job_item_status(&first.id, "running", None, None, None)
            .expect("item running");
        let (interrupted_count, active) = recover_interrupted_jobs(&db).expect("recover");
        assert_eq!(interrupted_count, 1);
        assert_eq!(active, vec![job.id.clone()]);
        assert_eq!(
            db.get_image_job(&job.id)
                .expect("job")
                .expect("present")
                .status,
            "interrupted"
        );
        assert_eq!(
            db.get_image_job_item(&first.id)
                .expect("item")
                .expect("present")
                .status,
            "interrupted"
        );

        // Reprise silencieuse : les éléments interrompus sont retraités.
        let generate =
            |_preset: &str, _prompt: &str, _platform: &str, _width: u32, _height: u32| async move {
                Err::<JobGeneration, String>("ne doit pas être appelé".into())
            };
        let resumed = run_image_job(
            &db,
            &job.id,
            directory.path(),
            tokio_util::sync::CancellationToken::new(),
            generate,
            |_, _| {},
            |_| {},
        )
        .await
        .expect("resume");
        assert_eq!(resumed.status, "done");
        assert_eq!(resumed.completed, 2);

        // Annulation globale : jeton annulé, éléments restants annulés.
        let (cancelled_job, _) = db
            .create_image_job(Some(&source.id), "paysage", None, None, &items)
            .expect("job 2");
        let token = tokio_util::sync::CancellationToken::new();
        token.cancel();
        let cancelled = run_image_job(
            &db,
            &cancelled_job.id,
            directory.path(),
            token,
            |_preset: &str, _prompt: &str, _platform: &str, _width: u32, _height: u32| async move {
                Err::<JobGeneration, String>("ne doit pas être appelé".into())
            },
            |_, _| {},
            |_| {},
        )
        .await
        .expect("cancel");
        assert_eq!(cancelled.status, "canceled");
        assert_eq!(cancelled.completed, 0);
        for item in db.list_image_job_items(&cancelled_job.id).expect("items") {
            assert_eq!(item.status, "canceled");
        }
    }
    #[test]
    fn exporte_avec_guides_de_zone_sure_et_conserve_les_dimensions() {
        let source = solid_png(1080, 1920, [200, 80, 40], [40, 80, 200]);
        let without = render_export(&source, Some("instagram-story"), Some("png"), None, false)
            .expect("png sans guides");
        assert_eq!(png_size(&without), Some((1080, 1920)));
        let guided = render_export(&source, Some("instagram-story"), Some("png"), None, true)
            .expect("guides");
        assert_eq!(png_size(&guided), Some((1080, 1920)));
        let decoded = image::load_from_memory(&guided).expect("image").to_rgb8();
        // Coin hors zone sûre assombri, bord de zone sûre accentué.
        let corner = decoded.get_pixel(10, 10).0;
        assert!(corner[0] < 160, "coin assombri : {corner:?}");
        let border = decoded.get_pixel(0, 250).0;
        assert_eq!(border, [56, 189, 248]);
        // Centre de la zone sûre inchangé (au-dessus du bord supérieur).
        let inside = decoded.get_pixel(540, 400).0;
        assert_eq!(inside[0], 200);
        assert!(render_export(&source, Some("square-1024"), Some("png"), None, true).is_err());
        assert!(render_export(&source, None, Some("png"), None, true).is_err());
        assert!(render_export(&source, Some("instagram-story"), Some("bmp"), None, false).is_err());

        let jpeg = render_export(
            &source,
            Some("instagram-story"),
            Some("jpeg"),
            Some(70),
            true,
        )
        .expect("jpeg");
        assert_eq!(&jpeg[..2], &[0xff, 0xd8]);
        let jpeg_image = image::load_from_memory(&jpeg).expect("jpeg image");
        assert_eq!((jpeg_image.width(), jpeg_image.height()), (1080, 1920));
    }

    #[test]
    fn nomme_les_exports_selon_plateforme_preset_slug_et_zst_une_declinaison() {
        let directory = tempfile::tempdir().expect("tempdir");
        let db = Db::open_in_memory().expect("db");
        let source = solid_png(300, 300, [10, 20, 30], [40, 50, 60]);
        let image = GalleryImage {
            id: "img-export".into(),
            path: directory
                .path()
                .join("source.png")
                .to_string_lossy()
                .into_owned(),
            prompt: "Un Renard dans la neige !".into(),
            provider: "openrouter".into(),
            model: "model".into(),
            width: 300,
            height: 300,
            bytes: source.len() as u64,
            favorite: false,
            created_at: 1,
            preset_id: Some("instagram-story".into()),
            platform: Some("instagram".into()),
            prompt_used: None,
            source_image_id: None,
            group_id: None,
        };
        assert_eq!(
            default_export_name(&image, Some("png"), false).expect("nom"),
            "instagram-instagram-story-un-renard-dans-la-neige.png"
        );
        assert_eq!(
            default_export_name(&image, Some("jpeg"), true).expect("nom"),
            "instagram-instagram-story-un-renard-dans-la-neige-guides.jpg"
        );
        assert_eq!(export_slug("Été 2026 — Poster !!"), "ete-2026-poster");
        assert_eq!(export_slug("   "), "image");

        let mut ids = Vec::new();
        for (index, preset_id) in ["instagram-post", "x-post", "instagram-story"]
            .iter()
            .enumerate()
        {
            let (width, height) = if *preset_id == "x-post" {
                (1600, 900)
            } else if *preset_id == "instagram-post" {
                (1080, 1080)
            } else {
                (1080, 1920)
            };
            let bytes = solid_png(width, height, [20, 30, 40], [50, 60, 70]);
            let saved =
                save_png_in(directory.path(), &bytes, "un renard", "openrouter").expect("save");
            let group_image = record_with_metadata(
                &db,
                &saved,
                "un renard",
                "un renard",
                "openrouter",
                "model",
                Some(preset_id),
                Some(if *preset_id == "x-post" {
                    "x"
                } else {
                    "instagram"
                }),
                None,
                Some("groupe-zip"),
            )
            .expect("record");
            assert_eq!(group_image.width, width);
            assert_eq!(group_image.height, height);
            ids.push(group_image.id);
            if index == 0 {
                let slashed = std::path::Path::new(&group_image.path);
                assert!(slashed.is_file(), "fichier image source créé");
            }
        }
        assert_eq!(ids.len(), 3);
        let zip_bytes =
            build_export_zip(&db, "groupe-zip", Some("jpeg"), Some(80), false).expect("zip");
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).expect("archive");
        assert_eq!(archive.len(), 3);
        let mut names = Vec::new();
        for index in 0..archive.len() {
            let file = archive.by_index(index).expect("entrée");
            names.push(file.name().expect("nom").to_string());
        }
        names.sort();
        assert!(names.iter().any(|name| name.ends_with(".jpg")));
        assert!(names
            .iter()
            .any(|name| name.starts_with("instagram-instagram-story-un-renard")));
        assert!(names
            .iter()
            .any(|name| name.starts_with("x-x-post-un-renard")));
        assert!(build_export_zip(&db, "groupe-inconnu", None, None, false).is_err());
    }
}
