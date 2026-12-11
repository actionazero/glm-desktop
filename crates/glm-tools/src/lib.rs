//! Outils locaux sandboxés via `bwrap` (bubblewrap).
//!
//! M2 fournit les primitives (lecture/écriture/liste de fichiers, shell
//! approuvé, capture d'écran) avec confinement au répertoire personnel.
//! Le branchement au tool-calling du modèle arrive avec le registre d'outils
//! du jalon M3 (MCP).

use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output};

/// Binaire de sandbox attendu sur Arch/Omarchy.
pub const SANDBOX_BINARY: &str = "bwrap";

/// Taille maximale d'un fichier lu par un outil (2 Mio).
pub const MAX_READ_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("chemin hors du périmètre autorisé : {0}")]
    OutsideRoot(String),
    #[error("fichier trop volumineux (max {} octets)", MAX_READ_BYTES)]
    TooLarge,
    #[error("exécution refusée : approbation explicite manquante")]
    NotApproved,
    #[error("entrée/sortie : {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

/// Périmètre d'action des outils : tout est confiné sous `root`.
#[derive(Debug, Clone)]
pub struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    /// Crée un bac à sable. `root` doit exister (répertoire personnel).
    pub fn new(root: impl AsRef<Path>) -> Result<Self, ToolError> {
        let root = std::fs::canonicalize(root)?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Résout un chemin relatif (ou absolu) sous `root`, en refusant `..` et
    /// les liens symboliques qui sortiraient du périmètre.
    pub fn resolve(&self, candidate: &str) -> Result<PathBuf, ToolError> {
        if candidate.trim().is_empty() {
            return Err(ToolError::OutsideRoot(candidate.to_string()));
        }
        let raw = Path::new(candidate);
        let joined = if raw.is_absolute() {
            raw.to_path_buf()
        } else {
            self.root.join(raw)
        };
        let normalized = normalize_lexically(&joined)?;
        if !normalized.starts_with(&self.root) {
            return Err(ToolError::OutsideRoot(candidate.to_string()));
        }

        // Si le chemin existe, on vérifie aussi les liens symboliques.
        let existing = if normalized.exists() {
            Some(normalized.clone())
        } else {
            normalized.parent().map(Path::to_path_buf)
        };
        if let Some(existing) = existing {
            if existing.exists() {
                let canonical = std::fs::canonicalize(&existing)?;
                if !canonical.starts_with(&self.root) {
                    return Err(ToolError::OutsideRoot(candidate.to_string()));
                }
            }
        }
        Ok(normalized)
    }

    pub fn read_text(&self, candidate: &str) -> Result<String, ToolError> {
        let path = self.resolve(candidate)?;
        let metadata = std::fs::metadata(&path)?;
        if metadata.len() > MAX_READ_BYTES {
            return Err(ToolError::TooLarge);
        }
        Ok(std::fs::read_to_string(path)?)
    }

    pub fn write_text(&self, candidate: &str, content: &str) -> Result<PathBuf, ToolError> {
        let path = self.resolve(candidate)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, content)?;
        Ok(path)
    }

    pub fn list_dir(&self, candidate: &str) -> Result<Vec<DirEntry>, ToolError> {
        let path = self.resolve(candidate)?;
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            entries.push(DirEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                is_dir: metadata.is_dir(),
                size: metadata.len(),
            });
        }
        entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(entries)
    }

    /// Construit la commande sandboxée (sans l'exécuter).
    ///
    /// Réseau coupé par défaut ; `network = true` uniquement pour un outil web
    /// explicitement approuvé.
    pub fn sandboxed_shell(&self, command: &str, network: bool) -> Command {
        let mut process = Command::new(SANDBOX_BINARY);
        process.arg("--unshare-all").arg("--die-with-parent");
        if network {
            process.arg("--share-net");
        }

        for directory in [
            "/usr", "/etc", "/opt", "/run", "/bin", "/sbin", "/lib", "/lib64",
        ] {
            if Path::new(directory).exists() {
                process.arg("--ro-bind-try").arg(directory).arg(directory);
            }
        }

        process
            .arg("--bind")
            .arg(&self.root)
            .arg(&self.root)
            .arg("--chdir")
            .arg(&self.root)
            .arg("--proc")
            .arg("/proc")
            .arg("--dev")
            .arg("/dev")
            .arg("--tmpfs")
            .arg("/tmp")
            .arg("--clearenv")
            .arg("--setenv")
            .arg("HOME")
            .arg(&self.root)
            .arg("--setenv")
            .arg("PATH")
            .arg("/usr/local/bin:/usr/bin:/bin")
            .arg("--")
            .arg("/usr/bin/bash")
            .arg("-lc")
            .arg(command);
        process
    }

    /// Exécute une commande shell, uniquement après approbation explicite.
    pub fn run_shell(
        &self,
        command: &str,
        network: bool,
        approved: bool,
    ) -> Result<Output, ToolError> {
        if !approved {
            return Err(ToolError::NotApproved);
        }
        Ok(self.sandboxed_shell(command, network).output()?)
    }

    /// Capture d'écran Wayland (`grim`), écrite sous `root`.
    pub fn screenshot(&self, candidate: &str) -> Result<PathBuf, ToolError> {
        let path = self.resolve(candidate)?;
        let status = Command::new("grim").arg(&path).status()?;
        if !status.success() {
            return Err(ToolError::Io(std::io::Error::other(format!(
                "grim a échoué ({status})"
            ))));
        }
        Ok(path)
    }
}

