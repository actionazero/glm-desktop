//! Détection du mode d'exécution de la flotte : dépôt git (worktrees) ou
//! dossier normal (mode direct, séquentiel).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::AgentError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FleetMode {
    /// Dépôt git : un worktree isolé par agent (comportement historique).
    Worktree,
    /// Dossier non-git : les agents travaillent directement dedans, un à la fois.
    Direct,
}

impl FleetMode {
    pub fn as_str(self) -> &'static str {
        match self {
            FleetMode::Worktree => "worktree",
            FleetMode::Direct => "direct",
        }
    }
}

/// Résout la cible d'une mission : canonicalise le dossier et détecte s'il
/// s'agit d'un dépôt git (`git rev-parse --is-inside-work-tree`).
pub fn resolve_fleet_target(path: &Path) -> Result<(PathBuf, FleetMode), AgentError> {
    let canonical = std::fs::canonicalize(path)?;
    if !canonical.is_dir() {
        return Err(AgentError::NotARepository(format!(
            "{} n'est pas un répertoire",
            canonical.display()
        )));
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(&canonical)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()?;
    let inside =
        output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == "true";
    let mode = if inside {
        FleetMode::Worktree
    } else {
        FleetMode::Direct
    };
    Ok((canonical, mode))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_direct_mode_for_a_plain_folder() {
        let directory = tempfile::tempdir().expect("dossier");
        let (path, mode) = resolve_fleet_target(directory.path()).expect("résolution");
        assert_eq!(mode, FleetMode::Direct);
        assert_eq!(
            path,
            std::fs::canonicalize(directory.path()).expect("canonique")
        );
        assert_eq!(mode.as_str(), "direct");
    }

    #[test]
    fn detects_worktree_mode_for_a_git_repository() {
        let directory = tempfile::tempdir().expect("dossier");
        let status = Command::new("git")
            .arg("-C")
            .arg(directory.path())
            .args(["init", "-q", "-b", "main"])
            .status()
            .expect("git init");
        assert!(status.success());
        let (_, mode) = resolve_fleet_target(directory.path()).expect("résolution");
        assert_eq!(mode, FleetMode::Worktree);
        assert_eq!(mode.as_str(), "worktree");
    }
}
