//! Outils locaux sandboxés via `bwrap` (bubblewrap).
//!
//! M2 fournit les primitives (lecture/écriture/liste de fichiers, shell
//! approuvé, capture d'écran) avec confinement au répertoire personnel.
//! Le branchement au tool-calling du modèle arrive avec le registre d'outils
//! du jalon M3 (MCP).

pub mod injection;
pub mod security;
pub mod web;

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

/// Périmètre d'action des outils : tout est confiné sous `root`, plus
/// éventuellement le dossier de travail choisi par l'utilisateur.
#[derive(Debug, Clone)]
pub struct Sandbox {
    root: PathBuf,
    extra_roots: Vec<PathBuf>,
}

impl Sandbox {
    /// Crée un bac à sable. `root` doit exister (répertoire personnel).
    pub fn new(root: impl AsRef<Path>) -> Result<Self, ToolError> {
        Self::with_extra_roots(root, std::iter::empty::<PathBuf>())
    }

    /// Crée un bac à sable avec des racines autorisées supplémentaires
    /// (dossier de travail). Les chemins invalides ou absents sont ignorés ;
    /// le confinement de `root` reste inchangé.
    pub fn with_extra_roots<I, P>(root: impl AsRef<Path>, additional: I) -> Result<Self, ToolError>
    where
        I: IntoIterator<Item = P>,
        P: AsRef<Path>,
    {
        let root = std::fs::canonicalize(root)?;
        let mut extra_roots: Vec<PathBuf> = Vec::new();
        for candidate in additional {
            let Ok(canonical) = std::fs::canonicalize(candidate) else {
                continue;
            };
            if !canonical.is_dir() || canonical == root || extra_roots.contains(&canonical) {
                continue;
            }
            extra_roots.push(canonical);
        }
        Ok(Self { root, extra_roots })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Racines autorisées, de la plus large à la plus étroite (les parents
    /// d'abord pour que les montages `bwrap` se superposent correctement).
    fn authorized_roots(&self) -> Vec<&Path> {
        let mut roots: Vec<&Path> = vec![&self.root];
        for extra in &self.extra_roots {
            // Une racine déjà accessible sous le home n'a pas besoin d'être
            // montée une seconde fois.
            if extra.starts_with(&self.root) {
                continue;
            }
            roots.push(extra);
        }
        roots.sort_by_key(|path| path.components().count());
        roots
    }

    fn is_authorized(&self, path: &Path) -> bool {
        path.starts_with(&self.root) || self.extra_roots.iter().any(|root| path.starts_with(root))
    }

    /// Résout un chemin relatif (ou absolu) sous `root` ou une racine autorisée,
    /// en refusant `..` et les liens symboliques qui sortiraient du périmètre.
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
        if !self.is_authorized(&normalized) {
            return Err(ToolError::OutsideRoot(candidate.to_string()));
        }
        self.ensure_authorized(&normalized, candidate, 0)?;
        Ok(normalized)
    }

    /// Vérifie le plus proche ancêtre existant (ou le chemin lui-même), mais
    /// aussi les liens symboliques pendants : un chemin inexistant construit
    /// sous un lien sortant du périmètre doit être refusé avant toute écriture.
    fn ensure_authorized(
        &self,
        path: &Path,
        candidate: &str,
        depth: usize,
    ) -> Result<(), ToolError> {
        const MAX_SYMLINK_DEPTH: usize = 40;
        if depth > MAX_SYMLINK_DEPTH {
            return Err(ToolError::OutsideRoot(candidate.to_string()));
        }
        let mut probe = path.to_path_buf();
        loop {
            match std::fs::symlink_metadata(&probe) {
                Ok(metadata) => {
                    if metadata.file_type().is_symlink() {
                        let target = std::fs::read_link(&probe)?;
                        let target = if target.is_absolute() {
                            target
                        } else {
                            probe
                                .parent()
                                .unwrap_or_else(|| Path::new("/"))
                                .join(target)
                        };
                        let normalized_target = normalize_lexically(&target)?;
                        if !self.is_authorized(&normalized_target) {
                            return Err(ToolError::OutsideRoot(candidate.to_string()));
                        }
                        return self.ensure_authorized(&normalized_target, candidate, depth + 1);
                    }
                    let canonical = std::fs::canonicalize(&probe)?;
                    if !self.is_authorized(&canonical) {
                        return Err(ToolError::OutsideRoot(candidate.to_string()));
                    }
                    return Ok(());
                }
                Err(_) => match probe.parent() {
                    Some(parent) if parent != probe => probe = parent.to_path_buf(),
                    _ => return Ok(()),
                },
            }
        }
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

        // `/tmp` est monté avant les racines autorisées : sinon un dossier de
        // travail situé sous /tmp serait masqué par le tmpfs.
        process.arg("--tmpfs").arg("/tmp");

        for root in self.authorized_roots() {
            process.arg("--bind").arg(root).arg(root);
        }

        process
            .arg("--chdir")
            .arg(&self.root)
            .arg("--proc")
            .arg("/proc")
            .arg("--dev")
            .arg("/dev")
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
    fn allows_paths_under_an_extra_root() {
        let (directory, _sandbox) = sandbox();
        let extra = tempfile::tempdir().expect("racine supplémentaire");
        std::fs::write(extra.path().join("note.txt"), "bonjour").expect("écriture");
        let sandbox = Sandbox::with_extra_roots(directory.path(), [extra.path()]).expect("sandbox");
        let absolute = extra.path().join("note.txt");
        assert_eq!(
            sandbox
                .read_text(absolute.to_str().expect("chemin UTF-8"))
                .expect("lecture"),
            "bonjour"
        );
        assert!(sandbox
            .resolve("notes/test.md")
            .expect("home")
            .starts_with(sandbox.root()));
    }

    #[test]
    fn extra_roots_do_not_weaken_confinement() {
        let (directory, _sandbox) = sandbox();
        let extra = tempfile::tempdir().expect("racine supplémentaire");
        let outside = tempfile::tempdir().expect("hors périmètre");
        let sandbox = Sandbox::with_extra_roots(directory.path(), [extra.path()]).expect("sandbox");
        assert!(sandbox
            .resolve(outside.path().to_str().expect("chemin UTF-8"))
            .is_err());
        assert!(sandbox.resolve("../secret").is_err());
        let escape = format!("{}/../secret", extra.path().display());
        assert!(sandbox.resolve(&escape).is_err());
    }

    #[test]
    fn extra_roots_reject_symlink_escapes() {
        use std::os::unix::fs::symlink;

        let (directory, _sandbox) = sandbox();
        let extra = tempfile::tempdir().expect("racine supplémentaire");
        let outside = tempfile::tempdir().expect("hors périmètre");
        std::fs::write(outside.path().join("secret.txt"), "secret").expect("écriture");
        symlink(
            outside.path().join("secret.txt"),
            extra.path().join("lien.txt"),
        )
        .expect("lien fichier");
        symlink(outside.path(), extra.path().join("lien")).expect("lien dossier");
        let sandbox = Sandbox::with_extra_roots(directory.path(), [extra.path()]).expect("sandbox");
        assert!(sandbox
            .read_text(extra.path().join("lien.txt").to_str().expect("UTF-8"))
            .is_err());
        assert!(sandbox
            .read_text(
                extra
                    .path()
                    .join("lien/secret.txt")
                    .to_str()
                    .expect("UTF-8")
            )
            .is_err());
    }

    #[test]
    fn rejects_nonexistent_descendants_under_escaping_symlink() {
        use std::os::unix::fs::symlink;

        let (directory, _sandbox) = sandbox();
        let outside = tempfile::tempdir().expect("hors périmètre");
        let escape = directory.path().join("lien");
        symlink(outside.path(), &escape).expect("lien dossier");
        let sandbox = Sandbox::new(directory.path()).expect("sandbox");
        assert!(sandbox
            .write_text("lien/nouveau/sous-dossier/fichier.txt", "fuite")
            .is_err());
        assert!(!outside.path().join("nouveau").exists());
    }

    #[test]
    fn rejects_writes_through_dangling_symlink_to_outside() {
        use std::os::unix::fs::symlink;

        let (directory, _sandbox) = sandbox();
        let outside = tempfile::tempdir().expect("hors périmètre");
        let target = outside.path().join("cree.txt");
        symlink(&target, directory.path().join("lien")).expect("lien pendant");
        let sandbox = Sandbox::new(directory.path()).expect("sandbox");
        assert!(sandbox.write_text("lien", "fuite").is_err());
        assert!(!target.exists());
    }

    #[test]
    fn allows_symlinks_that_stay_inside_the_root() {
        use std::os::unix::fs::symlink;

        let (directory, _sandbox) = sandbox();
        std::fs::create_dir(directory.path().join("reel")).expect("dossier");
        symlink(directory.path().join("reel"), directory.path().join("lien")).expect("lien");
        let sandbox = Sandbox::new(directory.path()).expect("sandbox");
        let written = sandbox
            .write_text("lien/sous/fichier.txt", "ok")
            .expect("écriture");
        assert!(written.starts_with(sandbox.root()));
        assert_eq!(
            std::fs::read_to_string(directory.path().join("reel/sous/fichier.txt")).expect("lu"),
            "ok"
        );
    }

    #[test]
    fn binds_extra_roots_in_the_shell() {
        let (directory, _sandbox) = sandbox();
        let extra = tempfile::tempdir().expect("racine supplémentaire");
        let sandbox = Sandbox::with_extra_roots(directory.path(), [extra.path()]).expect("sandbox");
        let command = sandbox.sandboxed_shell("echo ok", false);
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        let extra_path = extra.path().to_string_lossy().into_owned();
        let bind_index = args
            .windows(3)
            .position(|pair| pair[0] == "--bind" && pair[1] == extra_path && pair[2] == extra_path)
            .expect("extra root monté");
        let tmpfs_index = args
            .iter()
            .position(|arg| arg == "--tmpfs")
            .expect("tmpfs /tmp");
        assert!(tmpfs_index < bind_index);
        assert!(args
            .windows(3)
            .any(|pair| pair[0] == "--chdir" && pair[1] == sandbox.root().to_string_lossy()));
    }

    #[test]
    fn ignores_invalid_extra_roots() {
        let (directory, _sandbox) = sandbox();
        let sandbox =
            Sandbox::with_extra_roots(directory.path(), [Path::new("/chemin/qui/n/existe/pas")])
                .expect("sandbox");
        let command = sandbox.sandboxed_shell("echo ok", false);
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(!args.iter().any(|arg| arg == "/chemin/qui/n/existe/pas"));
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
