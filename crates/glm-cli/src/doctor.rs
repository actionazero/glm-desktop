//! `glm doctor` et `glm doctor benchmark` : diagnostic et mesure réels.

use std::io::{BufRead, BufReader, IsTerminal};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};

use crate::provider::{unsloth_embedding, unsloth_provider, virtual_unsloth};

const OLLAMA_URL: &str = "http://127.0.0.1:11434";

struct Style {
    colors: bool,
}

impl Style {
    fn new() -> Self {
        Self {
            colors: std::io::stdout().is_terminal(),
        }
    }
    fn paint(&self, code: &str, text: &str) -> String {
        if self.colors {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
    fn ok(&self, text: &str) -> String {
        self.paint("32", text)
    }
    fn warn(&self, text: &str) -> String {
        self.paint("33", text)
    }
    fn bad(&self, text: &str) -> String {
        self.paint("31", text)
    }
    fn dim(&self, text: &str) -> String {
        self.paint("2", text)
    }
    fn bold(&self, text: &str) -> String {
        self.paint("1", text)
    }
}

pub fn run_doctor() -> ExitCode {
    let style = Style::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut fatal = false;

    println!(
        "\n{} {} — {}\n",
        style.bold("GLM Desktop"),
        glm_core::APP_VERSION,
        style.dim("diagnostic")
    );

    let (ram_total, ram_available) = meminfo();
    let zram = zram_gib();
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let line = format!(
        "Système     {} {} · {} · RAM {:.1} Go ({:.1} dispo) · zram {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        if wayland { "Wayland" } else { "X11/XWayland" },
        ram_total as f64 / 1024.0,
        ram_available as f64 / 1024.0,
        zram.map(|gib| format!("{gib:.1} Go"))
            .unwrap_or_else(|| "absent".into())
    );
    println!("{line}");
    if let Some(zram) = zram {
        if zram < 8.0 {
            warnings.push(format!(
                "zram de {zram:.1} Go : 8 Go recommandés (voir docs/OMARCHY.md)."
            ));
        }
    }

    let gpu = nvidia();
    match &gpu {
        Some(gpu) => println!(
            "GPU         {} · {:.1} Go · libre {:.1} Go · pilote {}",
            gpu.name,
            gpu.total_mib as f64 / 1024.0,
            gpu.free_mib as f64 / 1024.0,
            gpu.driver
        ),
        None => {
            println!(
                "GPU         {}",
                style.warn("aucun GPU NVIDIA détecté — inférence CPU (lente)")
            );
            warnings.push("Pas de GPU NVIDIA/CUDA : les modèles tourneront sur CPU.".into());
        }
    }

    let models = ollama_models();
    match &models {
        Some(models) if !models.is_empty() => {
            let processor = ollama_processor();
            println!(
                "Ollama      {} {} · {} modèle(s){}",
                style.ok("✓"),
                OLLAMA_URL,
                models.len(),
                processor
                    .as_ref()
                    .map(|value| format!(" · backend {value}"))
                    .unwrap_or_default()
            );
            for model in models {
                println!("            {}", style.dim(model));
            }
            if !models.iter().any(|model| model.starts_with("qwen3")) {
                warnings.push("Modèle de chat conseillé absent : `ollama pull qwen3:8b`.".into());
            }
            if let (Some(_), Some(processor)) = (&gpu, &processor) {
                if processor.contains("CPU") {
                    warnings.push(
                        "Ollama tourne sur CPU alors qu'un GPU est présent : installez \
                         `ollama-cuda` (+ paquet `cuda`) puis redémarrez Ollama."
                            .into(),
                    );
                }
            }
        }
        Some(_) => {
            println!(
                "Ollama      {} serveur joignable, aucun modèle",
                style.warn("!")
            );
            warnings.push("Aucun modèle installé : `ollama pull qwen3:8b`.".into());
            fatal = true;
        }
        None => {
            println!("Ollama      {} injoignable ({OLLAMA_URL})", style.bad("✗"));
            warnings.push(
                "Démarrez Ollama : `systemctl --user start ollama` ou `ollama serve`.".into(),
            );
            fatal = true;
        }
    }

    let agents = glm_agents::detect_all();
    let installed: Vec<&glm_agents::AgentInfo> =
        agents.iter().filter(|agent| agent.installed).collect();
    if installed.is_empty() {
        println!("Agents      {} aucun CLI détecté", style.warn("!"));
        warnings.push(
            "Installez un agent (OpenCode, Claude Code, Codex, Gemini) pour la flotte.".into(),
        );
    } else {
        let summary = installed
            .iter()
            .map(|agent| {
                format!(
                    "{} {}",
                    agent.name,
                    agent.version.clone().unwrap_or_default()
                )
            })
            .collect::<Vec<_>>()
            .join(" · ");
        println!("Agents      {} {summary}", style.ok("✓"));
    }

    let tools: [(&str, &str); 6] = [
        ("bwrap", "sandbox"),
        ("wl-paste", "presse-papiers"),
        ("grim", "captures"),
        ("tesseract", "OCR"),
        ("notify-send", "notifications"),
        ("piper", "TTS"),
    ];
    let tools_line = tools
        .iter()
        .map(|(tool, label)| {
            let found = have(tool);
            format!(
                "{} {label}",
                if found {
                    style.ok("✓")
                } else {
                    style.dim("·")
                }
            )
        })
        .collect::<Vec<_>>()
        .join("  ");
    println!("Outils      {tools_line}");
    if !have("bwrap") {
        warnings.push("bubblewrap absent : les outils sandboxés ne fonctionneront pas.".into());
    }

    let data = glm_core::data_dir();
    let db = data.join(glm_memory::DATABASE_FILE);
    let db_size = {
        let mut bytes = 0u64;
        for suffix in ["", "-wal", "-shm"] {
            let path = std::path::PathBuf::from(format!("{}{suffix}", db.display()));
            bytes += std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
        }
        format!("{:.1} Mo", bytes as f64 / 1_000_000.0)
    };
    println!(
        "Données     {} · base {} · {}",
        data.to_string_lossy(),
        db_size,
        if data.exists() {
            style.ok("✓")
        } else {
            style.warn("pas encore créée")
        }
    );

    warnings.extend(unsloth_diagnostics(&style));

    println!(
        "\n{}",
        style.dim(
            "Local-first : réseau uniquement vers les providers opt-in et les outils approuvés."
        )
    );

    if !warnings.is_empty() {
        println!("\n{}", style.bold("À corriger :"));
        for warning in &warnings {
            println!("  {} {warning}", style.warn("•"));
        }
    }

    println!();
    if fatal {
        ExitCode::FAILURE
    } else {
        println!("{}", style.ok("Diagnostic OK."));
        ExitCode::SUCCESS
    }
}

struct StudioProbe {
    status: Option<u16>,
    payload: Option<Value>,
    error: Option<String>,
}

fn studio_request(
    client: &reqwest::blocking::Client,
    base_url: &str,
    key: Option<&str>,
    path: &str,
    body: Option<Value>,
) -> StudioProbe {
    let base = glm_llm::unsloth::UnslothProvider::new(base_url, None)
        .base_url()
        .to_string();
    let url = format!("{}{path}", base.trim_end_matches('/'));
    let mut request = match body {
        Some(body) => client.post(url).json(&body),
        None => client.get(url),
    };
    if let Some(key) = key.filter(|value| !value.trim().is_empty()) {
        request = request.bearer_auth(key);
    }
    match request.send() {
        Ok(response) => {
            let status = response.status().as_u16();
            match response.json::<Value>() {
                Ok(payload) => StudioProbe {
                    status: Some(status),
                    payload: Some(payload),
                    error: None,
                },
                Err(error) => StudioProbe {
                    status: Some(status),
                    payload: None,
                    error: Some(format!("réponse illisible : {error}")),
                },
            }
        }
        Err(error) => StudioProbe {
            status: None,
            payload: None,
            error: Some(error.to_string()),
        },
    }
}

fn studio_detail(payload: &Value) -> String {
    payload
        .get("error")
        .and_then(|error| error.get("message"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn unsloth_version() -> Option<String> {
    let output = Command::new("unsloth").arg("--version").output().ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

/// Contrôles Unsloth Studio : binaire, studio joignable, clé valide, modèle
/// chargé et embeddings configurés. Ne journalise jamais la clé.
fn unsloth_diagnostics(style: &Style) -> Vec<String> {
    let mut warnings = Vec::new();
    let db_path = glm_core::data_dir().join(glm_memory::DATABASE_FILE);
    let db = glm_memory::Db::open(&db_path).ok();
    let configured = db
        .as_ref()
        .map(|db| {
            db.list_providers()
                .unwrap_or_default()
                .iter()
                .any(|provider| provider.protocol == "unsloth")
        })
        .unwrap_or(false);
    let provider = db
        .as_ref()
        .map(unsloth_provider)
        .unwrap_or_else(virtual_unsloth);
    let key = glm_core::secrets::load(&provider.id).ok().flatten();
    let installed = have("unsloth");
    let version = installed.then(unsloth_version).flatten();

    if installed {
        println!(
            "Unsloth     {} binaire{}{}",
            style.ok("✓"),
            version
                .as_deref()
                .map(|value| format!(" · {value}"))
                .unwrap_or_default(),
            if key.is_some() {
                " · clé enregistrée"
            } else {
                ""
            }
        );
    } else {
        println!("Unsloth     {} binaire absent", style.warn("!"));
        warnings.push(
            "Unsloth Studio n'est pas installé : `uv tool install unsloth` puis \
             `unsloth studio run --model <modèle>`."
                .into(),
        );
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()
        .ok();
    let mut studio_ok = false;
    let mut models_loaded = 0usize;
    if let Some(client) = &client {
        let probe = studio_request(client, &provider.base_url, key.as_deref(), "/models", None);
        let probe_error = probe.error.clone();
        match (probe.status, probe.payload) {
            (Some(401) | Some(403), _) => {
                println!(
                    "            {} clé absente ou refusée (HTTP {})",
                    style.bad("✗"),
                    probe.status.unwrap_or(401)
                );
                warnings.push(
                    "Clé API Unsloth refusée : Réglages → Connexions, ou \
                     `secret-tool store --label \"GLM Desktop — Unsloth\" service glm-desktop \
                     account unsloth-local`."
                        .into(),
                );
            }
            (Some(status), Some(payload)) if (200..300).contains(&status) => {
                studio_ok = true;
                let models = payload
                    .get("data")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for model in &models {
                    let loaded = model
                        .get("loaded")
                        .and_then(Value::as_bool)
                        .or_else(|| {
                            model
                                .pointer("/status/value")
                                .and_then(Value::as_str)
                                .map(|value| value == "loaded")
                        })
                        .unwrap_or(false);
                    if loaded {
                        models_loaded += 1;
                        if let Some(name) = model.get("id").and_then(Value::as_str) {
                            println!(
                                "            {} studio joignable · modèle chargé {}",
                                style.ok("✓"),
                                style.dim(name)
                            );
                        }
                    }
                }
                if models.is_empty() {
                    warnings.push(
                        "Aucun modèle listé par Unsloth Studio : démarrez-le avec \
                         `unsloth studio run --model <modèle>`."
                            .into(),
                    );
                } else if models_loaded == 0 {
                    println!(
                        "            {} studio joignable · aucun modèle chargé",
                        style.warn("!")
                    );
                    warnings.push(format!(
                        "Aucun modèle chargé côté studio. {}",
                        glm_llm::unsloth::LOAD_GUIDANCE
                    ));
                }
            }
            (Some(status), payload) => {
                let detail = payload.as_ref().map(studio_detail).unwrap_or_default();
                println!(
                    "            {} studio HTTP {status}{}",
                    style.warn("!"),
                    if detail.is_empty() {
                        String::new()
                    } else {
                        format!(" — {detail}")
                    }
                );
                warnings.push(format!(
                    "Unsloth Studio répond HTTP {status}. Vérifiez l'URL ({}).",
                    provider.base_url
                ));
            }
            (None, _) => {
                println!(
                    "            {} studio injoignable ({}){}",
                    style.bad("✗"),
                    provider.base_url,
                    probe_error
                        .as_deref()
                        .map(|error| format!(" — {error}"))
                        .unwrap_or_default()
                );
                warnings.push(format!(
                    "Unsloth Studio injoignable : lancez `unsloth studio run --model <modèle>` \
                     puis vérifiez l'URL ({}).",
                    provider.base_url
                ));
            }
        }
    }
    if studio_ok {
        if let Some(client) = &client {
            if let Some(db) = db.as_ref() {
                if let Some((stored, model)) = unsloth_embedding(db) {
                    let embed_key = glm_core::secrets::load(&stored.id).ok().flatten();
                    if embed_key.is_none() {
                        println!(
                            "Embeddings  {} clé absente (compte {})",
                            style.bad("✗"),
                            stored.id
                        );
                        warnings.push(
                            "Embeddings Unsloth configurés sans clé : enregistrez la clé API \
                         dans Réglages → Connexions."
                                .into(),
                        );
                    } else {
                        let probe = studio_request(
                            client,
                            &stored.base_url,
                            embed_key.as_deref(),
                            "/embeddings",
                            Some(json!({ "model": model, "input": ["ping"] })),
                        );
                        match (probe.status, probe.payload) {
                            (Some(status), Some(payload)) if (200..300).contains(&status) => {
                                let dimension = payload
                                    .pointer("/data/0/embedding")
                                    .and_then(Value::as_array)
                                    .map(Vec::len)
                                    .unwrap_or(0);
                                if dimension == 0 {
                                    println!(
                                        "Embeddings  {} réponse sans vecteur",
                                        style.warn("!")
                                    );
                                    warnings.push(
                                        "Le serveur d'embeddings Unsloth n'a renvoyé aucun \
                                     vecteur : vérifiez `documents.embedModel`."
                                            .into(),
                                    );
                                } else {
                                    println!(
                                        "Embeddings  {} {} · {dimension} dimensions",
                                        style.ok("✓"),
                                        style.dim(&model)
                                    );
                                }
                            }
                            (Some(status), payload) => {
                                let detail =
                                    payload.as_ref().map(studio_detail).unwrap_or_default();
                                println!(
                                    "Embeddings  {} HTTP {status}{}",
                                    style.bad("✗"),
                                    if detail.is_empty() {
                                        String::new()
                                    } else {
                                        format!(" — {detail}")
                                    }
                                );
                                warnings.push(format!(
                                "Embeddings Unsloth indisponibles (HTTP {status}). Vérifiez le \
                                 modèle configuré côté studio (`documents.embedModel`)."
                            ));
                            }
                            (None, _) => {
                                println!("Embeddings  {} studio injoignable", style.bad("✗"));
                                warnings.push(
                                    "Embeddings Unsloth injoignables : démarrez le studio puis \
                                 réessayez."
                                        .into(),
                                );
                            }
                        }
                    }
                } else if configured {
                    println!("Embeddings  {} non routés vers Unsloth", style.warn("!"));
                    warnings.push(
                        "Unsloth est configuré mais les embeddings ne l'utilisent pas : \
                     Réglages → Documents & RAG → moteur « Unsloth Studio »."
                            .into(),
                    );
                }
            }
        }
    }

    warnings
}

#[derive(Debug)]
struct Gpu {
    name: String,
    total_mib: u64,
    free_mib: u64,
    driver: String,
}

fn nvidia() -> Option<Gpu> {
    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total,memory.free,driver_version",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().next()?;
    let parts: Vec<&str> = line.rsplitn(4, ',').collect();
    if parts.len() != 4 {
        return None;
    }
    Some(Gpu {
        name: parts[3].trim().to_string(),
        total_mib: parts[2].trim().parse().ok()?,
        free_mib: parts[1].trim().parse().ok()?,
        driver: parts[0].trim().to_string(),
    })
}

fn meminfo() -> (u64, u64) {
    let mut total = 0;
    let mut available = 0;
    if let Ok(content) = std::fs::read_to_string("/proc/meminfo") {
        for line in content.lines() {
            if let Some(value) = line.strip_prefix("MemTotal:") {
                total = value
                    .split_whitespace()
                    .next()
                    .and_then(|value| value.parse::<u64>().ok())
                    .unwrap_or(0)
                    / 1024;
            } else if let Some(value) = line.strip_prefix("MemAvailable:") {
                available = value
                    .split_whitespace()
                    .next()
                    .and_then(|value| value.parse::<u64>().ok())
                    .unwrap_or(0)
                    / 1024;
            }
        }
    }
    (total, available)
}

fn zram_gib() -> Option<f64> {
    let bytes = std::fs::read_to_string("/sys/block/zram0/disksize")
        .ok()?
        .trim()
        .parse::<f64>()
        .ok()?;
    Some(bytes / 1024.0 / 1024.0 / 1024.0)
}

fn have(binary: &str) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|directory| directory.join(binary).is_file())
}

fn ollama_processor() -> Option<String> {
    let output = Command::new("ollama").arg("ps").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().skip(1).find(|line| !line.trim().is_empty())?;
    if line.contains("100% GPU") {
        Some("GPU".into())
    } else if line.contains("100% CPU") {
        Some("CPU".into())
    } else {
        Some("partagé".into())
    }
}

fn ollama_models() -> Option<Vec<String>> {
    let output = Command::new("ollama").arg("list").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut models = Vec::new();
    for line in text.lines().skip(1) {
        let name = line.split_whitespace().next().unwrap_or("").trim();
        if !name.is_empty() {
            models.push(name.to_string());
        }
    }
    Some(models)
}

// ---- Benchmark -----------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Benchmark {
    model: String,
    first_token_ms: u128,
    total_ms: u128,
    prompt_tokens: u64,
    eval_tokens: u64,
    tokens_per_second: f64,
    model_load_ms: u64,
    ram_before_mib: u64,
    ram_after_mib: u64,
    vram_free_before_mib: Option<u64>,
    vram_free_after_mib: Option<u64>,
    response: String,
}

pub fn run_benchmark(args: &[String]) -> ExitCode {
    let mut model: Option<String> = None;
    let mut as_json = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--model" | "-m" => {
                model = args.get(index + 1).cloned();
                index += 2;
            }
            "--json" => {
                as_json = true;
                index += 1;
            }
            other => {
                eprintln!("Option inconnue : {other}");
                return ExitCode::from(2);
            }
        }
    }

    let model = match model.or_else(default_model) {
        Some(model) => model,
        None => {
            eprintln!("Aucun modèle disponible. Installez-en un : `ollama pull qwen3:8b`.");
            return ExitCode::FAILURE;
        }
    };

    let (_, ram_before) = meminfo();
    let vram_before = nvidia().map(|gpu| gpu.free_mib);
    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(600))
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            eprintln!("Client HTTP : {error}");
            return ExitCode::FAILURE;
        }
    };

    eprintln!("Benchmark de {model}…");
    let started = Instant::now();
    let response = client
        .post(format!("{OLLAMA_URL}/api/chat"))
        .json(&json!({
            "model": model,
            "messages": [{
                "role": "user",
                "content": "Explique en trois phrases pourquoi la mesure des performances d'un modèle local est utile."
            }],
            "stream": true,
            "options": { "temperature": 0, "num_predict": 160 }
        }))
        .send();

    let response = match response {
        Ok(response) if response.status().is_success() => response,
        Ok(response) => {
            eprintln!("Ollama a répondu {}", response.status());
            return ExitCode::FAILURE;
        }
        Err(error) => {
            eprintln!("Ollama injoignable : {error}");
            return ExitCode::FAILURE;
        }
    };

    let mut first_token_ms = 0;
    let mut text = String::new();
    let mut final_chunk = Value::Null;

    for line in BufReader::new(response).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(content) = value.pointer("/message/content").and_then(Value::as_str) {
            if !content.is_empty() && first_token_ms == 0 {
                first_token_ms = started.elapsed().as_millis();
            }
            text.push_str(content);
        }
        if value.get("done").and_then(Value::as_bool) == Some(true) {
            final_chunk = value;
        }
    }

    let total_ms = started.elapsed().as_millis();
    let (_, ram_after) = meminfo();
    let vram_after = nvidia().map(|gpu| gpu.free_mib);
    let eval_count = final_chunk
        .get("eval_count")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let eval_duration = final_chunk
        .get("eval_duration")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let prompt_tokens = final_chunk
        .get("prompt_eval_count")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let load_ms = final_chunk
        .get("load_duration")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        / 1_000_000;
    let tokens_per_second = if eval_duration > 0 {
        eval_count as f64 / (eval_duration as f64 / 1_000_000_000.0)
    } else {
        0.0
    };

    let benchmark = Benchmark {
        model,
        first_token_ms,
        total_ms,
        prompt_tokens,
        eval_tokens: eval_count,
        tokens_per_second,
        model_load_ms: load_ms,
        ram_before_mib: ram_before,
        ram_after_mib: ram_after,
        vram_free_before_mib: vram_before,
        vram_free_after_mib: vram_after,
        response: text.trim().chars().take(240).collect(),
    };

    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&benchmark).unwrap_or_default()
        );
    } else {
        println!("\n{}", Style::new().bold("Résultat du benchmark"));
        println!("  Modèle              {}", benchmark.model);
        println!("  Premier token       {} ms", benchmark.first_token_ms);
        println!("  Durée totale        {} ms", benchmark.total_ms);
        println!(
            "  Débit               {:.1} tok/s ({} tokens)",
            benchmark.tokens_per_second, benchmark.eval_tokens
        );
        println!("  Chargement modèle   {} ms", benchmark.model_load_ms);
        println!(
            "  RAM                 {} → {} Mio",
            benchmark.ram_before_mib, benchmark.ram_after_mib
        );
        if let (Some(before), Some(after)) = (vram_before, vram_after) {
            println!("  VRAM libre          {before} → {after} Mio");
        }
        println!("\n  « {} »", benchmark.response);
    }

    if benchmark.eval_tokens == 0 {
        eprintln!("Aucun token généré : benchmark invalide.");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn default_model() -> Option<String> {
    let models = ollama_models()?;
    let preferred = [
        "qwen3:8b",
        "qwen2.5-coder:7b",
        "qwen2.5:7b",
        "gemma3:4b",
        "qwen2.5vl:3b",
        "qwen2.5:1.5b",
    ];
    for name in preferred {
        if models.iter().any(|model| model == name) {
            return Some(name.to_string());
        }
    }
    models.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meminfo_returns_totals() {
        let (total, available) = meminfo();
        assert!(total > 0);
        assert!(available <= total);
    }

    #[test]
    fn detects_common_tools() {
        assert!(have("sh"));
        assert!(!have("commande-inexistante-glm"));
    }
}
