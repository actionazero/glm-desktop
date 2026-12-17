//! Serveur MCP stdio `glm-studio` : jobs vidéo non bloquants, statut,
//! annulation et miniatures.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine as _;
use glm_memory::StudioJob;
use serde_json::{json, Value};

use crate::error::StudioError;
use crate::render::{binary_available, probe_video};
use crate::service::StudioService;
use crate::storyboard::{load_storyboard, parse_storyboard, Storyboard};

fn required_str<'a>(arguments: &'a Value, key: &str) -> Result<&'a str, StudioError> {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| StudioError::InvalidInput(format!("paramètre « {key} » manquant")))
}

fn parse_storyboard_arguments(
    arguments: &Value,
) -> Result<(Storyboard, Option<PathBuf>), StudioError> {
    if let Some(raw) = arguments
        .get("storyboard_json")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return Ok((parse_storyboard(raw)?, None));
    }
    if let Some(path) = arguments
        .get("storyboard_path")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let path = PathBuf::from(path);
        let storyboard = load_storyboard(&path)?;
        return Ok((storyboard, Some(path)));
    }
    Err(StudioError::InvalidInput(
        "storyboard_json ou storyboard_path requis".into(),
    ))
}

fn optional_path(arguments: &Value, key: &str) -> Option<PathBuf> {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn job_to_value(service: &StudioService, job: &StudioJob) -> Value {
    let assets = service
        .job_assets(&job.id)
        .unwrap_or_default()
        .into_iter()
        .map(|asset| {
            json!({
                "id": asset.id,
                "kind": asset.kind,
                "sceneIndex": asset.scene_index,
                "path": asset.path,
                "durationS": asset.duration_s
            })
        })
        .collect::<Vec<_>>();
    let relaunchable = matches!(job.status.as_str(), "interrupted" | "failed" | "canceled");
    json!({
        "id": job.id,
        "kind": job.kind,
        "status": job.status,
        "title": job.title,
        "storyboardPath": job.storyboard_path,
        "outputPath": job.output_path,
        "progressPct": job.progress_pct,
        "error": job.error,
        "createdAt": job.created_at,
        "updatedAt": job.updated_at,
        "finishedAt": job.finished_at,
        "relaunchable": relaunchable,
        "assets": assets
    })
}

async fn call_tool(
    service: &Arc<StudioService>,
    name: &str,
    arguments: &Value,
) -> Result<String, StudioError> {
    match name {
        "studio_create_video" => {
            let (storyboard, source) = parse_storyboard_arguments(arguments)?;
            let work_dir = optional_path(arguments, "work_dir");
            let job = service.create_job(storyboard, source, work_dir).await?;
            Ok(serde_json::to_string_pretty(&job_to_value(service, &job))?)
        }
        "studio_job_status" => {
            let job_id = required_str(arguments, "job_id")?;
            let job = service.job(job_id)?;
            Ok(serde_json::to_string_pretty(&job_to_value(service, &job))?)
        }
        "studio_list_jobs" => {
            let jobs = service.list_jobs()?;
            let values: Vec<Value> = jobs.iter().map(|job| job_to_value(service, job)).collect();
            Ok(serde_json::to_string_pretty(&values)?)
        }
        "studio_cancel_job" => {
            let job_id = required_str(arguments, "job_id")?;
            let job = service.cancel_job(job_id)?;
            Ok(serde_json::to_string_pretty(&job_to_value(service, &job))?)
        }
        "studio_render_thumbnail" => {
            let (storyboard, _) = parse_storyboard_arguments(arguments)?;
            let output_path = optional_path(arguments, "output_path");
            let work_dir = optional_path(arguments, "work_dir");
            let job = service
                .render_thumbnail(storyboard, output_path, work_dir)
                .await?;
            Ok(serde_json::to_string_pretty(&job_to_value(service, &job))?)
        }
        other => Err(StudioError::InvalidInput(format!(
            "outil Studio inconnu : {other}"
        ))),
    }
}

fn encode_image(path: &Path, mime: &str) -> Option<Value> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() || bytes.len() > 8 * 1024 * 1024 {
        return None;
    }
    Some(json!({
        "type": "image",
        "data": base64::engine::general_purpose::STANDARD.encode(bytes),
        "mimeType": mime
    }))
}

