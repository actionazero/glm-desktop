//! Accès au Secret Service (secret-tool) partagé par l'application et la CLI.
//!
//! Aucun secret n'est écrit en SQLite, dans les logs ou dans un fichier de
//! configuration. Si le daemon est absent, l'enregistrement échoue clairement.

use std::io::Write;
use std::process::{Command, Stdio};

pub const SERVICE: &str = "glm-desktop";

/// Indique si `secret-tool` est disponible dans le `PATH`.
pub fn available() -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|directory| directory.join("secret-tool").is_file())
}

/// Enregistre un secret sous `service=glm-desktop`, `account=<account>`.
pub fn store(account: &str, label: &str, secret: &str) -> Result<(), String> {
    if !available() {
        return Err("Secret Service indisponible (installez gnome-keyring ou KWallet).".into());
    }
    let mut child = Command::new("secret-tool")
        .args([
            "store", "--label", label, "service", SERVICE, "account", account,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(stdin) = child.stdin.as_mut() {
        stdin
            .write_all(secret.as_bytes())
            .map_err(|error| error.to_string())?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Enregistrement de la clé impossible : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Lit un secret, ou `None` s'il n'existe pas (ou si le daemon est absent).
pub fn load(account: &str) -> Result<Option<String>, String> {
    if !available() {
        return Ok(None);
    }
    let output = Command::new("secret-tool")
        .args(["lookup", "service", SERVICE, "account", account])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Ok(None);
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if value.is_empty() {
        Ok(None)
    } else {
        Ok(Some(value))
    }
}

/// Supprime un secret (idempotent).
pub fn delete(account: &str) -> Result<(), String> {
    if !available() {
        return Ok(());
    }
    let _ = Command::new("secret-tool")
        .args(["clear", "service", SERVICE, "account", account])
        .output()
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// Aperçu masqué d'une clé (`sk-…1234`), sans révéler le secret.
pub fn hint(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() <= 8 {
        return "••••".to_string();
    }
    let prefix: String = chars.iter().take(3).collect();
    let suffix: String = chars.iter().skip(chars.len().saturating_sub(4)).collect();
    format!("{prefix}…{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_secrets() {
        assert_eq!(hint("sk-or-v1-abcdefghijklmnop"), "sk-…mnop");
        assert_eq!(hint("court"), "••••");
    }
}
