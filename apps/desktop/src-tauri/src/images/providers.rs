//! Providers d'images : ComfyUI, Automatic1111, OpenAI, Gemini/Imagen et OpenRouter.

use super::*;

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

pub fn comfy_error(status: Option<&Value>) -> String {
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

pub async fn comfyui_generate(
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

pub fn percent_encode(value: &str) -> String {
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

pub async fn a1111_generate(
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

pub fn parse_data_images(body: &Value, label: &str) -> Result<Vec<CloudImage>, String> {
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

pub fn aspect_ratio(width: u32, height: u32) -> &'static str {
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

pub async fn fetch_cloud_image(
    client: &reqwest::Client,
    image: CloudImage,
) -> Result<Vec<u8>, String> {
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

pub fn require_key<'a>(config: &'a ImageConfig, label: &str) -> Result<&'a str, String> {
    config.api_key.as_deref().filter(|key| !key.trim().is_empty()).ok_or_else(|| {
        format!(
            "{label} : aucune clé API. Ajoutez un provider {label} et sa clé dans Réglages → Modèles & Providers, puis sélectionnez-le dans Réglages → Images."
        )
    })
}

pub async fn openai_generate(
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

pub async fn gemini_generate(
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

pub fn provider_base(config: &ImageConfig, provider: &str) -> String {
    let base = config.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        default_base_url(provider).to_string()
    } else {
        base.to_string()
    }
}

pub fn cloud_error(status: reqwest::StatusCode, body: &Value, label: &str) -> String {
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

pub async fn discover_comfyui_models(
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

pub async fn discover_a1111_models(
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

pub fn openai_models_url(base: &str) -> String {
    if base.ends_with("/v1") {
        format!("{base}/models")
    } else {
        format!("{base}/v1/models")
    }
}

pub async fn discover_openai_models(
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

pub async fn discover_gemini_models(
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
pub fn openrouter_api_base(base_url: &str) -> String {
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

pub async fn fetch_openrouter_models_json(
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

pub async fn discover_openrouter_models(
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
pub struct OpenRouterModelCaps {
    aspect_ratio: Option<Vec<String>>,
    resolution: Option<Vec<String>>,
    output_format_png: bool,
}

pub fn param_enum_values(entry: &Value, key: &str) -> Option<Vec<String>> {
    let param = entry.get("supported_parameters")?.get(key)?;
    let values = param.get("values")?.as_array()?;
    let list: Vec<String> = values
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    (!list.is_empty()).then_some(list)
}

pub fn openrouter_caps_for(body: &Value, model: &str) -> OpenRouterModelCaps {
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

pub fn choose_openrouter_resolution(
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

pub async fn openrouter_generate(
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