/// Images d'outil pour le contrôle visuel : miniature + 3 frames extraites.
fn job_images(job: &StudioJob) -> Vec<Value> {
    let mut images = Vec::new();
    let Some(output) = job.output_path.as_deref() else {
        return images;
    };
    let output_path = Path::new(output);
    let Some(directory) = output_path.parent() else {
        return images;
    };
    if let Some(thumbnail) = std::fs::read_dir(directory)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .map(|name| name == "thumbnail.png")
                .unwrap_or(false)
        })
    {
        if let Some(image) = encode_image(&thumbnail, "image/png") {
            images.push(image);
        }
    }
    if output_path.is_file() && binary_available("ffmpeg") {
        let duration = probe_video(output_path)
            .map(|probe| probe.duration_s)
            .unwrap_or(6.0);
        let frames_dir = directory.join("frames").join(&job.id);
        let _ = std::fs::create_dir_all(&frames_dir);
        for (index, ratio) in [0.2_f64, 0.5, 0.8].into_iter().enumerate() {
            let frame_path = frames_dir.join(format!("frame_{index}.jpg"));
            if !frame_path.is_file() {
                let timestamp = format!("{:.2}", (duration * ratio).max(0.1));
                let _ = std::process::Command::new("ffmpeg")
                    .args(["-y", "-loglevel", "error", "-ss", &timestamp, "-i"])
                    .arg(output_path)
                    .args(["-frames:v", "1", "-q:v", "3"])
                    .arg(&frame_path)
                    .output();
            }
            if let Some(image) = encode_image(&frame_path, "image/jpeg") {
                images.push(image);
            }
        }
    }
    images
}

/// Définitions `tools/list` du serveur MCP Studio.
pub fn tool_definitions() -> Value {
    json!([
        {
            "name": "studio_create_video",
            "description": "Crée un job de rendu vidéo professionnel 1920×1080 (script/storyboard → voix off, SVG, ffmpeg, sous-titres, miniature). Non bloquant : renvoie immédiatement le job avec son id ; suivre avec studio_job_status.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "storyboard_json": { "type": "string", "description": "Storyboard JSON conforme (voir docs/STORYBOARD.md)" },
                    "storyboard_path": { "type": "string", "description": "Chemin d'un storyboard JSON" },
                    "work_dir": { "type": "string", "description": "Dossier de sortie optionnel (défaut ~/Videos/glm-studio/<slug>/)" }
                }
            }
        },
        {
            "name": "studio_job_status",
            "description": "Statut, progression, assets et images de contrôle d'un job Studio. Les images (miniature + frames) sont ajoutées pour vérification visuelle quand le rendu est terminé.",
            "inputSchema": {
                "type": "object",
                "properties": { "job_id": { "type": "string" } },
                "required": ["job_id"]
            }
        },
        {
            "name": "studio_list_jobs",
            "description": "Liste les jobs Studio récents (rendus et miniatures) avec statut et progression.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "studio_cancel_job",
            "description": "Annule un job Studio en cours.",
            "inputSchema": {
                "type": "object",
                "properties": { "job_id": { "type": "string" } },
                "required": ["job_id"]
            }
        },
        {
            "name": "studio_render_thumbnail",
            "description": "Génère une miniature PNG 1280×720 depuis un storyboard (scène titre). Non bloquant : renvoie un job que le client poll.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "storyboard_json": { "type": "string" },
                    "storyboard_path": { "type": "string" },
                    "output_path": { "type": "string" },
                    "work_dir": { "type": "string" }
                }
            }
        }
    ])
}

