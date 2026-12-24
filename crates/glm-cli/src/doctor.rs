//! `glm doctor` et `glm doctor benchmark` : diagnostic et mesure réels.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, IsTerminal};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};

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
    let desktop = glm_core::platform::desktop_label();
    let distro = if glm_core::platform::is_biglinux() {
        "BigLinux · "
    } else {
        ""
    };
    let session = if wayland {
        format!("Wayland ({desktop})")
    } else {
        format!("X11/XWayland ({desktop})")
    };
    let line = format!(
        "Système     {} {} · {}{} · RAM {:.1} Go ({:.1} dispo) · zram {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        distro,
        session,
        ram_total as f64 / 1024.0,
        ram_available as f64 / 1024.0,
        zram.map(|gib| format!("{gib:.1} Go"))
            .unwrap_or_else(|| "absent".into())
    );
    println!("{line}");
    if let Some(zram) = zram {
        if zram < 8.0 {
            warnings.push(format!(
                "zram de {zram:.1} Go : 8 Go recommandés (voir docs/OMARCHY.md ou docs/BIGLINUX.md)."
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

    let planner_capabilities =
        load_planner_capabilities(&glm_core::data_dir().join(glm_memory::DATABASE_FILE));
    let models = ollama_model_infos();
    match &models {
        Some(models) if !models.is_empty() => {
            let processor = ollama_processor();
            let chat_models = models
                .iter()
                .filter(|model| is_chat_model_name(&model.name))
                .count();
            println!(
                "Ollama      {} {} · {} modèle(s) de chat{}",
                style.ok("✓"),
                OLLAMA_URL,
                chat_models,
                processor
                    .as_ref()
                    .map(|value| format!(" · backend {value}"))
                    .unwrap_or_default()
            );
            for model in models
                .iter()
                .filter(|model| is_chat_model_name(&model.name))
            {
                println!("            {}", style.dim(&model.name));
            }
            if let Some(recommendation) =
                recommended_local_model(models, gpu.as_ref(), &planner_capabilities)
            {
                let recommended = recommendation.model;
                let vram = gpu
                    .as_ref()
                    .map(|value| format!("{:.1} Go", value.total_mib as f64 / 1024.0))
                    .unwrap_or_else(|| "sans GPU".into());
                let capability_label = match recommendation.capability {
                    Some(capability) if capability.validated() => format!(
                        ", planificateur validé {}/{}",
                        capability.passed, capability.total
                    ),
                    Some(capability) => format!(
                        ", planificateur NON validé {}/{}",
                        capability.passed, capability.total
                    ),
                    None => ", planificateur non validé".to_string(),
                };
                println!(
                    "            {} conseillé : {} (VRAM {vram}{capability_label})",
                    style.ok("→"),
                    recommended.name
                );
                if let Some(ignored) = recommendation.ignored_unvalidated {
                    warnings.push(format!(
                        "VRAM {vram} : {ignored} tient mais n'est pas validé au planificateur ; \
                         {} est conseillé.",
                        recommended.name
                    ));
                } else if recommendation
                    .capability
                    .is_some_and(|capability| !capability.validated())
                {
                    warnings.push(format!(
                        "{} n'a pas validé le planificateur : relancez la validation dans \
                         Réglages → Flotte ou installez un modèle validé.",
                        recommended.name
                    ));
                }
                if let Some(gpu) = gpu.as_ref() {
                    let (tier, tier_min_mib) = vram_tier(gpu.total_mib);
                    if recommended.size_mib < tier_min_mib {
                        warnings.push(format!(
                            "VRAM {:.1} Go : le modèle conseillé {} est plus petit qu'un modèle \
                             de palier {tier} ; un modèle validé de ce palier pourrait tenir.",
                            gpu.total_mib as f64 / 1024.0,
                            recommended.name
                        ));
                    }
                }
            } else {
                warnings.push(
                    "Aucun modèle local adapté à la VRAM détectée : installe un modèle de chat \
                     plus petit ou libère de la VRAM."
                        .into(),
                );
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
            warnings.push("Aucun modèle installé : `ollama pull gemma4:e2b`.".into());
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

    let capture_tool = glm_core::platform::screenshot_tool();
    let kde = glm_core::platform::is_kde_plasma();
    let ydotool_binary = have("ydotool");
    let ydotoold_binary = have("ydotoold");
    let ydotool_daemon = if kde {
        ydotool_daemon_ready_from(ydotool_socket_ready(), ydotool_service_active())
    } else {
        false
    };
    let uinput_ok = uinput_accessible();
    let mut tools: Vec<(&str, bool)> = vec![
        ("sandbox", have("bwrap")),
        ("presse-papiers", have("wl-paste")),
        ("captures", have(capture_tool)),
        ("OCR", have("tesseract")),
        ("notifications", have("notify-send")),
        ("TTS", have("piper")),
    ];
    if kde {
        tools.push(("clavier/souris KDE", ydotool_binary));
        tools.push(("daemon input", ydotoold_binary && ydotool_daemon));
    } else {
        tools.push(("clavier wlroots", have("wtype")));
        tools.push(("pointeur wlroots", have("wlrctl")));
    }
    let tools_line = tools
        .iter()
        .map(|(label, found)| {
            format!(
                "{} {label}",
                if *found {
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
    if kde {
        if !ydotool_binary || !ydotoold_binary {
            warnings.push(
                "Computer Use KDE : installez ydotool (pacman -S ydotool), autorisez \
                 /dev/uinput (groupe input ou règle udev) et activez `systemctl --user \
                 enable --now ydotool.service`."
                    .into(),
            );
        } else if !ydotool_daemon {
            warnings.push(
                "Computer Use KDE : le daemon ydotoold ne tourne pas (socket \
                 /run/user/<uid>/.ydotool_socket absent) — lancez `systemctl --user \
                 enable --now ydotool.service`."
                    .into(),
            );
        }
        if !uinput_ok {
            warnings.push(
                "Computer Use KDE : /dev/uinput inaccessible en écriture — ajoutez une \
                 règle udev/ACL ou le groupe input, puis reconnectez la session."
                    .into(),
            );
        }
    } else if !have("wtype") || !have("wlrctl") {
        warnings.push(
            "Computer Use wlroots : installez wtype et wlrctl pour le clavier et le pointeur."
                .into(),
        );
    }
    let voices_dir = glm_core::data_dir().join("tts").join("voices");
    let has_voice = std::fs::read_dir(&voices_dir)
        .ok()
        .map(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .path()
                    .extension()
                    .and_then(|value| value.to_str())
                    .map(|value| value.eq_ignore_ascii_case("onnx"))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false);
    if !have("piper") || !has_voice {
        println!(
            "Voix Piper  {} non configuré (piper + voix .onnx requises pour la lecture des bots)",
            style.warn("!")
        );
        warnings.push(
            "Piper/TTS non configuré : la voix par bot et la lecture en mode Conversation sont indisponibles.".into(),
        );
    } else {
        println!("Voix Piper  {} prête", style.ok("✓"));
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

    print_embeddings_section(&style, &db);
    let connections_warnings = print_connections_section(&style, &data, &db);
    warnings.extend(connections_warnings);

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

fn format_connection_time(ms: Option<i64>) -> String {
    match ms.and_then(chrono::DateTime::from_timestamp_millis) {
        Some(dt) => dt
            .with_timezone(&chrono::Local)
            .format("%d/%m %H:%M")
            .to_string(),
        None => "jamais".into(),
    }
}

fn connector_installation(
    id: glm_connect::ConnectorId,
    data: &std::path::Path,
) -> (bool, String, Option<String>) {
    match id {
        glm_connect::ConnectorId::Whatsapp => {
            let root = data.join("gateway");
            let node_ok = have("node");
            let deps_ok = root
                .join("node_modules")
                .join("@whiskeysockets")
                .join("baileys")
                .is_dir()
                && root.join("node_modules").join("qrcode").is_dir();
            if node_ok && deps_ok {
                (true, "✓".into(), None)
            } else {
                let action = format!(
                    "npm install --prefix {} @whiskeysockets/baileys qrcode",
                    root.display()
                );
                (false, "dépendances manquantes".into(), Some(action))
            }
        }
        glm_connect::ConnectorId::Imap => {
            if have("curl") {
                (true, "✓".into(), None)
            } else {
                (
                    false,
                    "✗ (curl absent)".into(),
                    Some("installer curl".into()),
                )
            }
        }
        _ => (true, "✓ (intégré)".into(), None),
    }
}

fn embedding_summary(provider: Option<&str>, model: Option<&str>) -> (String, String) {
    let provider = provider
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("ollama")
        .to_string();
    let default_model = match provider.as_str() {
        "local" => glm_memory::LOCAL_EMBEDDING_MODEL,
        "openai" => "text-embedding-3-small",
        _ => "nomic-embed-text",
    };
    let model = model
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(default_model)
        .to_string();
    (provider, model)
}

fn print_embeddings_section(style: &Style, db_path: &std::path::Path) {
    if !db_path.is_file() {
        return;
    }
    let Ok(db) = glm_memory::Db::open(db_path) else {
        return;
    };
    let provider = db.get_setting("documents.embedProvider").ok().flatten();
    let model = db.get_setting("documents.embedModel").ok().flatten();
    let (provider, model) = embedding_summary(provider.as_deref(), model.as_deref());
    println!("Embeddings  {} {provider} · {model}", style.ok("✓"));
    let (total, embedded) = db.user_memory_index_stats().unwrap_or((0, 0));
    println!(
        "Mémoire     {} {embedded}/{total} souvenir(s) indexé(s) vectoriellement",
        if total == 0 || embedded == total {
            style.ok("✓")
        } else {
            style.warn("!")
        }
    );
    if let Ok(report) = db.cost_report(now_ms(), glm_memory::COST_WINDOW_DAYS) {
        println!(
            "Coûts       {} mois en cours {:.2} $ · 30 jours {:.2} $",
            style.ok("✓"),
            report.month_total_usd,
            report.total_30d_usd
        );
    }
}

fn print_connections_section(
    style: &Style,
    data: &std::path::Path,
    db_path: &std::path::Path,
) -> Vec<String> {
    let mut warnings = Vec::new();
    if !db_path.is_file() {
        println!("Connexions  {} pas encore de base", style.dim("·"));
        return warnings;
    }
    let db = match glm_memory::Db::open(db_path) {
        Ok(db) => db,
        Err(error) => {
            println!("Connexions  {} base illisible : {error}", style.warn("!"));
            warnings.push(format!("Connexions : base illisible ({error})."));
            return warnings;
        }
    };
    let records = db.list_connections().unwrap_or_default();
    let by_id: std::collections::HashMap<String, glm_memory::ConnectionRecord> = records
        .into_iter()
        .map(|record| (record.id.clone(), record))
        .collect();
    let mut connected_count = 0usize;
    let mut rows: Vec<String> = Vec::new();
    for id in glm_connect::ConnectorId::ALL {
        let label = id.label();
        let record = by_id.get(id.as_str());
        let has_secret = glm_core::secrets::load(&format!("connection/{}", id.as_str()))
            .ok()
            .flatten()
            .is_some();
        let (installed, installed_label, install_action) = connector_installation(id, data);
        let enabled = record.map(|entry| entry.enabled).unwrap_or(false);
        let state = record
            .map(|entry| entry.state.as_str())
            .unwrap_or("needs-auth");
        let message = record.and_then(|entry| entry.message.clone());
        let error_code = record.and_then(|entry| entry.error_code.clone());
        let (status, status_label) = if !installed {
            ("dependency", "dépendances manquantes")
        } else if !enabled {
            ("disabled", "désactivé")
        } else if !has_secret {
            ("needs-auth", "connexion requise")
        } else if state == "error" {
            ("error", "erreur")
        } else if state == "connected" {
            ("connected", "connecté")
        } else {
            ("needs-auth", "à vérifier")
        };
        if status == "connected" {
            connected_count += 1;
        }
        let last_ping = format_connection_time(record.and_then(|entry| entry.last_test));
        let last_sync = format_connection_time(record.and_then(|entry| entry.last_sync));
        let items = record.map(|entry| entry.last_sync_items).unwrap_or(0);
        let error_text = message
            .as_deref()
            .map(|value| value.chars().take(90).collect::<String>())
            .unwrap_or_else(|| "—".into());
        let action = if !installed {
            install_action.clone().or_else(|| install_action.clone())
        } else {
            match status {
                "connected" => None,
                "disabled" => Some("réactiver dans Réglages → Connexions".to_string()),
                "needs-auth" => Some(if has_secret {
                    "tester la connexion dans Réglages → Connexions".to_string()
                } else {
                    "connecter dans Réglages → Connexions".to_string()
                }),
                "error" => Some(match error_code.as_deref().unwrap_or("api") {
                    "auth" => format!(
                        "régénérer le jeton dans {label} puis Réglages → Connexions → Tester"
                    ),
                    "network" => "vérifier le réseau ; reconnexion automatique planifiée".into(),
                    "rate_limit" => "limiter les appels ; reprise automatique planifiée".into(),
                    "dependency" => install_action
                        .clone()
                        .unwrap_or_else(|| "installer les dépendances".into()),
                    "pairing" => "démarrer l'appairage et scanner le QR dans Connexions".into(),
                    _ => "ouvrir Réglages → Connexions → Tester".into(),
                }),
                _ => Some("ouvrir Réglages → Connexions".to_string()),
            }
        };
        let mark = match status {
            "connected" => style.ok("✓"),
            "error" | "dependency" => style.bad("✗"),
            "disabled" => style.dim("·"),
            _ => style.warn("!"),
        };
        println!(
            "  {} {mark} {:<14} {} · installé {} · ping {} · sync {} ({} él.) · erreur {}",
            style.bold("•"),
            label,
            status_label,
            installed_label,
            last_ping,
            last_sync,
            items,
            error_text
        );
        if let Some(action) = action {
            println!("      {} {}", style.dim("action :"), action);
        }
        if status == "error" {
            warnings.push(format!(
                "Connexion {label} en erreur : action requise (voir section Connexions)."
            ));
        }
        rows.push(format!("{label}: {status_label}"));
    }
    println!(
        "Connexions  {} {}/{} connecté(s) · {} rôle(s) configuré(s)",
        if connected_count == glm_connect::ConnectorId::ALL.len() {
            style.ok("✓")
        } else {
            style.dim("·")
        },
        connected_count,
        glm_connect::ConnectorId::ALL.len(),
        by_id.values().filter(|record| record.send_allowed).count()
    );
    let _ = rows;
    warnings
}

/// Construit le plan d'injection d'endpoint configuré pour un agent dans la
/// base (réglage `fleet.agentEndpoint.<id>` + provider + clé Secret Service).
/// Retourne `None` si aucun endpoint n'est configuré ou si le protocole du
/// fournisseur n'est pas compatible avec l'agent.
fn endpoint_plan_for(
    db: &glm_memory::Db,
    spec: &glm_agents::AgentSpec,
) -> Option<glm_agents::EndpointPlan> {
    let binding = spec.endpoint.as_ref()?;
    let raw = db
        .get_setting(&format!("fleet.agentEndpoint.{}", spec.id))
        .ok()
        .flatten()?;
    let config: Value = serde_json::from_str(&raw).ok()?;
    let provider_id = config.get("providerId").and_then(Value::as_str)?.trim();
    if provider_id.is_empty() {
        return None;
    }
    let provider = db.get_provider(provider_id).ok().flatten()?;
    let protocol = glm_agents::EndpointProtocol::from_str(&provider.protocol)
        .unwrap_or(glm_agents::EndpointProtocol::Openai);
    if !binding.protocols.contains(&protocol) {
        return None;
    }
    let base_url = glm_agents::normalize_provider_base(&provider.protocol, &provider.base_url);
    let api_key = glm_core::secrets::load(&provider.id).ok().flatten();
    let model = config
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let target = glm_agents::EndpointTarget {
        base_url,
        api_key,
        model,
        protocol,
        provider_id: Some(provider.id),
    };
    let plan = binding.apply(&target, None);
    if plan.is_empty() {
        None
    } else {
        Some(plan)
    }
}

/// `glm doctor agents [--deep]` : liste les adaptateurs détectés et, avec
/// `--deep`, lance la sonde réelle dans un dossier temporaire pour chacun. Le
/// statut est persisté par agent (`fleet.agentProbe.<id>`), sans secret.
pub fn run_agents(args: &[String], db_override: Option<&std::path::Path>) -> ExitCode {
    let style = Style::new();
    let mut deep = false;
    for arg in args {
        match arg.as_str() {
            "--deep" => deep = true,
            other => {
                eprintln!("Option inconnue : {other}");
                return ExitCode::from(2);
            }
        }
    }
    let db_path = db_override
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| glm_core::data_dir().join(glm_memory::DATABASE_FILE));
    let db = glm_memory::Db::open(&db_path).ok();
    let mut specs: Vec<(glm_agents::AgentSpec, glm_agents::AgentInfo)> = glm_agents::builtins()
        .into_iter()
        .map(|spec| {
            let info = spec.detect();
            (spec, info)
        })
        .collect();
    if let Some(db) = &db {
        for custom in db.list_custom_agents().unwrap_or_default() {
            let env: Vec<(String, String)> = serde_json::from_str(&custom.env).unwrap_or_default();
            let spec = glm_agents::AgentSpec::custom(
                custom.id.clone(),
                custom.name.clone(),
                custom.detection_command.clone(),
                custom.command_template.clone(),
                glm_agents::OutputFormat::from_str(&custom.output_format),
                env,
                custom.avatar_seed.clone(),
                custom.doc_url.clone(),
            );
            let info = spec.detect();
            specs.push((spec, info));
        }
    }

    println!(
        "\n{} {} — {}\n",
        style.bold("GLM Desktop"),
        glm_core::APP_VERSION,
        if deep {
            "sonde réelle des adaptateurs"
        } else {
            "adaptateurs"
        }
    );
    let mut failures = 0usize;
    let mut installed = 0usize;
    for (spec, info) in &specs {
        if !info.installed {
            if !deep {
                println!(
                    "  {} {} — non installé ({})",
                    style.dim("·"),
                    info.name,
                    spec.binary
                );
            }
            continue;
        }
        installed += 1;
        if deep {
            let plan = db.as_ref().and_then(|db| endpoint_plan_for(db, spec));
            let result = glm_agents::probe_spec_with_plan(
                spec,
                plan.as_ref(),
                glm_agents::PROBE_TIMEOUT_SECS,
            );
            let status = result.status(&spec.id, now_ms());
            if let Some(db) = &db {
                if let Ok(raw) = serde_json::to_string(&status) {
                    if let Err(error) = db.set_setting(&status.key(), &raw) {
                        eprintln!(
                            "  {} statut non persisté pour {} : {error}",
                            style.warn("!"),
                            spec.id
                        );
                    }
                }
            }
            let mark = if result.success {
                style.ok("✓")
            } else {
                style.bad("✗")
            };
            println!(
                "  {mark} {:<24} {} · {} · {} ms",
                info.name, info.binary, status.output_shape, status.duration_ms
            );
            if let Some(error) = &status.error {
                println!("      {} {}", style.dim("raison :"), error);
            }
            if !result.success {
                failures += 1;
            }
        } else {
            let persisted = db.as_ref().and_then(|db| {
                let key = format!("{}{}", glm_agents::AGENT_PROBE_KEY_PREFIX, spec.id);
                db.get_setting(&key)
                    .ok()
                    .flatten()
                    .and_then(|raw| serde_json::from_str::<glm_agents::AgentProbeStatus>(&raw).ok())
            });
            let probe = persisted
                .map(|status| {
                    format!(
                        " · sonde {} ({})",
                        if status.validated {
                            "validée"
                        } else {
                            "échouée"
                        },
                        status.output_shape
                    )
                })
                .unwrap_or_default();
            println!(
                "  {} {:<24} {} · {}{probe}",
                style.ok("✓"),
                info.name,
                info.binary,
                info.version.as_deref().unwrap_or("version inconnue")
            );
        }
    }
    println!(
        "\n{} adaptateur(s) installé(s) sur {} déclaré(s).{}",
        installed,
        specs.len(),
        if deep {
            format!(" {} échec(s) de sonde.", failures)
        } else {
            " Utilisez --deep pour lancer la sonde réelle.".to_string()
        }
    );
    if deep && failures > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn ydotool_daemon_ready_from(socket_exists: bool, service_active: bool) -> bool {
    socket_exists || service_active
}

fn ydotool_runtime_dir() -> Option<std::path::PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        if !dir.is_empty() {
            return Some(std::path::PathBuf::from(dir));
        }
    }
    let output = Command::new("id").arg("-u").output().ok()?;
    let uid = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if uid.is_empty() {
        return None;
    }
    Some(std::path::PathBuf::from(format!("/run/user/{uid}")))
}

fn ydotool_socket_ready() -> bool {
    ydotool_runtime_dir()
        .map(|dir| dir.join(".ydotool_socket").exists())
        .unwrap_or(false)
}

fn ydotool_service_active() -> bool {
    Command::new("systemctl")
        .args(["--user", "is-active", "--quiet", "ydotool.service"])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn uinput_accessible() -> bool {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/uinput")
        .is_ok()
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

#[derive(Debug, Clone)]
struct OllamaModelInfo {
    name: String,
    size_mib: u64,
}

fn ollama_model_infos() -> Option<Vec<OllamaModelInfo>> {
    let output = Command::new("ollama").arg("list").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut models = Vec::new();
    for line in text.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        let name = parts[0].trim();
        if name.is_empty() {
            continue;
        }
        let size_mib = parse_ollama_size(parts[2], parts[3]).unwrap_or(0);
        models.push(OllamaModelInfo {
            name: name.to_string(),
            size_mib,
        });
    }
    Some(models)
}

fn parse_ollama_size(value: &str, unit: &str) -> Option<u64> {
    let value: f64 = value.parse().ok()?;
    let mib = match unit.to_ascii_uppercase().as_str() {
        "B" => value / (1024.0 * 1024.0),
        "KB" => value / 1024.0,
        "MB" => value,
        "GB" => value * 1024.0,
        "TB" => value * 1024.0 * 1024.0,
        _ => return None,
    };
    Some(mib.round() as u64)
}

const PREFERRED_LOCAL_MODELS: &[&str] = &["gemma4:e2b", "lfm3:1.7b"];

fn is_chat_model_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ![
        "mmproj",
        "embed",
        "bge-",
        "bge_",
        "clip",
        "whisper",
        "tts",
        "rerank",
        "classifier",
        "sentence-transformers",
    ]
    .iter()
    .any(|marker| name.contains(marker))
}

#[cfg(test)]
fn preferred_local_model(models: &[String]) -> Option<&str> {
    PREFERRED_LOCAL_MODELS.iter().find_map(|preferred| {
        models
            .iter()
            .find(|model| model.as_str() == *preferred)
            .map(String::as_str)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PlannerCapabilityStatus {
    passed: usize,
    total: usize,
    required: usize,
}

impl PlannerCapabilityStatus {
    fn validated(&self) -> bool {
        self.required > 0 && self.passed >= self.required
    }
}

fn load_planner_capabilities(
    db_path: &std::path::Path,
) -> HashMap<String, PlannerCapabilityStatus> {
    let mut capabilities = HashMap::new();
    if !db_path.is_file() {
        return capabilities;
    }
    let Ok(db) = glm_memory::Db::open(db_path) else {
        return capabilities;
    };
    let Some(raw) = db.get_setting("fleet.plannerCapability").ok().flatten() else {
        return capabilities;
    };
    let Ok(value) = serde_json::from_str::<Value>(&raw) else {
        return capabilities;
    };
    let Some(records) = value.as_object() else {
        return capabilities;
    };
    for (key, record) in records {
        let passed = record.get("passed").and_then(Value::as_u64);
        let total = record.get("total").and_then(Value::as_u64);
        let required = record.get("required").and_then(Value::as_u64);
        if let (Some(passed), Some(total), Some(required)) = (passed, total, required) {
            capabilities.insert(
                key.clone(),
                PlannerCapabilityStatus {
                    passed: passed as usize,
                    total: total as usize,
                    required: required as usize,
                },
            );
        }
    }
    capabilities
}

#[derive(Debug, Clone)]
struct LocalModelRecommendation<'a> {
    model: &'a OllamaModelInfo,
    capability: Option<PlannerCapabilityStatus>,
    ignored_unvalidated: Option<String>,
}

/// Choisit le modèle local conseillé : parmi les modèles de chat qui tiennent
/// dans une marge de 60 % de la VRAM, privilégie ceux dont la capacité
/// planificateur est validée, puis le plus grand ; sans validation connue,
/// retombe sur le plus grand modèle qui tient. Sans GPU, utilise la liste de
/// préférence.
fn recommended_local_model<'a>(
    models: &'a [OllamaModelInfo],
    gpu: Option<&Gpu>,
    capabilities: &HashMap<String, PlannerCapabilityStatus>,
) -> Option<LocalModelRecommendation<'a>> {
    let fitting: Vec<&OllamaModelInfo> = if let Some(gpu) = gpu {
        let budget_mib = gpu.total_mib * 6 / 10;
        models
            .iter()
            .filter(|model| {
                is_chat_model_name(&model.name)
                    && model.size_mib > 0
                    && model.size_mib <= budget_mib
            })
            .collect()
    } else {
        PREFERRED_LOCAL_MODELS
            .iter()
            .filter_map(|preferred| {
                models
                    .iter()
                    .find(|model| model.name == *preferred && is_chat_model_name(&model.name))
            })
            .collect()
    };
    if fitting.is_empty() {
        return None;
    }
    let capability_for = |name: &str| capabilities.get(&format!("ollama-local/{name}")).copied();
    let validated: Vec<&OllamaModelInfo> = fitting
        .iter()
        .copied()
        .filter(|model| capability_for(&model.name).is_some_and(|cap| cap.validated()))
        .collect();
    let largest = fitting.iter().copied().max_by_key(|model| model.size_mib)?;
    if !validated.is_empty() {
        let chosen = validated
            .iter()
            .copied()
            .max_by_key(|model| model.size_mib)?;
        return Some(LocalModelRecommendation {
            model: chosen,
            capability: capability_for(&chosen.name),
            ignored_unvalidated: (largest.name != chosen.name).then(|| largest.name.clone()),
        });
    }
    Some(LocalModelRecommendation {
        model: largest,
        capability: capability_for(&largest.name),
        ignored_unvalidated: None,
    })
}

/// Palier indicatif de taille de modèle pour une VRAM donnée, avec la taille
/// minimale (Mio) qu'un modèle de ce palier occupe généralement.
fn vram_tier(total_mib: u64) -> (&'static str, u64) {
    if total_mib < 8192 {
        ("4B", 3000)
    } else if total_mib < 14336 {
        ("9B", 3500)
    } else if total_mib < 32768 {
        ("14B", 8000)
    } else {
        ("32B", 16000)
    }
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
            eprintln!("Aucun modèle disponible. Installez-en un : `ollama pull gemma4:e2b`.");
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
    let preferred = ["gemma4:e2b", "lfm3:1.7b"];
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

    #[test]
    fn ydotool_daemon_requires_socket_or_active_service() {
        assert!(!ydotool_daemon_ready_from(false, false));
        assert!(ydotool_daemon_ready_from(true, false));
        assert!(ydotool_daemon_ready_from(false, true));
        assert!(ydotool_daemon_ready_from(true, true));
    }

    #[test]
    fn embedding_summary_reflects_provider_defaults_and_overrides() {
        assert_eq!(
            embedding_summary(None, None),
            ("ollama".to_string(), "nomic-embed-text".to_string())
        );
        assert_eq!(
            embedding_summary(Some("openai"), None),
            ("openai".to_string(), "text-embedding-3-small".to_string())
        );
        assert_eq!(
            embedding_summary(Some("local"), Some("ignored")),
            ("local".to_string(), "ignored".to_string())
        );
        assert_eq!(
            embedding_summary(Some("ollama"), Some("  mxbai-embed-large ")),
            ("ollama".to_string(), "mxbai-embed-large".to_string())
        );
    }

    #[test]
    fn recommends_a_small_chat_model_and_ignores_embeddings() {
        let models = vec![
            "nomic-embed-text:latest".to_string(),
            "mmproj-bf16:latest".to_string(),
            "lfm3:1.7b".to_string(),
            "gemma4:e2b".to_string(),
        ];
        assert!(!is_chat_model_name("nomic-embed-text:latest"));
        assert!(!is_chat_model_name("mmproj-bf16:latest"));
        assert!(is_chat_model_name("gemma4:e2b"));
        assert_eq!(preferred_local_model(&models), Some("gemma4:e2b"));
        assert_eq!(
            preferred_local_model(&["autre-modele:latest".to_string()]),
            None
        );
    }

    #[test]
    fn recommends_the_largest_chat_model_that_fits_vram() {
        let models = vec![
            OllamaModelInfo {
                name: "lfm3:1.7b".into(),
                size_mib: 1126,
            },
            OllamaModelInfo {
                name: "gemma4:e2b".into(),
                size_mib: 4710,
            },
            OllamaModelInfo {
                name: "grand-modele:32b".into(),
                size_mib: 18000,
            },
        ];
        let gpu = |total_mib| Gpu {
            name: "test".into(),
            total_mib,
            free_mib: total_mib,
            driver: "test".into(),
        };
        let empty = HashMap::new();
        // La marge de 60 % de 6 Go (3686 Mio) ne laisse passer que lfm3.
        assert_eq!(
            recommended_local_model(&models, Some(&gpu(6144)), &empty)
                .expect("6 Go")
                .model
                .name,
            "lfm3:1.7b"
        );
        assert_eq!(
            recommended_local_model(&models, Some(&gpu(12288)), &empty)
                .expect("12 Go")
                .model
                .name,
            "gemma4:e2b"
        );
        assert_eq!(parse_ollama_size("1.1", "GB"), Some(1126));
        assert_eq!(parse_ollama_size("274", "MB"), Some(274));
        assert_eq!(vram_tier(6144), ("4B", 3000));
        assert_eq!(vram_tier(12288), ("9B", 3500));
        assert_eq!(vram_tier(24576), ("14B", 8000));
        assert_eq!(vram_tier(32768), ("32B", 16000));
    }

    #[test]
    fn recommended_model_prefers_validated_planner_capability() {
        let models = vec![
            OllamaModelInfo {
                name: "lfm3:1.7b".into(),
                size_mib: 1126,
            },
            OllamaModelInfo {
                name: "gemma4:e2b".into(),
                size_mib: 4710,
            },
        ];
        let gpu = |total_mib| Gpu {
            name: "test".into(),
            total_mib,
            free_mib: total_mib,
            driver: "test".into(),
        };
        let capabilities = HashMap::from([
            (
                "ollama-local/gemma4:e2b".to_string(),
                PlannerCapabilityStatus {
                    passed: 5,
                    total: 5,
                    required: 3,
                },
            ),
            (
                "ollama-local/lfm3:1.7b".to_string(),
                PlannerCapabilityStatus {
                    passed: 4,
                    total: 5,
                    required: 3,
                },
            ),
        ]);
        let recommendation =
            recommended_local_model(&models, Some(&gpu(12288)), &capabilities).expect("12 Go");
        assert_eq!(recommendation.model.name, "gemma4:e2b");
        assert!(recommendation.capability.expect("capacité").validated());

        let failed = HashMap::from([(
            "ollama-local/gemma4:e2b".to_string(),
            PlannerCapabilityStatus {
                passed: 0,
                total: 5,
                required: 3,
            },
        )]);
        let recommendation =
            recommended_local_model(&models, Some(&gpu(12288)), &failed).expect("12 Go");
        assert_eq!(recommendation.model.name, "gemma4:e2b");
        assert!(!recommendation.capability.expect("capacité").validated());
    }

    #[test]
    fn recommended_model_skips_larger_unvalidated_model() {
        let models = vec![
            OllamaModelInfo {
                name: "lfm3:1.7b".into(),
                size_mib: 1126,
            },
            OllamaModelInfo {
                name: "vibethinker-3b:latest".into(),
                size_mib: 3379,
            },
        ];
        let gpu = Gpu {
            name: "test".into(),
            total_mib: 6144,
            free_mib: 6144,
            driver: "test".into(),
        };
        let capabilities = HashMap::from([
            (
                "ollama-local/lfm3:1.7b".to_string(),
                PlannerCapabilityStatus {
                    passed: 5,
                    total: 5,
                    required: 3,
                },
            ),
            (
                "ollama-local/vibethinker-3b:latest".to_string(),
                PlannerCapabilityStatus {
                    passed: 0,
                    total: 5,
                    required: 3,
                },
            ),
        ]);
        let recommendation =
            recommended_local_model(&models, Some(&gpu), &capabilities).expect("6 Go");
        assert_eq!(recommendation.model.name, "lfm3:1.7b");
        assert_eq!(
            recommendation.ignored_unvalidated.as_deref(),
            Some("vibethinker-3b:latest")
        );
    }

    #[test]
    fn endpoint_plan_for_respects_provider_protocols_and_settings() {
        let db = glm_memory::Db::open_in_memory().expect("db");
        let specs = glm_agents::builtins();
        let spec = |id: &str| {
            specs
                .iter()
                .find(|spec| spec.id == id)
                .unwrap_or_else(|| panic!("spec {id}"))
        };
        let openai = db
            .create_provider(None, "OpenAI", "openai", "https://api.exemple.fr/v1", true)
            .expect("provider openai");
        let setting = |provider_id: &str, model: &str| {
            format!(r#"{{"providerId":"{provider_id}","model":"{model}"}}"#)
        };
        db.set_setting(
            "fleet.agentEndpoint.claude-code",
            &setting(&openai.id, "deepseek/deepseek-v4.1-flash-1214"),
        )
        .expect("setting");
        assert!(
            endpoint_plan_for(&db, spec("claude-code")).is_none(),
            "un fournisseur openai ne doit pas être injecté dans Claude Code"
        );

        let anthropic = db
            .create_provider(
                None,
                "OpenRouter Anthropic",
                "anthropic",
                "https://openrouter.ai/api",
                true,
            )
            .expect("provider anthropic");
        db.set_setting(
            "fleet.agentEndpoint.claude-code",
            &setting(&anthropic.id, "deepseek/deepseek-v4.1-flash-1214"),
        )
        .expect("setting");
        let plan = endpoint_plan_for(&db, spec("claude-code")).expect("plan claude");
        let settings = plan
            .files
            .iter()
            .find(|file| file.name == "settings.json")
            .expect("settings claude");
        assert!(settings.content.contains("https://openrouter.ai/api"));
        assert!(settings
            .content
            .contains("deepseek/deepseek-v4.1-flash-1214"));

        let gemini = db
            .create_provider(
                None,
                "OpenRouter Gemini",
                "gemini",
                "https://openrouter.ai/api",
                true,
            )
            .expect("provider gemini");
        db.set_setting(
            "fleet.agentEndpoint.antigravity",
            &setting(&gemini.id, "google/gemini-3.5-flash"),
        )
        .expect("setting");
        let plan = endpoint_plan_for(&db, spec("antigravity")).expect("plan antigravity");
        assert!(plan.env.contains(&(
            "GOOGLE_GEMINI_BASE_URL".into(),
            "https://openrouter.ai/api".into()
        )));

        db.set_setting(
            "fleet.agentEndpoint.codex",
            &setting(&openai.id, "deepseek-flash"),
        )
        .expect("setting");
        let plan = endpoint_plan_for(&db, spec("codex")).expect("plan codex");
        assert!(plan
            .args
            .iter()
            .any(|arg| arg.contains("model_providers.glm-fleet.base_url")));
    }
}
