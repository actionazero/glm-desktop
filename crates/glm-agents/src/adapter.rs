//! Détection des CLIs d'agents et construction de leurs commandes headless.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::AgentError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentKind {
    ClaudeCode,
    Codex,
    OpenCode,
    Gemini,
}

impl AgentKind {
    pub const ALL: [AgentKind; 4] = [
        AgentKind::ClaudeCode,
        AgentKind::OpenCode,
        AgentKind::Codex,
        AgentKind::Gemini,
    ];

    pub fn id(self) -> &'static str {
        match self {
            AgentKind::ClaudeCode => "claude-code",
            AgentKind::Codex => "codex",
            AgentKind::OpenCode => "opencode",
            AgentKind::Gemini => "gemini",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            AgentKind::ClaudeCode => "Claude Code",
            AgentKind::Codex => "Codex CLI",
            AgentKind::OpenCode => "OpenCode",
            AgentKind::Gemini => "Gemini CLI",
        }
    }

    pub fn binary(self) -> &'static str {
        match self {
            AgentKind::ClaudeCode => "claude",
            AgentKind::Codex => "codex",
            AgentKind::OpenCode => "opencode",
            AgentKind::Gemini => "gemini",
        }
    }

    /// Commande headless. Les flags évoluent vite : à revérifier à chaque mise
    /// à jour d'un CLI (voir `docs/ADAPTERS.md`).
    pub fn build_command(self, prompt: &str) -> (String, Vec<String>) {
        let binary = self.binary().to_string();
        let args = match self {
            AgentKind::OpenCode => vec![
                "run".to_string(),
                "--format".to_string(),
                "json".to_string(),
                "--auto".to_string(),
                "--archived".to_string(),
                prompt.to_string(),
            ],
            AgentKind::ClaudeCode => vec![
                "-p".to_string(),
                prompt.to_string(),
                "--output-format".to_string(),
                "stream-json".to_string(),
                "--verbose".to_string(),
            ],
            AgentKind::Codex => vec![
                "exec".to_string(),
                "--json".to_string(),
                "--full-auto".to_string(),
                prompt.to_string(),
            ],
            AgentKind::Gemini => vec![
                "-p".to_string(),
                prompt.to_string(),
                "--output-format".to_string(),
                "json".to_string(),
                "--yolo".to_string(),
            ],
        };
        (binary, args)
    }

    pub fn from_id(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == value)
    }
}

/// État d'un adaptateur sur la machine.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInfo {
    pub id: String,
    pub name: String,
    pub binary: String,
    pub installed: bool,
    pub version: Option<String>,
}

pub fn detect_all() -> Vec<AgentInfo> {
    AgentKind::ALL
        .into_iter()
        .map(|kind| {
            let binary = find_in_path(kind.binary());
            let installed = binary.is_some();
            let version = binary.as_ref().and_then(|path| read_version(path));
            AgentInfo {
                id: kind.id().to_string(),
                name: kind.name().to_string(),
                binary: binary
                    .map(|path| path.to_string_lossy().into_owned())
                    .unwrap_or_else(|| kind.binary().to_string()),
                installed,
                version,
            }
        })
        .collect()
}

fn find_in_path(binary: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|directory| directory.join(binary))
        .find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|metadata| metadata.is_file())
        .unwrap_or(false)
}

fn read_version(binary: &Path) -> Option<String> {
    let output = Command::new(binary).arg("--version").output().ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let line = stdout.lines().next().or_else(|| stderr.lines().next())?;
    let trimmed = line.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(120).collect())
    }
}

/// Vérifie que le chemin est un dépôt git et renvoie sa racine canonique.
pub fn repository_root(path: &Path) -> Result<PathBuf, AgentError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["rev-parse", "--show-toplevel"])
        .output()?;
    if !output.status.success() {
        return Err(AgentError::NotARepository(
            path.to_string_lossy().into_owned(),
        ));
    }
    let root = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(PathBuf::from(root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_headless_commands() {
        let (binary, args) = AgentKind::OpenCode.build_command("fais X");
        assert_eq!(binary, "opencode");
        assert!(args.contains(&"run".to_string()));
        assert!(args.contains(&"--format".to_string()));
        assert_eq!(args.last().map(String::as_str), Some("fais X"));

        let (binary, args) = AgentKind::Codex.build_command("fais Y");
        assert_eq!(binary, "codex");
        assert_eq!(args.first().map(String::as_str), Some("exec"));
    }

    #[test]
    fn maps_ids_both_ways() {
        for kind in AgentKind::ALL {
            assert_eq!(AgentKind::from_id(kind.id()), Some(kind));
        }
        assert_eq!(AgentKind::from_id("inconnu"), None);
    }

    #[test]
    fn detection_returns_four_entries() {
        let agents = detect_all();
        assert_eq!(agents.len(), 4);
        assert!(agents.iter().all(|agent| !agent.id.is_empty()));
    }
}