/// Traite un message JSON-RPC MCP ; `None` pour une notification.
pub async fn handle_request(service: &Arc<StudioService>, request: &Value) -> Option<Value> {
    let id = request.get("id")?.clone();
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
    let outcome: Result<Value, (i64, String)> = match method {
        "initialize" => {
            let requested = params.get("protocolVersion").and_then(Value::as_str);
            Ok(json!({
                "protocolVersion": glm_mcp::negotiate_protocol_version(requested),
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false },
                    "prompts": { "listChanged": false }
                },
                "serverInfo": { "name": "glm-studio", "version": glm_core::APP_VERSION },
                "instructions": "Studio vidéo GLM Desktop : studio_create_video lance un rendu non bloquant (storyboard → voix off → slides SVG → ffmpeg → SRT → MP4 1080p → miniature). Suivre avec studio_job_status ; aucun outil ne bloque pendant le rendu."
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "resources/list" => Ok(json!({ "resources": [] })),
        "prompts/list" => Ok(json!({ "prompts": [] })),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(json!({
                    "jsonrpc": "2.0", "id": id,
                    "error": { "code": -32602, "message": "nom d'outil manquant" }
                }));
            };
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match call_tool(service, name, &arguments).await {
                Ok(text) => {
                    let mut content = vec![json!({ "type": "text", "text": text })];
                    if name == "studio_job_status" {
                        if let Some(job_id) = arguments.get("job_id").and_then(Value::as_str) {
                            if let Ok(job) = service.job(job_id) {
                                if job.status == "done" {
                                    content.extend(job_images(&job));
                                }
                            }
                        }
                    }
                    Ok(json!({ "content": content, "isError": false }))
                }
                Err(error) => Ok(json!({
                    "content": [{ "type": "text", "text": error.to_string() }],
                    "isError": true
                })),
            }
        }
        other => Err((-32601, format!("méthode inconnue : {other}"))),
    };
    Some(match outcome {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => json!({
            "jsonrpc": "2.0", "id": id,
            "error": { "code": code, "message": message }
        }),
    })
}