fn normalize_lexically(path: &Path) -> Result<PathBuf, ToolError> {
    let mut output = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) => output.push(component.as_os_str()),
            Component::RootDir => output.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !output.pop() {
                    return Err(ToolError::OutsideRoot(path.to_string_lossy().into_owned()));
                }
            }
            Component::Normal(part) => output.push(part),
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox() -> (tempfile::TempDir, Sandbox) {
        let directory = tempfile::tempdir().expect("répertoire temporaire");
        let sandbox = Sandbox::new(directory.path()).expect("sandbox");
        (directory, sandbox)
    }

    #[test]
    fn resolves_paths_inside_the_root() {
        let (_directory, sandbox) = sandbox();
        let path = sandbox.resolve("notes/test.md").expect("résolution");
        assert!(path.starts_with(sandbox.root()));
    }

    #[test]
    fn rejects_parent_escapes() {
        let (_directory, sandbox) = sandbox();
        assert!(sandbox.resolve("../secret").is_err());
        assert!(sandbox.resolve("a/../../secret").is_err());
    }

    #[test]
    fn rejects_absolute_paths_outside_the_root() {
        let (_directory, sandbox) = sandbox();
        assert!(sandbox.resolve("/etc/passwd").is_err());
    }

    #[test]
    fn rejects_empty_paths() {
        let (_directory, sandbox) = sandbox();
        assert!(sandbox.resolve("   ").is_err());
    }

    #[test]
    fn writes_reads_and_lists_files() {
        let (_directory, sandbox) = sandbox();
        sandbox
            .write_text("dossier/note.txt", "bonjour")
            .expect("écriture");
        assert_eq!(
            sandbox.read_text("dossier/note.txt").expect("lecture"),
            "bonjour"
        );
        let entries = sandbox.list_dir(".").expect("liste");
        assert_eq!(entries[0].name, "dossier");
        assert!(entries[0].is_dir);
    }

    #[test]
    fn builds_a_sandboxed_shell_without_network_by_default() {
        let (_directory, sandbox) = sandbox();
        let command = sandbox.sandboxed_shell("echo ok", false);
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(command.get_program(), SANDBOX_BINARY);
        assert!(args.contains(&"--unshare-all".to_string()));
        assert!(!args.contains(&"--share-net".to_string()));
        assert!(args.contains(&"--die-with-parent".to_string()));
        assert!(args.windows(2).any(|pair| pair[0] == "--clearenv"));
        assert_eq!(args.last().map(String::as_str), Some("echo ok"));
    }

    #[test]
    fn enables_network_only_when_requested() {
        let (_directory, sandbox) = sandbox();
        let command = sandbox.sandboxed_shell("curl example.com", true);
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(args.contains(&"--share-net".to_string()));
    }

    #[test]
    fn refuses_shell_without_approval() {
        let (_directory, sandbox) = sandbox();
        let error = sandbox
            .run_shell("echo ok", false, false)
            .expect_err("approbation requise");
        assert!(matches!(error, ToolError::NotApproved));
    }
}
