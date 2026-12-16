//! Mises à jour depuis les releases GitHub : vérification cryptographique
//! Minisign (clé publique embarquée), contrôle SHA256 et installation via
//! `pkexec pacman -U`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use minisign_verify::{PublicKey, Signature};

use glm_core::APP_VERSION;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, State};

use crate::state::AppState;

const RELEASES_URL: &str = "https://api.github.com/repos/actionazero/glm-desktop/releases/latest";
const CACHE_KEY: &str = "update.cache";
const CACHE_TTL_MS: i64 = 3_600_000;
const EVENT_PROGRESS: &str = "update://progress";

/// Clé publique Minisign de l'updater (générée avec `tauri signer generate`).
/// Seule la clé publique est embarquée ; la clé privée est conservée dans le
/// trousseau Secret Service et n'est jamais commitée.
pub const UPDATER_PUBLIC_KEY: &str = "untrusted comment: minisign public key: 7FB346E3F413B8C1\nRWTBuBP040azf62czBYDMcHlh5LTrL3juD7wU+6MHLGYOBQIBxYk7+7f";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    /// Analyse stricte : `1.2.3` ou `v1.2.3`, trois nombres, aucun suffixe.
    pub fn parse(input: &str) -> Option<Self> {
        let trimmed = input.trim().trim_start_matches('v');
        let mut parts = trimmed.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }

    pub fn as_string(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub available: bool,
    pub tag_name: String,
    pub html_url: String,
    pub notes: String,
    pub published_at: String,
    pub package: Option<UpdateAsset>,
    pub sums: Option<UpdateAsset>,
    pub signature: Option<UpdateAsset>,
    pub checked_at: i64,
    pub from_cache: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    pub ok: bool,
    pub output: String,
    pub fallback_command: Option<String>,
}

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn now_ms() -> i64 {
    glm_memory::now_ms()
}

fn repo_file_name(name: &str) -> Option<&str> {
    let valid = name.ends_with(".pkg.tar.zst")
        && !name.contains('/')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || ".-_".contains(character));
    valid.then_some(name)
}

fn asset_from(value: &serde_json::Value) -> Option<UpdateAsset> {
    Some(UpdateAsset {
        name: value.get("name")?.as_str()?.to_string(),
        url: value.get("browser_download_url")?.as_str()?.to_string(),
        size: value
            .get("size")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0),
    })
}

async fn fetch_latest() -> Result<UpdateInfo, String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("GLM-Desktop/{APP_VERSION} (Linux)"))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(failure)?;
    let response = client
        .get(RELEASES_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|error| format!("Réseau indisponible : {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "GitHub a répondu {} — réessayez plus tard.",
            response.status()
        ));
    }
    let payload: serde_json::Value = response.json().await.map_err(failure)?;
    let tag_name = payload
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .ok_or("Réponse GitHub invalide : tag_name manquant.")?
        .to_string();
    let latest = Version::parse(&tag_name)
        .ok_or_else(|| format!("Version de release invalide : {tag_name}"))?;
    let current = Version::parse(APP_VERSION).ok_or("Version locale invalide.")?;

    let assets = payload
        .get("assets")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut package = None;
    let mut sums = None;
    for asset in &assets {
        let Some(entry) = asset_from(asset) else {
            continue;
        };
        if entry.name == "SHA256SUMS" {
            sums = Some(entry);
        } else if repo_file_name(&entry.name).is_some() {
            package = Some(entry);
        }
    }
    let signature = package.as_ref().and_then(|package| {
        let expected = format!("{}.minisig", package.name);
        assets
            .iter()
            .filter_map(asset_from)
            .find(|entry| entry.name == expected)
    });

    Ok(UpdateInfo {
        current_version: current.as_string(),
        latest_version: latest.as_string(),
        available: latest > current,
        tag_name,
        html_url: payload
            .get("html_url")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string(),
        notes: payload
            .get("body")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string(),
        published_at: payload
            .get("published_at")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string(),
        package,
        sums,
        signature,
        checked_at: now_ms(),
        from_cache: false,
    })
}

