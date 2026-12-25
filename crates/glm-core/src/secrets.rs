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

/// Masque les motifs de secrets courants dans un texte destiné aux rapports,
/// journaux ou exports (clés API, jetons GitHub, identités age, Bearer).
pub fn redact_sensitive(input: &str) -> String {
    fn token_end(text: &str, start: usize, allow_dot: bool) -> usize {
        let bytes = text.as_bytes();
        let mut index = start;
        while index < bytes.len() {
            let byte = bytes[index];
            let allowed = byte.is_ascii_alphanumeric()
                || byte == b'-'
                || byte == b'_'
                || (allow_dot && byte == b'.');
            if !allowed {
                break;
            }
            index += 1;
        }
        index
    }

    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    let mut replaced = false;
    while cursor < input.len() {
        let rest = &input[cursor..];
        let mut replacement: Option<(usize, &str)> = None;
        if rest.starts_with("AGE-SECRET-KEY-1") {
            let end = token_end(input, cursor, false);
            if end - cursor > "AGE-SECRET-KEY-1".len() + 4 {
                replacement = Some((end, "AGE-SECRET-KEY-1…[masqué]"));
            }
        } else if rest.starts_with("sk-") {
            let end = token_end(input, cursor, false);
            if end - cursor >= 12 {
                replacement = Some((end, "sk-…[masqué]"));
            }
        } else if ["ghp_", "gho_", "ghs_", "github_pat_"]
            .iter()
            .any(|prefix| rest.starts_with(prefix))
        {
            let end = token_end(input, cursor, false);
            if end - cursor >= 12 {
                replacement = Some((end, "gh…[masqué]"));
            }
        } else if ["Bearer ", "Basic "]
            .iter()
            .any(|prefix| rest.starts_with(prefix))
        {
            let prefix_len = if rest.starts_with("Bearer ") { 7 } else { 6 };
            let end = token_end(input, cursor + prefix_len, false);
            if end > cursor + prefix_len {
                replacement = Some((
                    end,
                    if prefix_len == 7 {
                        "Bearer [masqué]"
                    } else {
                        "Basic [masqué]"
                    },
                ));
            }
        }
        if let Some((end, label)) = replacement {
            out.push_str(label);
            cursor = end;
            replaced = true;
        } else {
            let ch = rest.chars().next().unwrap_or_default();
            out.push(ch);
            cursor += ch.len_utf8();
        }
    }
    if replaced {
        out
    } else {
        input.to_string()
    }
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

    #[test]
    fn redacts_common_secret_patterns() {
        let raw = "échec avec sk-or-v1-abcdef1234567890 puis AGE-SECRET-KEY-1ABCDEF0123456789 et ghp_abcdefghijklmnop et Authorization: Bearer jeton-tres-long-123";
        let redacted = redact_sensitive(raw);
        assert!(
            !redacted.contains("sk-or-v1-abcdef1234567890"),
            "{redacted}"
        );
        assert!(
            !redacted.contains("AGE-SECRET-KEY-1ABCDEF0123456789"),
            "{redacted}"
        );
        assert!(!redacted.contains("ghp_abcdefghijklmnop"), "{redacted}");
        assert!(!redacted.contains("jeton-tres-long-123"), "{redacted}");
        assert!(redacted.contains("sk-…[masqué]"), "{redacted}");
        assert!(redacted.contains("AGE-SECRET-KEY-1…[masqué]"), "{redacted}");
        assert!(redacted.contains("Bearer [masqué]"), "{redacted}");
        assert_eq!(
            redact_sensitive("texte normal sans secret"),
            "texte normal sans secret"
        );
    }
}
