//! Connexion automatique de la suite ArtCraft au démarrage.
//!
//! Détecte le gateway MCP unifié `craft-ai-mcp` et les CLI `*-cli` installés,
//! construit un registre `apps.json` possédant des racines de travail
//! accessibles par GLM, puis enregistre le serveur MCP `artcraft` dans la base.
//! Aucune configuration manuelle ni aucun bouton n'est nécessaire ; les
//! applications restent lancées à la demande par le gateway quand un outil est
//! appelé.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use glm_memory::Db;
use serde_json::{json, Value};

pub const SERVER_ID: &str = "artcraft";
pub const SERVER_NAME: &str = "ArtCraft (suite)";
pub const GATEWAY_BINARY: &str = "craft-ai-mcp";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RootMode {
    None,
    HeadlessOnly,
    Automation,
    HeadlessAutomation,
    AllowPaths,
}

#[derive(Debug, Clone, Copy)]
struct SuiteApp {
    id: &'static str,
    cli: &'static str,
    roots: RootMode,
}

const SUITE_APPS: &[SuiteApp] = &[
    SuiteApp {
        id: "anicraft",
        cli: "anicraft-cli",
        roots: RootMode::Automation,
    },
    SuiteApp {
        id: "cadcraft",
        cli: "cadcraft-cli",
        roots: RootMode::HeadlessAutomation,
    },
    SuiteApp {
        id: "craft-anything",
        cli: "craft-anything-cli",
        roots: RootMode::None,
    },
    SuiteApp {
        id: "deckcraft",
        cli: "deckcraft-cli",
        roots: RootMode::Automation,
    },
    SuiteApp {
        id: "designcraft",
        cli: "designcraft-cli",
        roots: RootMode::Automation,
    },
    SuiteApp {
        id: "effectcraft",
        cli: "effectcraft-cli",
        roots: RootMode::Automation,
    },
    SuiteApp {
        id: "figcraft",
        cli: "figcraft-cli",
        roots: RootMode::HeadlessAutomation,
    },
    SuiteApp {
        id: "filmcraft",
        cli: "filmcraft-cli",
        roots: RootMode::None,
    },
    SuiteApp {
        id: "gridcraft",
        cli: "gridcraft-cli",
        roots: RootMode::None,
    },
    SuiteApp {
        id: "lightcraft",
        cli: "lightcraft-cli",
        roots: RootMode::HeadlessOnly,
    },
    SuiteApp {
        id: "materialcraft",
        cli: "materialcraft-cli",
        roots: RootMode::HeadlessAutomation,
    },
    SuiteApp {
        id: "notecraft",
        cli: "notecraft-cli",
        roots: RootMode::HeadlessAutomation,
    },
    SuiteApp {
        id: "pdfcraft",
        cli: "pdfcraft-cli",
        roots: RootMode::Automation,
    },
    SuiteApp {
        id: "photocraft",
        cli: "photocraft-cli",
        roots: RootMode::HeadlessAutomation,
    },
    SuiteApp {
        id: "solidcraft",
        cli: "solidcraft-cli",
        roots: RootMode::AllowPaths,
    },
    SuiteApp {
        id: "soundcraft",
        cli: "soundcraft-cli",
        roots: RootMode::Automation,
    },
    SuiteApp {
        id: "texturecraft",
        cli: "texturecraft-cli",
        roots: RootMode::HeadlessAutomation,
    },
    SuiteApp {
        id: "vectorcraft",
        cli: "vectorcraft-cli",
        roots: RootMode::HeadlessAutomation,
    },
    SuiteApp {
        id: "wordcraft",
        cli: "wordcraft-cli",
        roots: RootMode::HeadlessAutomation,
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provisioned {
    pub gateway: PathBuf,
    pub registry: PathBuf,
    pub read_root: PathBuf,
    pub write_root: PathBuf,
    pub apps: usize,
}

fn is_executable(path: &Path) -> bool {
    path.is_file()
        && std::fs::metadata(path)
            .map(|meta| meta.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
}

fn find_in_dirs(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    dirs.iter()
        .map(|directory| directory.join(name))
        .find(|candidate| is_executable(candidate))
        .and_then(|candidate| std::fs::canonicalize(&candidate).ok().or(Some(candidate)))
}

fn discovery_dirs(home: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(path) = std::env::var("PATH") {
        dirs.extend(
            path.split(':')
                .filter(|entry| !entry.trim().is_empty())
                .map(PathBuf::from),
        );
    }
    for extra in ["/usr/local/bin", "/usr/bin", "/bin"] {
        let directory = PathBuf::from(extra);
        if !dirs.contains(&directory) {
            dirs.push(directory);
        }
    }
    let local = home.join(".local").join("bin");
    if !dirs.contains(&local) {
        dirs.push(local);
    }
    dirs
}

fn extract_version(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    line.split_whitespace().find_map(|part| {
        let cleaned = part
            .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-' && c != '+');
        (cleaned.chars().next().is_some_and(|c| c.is_ascii_digit()) && cleaned.contains('.'))
            .then(|| cleaned.trim_end_matches('.').to_string())
    })
}

fn probe_version(cli: &Path) -> String {
    let output = Command::new(cli).arg("--version").output().ok();
    let Some(output) = output else {
        return "1.0.0".into();
    };
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if text.trim().is_empty() {
        text = String::from_utf8_lossy(&output.stderr).into_owned();
    }
    extract_version(&text).unwrap_or_else(|| "1.0.0".into())
}

fn args_for(roots: RootMode, read_root: &str, write_root: &str) -> Vec<String> {
    let mut args = vec!["mcp".to_string()];
    if matches!(
        roots,
        RootMode::HeadlessOnly | RootMode::HeadlessAutomation | RootMode::AllowPaths
    ) {
        args.push("--headless".into());
    }
    match roots {
        RootMode::None | RootMode::HeadlessOnly => {}
        RootMode::Automation | RootMode::HeadlessAutomation => {
            args.push("--automation-read-root".into());
            args.push(read_root.to_string());
            args.push("--automation-write-root".into());
            args.push(write_root.to_string());
        }
        RootMode::AllowPaths => {
            args.push("--allow-path".into());
            args.push(read_root.to_string());
            args.push("--allow-path".into());
            args.push(write_root.to_string());
        }
    }
    args
}

fn working_dir_for(db: &Db, home: &Path) -> PathBuf {
    db.get_setting(crate::commands_settings::WORKING_DIR_KEY)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .unwrap_or_else(|| home.to_path_buf())
}

fn provision_from_dirs(
    db: &Db,
    data_dir: &Path,
    working_dir: &Path,
    dirs: &[PathBuf],
) -> Result<Option<Provisioned>, String> {
    let Some(gateway) = find_in_dirs(GATEWAY_BINARY, dirs) else {
        return Ok(None);
    };
    let workspace = working_dir.join("ArtCraftAgents");
    let read_root = workspace.join("read");
    let write_root = workspace.join("write");
    let mcp_dir = data_dir.join("artcraft").join("mcp");
    let registry = mcp_dir.join("apps.json");
    std::fs::create_dir_all(&read_root).map_err(|error| error.to_string())?;
    std::fs::create_dir_all(&write_root).map_err(|error| error.to_string())?;
    std::fs::create_dir_all(&mcp_dir).map_err(|error| error.to_string())?;

    let read_string = read_root.to_string_lossy().into_owned();
    let write_string = write_root.to_string_lossy().into_owned();
    let mut apps: Vec<Value> = Vec::new();
    for app in SUITE_APPS {
        let Some(cli) = find_in_dirs(app.cli, dirs) else {
            continue;
        };
        let version = probe_version(&cli);
        let args = args_for(app.roots, &read_string, &write_string);
        apps.push(json!({
            "id": app.id,
            "command": cli.to_string_lossy(),
            "version": version,
            "args": args,
        }));
    }
    if apps.is_empty() {
        return Ok(None);
    }

    let app_count = apps.len();
    let payload = json!({ "version": 1, "apps": apps });
    let serialized = serde_json::to_string_pretty(&payload).map_err(|error| error.to_string())?;
    let current = std::fs::read_to_string(&registry).unwrap_or_default();
    if current != serialized {
        std::fs::write(&registry, serialized).map_err(|error| error.to_string())?;
    }

    let mut env = BTreeMap::new();
    env.insert(
        "CRAFT_MCP_DIR".to_string(),
        mcp_dir.to_string_lossy().into_owned(),
    );
    db.save_mcp_server(
        Some(SERVER_ID),
        SERVER_NAME,
        &gateway.to_string_lossy(),
        &["--stdio".to_string()],
        &env,
        "stdio",
        true,
    )
    .map_err(|error| error.to_string())?;

    Ok(Some(Provisioned {
        gateway,
        registry,
        read_root,
        write_root,
        apps: app_count,
    }))
}

/// Détecte ArtCraft et enregistre automatiquement le serveur MCP unifié.
/// Retourne `None` si la suite n'est pas installée sur la machine.
pub fn provision(db: &Db, data_dir: &Path) -> Result<Option<Provisioned>, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let working_dir = working_dir_for(db, &home);
    let dirs = discovery_dirs(&home);
    provision_from_dirs(db, data_dir, &working_dir, &dirs)
}

/// Vrai si le serveur MCP ArtCraft est enregistré et actif.
pub fn enabled(db: &Db) -> bool {
    db.get_mcp_server(SERVER_ID)
        .ok()
        .flatten()
        .is_some_and(|server| server.enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn fake_bin(dir: &Path, name: &str, version: &str) {
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\necho \"{name} {version}\"\n")).expect("script");
        let mut permissions = std::fs::metadata(&path).expect("meta").permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).expect("chmod");
    }

    #[test]
    fn provisionne_le_gateway_et_le_registre_sans_configuration() {
        let root = tempdir().expect("tempdir");
        let bin = root.path().join("bin");
        let home = root.path().join("home");
        let work = root.path().join("work");
        let data = root.path().join("data");
        for dir in [&bin, &home, &work, &data] {
            std::fs::create_dir_all(dir).expect("mkdir");
        }
        fake_bin(&bin, "craft-ai-mcp", "0.1.0");
        fake_bin(&bin, "vectorcraft-cli", "0.26.0");
        fake_bin(&bin, "pdfcraft-cli", "0.23.2");

        let db = Db::open_in_memory().expect("db");
        db.set_setting(
            crate::commands_settings::WORKING_DIR_KEY,
            &work.to_string_lossy(),
        )
        .expect("setting");
        let provisioned = provision_from_dirs(&db, &data, &work, std::slice::from_ref(&bin))
            .expect("provision")
            .expect("suite détectée");
        assert_eq!(provisioned.apps, 2);
        assert_eq!(
            provisioned.read_root,
            work.join("ArtCraftAgents").join("read")
        );
        assert_eq!(
            provisioned.write_root,
            work.join("ArtCraftAgents").join("write")
        );
        assert!(provisioned.read_root.is_dir());
        assert!(provisioned.write_root.is_dir());

        let registry: Value = serde_json::from_str(
            &std::fs::read_to_string(&provisioned.registry).expect("registre"),
        )
        .expect("json");
        assert_eq!(registry["version"], 1);
        let apps = registry["apps"].as_array().expect("apps");
        assert_eq!(apps.len(), 2);
        let vector = apps
            .iter()
            .find(|app| app["id"] == "vectorcraft")
            .expect("vectorcraft");
        assert_eq!(vector["version"], "0.26.0");
        let args = vector["args"].as_array().expect("args");
        assert!(args.contains(&json!("--headless")));
        assert!(args.contains(&json!("--automation-read-root")));
        assert!(args.contains(&json!(provisioned.read_root.to_string_lossy())));
        let pdf = apps
            .iter()
            .find(|app| app["id"] == "pdfcraft")
            .expect("pdfcraft");
        let pdf_args = pdf["args"].as_array().expect("args");
        assert!(!pdf_args.contains(&json!("--headless")));
        assert!(pdf_args.contains(&json!("--automation-write-root")));

        let server = db
            .get_mcp_server(SERVER_ID)
            .expect("serveur")
            .expect("ligne artcraft");
        assert!(server.enabled);
        assert_eq!(server.command, provisioned.gateway.to_string_lossy());
        assert_eq!(server.args, vec!["--stdio".to_string()]);
        assert_eq!(
            server.env.get("CRAFT_MCP_DIR"),
            Some(
                &data
                    .join("artcraft")
                    .join("mcp")
                    .to_string_lossy()
                    .into_owned()
            )
        );
        assert!(enabled(&db));

        // Un second passage reste idempotent.
        let again = provision_from_dirs(&db, &data, &work, &[bin])
            .expect("provision 2")
            .expect("suite");
        assert_eq!(again.apps, 2);
        assert_eq!(
            db.list_mcp_servers()
                .expect("liste")
                .iter()
                .filter(|s| s.id == SERVER_ID)
                .count(),
            1
        );
    }

    #[test]
    fn sans_gateway_aucune_entree_artcraft_nest_creee() {
        let root = tempdir().expect("tempdir");
        let bin = root.path().join("bin");
        let home = root.path().join("home");
        let work = root.path().join("work");
        let data = root.path().join("data");
        for dir in [&bin, &home, &work, &data] {
            std::fs::create_dir_all(dir).expect("mkdir");
        }
        fake_bin(&bin, "vectorcraft-cli", "0.26.0");
        let db = Db::open_in_memory().expect("db");
        let provisioned = provision_from_dirs(&db, &data, &work, &[bin]).expect("provision");
        assert!(provisioned.is_none());
        assert!(db.get_mcp_server(SERVER_ID).expect("get").is_none());
        assert!(!data.join("artcraft").join("mcp").join("apps.json").exists());
    }
}