fn read_cache(state: &AppState) -> Option<UpdateInfo> {
    let raw = state.db.get_setting(CACHE_KEY).ok().flatten()?;
    serde_json::from_str(&raw).ok()
}

#[tauri::command]
pub async fn check_update(
    state: State<'_, AppState>,
    force: Option<bool>,
) -> Result<UpdateInfo, String> {
    let force = force.unwrap_or(false);
    if !force {
        if let Some(cached) = read_cache(&state) {
            if now_ms() - cached.checked_at < CACHE_TTL_MS {
                let mut cached = cached;
                cached.from_cache = true;
                return Ok(cached);
            }
        }
    }
    let info = fetch_latest().await?;
    if let Ok(json) = serde_json::to_string(&info) {
        let _ = state.db.set_setting(CACHE_KEY, &json);
    }
    Ok(info)
}

fn update_directory() -> PathBuf {
    glm_core::data_dir().join("updates")
}

fn parse_checksum(text: &str, file_name: &str) -> Option<String> {
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else {
            continue;
        };
        if name.trim_start_matches('*') == file_name && hash.len() == 64 {
            return Some(hash.to_lowercase());
        }
    }
    None
}

/// Décode la signature Tauri (base64 du fichier Minisign) ou accepte
/// directement le texte Minisign brut.
fn decode_signature(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Signature de mise à jour vide.".into());
    }
    if trimmed.contains("untrusted comment:") {
        return Ok(trimmed.to_string());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(trimmed)
        .map_err(|_| "Signature de mise à jour illisible.".to_string())?;
    String::from_utf8(bytes).map_err(|_| "Signature de mise à jour invalide.".to_string())
}

/// Vérifie une signature Minisign pré-hachée sur un fichier, sans charger tout
/// le paquet en mémoire.
fn verify_package_signature(
    public_key_text: &str,
    path: &Path,
    signature_text: &str,
) -> Result<(), String> {
    let public_key = PublicKey::decode(public_key_text)
        .map_err(|error| format!("Clé publique de mise à jour invalide : {error}"))?;
    let decoded = decode_signature(signature_text)?;
    let signature = Signature::decode(&decoded)
        .map_err(|error| format!("Signature de mise à jour invalide : {error}"))?;
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("Paquet de mise à jour illisible : {error}"))?;
    let mut verifier = public_key
        .verify_stream(&signature)
        .map_err(|error| format!("Signature non vérifiable : {error}"))?;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("Lecture du paquet impossible : {error}"))?;
        if read == 0 {
            break;
        }
        verifier.update(&buffer[..read]);
    }
    verifier
        .finalize()
        .map_err(|error| format!("Signature de mise à jour invalide : {error}"))
}

