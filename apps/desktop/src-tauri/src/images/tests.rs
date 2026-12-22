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
    let bytes = decode_image_base64(&format!("data:image/png;base64,{PNG_1X1}")).expect("décodage");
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
    let saved = save_png_in(directory.path(), &bytes, "un renard", "comfyui").expect("écriture");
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
        format!(r#"{{"data":[{{"b64_json":"{jpeg_b64}","media_type":"image/jpeg"}}]}}"#).as_bytes(),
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
    let error = crop_cover_png(&source, 800, 450, CropAnchor::Center).expect_err("upscale refusé");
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
    let generate = move |preset: &str, prompt: &str, _platform: &str, width: u32, height: u32| {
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
    let generate = |_preset: &str, _prompt: &str, _platform: &str, _width: u32, _height: u32| async move {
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
    let guided =
        render_export(&source, Some("instagram-story"), Some("png"), None, true).expect("guides");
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
        let saved = save_png_in(directory.path(), &bytes, "un renard", "openrouter").expect("save");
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
