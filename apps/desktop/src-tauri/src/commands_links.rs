//! Ouverture des liens externes dans le navigateur par défaut.
//!
//! Le WebView Tauri n'ouvre pas les liens `target="_blank"` de façon fiable
//! (et ne doit pas naviguer hors de l'application) : le frontend intercepte
//! les clics et demande au backend d'ouvrir l'URL via `xdg-open`.

use std::process::{Command, Stdio};

/// Valide qu'une URL peut être confiée au navigateur système.
///
/// Seuls `http`, `https` et `mailto` sont acceptés : `javascript:`, `data:`,
/// `file:` et les schémas inconnus sont refusés.
pub fn validate_external_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL vide.".into());
    }
    if trimmed.len() > 4096 {
        return Err("URL trop longue.".into());
    }
    if trimmed
        .chars()
        .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err("URL invalide (espaces ou caractères de contrôle).".into());
    }
    let parsed = url::Url::parse(trimmed).map_err(|error| format!("URL invalide : {error}"))?;
    match parsed.scheme() {
        "http" | "https" => {
            if parsed.host_str().is_none() {
                return Err("URL sans hôte.".into());
            }
        }
        "mailto" => {
            if parsed.path().is_empty() {
                return Err("Adresse mailto vide.".into());
            }
        }
        other => {
            return Err(format!("Schéma de lien non autorisé : {other}"));
        }
    }
    Ok(trimmed.to_string())
}

fn spawn_opener(program: &str, args: &[&str]) -> std::io::Result<()> {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

#[tauri::command(async)]
pub fn open_external_url(url: String) -> Result<(), String> {
    let url = validate_external_url(&url)?;
    if spawn_opener("xdg-open", &[url.as_str()]).is_ok() {
        return Ok(());
    }
    spawn_opener("gio", &["open", url.as_str()])
        .map_err(|error| format!("Impossible d'ouvrir le navigateur : {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_http_https_and_mailto() {
        assert_eq!(
            validate_external_url(" https://example.com/a?b=1#c ").expect("https"),
            "https://example.com/a?b=1#c"
        );
        assert!(validate_external_url("http://127.0.0.1:8080/x").is_ok());
        assert!(validate_external_url("mailto:contact@example.com").is_ok());
    }

    #[test]
    fn rejects_unsafe_or_malformed_urls() {
        for invalid in [
            "",
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "file:///etc/passwd",
            "ftp://example.com/file",
            "https://example.com/avec espace",
            "https://",
            "mailto:",
            "pas-une-url",
        ] {
            assert!(
                validate_external_url(invalid).is_err(),
                "URL refusée attendue : {invalid:?}"
            );
        }
    }
}
