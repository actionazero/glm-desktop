//! Exports PNG (artifacts) et PDF (conversations) via Chrome headless.

use std::path::{Path, PathBuf};
use std::process::Command;

use tauri::State;

use crate::commands::render_html;
use crate::state::AppState;

fn find_chrome() -> Result<String, String> {
    let candidates = [
        "google-chrome-stable",
        "google-chrome",
        "chromium",
        "chromium-browser",
    ];
    let path = std::env::var_os("PATH").unwrap_or_default();
    for candidate in candidates {
        for directory in std::env::split_paths(&path) {
            let full = directory.join(candidate);
            if full.is_file() {
                return Ok(full.to_string_lossy().into_owned());
            }
        }
    }
    Err("Chrome/Chromium introuvable pour le rendu PNG/PDF.".into())
}

fn temp_html(content: &str) -> Result<PathBuf, String> {
    let path = std::env::temp_dir().join(format!("glm-export-{}.html", glm_memory::now_ms()));
    std::fs::write(&path, content).map_err(|error| error.to_string())?;
    Ok(path)
}

fn run_chrome(args: &[String]) -> Result<(), String> {
    let chrome = find_chrome()?;
    let output = Command::new(chrome)
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Chrome a échoué : {}",
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .take(300)
                .collect::<String>()
        ));
    }
    Ok(())
}

#[tauri::command(async)]
pub fn export_artifact_png(html: String, path: String) -> Result<String, String> {
    let temp = temp_html(&html)?;
    let url = format!("file://{}", temp.to_string_lossy());
    let result = run_chrome(&[
        "--headless=new".into(),
        "--disable-gpu".into(),
        "--no-sandbox".into(),
        "--hide-scrollbars".into(),
        "--window-size=1200,1600".into(),
        format!("--screenshot={path}"),
        url,
    ]);
    let _ = std::fs::remove_file(&temp);
    result?;
    if !Path::new(&path).is_file() {
        return Err("Le PNG n'a pas été produit.".into());
    }
    Ok(path)
}

#[tauri::command(async)]
pub fn export_conversation_pdf(
    state: State<'_, AppState>,
    session_id: String,
    path: String,
) -> Result<String, String> {
    let session = state
        .db
        .require_session(&session_id)
        .map_err(|error| error.to_string())?;
    let messages = state
        .db
        .list_messages(&session_id)
        .map_err(|error| error.to_string())?;
    let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    let html = render_html(&session, &messages, &timestamp);
    let temp = temp_html(&html)?;
    let url = format!("file://{}", temp.to_string_lossy());
    let result = run_chrome(&[
        "--headless=new".into(),
        "--disable-gpu".into(),
        "--no-sandbox".into(),
        format!("--print-to-pdf={path}"),
        "--no-pdf-header-footer".into(),
        url,
    ]);
    let _ = std::fs::remove_file(&temp);
    result?;
    if !Path::new(&path).is_file() {
        return Err("Le PDF n'a pas été produit.".into());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "nécessite Chrome/Chromium"]
    fn renders_a_png_artifact() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("artifact.png");
        export_artifact_png(
            "<html><body><h1>GLM</h1><p>Export PNG</p></body></html>".into(),
            path.to_string_lossy().into_owned(),
        )
        .expect("export png");
        let bytes = std::fs::read(&path).expect("png");
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
    }
}