#[tauri::command]
pub async fn download_update(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    name: String,
    sums_url: String,
    signature_url: String,
) -> Result<String, String> {
    let file_name = repo_file_name(&name).ok_or("Nom de paquet invalide.")?;
    let directory = update_directory();
    std::fs::create_dir_all(&directory).map_err(failure)?;
    let target = directory.join(file_name);

    let client = reqwest::Client::builder()
        .user_agent(format!("GLM-Desktop/{APP_VERSION} (Linux)"))
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(failure)?;
    let sums_text = client
        .get(&sums_url)
        .send()
        .await
        .map_err(|error| format!("Téléchargement de SHA256SUMS impossible : {error}"))?
        .text()
        .await
        .map_err(failure)?;
    let expected = parse_checksum(&sums_text, file_name)
        .ok_or_else(|| format!("Empreinte SHA256 introuvable pour {file_name}."))?;
    let signature_text = client
        .get(&signature_url)
        .send()
        .await
        .map_err(|error| format!("Téléchargement de la signature impossible : {error}"))?
        .text()
        .await
        .map_err(failure)?;

    if target.exists() {
        if let Ok(bytes) = std::fs::read(&target) {
            let hash = format!("{:x}", Sha256::digest(&bytes));
            if hash == expected
                && verify_package_signature(UPDATER_PUBLIC_KEY, &target, &signature_text).is_ok()
            {
                return Ok(target.to_string_lossy().into_owned());
            }
        }
        let _ = std::fs::remove_file(&target);
    }

    let mut response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| format!("Téléchargement impossible : {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Téléchargement refusé : HTTP {}.",
            response.status()
        ));
    }
    let total = response.content_length().unwrap_or(0);
    let temporary = target.with_extension("part");
    let mut file = tokio::fs::File::create(&temporary).await.map_err(failure)?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    while let Some(chunk) = response.chunk().await.map_err(failure)? {
        use tokio::io::AsyncWriteExt;
        file.write_all(&chunk).await.map_err(failure)?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;
        let _ = app.emit(EVENT_PROGRESS, UpdateProgress { downloaded, total });
    }
    use tokio::io::AsyncWriteExt;
    file.flush().await.map_err(failure)?;
    drop(file);

    let actual = format!("{:x}", hasher.finalize());
    if actual != expected {
        let _ = std::fs::remove_file(&temporary);
        return Err("Empreinte SHA256 invalide : fichier supprimé.".into());
    }
    if let Err(error) = verify_package_signature(UPDATER_PUBLIC_KEY, &temporary, &signature_text) {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("{error} : fichier supprimé."));
    }
    std::fs::rename(&temporary, &target).map_err(failure)?;
    let _ = state
        .db
        .set_setting("update.pendingPath", &target.to_string_lossy());
    Ok(target.to_string_lossy().into_owned())
}

/// Vrai si un agent d'authentification polkit tourne sur la session.
#[tauri::command(async)]
pub fn polkit_agent_available() -> bool {
    // Omarchy embarque son agent polkit dans Quickshell (plugin omarchy.polkit).
    const AGENTS: [&str; 9] = [
        "hyprpolkitagent",
        "polkit-kde-authentication-agent-1",
        "polkit-gnome-authentication-agent-1",
        "lxpolkit",
        "mate-polkit",
        "xfce-polkit",
        "gnome-shell",
        "polkit-1-auth-agent",
        "quickshell",
    ];
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(comm) = std::fs::read_to_string(path.join("comm")) else {
            continue;
        };
        let comm = comm.trim();
        if AGENTS.contains(&comm) {
            return true;
        }
        let Ok(cmdline) = std::fs::read_to_string(path.join("cmdline")) else {
            continue;
        };
        if AGENTS
            .iter()
            .any(|agent| cmdline.split('\0').any(|part| part.contains(agent)))
        {
            return true;
        }
    }
    false
}

#[tauri::command]
pub async fn install_update(path: String) -> Result<InstallResult, String> {
    let candidate = Path::new(&path);
    let canonical = std::fs::canonicalize(candidate)
        .map_err(|_| "Paquet de mise à jour introuvable.".to_string())?;
    let directory = std::fs::canonicalize(update_directory()).map_err(failure)?;
    if !canonical.starts_with(&directory) {
        return Err("Chemin de mise à jour invalide.".into());
    }
    let file_name = canonical
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if repo_file_name(&file_name).is_none() {
        return Err("Ce fichier n'est pas un paquet GLM Desktop.".into());
    }
    let fallback = format!(
        "pkexec pacman -U --noconfirm {}",
        canonical.to_string_lossy()
    );
    if !polkit_agent_available() {
        return Ok(InstallResult {
            ok: false,
            output: String::new(),
            fallback_command: Some(fallback),
        });
    }

    let output = tokio::time::timeout(
        Duration::from_secs(600),
        tokio::process::Command::new("pkexec")
            .arg("pacman")
            .arg("-U")
            .arg("--noconfirm")
            .arg(&canonical)
            .output(),
    )
    .await
    .map_err(|_| "Installation expirée.".to_string())?
    .map_err(|error| format!("pkexec indisponible : {error}"))?;

    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    let ok = output.status.success();
    Ok(InstallResult {
        ok,
        output: text,
        fallback_command: if ok { None } else { Some(fallback) },
    })
}

