//! Classification de sécurité des commandes shell et chemins sensibles.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SecurityClass {
    Safe,
    Write,
    Destructive,
    Privileged,
    Blocked,
}

impl SecurityClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Safe => "safe",
            Self::Write => "write",
            Self::Destructive => "destructive",
            Self::Privileged => "privileged",
            Self::Blocked => "blocked",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Safe => "SAFE",
            Self::Write => "WRITE",
            Self::Destructive => "DESTRUCTIVE",
            Self::Privileged => "PRIVILEGED",
            Self::Blocked => "BLOQUÉ",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityVerdict {
    pub class: SecurityClass,
    pub reason: String,
}

impl SecurityVerdict {
    fn new(class: SecurityClass, reason: impl Into<String>) -> Self {
        Self {
            class,
            reason: reason.into(),
        }
    }
}

fn tokens(command: &str) -> impl Iterator<Item = &str> {
    command.split(|character: char| {
        character.is_whitespace()
            || matches!(
                character,
                '\'' | '"' | '`' | '=' | ';' | '|' | '&' | '(' | ')' | '<' | '>'
            )
    })
}

/// Vrai si un chemin (ou un token de commande) désigne un secret.
pub fn is_sensitive_path(candidate: &str) -> bool {
    let cleaned = candidate.trim().trim_matches(['\'', '"', '`', ',', ';']);
    if cleaned.is_empty() {
        return false;
    }
    let path = std::path::Path::new(cleaned);
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if path
        .components()
        .any(|component| component.as_os_str() == ".ssh")
    {
        return true;
    }
    if matches!(
        name.as_str(),
        ".netrc"
            | ".git-credentials"
            | "id_rsa"
            | "id_dsa"
            | "id_ecdsa"
            | "id_ed25519"
            | "credentials"
    ) {
        return true;
    }
    if name == ".env" {
        return true;
    }
    if name.starts_with(".env.")
        && !matches!(
            name.as_str(),
            ".env.example" | ".env.sample" | ".env.template"
        )
    {
        return true;
    }
    matches!(
        path.extension()
            .map(|value| value.to_string_lossy().to_ascii_lowercase())
            .as_deref(),
        Some("pem" | "key" | "p12" | "pfx")
    )
}

/// Vrai si un texte (arguments JSON, commande) référence un secret.
pub fn contains_sensitive_reference(text: &str) -> Option<String> {
    command_references_secret(text)
}

fn command_references_secret(command: &str) -> Option<String> {
    for token in tokens(command) {
        if token.is_empty() || token == ".env.example" || token == ".env.sample" {
            continue;
        }
        if is_sensitive_path(token) {
            return Some(token.to_string());
        }
        let lowered = token.to_ascii_lowercase();
        if lowered.starts_with(".env")
            || lowered.contains(".ssh/")
            || lowered.ends_with(".pem")
            || lowered.ends_with(".key")
        {
            return Some(token.to_string());
        }
    }
    None
}

fn has_word(command: &str, needle: &str) -> bool {
    command
        .split(|character: char| character.is_whitespace() || ";|&()'\"`".contains(character))
        .any(|token| token == needle)
}

/// Classe une commande shell complète.
pub fn classify_command(command: &str) -> SecurityVerdict {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return SecurityVerdict::new(SecurityClass::Safe, "commande vide");
    }
    if let Some(secret) = command_references_secret(trimmed) {
        return SecurityVerdict::new(
            SecurityClass::Blocked,
            format!("accès à un fichier sensible interdit : {secret}"),
        );
    }
    let lower = trimmed.to_ascii_lowercase();

    if has_word(&lower, "sudo")
        || has_word(&lower, "su")
        || has_word(&lower, "doas")
        || has_word(&lower, "pkexec")
    {
        return SecurityVerdict::new(SecurityClass::Privileged, "élévation de privilèges bloquée");
    }

    for word in ["rm", "rmdir", "shred", "truncate", "dd", "mkfs"] {
        if has_word(&lower, word) {
            return SecurityVerdict::new(
                SecurityClass::Destructive,
                format!("commande destructrice détectée : {word}"),
            );
        }
    }
    for marker in [
        "git reset --hard",
        "git clean",
        "git checkout --",
        "chmod -r",
        "chown -r",
        "git branch -d",
        "git push --force",
    ] {
        if lower.contains(marker) {
            return SecurityVerdict::new(
                SecurityClass::Destructive,
                format!("commande destructrice détectée : {marker}"),
            );
        }
    }

    for word in ["tee", "touch", "mkdir", "cp", "mv", "ln"] {
        if has_word(&lower, word) {
            return SecurityVerdict::new(
                SecurityClass::Write,
                format!("écriture dans le projet : {word}"),
            );
        }
    }
    for marker in [
        "npm install",
        "npm i ",
        "pnpm add",
        "pnpm install",
        "yarn add",
        "pip install",
        "cargo add",
        "git add",
        "git commit",
        "sed -i",
        "perl -i",
        "patch ",
        "install ",
        "> ",
        ">>",
    ] {
        if lower.contains(marker) {
            return SecurityVerdict::new(
                SecurityClass::Write,
                format!("écriture dans le projet : {marker}"),
            );
        }
    }

    SecurityVerdict::new(SecurityClass::Safe, "lecture seule")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_commands() {
        assert_eq!(
            classify_command("ls -la && git status").class,
            SecurityClass::Safe
        );
        assert_eq!(
            classify_command("touch fichier.txt").class,
            SecurityClass::Write
        );
        assert_eq!(classify_command("npm install").class, SecurityClass::Write);
        assert_eq!(
            classify_command("rm -rf build").class,
            SecurityClass::Destructive
        );
        assert_eq!(
            classify_command("git reset --hard HEAD").class,
            SecurityClass::Destructive
        );
        assert_eq!(
            classify_command("sudo pacman -S git").class,
            SecurityClass::Privileged
        );
    }

    #[test]
    fn blocks_secret_access() {
        assert_eq!(classify_command("cat .env").class, SecurityClass::Blocked);
        assert_eq!(
            classify_command("cat ~/.ssh/id_rsa").class,
            SecurityClass::Blocked
        );
        assert!(is_sensitive_path("config/prod.pem"));
        assert!(is_sensitive_path(".ssh/config"));
        assert!(!is_sensitive_path(".env.example"));
        assert!(!is_sensitive_path("src/keyboard.rs"));
        assert!(contains_sensitive_reference(r#"{"path":".env"}"#).is_some());
    }
}