/// Sert le protocole MCP sur stdin/stdout jusqu'à la fermeture du flux.
pub fn serve_stdio(db: glm_memory::Db) -> Result<(), StudioError> {
    let service = Arc::new(StudioService::from_real(db));
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|error| StudioError::InvalidInput(format!("runtime MCP : {error}")))?;
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(request) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(response) = runtime.block_on(handle_request(&service, &request)) {
            writeln!(stdout, "{}", serde_json::to_string(&response)?)?;
            stdout.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::binary_available;
    use crate::tts::MockTts;
    use glm_memory::Db;

    fn service(tts: bool) -> Arc<StudioService> {
        let db = Arc::new(Db::open_in_memory().expect("db"));
        let backend: Option<Arc<dyn crate::tts::TtsBackend>> = if tts {
            Some(Arc::new(MockTts::new(1.0)))
        } else {
            None
        };
        Arc::new(StudioService::new(db, backend))
    }

    fn text_and_images(response: &Value) -> (String, bool, usize) {
        let content = response
            .pointer("/result/content")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let text = content
            .iter()
            .find(|item| item["type"] == "text")
            .and_then(|item| item["text"].as_str())
            .unwrap_or("")
            .to_string();
        let images = content
            .iter()
            .filter(|item| item["type"] == "image")
            .count();
        let is_error = response
            .pointer("/result/isError")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        (text, is_error, images)
    }

    fn storyboard_json() -> String {
        json!({
            "version": 1,
            "title": "Démo MCP Studio",
            "language": "fr",
            "fps": 24,
            "scenes": [
                {"id": "intro", "layout": "title", "title": "Démo MCP", "narration": "Une démonstration courte du studio."}
            ]
        })
        .to_string()
    }

    #[tokio::test]
    async fn initializes_lists_tools_and_lists_empty_jobs() {
        let service = service(false);
        let init = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        )
        .await
        .expect("init");
        assert_eq!(init["result"]["serverInfo"]["name"], "glm-studio");
        let tools = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        )
        .await
        .expect("tools");
        let names: Vec<&str> = tools["result"]["tools"]
            .as_array()
            .expect("array")
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        for expected in [
            "studio_create_video",
            "studio_job_status",
            "studio_list_jobs",
            "studio_cancel_job",
            "studio_render_thumbnail",
        ] {
            assert!(names.contains(&expected), "outil manquant : {expected}");
        }
        let listed = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"studio_list_jobs","arguments":{}}}),
        )
        .await
        .expect("list");
        let (text, is_error, _) = text_and_images(&listed);
        assert!(!is_error, "{text}");
        let jobs: Value = serde_json::from_str(&text).expect("json");
        assert_eq!(jobs, json!([]));
    }

    #[tokio::test]
    async fn invalid_storyboard_and_unknown_job_return_clear_tool_errors() {
        let service = service(true);
        let invalid = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"studio_create_video","arguments":{"storyboard_json":"{\"version\":2}"}}}),
        )
        .await
        .expect("invalid");
        let (text, is_error, _) = text_and_images(&invalid);
        assert!(is_error);
        assert!(text.contains("storyboard"));
        let unknown = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"studio_job_status","arguments":{"job_id":"nope"}}}),
        )
        .await
        .expect("unknown");
        let (text, is_error, _) = text_and_images(&unknown);
        assert!(is_error);
        assert!(text.contains("introuvable"));
    }

    #[tokio::test]
    async fn create_video_persists_job_and_poll_reaches_done() {
        if !binary_available("ffmpeg")
            || !binary_available("ffprobe")
            || !binary_available("rsvg-convert")
        {
            eprintln!("ffmpeg/rsvg absents : test MCP Studio réel ignoré");
            return;
        }
        let service = service(true);
        let temp = tempfile::tempdir().expect("tempdir");
        let created = handle_request(
            &service,
            &json!({
                "jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":"studio_create_video","arguments":{
                    "storyboard_json": storyboard_json(),
                    "work_dir": temp.path().to_string_lossy()
                }}
            }),
        )
        .await
        .expect("create");
        let (text, is_error, _) = text_and_images(&created);
        assert!(!is_error, "{text}");
        let created_json: Value = serde_json::from_str(&text).expect("job json");
        let job_id = created_json["id"].as_str().expect("id").to_string();
        assert!(matches!(
            created_json["status"].as_str(),
            Some("queued" | "running")
        ));

        let mut status_json = created_json;
        for _ in 0..400 {
            let status = handle_request(
                &service,
                &json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"studio_job_status","arguments":{"job_id":job_id}}}),
            )
            .await
            .expect("status");
            let (status_text, status_error, images) = text_and_images(&status);
            assert!(!status_error, "{status_text}");
            status_json = serde_json::from_str(&status_text).expect("status json");
            if status_json["status"] == "done" {
                assert!(images >= 1, "images d'outil attendues : {images}");
                break;
            }
            if status_json["status"] == "failed" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert_eq!(status_json["status"], "done", "{status_json}");
        assert_eq!(status_json["progressPct"], 100.0);
        assert!(!status_json["assets"].as_array().expect("assets").is_empty());

        let listed = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"studio_list_jobs","arguments":{}}}),
        )
        .await
        .expect("list");
        let (text, _, _) = text_and_images(&listed);
        assert!(text.contains(&job_id));

        let thumb = handle_request(
            &service,
            &json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"studio_render_thumbnail","arguments":{
                "storyboard_json": storyboard_json(),
                "output_path": temp.path().join("custom-thumb.png").to_string_lossy()
            }}}),
        )
        .await
        .expect("thumb");
        let (text, is_error, _) = text_and_images(&thumb);
        assert!(!is_error, "{text}");
        let thumb_json: Value = serde_json::from_str(&text).expect("thumb json");
        let thumb_id = thumb_json["id"].as_str().expect("id");
        for _ in 0..100 {
            let status = handle_request(
                &service,
                &json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"studio_job_status","arguments":{"job_id":thumb_id}}}),
            )
            .await
            .expect("thumb status");
            let (text, _, _) = text_and_images(&status);
            let json: Value = serde_json::from_str(&text).expect("json");
            if json["status"] == "done" {
                assert!(temp.path().join("custom-thumb.png").is_file());
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }
}