#[tauri::command]
pub fn restart_app(app: AppHandle) {
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_strictly() {
        assert_eq!(
            Version::parse("1.4.0"),
            Some(Version {
                major: 1,
                minor: 4,
                patch: 0
            })
        );
        assert_eq!(
            Version::parse("v1.4.1").expect("v"),
            Version {
                major: 1,
                minor: 4,
                patch: 1
            }
        );
        assert!(Version::parse("1.10.0") > Version::parse("1.9.9"));
        assert!(Version::parse("1.4.1") > Version::parse("1.4.0"));
        assert_eq!(Version::parse("1.4.0"), Version::parse("v1.4.0"));
        assert!(Version::parse("1.4").is_none());
        assert!(Version::parse("1.4.0-beta").is_none());
        assert!(Version::parse("1.4.0.1").is_none());
        assert!(Version::parse("").is_none());
    }

    #[test]
    fn selects_a_single_package_and_checksum() {
        let hash = "a".repeat(64);
        let text = format!("{hash}  glm-desktop-1.4.0-1-x86_64.pkg.tar.zst\n0123  autre.txt\n");
        assert_eq!(
            parse_checksum(&text, "glm-desktop-1.4.0-1-x86_64.pkg.tar.zst"),
            Some(hash)
        );
        assert!(parse_checksum(&text, "absent.pkg.tar.zst").is_none());
    }

    #[test]
    fn rejects_unsafe_package_names() {
        assert!(repo_file_name("glm-desktop-1.4.0-1-x86_64.pkg.tar.zst").is_some());
        assert!(repo_file_name("../evil.pkg.tar.zst").is_none());
        assert!(repo_file_name("glm-desktop.AppImage").is_none());
    }

    #[test]
    fn verifies_embedded_key_signature_and_rejects_tampering() {
        // Signature Minisign de test produite avec la clé privée du projet
        // (format Tauri base64) sur le contenu exact ci-dessous.
        const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUQnVCUDA0MGF6ZnpUWko1U1Nta20xUC8zU3hsak9nbzllNWloc3ZWV1cvYTJ2NW1VSUl1R2xUTHRqN1FmRGFkbHN2S3ZYWmtwMDdTVW15RXdJSjhXNVhyMFA0Vjl2THcwPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3NDU5ODcwCWZpbGU6Z2xtLXNlbGZ0ZXN0LmJpbgpqQXREcjNpQlkreUQ2cENhd01SaXI5TlNvWUpieGF5dmZ2QkgyNy9oQU8yVWp6VjBxQXZ6V3dmVjRtY2xSckwwb01PTXBaTGFNQ0pDV0ptUWtNbXREUT09Cg==";
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("payload.bin");
        std::fs::write(&path, b"glm-selftest-update-payload").expect("write");
        verify_package_signature(UPDATER_PUBLIC_KEY, &path, SIGNATURE).expect("signature valide");
        // Texte Minisign brut accepté aussi.
        let raw = decode_signature(SIGNATURE).expect("decode");
        verify_package_signature(UPDATER_PUBLIC_KEY, &path, &raw).expect("signature brute");
        // Un seul octet modifié invalide la signature.
        std::fs::write(&path, b"glm-selftest-update-payloae").expect("write");
        assert!(verify_package_signature(UPDATER_PUBLIC_KEY, &path, SIGNATURE).is_err());
        // Une signature d'une autre clé ou tronquée est refusée.
        assert!(verify_package_signature(UPDATER_PUBLIC_KEY, &path, "invalide").is_err());
    }
}
