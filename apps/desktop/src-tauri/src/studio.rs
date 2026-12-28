//! Studio Git & fichiers (M12).
//!
//! Ce module concentre la logique testable du Studio : exploration bornée au
//! dossier de travail, lecture de fichiers (texte / image / binaire), écriture
//! contrôlée via le bac à sable existant, et lecture Git en lecture seule.
//! Les actions d'écriture Git (stash, application de hunk) exigent une
//! approbation explicite transmise par l'UI et vérifiée ici.
//!
//! Aucune commande n'utilise de shell : `git` est invoqué avec une liste
//! d'arguments fixes et un chemin passé séparément (`-C <dir>`), ce qui exclut
//! toute injection. Chaque commande Git est bornée par un délai d'expiration.

use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, UNIX_EPOCH};

use base64::Engine;
use glm_tools::security::is_sensitive_path;
use serde::{Deserialize, Serialize};

use crate::commands_settings::WORKING_DIR_KEY;
use crate::state::AppState;

/// Taille maximale d'un fichier texte ouvert dans l'éditeur (2 Mio).
pub const MAX_TEXT_BYTES: u64 = 2 * 1024 * 1024;
/// Taille maximale d'une image prévisualisée (8 Mio).
pub const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
/// Entrées maximum renvoyées pour un dossier.
pub const MAX_ENTRIES: usize = 500;
/// Résultats maximum d'une recherche de fichier.
pub const MAX_SEARCH_HITS: usize = 200;
/// Profondeur maximale d'exploration pour la recherche.
pub const MAX_SEARCH_DEPTH: usize = 12;
/// Limites de la recherche/remplacement de contenu.
pub const MAX_CONTENT_MATCHES: usize = 500;
pub const MAX_CONTENT_FILE_BYTES: u64 = 1_500_000;
pub const MAX_CONTENT_FILES: usize = 3_000;
/// Délai d'expiration de toute commande Git (15 s).
pub const GIT_TIMEOUT: Duration = Duration::from_secs(15);
/// Taille maximale d'un diff renvoyé à l'UI (512 Kio).
pub const MAX_DIFF_BYTES: usize = 512 * 1024;

const BINARY_SNIFF_BYTES: usize = 8192;
const IGNORED_DIRS: [&str; 9] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    ".turbo",
];

fn mtime_ms(metadata: &std::fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn ignored_dir(name: &str) -> bool {
    IGNORED_DIRS.contains(&name)
}

/// Extension normalisée (minuscules) d'un chemin.
fn extension(path: &Path) -> String {
    path.extension()
        .map(|value| value.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_image_extension(path: &Path) -> bool {
    matches!(
        extension(path).as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "svg" | "avif"
    )
}

fn image_mime(path: &Path) -> &'static str {
    match extension(path).as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        _ => "application/octet-stream",
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioEntry {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioList {
    pub root: String,
    pub path: String,
    pub entries: Vec<StudioEntry>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioSearchHit {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioSearch {
    pub query: String,
    pub hits: Vec<StudioSearchHit>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentSearchOptions {
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default)]
    pub regex: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioContentMatch {
    pub path: String,
    pub line: u32,
    pub column: u32,
    pub preview: String,
    pub matched: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioContentSearch {
    pub query: String,
    pub matches: Vec<StudioContentMatch>,
    pub files_scanned: u32,
    pub files_matched: u32,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioReplaceResult {
    pub files: Vec<String>,
    pub replacements: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    /// `text`, `image` ou `binary`.
    pub kind: String,
    pub text: Option<String>,
    pub data_url: Option<String>,
    pub truncated: bool,
    pub language: String,
    pub mtime: i64,
    pub is_secret: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioSaveResult {
    pub path: String,
    pub size: u64,
    pub mtime: i64,
}

/// Racine du Studio : le dossier de travail validé (ou le domicile).
#[derive(Debug, Clone)]
pub struct Workspace {
    root: PathBuf,
}

impl Workspace {
    /// Ouvre le dossier de travail configuré, avec repli sur `$HOME`.
    pub fn open(state: &AppState) -> Result<Self, String> {
        let configured = state
            .db
            .get_setting(WORKING_DIR_KEY)
            .ok()
            .flatten()
            .filter(|value| !value.trim().is_empty());
        let root = match configured {
            Some(directory) => PathBuf::from(directory),
            None => std::env::var_os("HOME")
                .map(PathBuf::from)
                .ok_or("Dossier de travail et HOME introuvables.")?,
        };
        Self::new(&root)
    }

    /// Construit un espace de travail à partir d'un chemin existant.
    pub fn new(root: impl AsRef<Path>) -> Result<Self, String> {
        let root = std::fs::canonicalize(root.as_ref())
            .map_err(|error| format!("Dossier de travail introuvable : {error}"))?;
        if !root.is_dir() {
            return Err(format!(
                "Le dossier de travail n'est pas un répertoire : {}",
                root.display()
            ));
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Chemin relatif affichable, séparateurs `/`.
    pub fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .map(|value| value.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"))
    }

    /// Résout un chemin relatif sous la racine, en refusant :
    /// les chemins absolus, `..`, le dossier `.git`, les secrets et les liens
    /// symboliques qui sortiraient du périmètre.
    pub fn resolve(&self, relative: &str) -> Result<PathBuf, String> {
        let trimmed = relative.trim();
        if trimmed.is_empty() || trimmed == "." {
            return Ok(self.root.clone());
        }
        if is_sensitive_path(trimmed) {
            return Err(format!(
                "Fichier sensible protégé : accès interdit ({trimmed})."
            ));
        }
        let raw = Path::new(trimmed);
        if raw.is_absolute() {
            return Err(
                "Chemin absolu refusé : utilisez un chemin relatif au dossier de travail.".into(),
            );
        }
        for component in raw.components() {
            match component {
                Component::Normal(value) => {
                    let name = value.to_string_lossy();
                    if name == ".git" {
                        return Err("Le dossier .git n'est pas accessible depuis le Studio.".into());
                    }
                }
                Component::CurDir => {}
                _ => {
                    return Err(format!(
                        "Chemin hors du dossier de travail refusé : {trimmed}"
                    ))
                }
            }
        }
        let joined = self.root.join(raw);

        // Vérifie les liens symboliques, y compris pour un fichier à créer ou
        // un lien pendant : on remonte au plus proche ancêtre existant, et on
        // contrôle la cible de chaque lien (sortie de racine et secrets).
        self.check_symlink_escape(&joined, trimmed, 0)?;
        Ok(joined)
    }

    fn check_symlink_escape(&self, path: &Path, trimmed: &str, depth: usize) -> Result<(), String> {
        const MAX_SYMLINK_DEPTH: usize = 40;
        if depth > MAX_SYMLINK_DEPTH {
            return Err(format!(
                "Chemin hors du dossier de travail refusé : {trimmed}"
            ));
        }
        let mut probe = path.to_path_buf();
        loop {
            match std::fs::symlink_metadata(&probe) {
                Ok(metadata) => {
                    if metadata.file_type().is_symlink() {
                        let target = std::fs::read_link(&probe)
                            .map_err(|error| format!("Chemin invalide : {error}"))?;
                        let target = if target.is_absolute() {
                            target
                        } else {
                            probe
                                .parent()
                                .unwrap_or_else(|| Path::new("/"))
                                .join(target)
                        };
                        let normalized = normalize_lexically(&target).ok_or_else(|| {
                            format!("Chemin hors du dossier de travail refusé : {trimmed}")
                        })?;
                        if !normalized.starts_with(&self.root) {
                            return Err(format!(
                                "Chemin hors du dossier de travail refusé : {trimmed}"
                            ));
                        }
                        if is_sensitive_path(&normalized.to_string_lossy()) {
                            return Err(format!(
                                "Fichier sensible protégé : accès interdit ({trimmed})."
                            ));
                        }
                        return self.check_symlink_escape(&normalized, trimmed, depth + 1);
                    }
                    let canonical = std::fs::canonicalize(&probe)
                        .map_err(|error| format!("Chemin invalide : {error}"))?;
                    if !canonical.starts_with(&self.root) {
                        return Err(format!(
                            "Chemin hors du dossier de travail refusé : {trimmed}"
                        ));
                    }
                    if is_sensitive_path(&canonical.to_string_lossy()) {
                        return Err(format!(
                            "Fichier sensible protégé : accès interdit ({trimmed})."
                        ));
                    }
                    return Ok(());
                }
                Err(_) => match probe.parent() {
                    Some(parent) if parent != probe => probe = parent.to_path_buf(),
                    _ => return Err(format!("Chemin invalide : {}", path.display())),
                },
            }
        }
    }

    /// Liste immédiatement les enfants d'un dossier (arbre paresseux).
    pub fn list_dir(&self, relative: &str) -> Result<StudioList, String> {
        let directory = self.resolve(relative)?;
        if !directory.is_dir() {
            return Err(format!("Ce n'est pas un répertoire : {relative}"));
        }
        let relative_dir = self.relative(&directory);
        let mut entries = Vec::new();
        let mut truncated = false;
        let read = std::fs::read_dir(&directory)
            .map_err(|error| format!("Lecture du dossier impossible : {error}"))?;
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == ".git" || ignored_dir(&name) || is_sensitive_path(&name) {
                continue;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            // Liens symboliques : uniquement s'ils restent dans la racine.
            let metadata = if file_type.is_symlink() {
                match std::fs::canonicalize(entry.path()) {
                    Ok(target) if target.starts_with(&self.root) => std::fs::metadata(&target),
                    _ => continue,
                }
            } else {
                entry.metadata()
            };
            let Ok(metadata) = metadata else {
                continue;
            };
            let child_relative = if relative_dir.is_empty() {
                name.clone()
            } else {
                format!("{relative_dir}/{name}")
            };
            let Some(entry_path) = self
                .resolve(&child_relative)
                .ok()
                .filter(|path| path.exists())
            else {
                continue;
            };
            entries.push(StudioEntry {
                path: self.relative(&entry_path),
                name: name.clone(),
                is_dir: metadata.is_dir(),
                size: if metadata.is_dir() { 0 } else { metadata.len() },
                hidden: name.starts_with('.'),
            });
            if entries.len() >= MAX_ENTRIES {
                truncated = true;
                break;
            }
        }
        entries.sort_by(|left, right| {
            right
                .is_dir
                .cmp(&left.is_dir)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });
        Ok(StudioList {
            root: self.root.to_string_lossy().into_owned(),
            path: relative_dir,
            entries,
            truncated,
        })
    }

    /// Recherche récursive par nom de fichier, en ignorant les dossiers de
    /// build et en masquant les secrets.
    pub fn search_files(&self, query: &str) -> Result<StudioSearch, String> {
        let normalized = query.trim().to_lowercase();
        if normalized.is_empty() {
            return Ok(StudioSearch {
                query: String::new(),
                hits: Vec::new(),
                truncated: false,
            });
        }
        let mut hits = Vec::new();
        let mut truncated = false;
        self.walk_search(
            &self.root.clone(),
            &normalized,
            &mut hits,
            &mut truncated,
            0,
        );
        Ok(StudioSearch {
            query: query.trim().to_string(),
            hits,
            truncated,
        })
    }

    fn walk_search(
        &self,
        directory: &Path,
        query: &str,
        hits: &mut Vec<StudioSearchHit>,
        truncated: &mut bool,
        depth: usize,
    ) {
        if depth > MAX_SEARCH_DEPTH || *truncated {
            return;
        }
        let Ok(read) = std::fs::read_dir(directory) else {
            return;
        };
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == ".git" || ignored_dir(&name) || is_sensitive_path(&name) {
                continue;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if file_type.is_dir() {
                self.walk_search(&path, query, hits, truncated, depth + 1);
            } else if file_type.is_file() && name.to_lowercase().contains(query) {
                let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
                hits.push(StudioSearchHit {
                    path: self.relative(&path),
                    name,
                    is_dir: false,
                    size,
                });
                if hits.len() >= MAX_SEARCH_HITS {
                    *truncated = true;
                    return;
                }
            }
        }
    }

    fn content_matcher(
        query: &str,
        options: &ContentSearchOptions,
    ) -> Result<regex::Regex, String> {
        if query.trim().is_empty() {
            return Err("Terme de recherche vide.".into());
        }
        let pattern = if options.regex {
            query.to_string()
        } else {
            regex::escape(query)
        };
        regex::RegexBuilder::new(&pattern)
            .case_insensitive(!options.case_sensitive)
            .multi_line(true)
            .build()
            .map_err(|error| format!("Expression régulière invalide : {error}"))
    }

    fn collect_content_files(
        &self,
        directory: &Path,
        files: &mut Vec<PathBuf>,
        truncated: &mut bool,
        depth: usize,
    ) {
        if depth > MAX_SEARCH_DEPTH || *truncated {
            return;
        }
        let Ok(read) = std::fs::read_dir(directory) else {
            return;
        };
        let mut entries: Vec<PathBuf> = read.flatten().map(|entry| entry.path()).collect();
        entries.sort();
        for path in entries {
            if files.len() >= MAX_CONTENT_FILES {
                *truncated = true;
                return;
            }
            let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
                continue;
            };
            if name == ".git" || ignored_dir(name) || is_sensitive_path(name) {
                continue;
            }
            let Ok(file_type) = std::fs::symlink_metadata(&path).map(|meta| meta.file_type())
            else {
                continue;
            };
            if file_type.is_dir() {
                self.collect_content_files(&path, files, truncated, depth + 1);
            } else if file_type.is_file() {
                files.push(path);
            }
        }
    }

    /// Recherche le contenu des fichiers texte du dossier de travail (hors
    /// dossiers de build et fichiers sensibles).
    pub fn search_content(
        &self,
        query: &str,
        options: &ContentSearchOptions,
    ) -> Result<StudioContentSearch, String> {
        let matcher = Self::content_matcher(query, options)?;
        let mut files = Vec::new();
        let mut truncated = false;
        self.collect_content_files(&self.root, &mut files, &mut truncated, 0);
        let mut matches = Vec::new();
        let mut files_scanned = 0u32;
        let mut matched_files: std::collections::HashSet<String> = std::collections::HashSet::new();
        for path in files {
            let Ok(metadata) = std::fs::metadata(&path) else {
                continue;
            };
            if metadata.len() > MAX_CONTENT_FILE_BYTES {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if bytes.iter().take(BINARY_SNIFF_BYTES).any(|byte| *byte == 0) {
                continue;
            }
            let Ok(text) = String::from_utf8(bytes) else {
                continue;
            };
            files_scanned += 1;
            let relative = self.relative(&path);
            for (index, line) in text.lines().enumerate() {
                for found in matcher.find_iter(line) {
                    matched_files.insert(relative.clone());
                    if matches.len() >= MAX_CONTENT_MATCHES {
                        truncated = true;
                        break;
                    }
                    let compact: String = line.trim().chars().take(240).collect();
                    matches.push(StudioContentMatch {
                        path: relative.clone(),
                        line: (index + 1) as u32,
                        column: (line[..found.start()].chars().count() + 1) as u32,
                        preview: compact,
                        matched: found.as_str().chars().take(120).collect(),
                    });
                }
                if truncated {
                    break;
                }
            }
            if truncated {
                break;
            }
        }
        Ok(StudioContentSearch {
            query: query.trim().to_string(),
            matches,
            files_scanned,
            files_matched: matched_files.len() as u32,
            truncated,
        })
    }

    /// Remplace dans les fichiers indiqués (issus de la recherche), après
    /// approbation explicite.
    pub fn replace_content(
        &self,
        query: &str,
        replacement: &str,
        options: &ContentSearchOptions,
        paths: &[String],
        approved: bool,
    ) -> Result<StudioReplaceResult, String> {
        if !approved {
            return Err(
                "Approbation explicite requise pour remplacer le contenu des fichiers.".into(),
            );
        }
        let matcher = Self::content_matcher(query, options)?;
        let mut changed = Vec::new();
        let mut replacements = 0u32;
        let mut seen = std::collections::HashSet::new();
        for relative in paths.iter().take(MAX_CONTENT_FILES) {
            let relative = relative.trim();
            if relative.is_empty() || !seen.insert(relative.to_string()) {
                continue;
            }
            let path = self.resolve(relative)?;
            let metadata = std::fs::metadata(&path)
                .map_err(|error| format!("Fichier introuvable ({relative}) : {error}"))?;
            if !metadata.is_file() || metadata.len() > MAX_CONTENT_FILE_BYTES {
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .map_err(|error| format!("Lecture impossible ({relative}) : {error}"))?;
            let count = matcher.find_iter(&text).count();
            if count == 0 {
                continue;
            }
            let updated = matcher.replace_all(&text, replacement).into_owned();
            if updated == text {
                continue;
            }
            std::fs::write(&path, updated)
                .map_err(|error| format!("Écriture impossible ({relative}) : {error}"))?;
            replacements += count as u32;
            changed.push(self.relative(&path));
        }
        Ok(StudioReplaceResult {
            files: changed,
            replacements,
        })
    }

    /// Lit un fichier : texte, image (data URL) ou binaire.    /// Lit un fichier : texte, image (data URL) ou binaire.
    pub fn read_file(&self, relative: &str) -> Result<StudioFile, String> {
        let path = self.resolve(relative)?;
        let metadata =
            std::fs::metadata(&path).map_err(|error| format!("Fichier introuvable : {error}"))?;
        if metadata.is_dir() {
            return Err("Ce chemin est un dossier.".into());
        }
        let base = StudioFile {
            path: self.relative(&path),
            name: path
                .file_name()
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_default(),
            size: metadata.len(),
            kind: "text".into(),
            text: None,
            data_url: None,
            truncated: false,
            language: extension(&path),
            mtime: mtime_ms(&metadata),
            is_secret: false,
        };

        if is_image_extension(&path) {
            let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
            let truncated = bytes.len() as u64 > MAX_IMAGE_BYTES;
            let slice = if truncated {
                &bytes[..MAX_IMAGE_BYTES as usize]
            } else {
                &bytes
            };
            let encoded = base64::engine::general_purpose::STANDARD.encode(slice);
            return Ok(StudioFile {
                kind: "image".into(),
                data_url: Some(format!("data:{};base64,{encoded}", image_mime(&path))),
                truncated,
                ..base
            });
        }

        let mut bytes = Vec::new();
        let mut file = std::fs::File::open(&path).map_err(|error| error.to_string())?;
        use std::io::Read;
        // On lit un octet de plus pour détecter la troncature.
        (&mut file)
            .take(MAX_TEXT_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        let truncated = bytes.len() as u64 > MAX_TEXT_BYTES;
        if truncated {
            bytes.truncate(MAX_TEXT_BYTES as usize);
        }
        let sniff = &bytes[..bytes.len().min(BINARY_SNIFF_BYTES)];
        let binary = sniff.contains(&0)
            || sniff.iter().any(|byte| {
                // Contrôles C0 indésirables hors tabulation, saut de ligne et CR.
                *byte < 0x09 || (0x0e..0x20).contains(byte)
            });
        match String::from_utf8(bytes) {
            Ok(text) if !binary => Ok(StudioFile {
                text: Some(text),
                truncated,
                ..base
            }),
            _ => Ok(StudioFile {
                kind: "binary".into(),
                truncated,
                ..base
            }),
        }
    }

    /// Enregistre un fichier texte après approbation explicite.
    ///
    /// L'écriture passe par `Sandbox::write_text` (même confinement que
    /// l'outil `write_file`) et refuse un fichier modifié depuis la lecture.
    pub fn save_text(
        &self,
        state: &AppState,
        relative: &str,
        content: &str,
        expected_mtime: i64,
        approved: bool,
    ) -> Result<StudioSaveResult, String> {
        if !approved {
            return Err("Approbation explicite requise pour enregistrer le fichier.".into());
        }
        if content.len() > MAX_TEXT_BYTES as usize {
            return Err("Contenu trop volumineux pour une sauvegarde (max 2 Mio).".into());
        }
        let path = self.resolve(relative)?;
        if path.is_dir() {
            return Err("Impossible d'écrire dans un dossier.".into());
        }
        if path.exists() {
            let metadata = std::fs::metadata(&path).map_err(|error| error.to_string())?;
            if expected_mtime <= 0 {
                return Err(
                    "Ce fichier existe déjà : ouvrez-le dans le Studio avant de l'écraser.".into(),
                );
            }
            if mtime_ms(&metadata) != expected_mtime {
                return Err(
                    "Le fichier a changé sur le disque depuis son ouverture. Rouvrez-le avant d'enregistrer."
                        .into(),
                );
            }
        }
        let sandbox = crate::tools::sandbox_for(state)?;
        sandbox
            .write_text(&path.to_string_lossy(), content)
            .map_err(|error| format!("Écriture refusée : {error}"))?;
        let metadata = std::fs::metadata(&path).map_err(|error| error.to_string())?;
        Ok(StudioSaveResult {
            path: self.relative(&path),
            size: metadata.len(),
            mtime: mtime_ms(&metadata),
        })
    }

    /// Applique (ou annule) un hunk de diff sur un fichier du dossier de
    /// travail. Vérifie que le contenu attendu est bien présent avant toute
    /// écriture ; refuse un emplacement ambigu.
    pub fn apply_hunk(
        &self,
        state: &AppState,
        request: &HunkRequest,
    ) -> Result<HunkApplyResult, String> {
        if !request.approved {
            return Err("Approbation explicite requise pour appliquer un hunk.".into());
        }
        let path = self.resolve(&request.path)?;
        if !path.is_file() {
            return Err(format!("Fichier introuvable : {}", request.path));
        }
        let sandbox = crate::tools::sandbox_for(state)?;
        let text = sandbox
            .read_text(&path.to_string_lossy())
            .map_err(|error| format!("Lecture refusée : {error}"))?;

        // Conserve le style de fin de fichier (avec ou sans saut final).
        let ends_with_newline = text.ends_with('\n');
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        let (expected, replacement, start) = match request.direction {
            HunkDirection::Apply => (&request.old_lines, &request.new_lines, request.old_start),
            HunkDirection::Revert => (&request.new_lines, &request.old_lines, request.new_start),
        };
        let lines_before = lines.len();
        let range = locate_range(&lines, expected, start)?;
        if replacement.is_empty() {
            lines.drain(range);
        } else {
            lines.splice(range, replacement.iter().cloned());
        }
        let mut updated = lines.join("\n");
        if ends_with_newline {
            updated.push('\n');
        }
        sandbox
            .write_text(&path.to_string_lossy(), &updated)
            .map_err(|error| format!("Écriture refusée : {error}"))?;
        Ok(HunkApplyResult {
            path: self.relative(&path),
            applied: true,
            mode: match request.direction {
                HunkDirection::Apply => "apply".into(),
                HunkDirection::Revert => "revert".into(),
            },
            lines_before,
            lines_after: lines.len(),
        })
    }
}

/// Localise la plage attendue dans le fichier : d'abord à la position du
/// hunk, puis dans une fenêtre raisonnable, et refuse toute ambiguïté.
fn locate_range(
    lines: &[String],
    expected: &[String],
    start_hint: usize,
) -> Result<std::ops::Range<usize>, String> {
    if expected.is_empty() {
        // Insertion pure : la position du hunk suffit.
        let index = start_hint.saturating_sub(1).min(lines.len());
        return Ok(index..index);
    }
    let matches = |index: usize| -> bool {
        index + expected.len() <= lines.len()
            && lines[index..index + expected.len()] == expected[..]
    };
    let hint = start_hint.saturating_sub(1);
    if matches(hint) {
        return Ok(hint..hint + expected.len());
    }
    let window = 200usize;
    let low = hint.saturating_sub(window);
    let high = (hint + window).min(lines.len());
    let found: Vec<usize> = (low..high).filter(|index| matches(*index)).collect();
    match found.as_slice() {
        [] => Err("Le fichier ne correspond plus au diff : rouvrez-le et actualisez.".into()),
        [single] => Ok(*single..*single + expected.len()),
        _ => Err("Hunk ambigu : le contenu attendu apparaît plusieurs fois.".into()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HunkDirection {
    Apply,
    Revert,
}

#[derive(Debug, Clone)]
pub struct HunkRequest {
    pub path: String,
    pub old_start: usize,
    pub new_start: usize,
    pub old_lines: Vec<String>,
    pub new_lines: Vec<String>,
    pub direction: HunkDirection,
    pub approved: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HunkApplyResult {
    pub path: String,
    pub applied: bool,
    pub mode: String,
    pub lines_before: usize,
    pub lines_after: usize,
}

/* ------------------------------------------------------------------ */
/* Git — lecture seule bornée au dossier de travail                    */
/* ------------------------------------------------------------------ */

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitFileStatus {
    pub path: String,
    pub index: String,
    pub worktree: String,
    pub staged: bool,
    pub untracked: bool,
    pub conflicted: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStatusView {
    pub is_repo: bool,
    pub branch: String,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<GitFileStatus>,
    pub clean: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommit {
    pub hash: String,
    pub short: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub date: String,
    pub refs: String,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitLogView {
    pub is_repo: bool,
    pub graph: String,
    pub commits: Vec<GitCommit>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommitResult {
    pub hash: String,
    pub short: String,
    pub subject: String,
    pub branch: String,
    pub amended: bool,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBranch {
    pub name: String,
    pub current: bool,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub remote: bool,
    pub head: String,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBranchesView {
    pub is_repo: bool,
    pub current: String,
    pub branches: Vec<GitBranch>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBlameLine {
    pub line: u32,
    pub sha: String,
    pub short: String,
    pub author: String,
    pub date: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBlameView {
    pub is_repo: bool,
    pub path: String,
    pub lines: Vec<GitBlameLine>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStash {
    pub index: u32,
    pub name: String,
    pub branch: String,
    pub date: String,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStashView {
    pub is_repo: bool,
    pub stashes: Vec<GitStash>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitDiffView {
    pub is_repo: bool,
    pub staged: bool,
    pub path: Option<String>,
    pub text: String,
    pub files: Vec<String>,
}

/// Exécute `git` sans shell, avec un délai d'expiration et un environnement
/// minimal (aucun secret hérité du processus parent).
pub async fn run_git(directory: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = tokio::process::Command::new("git");
    command
        .arg("-C")
        .arg(directory)
        .arg("-c")
        .arg("core.quotePath=false")
        .args(args)
        .env_clear()
        .env(
            "PATH",
            std::env::var("PATH").unwrap_or_else(|_| "/usr/local/bin:/usr/bin:/bin".into()),
        )
        .env("HOME", std::env::var("HOME").unwrap_or_default())
        .env("LANG", "C.UTF-8")
        .env("LC_ALL", "C.UTF-8")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_PAGER", "cat")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let output = tokio::time::timeout(GIT_TIMEOUT, command.output())
        .await
        .map_err(|_| "Git interrompu après 15 s (timeout).".to_string())?
        .map_err(|error| format!("Git indisponible : {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Err(if stderr.is_empty() { stdout } else { stderr });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Nettoie une sortie Git des séparateurs internes.
fn clean_text(value: &str) -> String {
    value
        .replace('\u{1e}', "")
        .replace('\u{1f}', " ")
        .trim_end()
        .to_string()
}

/// Analyse `git status --porcelain=v1 --branch`.
pub fn parse_status(text: &str) -> GitStatusView {
    let mut branch = String::new();
    let mut ahead = 0;
    let mut behind = 0;
    let mut files = Vec::new();
    for line in text.lines() {
        if let Some(header) = line.strip_prefix("## ") {
            let (name, tracking) = match header.split_once(" [") {
                Some((name, rest)) => (name, Some(rest.trim_end_matches(']'))),
                None => (header, None),
            };
            branch = name
                .split("...")
                .next()
                .unwrap_or(name)
                .replace("No commits yet on ", "")
                .trim()
                .to_string();
            if let Some(tracking) = tracking {
                for part in tracking.split(',') {
                    let part = part.trim();
                    if let Some(value) = part.strip_prefix("ahead ") {
                        ahead = value.parse().unwrap_or(0);
                    } else if let Some(value) = part.strip_prefix("behind ") {
                        behind = value.parse().unwrap_or(0);
                    }
                }
            }
            continue;
        }
        if line.len() < 4 {
            continue;
        }
        let index = line.chars().next().unwrap_or(' ').to_string();
        let worktree = line.chars().nth(1).unwrap_or(' ').to_string();
        let mut path = line[3..].to_string();
        // Les renommages sont affichés « ancien -> nouveau ».
        if let Some((_, target)) = path.rsplit_once(" -> ") {
            path = target.to_string();
        }
        if is_sensitive_path(&path) {
            continue;
        }
        let untracked = index == "?" && worktree == "?";
        let conflicted = matches!(index.as_str(), "U")
            || matches!(worktree.as_str(), "U")
            || (index == "A" && worktree == "A")
            || (index == "D" && worktree == "D");
        files.push(GitFileStatus {
            path,
            staged: index != " " && index != "?",
            index,
            worktree,
            untracked,
            conflicted,
        });
    }
    GitStatusView {
        is_repo: true,
        branch,
        ahead,
        behind,
        clean: files.is_empty(),
        files,
    }
}

/// Analyse la sortie de `git log --graph` avec le format du Studio.
pub fn parse_log(text: &str) -> (String, Vec<GitCommit>) {
    let mut commits = Vec::new();
    let mut graph_lines = Vec::new();
    for line in text.lines() {
        let Some(marker) = line.find('\u{1f}') else {
            graph_lines.push(clean_text(line));
            continue;
        };
        let prefix = &line[..marker];
        let fields: Vec<&str> = line[marker + 1..].split('\u{1f}').collect();
        if fields.len() < 7 {
            graph_lines.push(clean_text(line));
            continue;
        }
        let commit = GitCommit {
            hash: fields[0].to_string(),
            short: fields[1].to_string(),
            parents: fields[2].split_whitespace().map(str::to_string).collect(),
            author: fields[3].to_string(),
            email: fields[4].to_string(),
            date: fields[5].to_string(),
            refs: fields[6].trim().to_string(),
            subject: fields
                .get(7)
                .map(|value| value.to_string())
                .unwrap_or_default(),
        };
        let mut display = format!("{prefix} {} {}", commit.short, commit.subject);
        if !commit.refs.is_empty() {
            display = format!(
                "{prefix} {} ({}) {}",
                commit.short, commit.refs, commit.subject
            );
        }
        graph_lines.push(display.trim_end().to_string());
        commits.push(commit);
    }
    (graph_lines.join("\n"), commits)
}

/// Analyse `git for-each-ref` (branches locales et distantes).
pub fn parse_branches(text: &str) -> Vec<GitBranch> {
    let mut branches = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\0').collect();
        if fields.len() < 6 {
            continue;
        }
        let name = fields[0].trim();
        if name.is_empty() {
            continue;
        }
        let (ahead, behind) = parse_track(fields[3]);
        branches.push(GitBranch {
            name: name.to_string(),
            current: fields[1].trim() == "*",
            upstream: Some(fields[2].trim().to_string()).filter(|value| !value.is_empty()),
            ahead,
            behind,
            remote: name.starts_with("remotes/"),
            head: fields[4].trim().to_string(),
            subject: fields[5].trim().to_string(),
        });
    }
    branches.sort_by(|left, right| {
        right
            .current
            .cmp(&left.current)
            .then_with(|| left.name.cmp(&right.name))
    });
    branches
}

fn parse_track(text: &str) -> (u32, u32) {
    let mut ahead = 0;
    let mut behind = 0;
    for part in text.split(',') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix("ahead ") {
            ahead = value.parse().unwrap_or(0);
        } else if let Some(value) = part.strip_prefix("behind ") {
            behind = value.parse().unwrap_or(0);
        }
    }
    (ahead, behind)
}

/// Analyse `git blame --line-porcelain`.
pub fn parse_blame(text: &str) -> Vec<GitBlameLine> {
    let mut lines = Vec::new();
    let mut pending: Option<(String, u32, String, String)> = None;
    for line in text.lines() {
        if !line.starts_with('\t') {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() >= 3
                && fields[0].len() >= 7
                && fields[0]
                    .chars()
                    .all(|character| character.is_ascii_hexdigit())
            {
                // Nouvelle entrée : sha, ligne d'origine, ligne finale.
                pending = Some((
                    fields[0].to_string(),
                    fields[2].parse::<u32>().unwrap_or(0),
                    String::new(),
                    String::new(),
                ));
            } else if let Some(rest) = line.strip_prefix("author ") {
                if let Some((_, _, author, _)) = pending.as_mut() {
                    *author = rest.trim().to_string();
                }
            } else if let Some(rest) = line.strip_prefix("author-time ") {
                if let Some((_, _, _, date)) = pending.as_mut() {
                    *date = rest
                        .trim()
                        .parse::<i64>()
                        .ok()
                        .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
                        .map(|time| time.format("%Y-%m-%d").to_string())
                        .unwrap_or_else(|| rest.trim().to_string());
                }
            }
            continue;
        }
        let content = line[1..].to_string();
        if let Some((sha, final_line, author, date)) = pending.take() {
            lines.push(GitBlameLine {
                line: final_line,
                short: sha.chars().take(7).collect(),
                sha,
                author,
                date,
                text: content,
            });
        }
    }
    lines
}

/// Analyse `git stash list`.
pub fn parse_stash(text: &str) -> Vec<GitStash> {
    let mut stashes = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\u{1f}').collect();
        if fields.len() < 3 {
            continue;
        }
        let reference = fields[0].trim();
        let index = reference
            .trim_start_matches("stash@{")
            .trim_end_matches('}')
            .parse::<u32>()
            .unwrap_or(0);
        let subject = fields[1].trim().to_string();
        // « WIP on main: 1a2b3c sujet » ou « On main: message ».
        let branch = subject
            .strip_prefix("WIP on ")
            .or_else(|| subject.strip_prefix("On "))
            .and_then(|rest| rest.split(':').next())
            .unwrap_or("")
            .trim()
            .to_string();
        stashes.push(GitStash {
            index,
            name: reference.to_string(),
            branch,
            date: fields[2].trim().to_string(),
            subject,
        });
    }
    stashes
}

/// Analyse les chemins d'un diff unifié.
pub fn diff_files(text: &str) -> Vec<String> {
    let mut files = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            // « a/chemin b/chemin »
            if let Some(index) = rest.rfind(" b/") {
                let path = rest[index + 3..].to_string();
                if !files.contains(&path) {
                    files.push(path);
                }
            }
        }
    }
    files
}

/// Retire du diff toute section dont le fichier est sensible (`.env`, `.ssh`,
/// clés…), pour ne jamais exposer un secret à l'UI.
pub fn filter_sensitive_diff(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut skipping = false;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let target = rest
                .rfind(" b/")
                .map(|index| &rest[index + 3..])
                .unwrap_or(rest);
            skipping = is_sensitive_path(target);
        }
        if !skipping {
            output.push_str(line);
            output.push('\n');
        }
    }
    output
}

/// Tronque un diff à `MAX_DIFF_BYTES` sur une frontière de ligne.
fn truncate_diff(text: String) -> String {
    if text.len() <= MAX_DIFF_BYTES {
        return text;
    }
    let mut cut = MAX_DIFF_BYTES;
    while cut > 0 && !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let mut sliced = text[..cut].to_string();
    if let Some(index) = sliced.rfind('\n') {
        sliced.truncate(index + 1);
    }
    sliced.push_str("\n… diff tronqué (512 Kio) …\n");
    sliced
}

/// Vrai si le dossier de travail est lui-même la racine du dépôt Git.
///
/// Le Studio refuse un sous-dossier : les chemins renvoyés par Git seraient
/// relatifs à la racine du dépôt, donc hors du périmètre validé par
/// `Workspace::resolve`.
pub async fn is_repo_root(workspace: &Workspace) -> bool {
    match run_git(workspace.root(), &["rev-parse", "--show-toplevel"]).await {
        Ok(text) => std::fs::canonicalize(text.trim())
            .map(|top| top == workspace.root())
            .unwrap_or(false),
        Err(_) => false,
    }
}

fn sanitize_git_path(workspace: &Workspace, path: &str) -> Result<String, String> {
    let resolved = workspace.resolve(path)?;
    if !resolved.is_file() {
        return Err(format!("Fichier introuvable : {path}"));
    }
    Ok(workspace.relative(&resolved))
}

pub async fn status_view(workspace: &Workspace) -> Result<GitStatusView, String> {
    let text = run_git(
        workspace.root(),
        &[
            "status",
            "--porcelain=v1",
            "--branch",
            "--untracked-files=all",
        ],
    )
    .await?;
    Ok(parse_status(&text))
}

pub async fn log_view(workspace: &Workspace) -> Result<GitLogView, String> {
    let text = run_git(
        workspace.root(),
        &[
            "log",
            "--all",
            "--graph",
            "--decorate=short",
            "-n",
            "80",
            "--pretty=format:%x1f%H%x1f%h%x1f%P%x1f%an%x1f%ae%x1f%aI%x1f%D%x1f%s",
        ],
    )
    .await?;
    let (graph, commits) = parse_log(&text);
    Ok(GitLogView {
        is_repo: true,
        graph,
        commits,
    })
}

pub async fn branches_view(workspace: &Workspace) -> Result<GitBranchesView, String> {
    let text = run_git(
        workspace.root(),
        &[
            "for-each-ref",
            "--format=%(refname:short)%00%(HEAD)%00%(upstream:short)%00%(upstream:track)%00%(objectname:short)%00%(contents:subject)",
            "refs/heads",
            "refs/remotes",
        ],
    )
    .await?;
    let branches = parse_branches(&text);
    let current = branches
        .iter()
        .find(|branch| branch.current && !branch.remote)
        .map(|branch| branch.name.clone())
        .unwrap_or_default();
    Ok(GitBranchesView {
        is_repo: true,
        current,
        branches,
    })
}

pub async fn blame_view(
    workspace: &Workspace,
    relative_path: &str,
) -> Result<GitBlameView, String> {
    let path = sanitize_git_path(workspace, relative_path)?;
    let text = run_git(
        workspace.root(),
        &["blame", "--line-porcelain", "--date=short", "--", &path],
    )
    .await?;
    Ok(GitBlameView {
        is_repo: true,
        path,
        lines: parse_blame(&text),
    })
}

pub async fn stash_view(workspace: &Workspace) -> Result<GitStashView, String> {
    let text = run_git(
        workspace.root(),
        &[
            "stash",
            "list",
            "--date=short",
            "--pretty=format:%gd%x1f%gs%x1f%ad",
        ],
    )
    .await?;
    Ok(GitStashView {
        is_repo: true,
        stashes: parse_stash(&text),
    })
}

/// `git stash push` — action d'écriture soumise à approbation.
pub async fn stash_push(
    workspace: &Workspace,
    message: Option<&str>,
    approved: bool,
) -> Result<String, String> {
    if !approved {
        return Err("Approbation explicite requise pour mettre de côté des modifications.".into());
    }
    let message = message
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("glm-desktop : stash manuel");
    if message.len() > 200 {
        return Err("Message de stash trop long (max 200 caractères).".into());
    }
    run_git(workspace.root(), &["stash", "push", "-m", message])
        .await
        .map(|text| clean_text(&text))
        .map(|text| {
            if text.is_empty() {
                "Modifications mises de côté.".to_string()
            } else {
                text
            }
        })
}

/// `git stash pop` — action d'écriture soumise à approbation.
pub async fn stash_pop(
    workspace: &Workspace,
    index: u32,
    approved: bool,
) -> Result<String, String> {
    if !approved {
        return Err("Approbation explicite requise pour restaurer un stash.".into());
    }
    if index > 999 {
        return Err("Index de stash invalide.".into());
    }
    let reference = format!("stash@{{{index}}}");
    let text = run_git(workspace.root(), &["stash", "pop", &reference]).await?;
    Ok(clean_text(&text))
}

pub async fn diff_view(
    workspace: &Workspace,
    staged: bool,
    relative_path: Option<&str>,
) -> Result<GitDiffView, String> {
    let mut args: Vec<String> = vec![
        "diff".into(),
        "--no-color".into(),
        // Normalise les préfixes même si l'utilisateur a activé
        // `diff.mnemonicPrefix` dans sa configuration Git.
        "--src-prefix=a/".into(),
        "--dst-prefix=b/".into(),
    ];
    if staged {
        args.push("--cached".into());
    }
    let path = match relative_path
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(value) => {
            // Un fichier supprimé n'existe plus : `resolve` valide le chemin
            // sans exiger sa présence, Git renverra le diff correspondant.
            let resolved = workspace.resolve(value)?;
            Some(workspace.relative(&resolved))
        }
        None => None,
    };
    if let Some(path) = &path {
        args.push("--".into());
        args.push(path.clone());
    }
    let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
    let text = run_git(workspace.root(), &borrowed).await?;
    let text = filter_sensitive_diff(&text);
    let files = diff_files(&text);
    let text = truncate_diff(text);
    Ok(GitDiffView {
        is_repo: true,
        staged,
        path,
        text,
        files,
    })
}

fn validate_git_paths(workspace: &Workspace, paths: &[String]) -> Result<Vec<String>, String> {
    if paths.is_empty() {
        return Err("Aucun fichier sélectionné.".into());
    }
    if paths.len() > 500 {
        return Err("Trop de fichiers sélectionnés pour une seule opération Git.".into());
    }
    let mut cleaned = Vec::with_capacity(paths.len());
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if is_sensitive_path(trimmed) {
            return Err(format!(
                "Fichier sensible refusé dans une opération Git : {trimmed}"
            ));
        }
        let resolved = workspace.resolve(trimmed)?;
        let relative = workspace.relative(&resolved);
        if relative.is_empty() || relative == "." {
            return Err("Chemin Git invalide.".into());
        }
        if !cleaned.contains(&relative) {
            cleaned.push(relative);
        }
    }
    if cleaned.is_empty() {
        return Err("Aucun fichier sélectionné.".into());
    }
    Ok(cleaned)
}

/// Indexe ou désindexe des fichiers du dossier de travail (approbation requise).
pub async fn stage_paths(
    workspace: &Workspace,
    paths: &[String],
    stage: bool,
    approved: bool,
) -> Result<GitStatusView, String> {
    if !approved {
        return Err(if stage {
            "Approbation explicite requise pour indexer des fichiers.".into()
        } else {
            "Approbation explicite requise pour désindexer des fichiers.".into()
        });
    }
    if !is_repo_root(workspace).await {
        return Err("Le dossier de travail n'est pas la racine d'un dépôt Git.".into());
    }
    let cleaned = validate_git_paths(workspace, paths)?;
    if stage {
        let mut args: Vec<&str> = vec!["add", "-A", "--"];
        args.extend(cleaned.iter().map(String::as_str));
        run_git(workspace.root(), &args).await?;
    } else {
        let mut args: Vec<&str> = vec!["restore", "--staged", "--"];
        args.extend(cleaned.iter().map(String::as_str));
        if let Err(error) = run_git(workspace.root(), &args).await {
            // Dépôt sans HEAD : `git restore --staged` échoue, on retire de l'index.
            if error.contains("HEAD") || error.contains("ambiguous argument") {
                let mut fallback: Vec<&str> = vec!["rm", "--cached", "-q", "--"];
                fallback.extend(cleaned.iter().map(String::as_str));
                run_git(workspace.root(), &fallback).await?;
            } else {
                return Err(error);
            }
        }
    }
    status_view(workspace).await
}

async fn staged_files(workspace: &Workspace) -> Result<Vec<String>, String> {
    let text = run_git(workspace.root(), &["diff", "--cached", "--name-only", "-z"]).await?;
    Ok(text
        .split('\0')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .collect())
}

/// Crée un commit supervisé (jamais de push) : fichiers sensibles et conflits
/// refusés, hooks Git exécutés normalement, erreurs remontées telles quelles.
pub async fn commit(
    workspace: &Workspace,
    message: &str,
    amend: bool,
    approved: bool,
) -> Result<GitCommitResult, String> {
    if !approved {
        return Err("Approbation explicite requise pour créer un commit.".into());
    }
    if !is_repo_root(workspace).await {
        return Err("Le dossier de travail n'est pas la racine d'un dépôt Git.".into());
    }
    let message = message.trim();
    if message.is_empty() {
        return Err("Le message de commit est obligatoire.".into());
    }
    if message.chars().count() > 5_000 {
        return Err("Message de commit trop long (5 000 caractères maximum).".into());
    }
    let conflicts = run_git(
        workspace.root(),
        &["diff", "--name-only", "--diff-filter=U"],
    )
    .await?;
    if !conflicts.trim().is_empty() {
        return Err(format!(
            "Conflits non résolus : {}",
            conflicts.lines().take(8).collect::<Vec<_>>().join(", ")
        ));
    }
    let files = staged_files(workspace).await?;
    for file in &files {
        if is_sensitive_path(file) {
            return Err(format!(
                "Fichier sensible indexé refusé : {file}. Désindexez-le avant de committer."
            ));
        }
    }
    if files.is_empty() && !amend {
        return Err("Aucune modification indexée : sélectionnez au moins un fichier.".into());
    }
    let mut args: Vec<&str> = vec!["commit"];
    if amend {
        args.push("--amend");
    }
    args.extend(["-m", message]);
    run_git(workspace.root(), &args).await?;
    let hash = run_git(workspace.root(), &["rev-parse", "HEAD"])
        .await?
        .trim()
        .to_string();
    let short = run_git(workspace.root(), &["rev-parse", "--short", "HEAD"])
        .await?
        .trim()
        .to_string();
    let subject = run_git(workspace.root(), &["log", "-1", "--pretty=%s"])
        .await?
        .trim()
        .to_string();
    let status = status_view(workspace).await?;
    Ok(GitCommitResult {
        hash,
        short,
        subject,
        branch: status.branch,
        amended: amend,
        files,
    })
}

fn normalize_lexically(path: &Path) -> Option<PathBuf> {
    let mut output = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) => output.push(component.as_os_str()),
            Component::RootDir => output.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !output.pop() {
                    return None;
                }
            }
            Component::Normal(part) => output.push(part),
        }
    }
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_memory::Db;

    fn temp_workspace() -> (tempfile::TempDir, Workspace) {
        let directory = tempfile::tempdir().expect("dossier");
        let workspace = Workspace::new(directory.path()).expect("espace");
        (directory, workspace)
    }

    fn state_for(directory: &Path) -> AppState {
        let state = AppState::new(Db::open_in_memory().expect("base"));
        state
            .db
            .set_setting(WORKING_DIR_KEY, &directory.to_string_lossy())
            .expect("réglage");
        state
    }

    #[test]
    fn resolve_refuses_escapes_secrets_and_absolute_paths() {
        let (directory, workspace) = temp_workspace();
        std::fs::create_dir_all(directory.path().join(".ssh")).expect("dossier");
        std::fs::write(directory.path().join(".env"), "TOKEN=1").expect("fichier");
        std::fs::write(directory.path().join("ok.txt"), "ok").expect("fichier");

        assert!(workspace.resolve("../secret").is_err());
        assert!(workspace.resolve("a/../../secret").is_err());
        assert!(workspace.resolve("/etc/passwd").is_err());
        assert!(workspace.resolve(".env").is_err());
        assert!(workspace.resolve(".ssh/config").is_err());
        assert!(workspace.resolve(".git/config").is_err());
        assert!(workspace.resolve("ok.txt").is_ok());
    }

    #[test]
    fn resolve_refuses_symlinks_escaping_or_targeting_secrets() {
        use std::os::unix::fs::symlink;

        let (directory, workspace) = temp_workspace();
        let outside = tempfile::tempdir().expect("hors périmètre");
        std::fs::write(outside.path().join("secret.txt"), "hors").expect("secret");
        std::fs::write(directory.path().join(".env"), "TOKEN=1").expect("env");
        std::fs::write(directory.path().join("ok.txt"), "ok").expect("ok");
        symlink(outside.path(), directory.path().join("dossier-lien")).expect("lien dossier");
        symlink(
            outside.path().join("secret.txt"),
            directory.path().join("fichier-lien"),
        )
        .expect("lien fichier");
        symlink(
            directory.path().join(".env"),
            directory.path().join("lien-env"),
        )
        .expect("lien env");
        symlink(
            outside.path().join("absent.txt"),
            directory.path().join("lien-pendant"),
        )
        .expect("lien pendant");
        symlink(
            directory.path().join("ok.txt"),
            directory.path().join("ok-lien"),
        )
        .expect("lien ok");

        assert!(workspace
            .resolve("dossier-lien/nouveau/fichier.txt")
            .is_err());
        assert!(workspace.resolve("fichier-lien").is_err());
        assert!(workspace.resolve("lien-env").is_err());
        assert!(workspace.resolve("lien-pendant").is_err());
        assert!(workspace.resolve("ok-lien").is_ok());
    }

    #[test]
    fn list_dir_masks_secrets_and_build_directories() {
        let (directory, workspace) = temp_workspace();
        std::fs::create_dir_all(directory.path().join("src")).expect("dossier");
        std::fs::create_dir_all(directory.path().join(".git")).expect("dossier");
        std::fs::create_dir_all(directory.path().join("node_modules/pkg")).expect("dossier");
        std::fs::create_dir_all(directory.path().join(".ssh")).expect("dossier");
        std::fs::write(directory.path().join("src/main.rs"), "fn main() {}\n").expect("fichier");
        std::fs::write(directory.path().join(".env"), "TOKEN=1").expect("fichier");
        std::fs::write(directory.path().join(".gitignore"), "target\n").expect("fichier");

        let list = workspace.list_dir("").expect("liste");
        let names: Vec<&str> = list
            .entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert!(names.contains(&"src"));
        assert!(names.contains(&".gitignore"));
        assert!(!names.contains(&".git"));
        assert!(!names.contains(&"node_modules"));
        assert!(!names.contains(&".ssh"));
        assert!(!names.contains(&".env"));
        // Les dossiers passent avant les fichiers.
        assert_eq!(names.first(), Some(&"src"));
    }

    #[test]
    fn read_file_detects_text_image_and_binary() {
        let (directory, workspace) = temp_workspace();
        std::fs::write(directory.path().join("notes.md"), "# Titre\n").expect("texte");
        let text = workspace.read_file("notes.md").expect("lecture");
        assert_eq!(text.kind, "text");
        assert_eq!(text.text.as_deref(), Some("# Titre\n"));
        assert_eq!(text.language, "md");

        let png = [0x89u8, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        std::fs::write(directory.path().join("image.png"), png).expect("image");
        let image = workspace.read_file("image.png").expect("image");
        assert_eq!(image.kind, "image");
        assert!(image
            .data_url
            .as_deref()
            .unwrap_or_default()
            .starts_with("data:image/png;base64,"));

        std::fs::write(directory.path().join("bin.dat"), [0u8, 1, 2, 3]).expect("binaire");
        let binary = workspace.read_file("bin.dat").expect("binaire");
        assert_eq!(binary.kind, "binary");
        assert!(binary.text.is_none());
    }

    #[test]
    fn read_file_refuses_secrets() {
        let (directory, workspace) = temp_workspace();
        std::fs::write(directory.path().join(".env"), "TOKEN=1").expect("fichier");
        let error = workspace.read_file(".env").expect_err("refus");
        assert!(error.contains("sensible"));
    }

    #[test]
    fn search_files_finds_nested_and_skips_secrets() {
        let (directory, workspace) = temp_workspace();
        std::fs::create_dir_all(directory.path().join("src/deep")).expect("dossier");
        std::fs::create_dir_all(directory.path().join("node_modules/pkg")).expect("dossier");
        std::fs::write(directory.path().join("src/deep/studio.rs"), "x").expect("fichier");
        std::fs::write(directory.path().join("node_modules/pkg/studio.js"), "x").expect("fichier");
        std::fs::write(directory.path().join(".env.studio"), "x").expect("fichier");

        let search = workspace.search_files("studio").expect("recherche");
        let paths: Vec<&str> = search.hits.iter().map(|hit| hit.path.as_str()).collect();
        assert_eq!(paths, vec!["src/deep/studio.rs"]);
    }

    #[test]
    fn save_text_requires_approval_and_detects_stale_file() {
        let (directory, workspace) = temp_workspace();
        let state = state_for(directory.path());
        std::fs::write(directory.path().join("a.txt"), "un\n").expect("fichier");
        let opened = workspace.read_file("a.txt").expect("lecture");

        let refused = workspace
            .save_text(&state, "a.txt", "deux\n", opened.mtime, false)
            .expect_err("approbation");
        assert!(refused.contains("Approbation"));

        let saved = workspace
            .save_text(&state, "a.txt", "deux\n", opened.mtime, true)
            .expect("écriture");
        assert_eq!(saved.path, "a.txt");
        assert_eq!(
            std::fs::read_to_string(directory.path().join("a.txt")).expect("fichier"),
            "deux\n"
        );

        let stale = workspace
            .save_text(&state, "a.txt", "trois\n", opened.mtime + 10_000, true)
            .expect_err("périmé");
        assert!(stale.contains("changé"));

        let overwrite = workspace
            .save_text(&state, "a.txt", "triche\n", 0, true)
            .expect_err("écrasement");
        assert!(overwrite.contains("existe déjà"));
    }

    #[test]
    fn apply_hunk_replaces_and_reverts_lines() {
        let (directory, workspace) = temp_workspace();
        let state = state_for(directory.path());
        std::fs::write(directory.path().join("a.txt"), "un\ndeux\ntrois\n").expect("fichier");
        let request = HunkRequest {
            path: "a.txt".into(),
            old_start: 2,
            new_start: 2,
            old_lines: vec!["deux".into()],
            new_lines: vec!["DEUX".into(), "deux-bis".into()],
            direction: HunkDirection::Apply,
            approved: true,
        };
        let result = workspace.apply_hunk(&state, &request).expect("hunk");
        assert!(result.applied);
        assert_eq!(
            std::fs::read_to_string(directory.path().join("a.txt")).expect("fichier"),
            "un\nDEUX\ndeux-bis\ntrois\n"
        );

        let revert = HunkRequest {
            direction: HunkDirection::Revert,
            ..request
        };
        workspace.apply_hunk(&state, &revert).expect("revert");
        assert_eq!(
            std::fs::read_to_string(directory.path().join("a.txt")).expect("fichier"),
            "un\ndeux\ntrois\n"
        );
    }

    #[test]
    fn apply_hunk_requires_approval_and_rejects_drift() {
        let (directory, workspace) = temp_workspace();
        let state = state_for(directory.path());
        std::fs::write(directory.path().join("a.txt"), "un\n").expect("fichier");
        let unapproved = HunkRequest {
            path: "a.txt".into(),
            old_start: 1,
            new_start: 1,
            old_lines: vec!["absent".into()],
            new_lines: vec!["deux".into()],
            direction: HunkDirection::Apply,
            approved: false,
        };
        let error = workspace
            .apply_hunk(&state, &unapproved)
            .expect_err("approbation");
        assert!(error.contains("Approbation"));

        let stale = HunkRequest {
            approved: true,
            ..unapproved
        };
        let error = workspace.apply_hunk(&state, &stale).expect_err("dérive");
        assert!(error.contains("ne correspond plus"));
    }

    #[test]
    fn parses_porcelain_status_with_branch_and_renames() {
        let text = "## main...origin/main [ahead 2, behind 1]\n M src/lib.rs\n?? notes.md\nR  old.txt -> new.txt\nUU conflit.rs\n";
        let status = parse_status(text);
        assert_eq!(status.branch, "main");
        assert_eq!(status.ahead, 2);
        assert_eq!(status.behind, 1);
        assert!(!status.clean);
        assert_eq!(status.files.len(), 4);
        assert!(!status.files[0].staged);
        assert!(status.files[1].untracked);
        assert_eq!(status.files[2].path, "new.txt");
        assert!(status.files[3].conflicted);
    }

    #[test]
    fn parses_status_masks_sensitive_paths() {
        let status = parse_status("## main\n M .env\n M src/app.ts\n");
        assert_eq!(status.files.len(), 1);
        assert_eq!(status.files[0].path, "src/app.ts");
    }

    #[test]
    fn parses_graph_log_into_commits() {
        let text = "* \u{1f}aaaa1111\u{1f}aaaa111\u{1f}bbbb2222\u{1f}Ada\u{1f}ada@example.com\u{1f}2026-12-13T10:00:00+01:00\u{1f}HEAD -> main\u{1f}Ajoute le Studio\n| * \u{1f}bbbb2222\u{1f}bbbb222\u{1f}\u{1f}Bob\u{1f}bob@example.com\u{1f}2026-12-12T09:00:00+01:00\u{1f}origin/dev\u{1f}Fixe le diff\n|/\n";
        let (graph, commits) = parse_log(text);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].short, "aaaa111");
        assert_eq!(commits[0].refs, "HEAD -> main");
        assert_eq!(commits[0].parents, vec!["bbbb2222"]);
        assert_eq!(commits[1].subject, "Fixe le diff");
        assert!(graph.contains("Ajoute le Studio"));
        assert!(graph.contains("(HEAD -> main)"));
        assert!(graph.contains("|/"));
    }

    #[test]
    fn parses_branches_and_tracking() {
        let text = "main\0*\0origin/main\0ahead 1, behind 3\0aaaa111\0Ajoute le Studio\ndev\0 \0\0\0bbbb222\0WIP\nremotes/origin/main\0 \0\0\0aaaa111\0Ajoute le Studio\n";
        let branches = parse_branches(text);
        assert_eq!(branches[0].name, "main");
        assert!(branches[0].current);
        assert_eq!(branches[0].ahead, 1);
        assert_eq!(branches[0].behind, 3);
        assert!(branches.iter().any(|branch| branch.remote));
    }

    #[test]
    fn parses_blame_porcelain() {
        let text = "abcd1234abcd 1 1 1\nauthor Ada Lovelace\nauthor-mail <ada@example.com>\nauthor-time 1765600000\nauthor-tz +0100\ncommitter Ada\ncommitter-time 1765600000\ncommitter-tz +0100\nsummary Ajoute\nfilename src/lib.rs\n\tfn answer() -> u32 { 42 }\nabcd1234abcd 2 2\nauthor Ada Lovelace\nauthor-time 1765600000\n\t}\n";
        let lines = parse_blame(text);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].line, 1);
        assert_eq!(lines[0].short, "abcd123");
        assert_eq!(lines[0].author, "Ada Lovelace");
        assert_eq!(lines[0].text, "fn answer() -> u32 { 42 }");
        assert_eq!(lines[1].line, 2);
    }

    #[test]
    fn parses_stash_list() {
        let text = "stash@{0}\u{1f}WIP on main: 1a2b3c refactor\u{1f}2026-12-13\nstash@{1}\u{1f}On dev: essai manuel\u{1f}2026-12-12\n";
        let stashes = parse_stash(text);
        assert_eq!(stashes.len(), 2);
        assert_eq!(stashes[0].index, 0);
        assert_eq!(stashes[0].branch, "main");
        assert_eq!(stashes[1].branch, "dev");
        assert_eq!(stashes[1].subject, "On dev: essai manuel");
    }

    #[test]
    fn extracts_files_from_unified_diff() {
        let diff = "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1 +1 @@\n-a\n+b\ndiff --git a/b.txt b/b.txt\n";
        assert_eq!(diff_files(diff), vec!["src/a.rs", "b.txt"]);
    }

    #[test]
    fn filters_sensitive_sections_out_of_a_diff() {
        let diff = "diff --git a/.env b/.env\n--- a/.env\n+++ b/.env\n@@ -1 +1 @@\n-TOKEN=1\n+TOKEN=2\ndiff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1 +1 @@\n-a\n+b\n";
        let filtered = filter_sensitive_diff(diff);
        assert!(!filtered.contains("TOKEN"));
        assert!(!filtered.contains(".env"));
        assert!(filtered.contains("src/a.rs"));
        assert_eq!(diff_files(&filtered), vec!["src/a.rs"]);
    }

    /* ---------------- Git réel sur un dépôt temporaire ---------------- */

    fn git(directory: &Path, args: &[&str]) {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(directory)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?} a échoué");
    }

    fn git_available() -> bool {
        std::process::Command::new("git")
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    }

    fn temp_repo() -> Option<(tempfile::TempDir, Workspace)> {
        if !git_available() {
            return None;
        }
        let directory = tempfile::tempdir().expect("dossier");
        let path = directory.path();
        git(path, &["init", "-q", "-b", "main"]);
        git(path, &["config", "user.name", "Test"]);
        git(path, &["config", "user.email", "test@example.com"]);
        std::fs::write(path.join("a.txt"), "un\ndeux\n").expect("fichier");
        git(path, &["add", "-A"]);
        git(path, &["commit", "-q", "-m", "Premier commit"]);
        let workspace = Workspace::new(path).expect("espace");
        Some((directory, workspace))
    }

    #[tokio::test]
    async fn git_status_log_blame_and_diff_on_a_temp_repo() {
        let Some((directory, workspace)) = temp_repo() else {
            return;
        };
        std::fs::write(directory.path().join("a.txt"), "un\ndeux\nmodifié\n").expect("fichier");

        let status = status_view(&workspace).await.expect("statut");
        assert!(status.is_repo);
        assert!(is_repo_root(&workspace).await);

        // Un sous-dossier n'est pas accepté : les chemins Git seraient
        // relatifs à la racine du dépôt, hors du périmètre du Studio.
        let subdirectory = directory.path().join("src");
        std::fs::create_dir_all(&subdirectory).expect("dossier");
        let nested = Workspace::new(&subdirectory).expect("sous-espace");
        assert!(!is_repo_root(&nested).await);

        assert_eq!(status.branch, "main");
        assert!(status.files.iter().any(|file| file.path == "a.txt"));
        assert!(!status.clean);

        let log = log_view(&workspace).await.expect("log");
        assert_eq!(log.commits.len(), 1);
        assert_eq!(log.commits[0].subject, "Premier commit");
        assert!(log.graph.contains("Premier commit"));

        let branches = branches_view(&workspace).await.expect("branches");
        assert_eq!(branches.current, "main");
        assert!(branches.branches.iter().any(|branch| branch.current));

        let blame = blame_view(&workspace, "a.txt").await.expect("blame");
        assert_eq!(blame.lines.len(), 3);
        assert_eq!(blame.lines[0].author, "Test");
        assert_eq!(blame.lines[2].text, "modifié");

        let diff = diff_view(&workspace, false, Some("a.txt"))
            .await
            .expect("diff");
        assert_eq!(diff.files, vec!["a.txt"]);
        assert!(diff.text.contains("+modifié"));

        // Les secrets sont refusés même côté Git.
        std::fs::write(directory.path().join(".env"), "TOKEN=1").expect("fichier");
        assert!(blame_view(&workspace, ".env").await.is_err());
        assert!(diff_view(&workspace, false, Some(".env")).await.is_err());
    }

    #[tokio::test]
    async fn git_stash_push_and_pop_require_approval() {
        let Some((directory, workspace)) = temp_repo() else {
            return;
        };
        std::fs::write(directory.path().join("a.txt"), "un\ndeux\ntrois\n").expect("fichier");

        assert!(stash_push(&workspace, Some("essai"), false).await.is_err());
        let message = stash_push(&workspace, Some("essai"), true)
            .await
            .expect("stash push");
        assert!(message.contains("essai") || message.contains("stash"));

        let stashes = stash_view(&workspace).await.expect("stash list");
        assert_eq!(stashes.stashes.len(), 1);
        assert_eq!(stashes.stashes[0].branch, "main");

        let status = status_view(&workspace).await.expect("statut");
        assert!(status.clean);

        assert!(stash_pop(&workspace, 0, false).await.is_err());
        stash_pop(&workspace, 0, true).await.expect("stash pop");
        assert_eq!(
            std::fs::read_to_string(directory.path().join("a.txt")).expect("fichier"),
            "un\ndeux\ntrois\n"
        );
        assert!(stash_view(&workspace)
            .await
            .expect("stash list")
            .stashes
            .is_empty());
    }
    #[test]
    fn content_search_and_replace_respects_options_and_approval() {
        let (directory, workspace) = temp_workspace();
        std::fs::create_dir_all(directory.path().join("src")).expect("src");
        std::fs::create_dir_all(directory.path().join("node_modules/pkg")).expect("nm");
        std::fs::write(
            directory.path().join("src/main.rs"),
            "fn Hello() {}
let hello = 1;
",
        )
        .expect("main");
        std::fs::write(directory.path().join("node_modules/pkg/x.js"), "hello").expect("nm file");
        std::fs::write(directory.path().join(".env"), "HELLO=secret").expect("secret");
        let insensitive = ContentSearchOptions::default();
        let result = workspace
            .search_content("hello", &insensitive)
            .expect("recherche");
        assert_eq!(result.matches.len(), 2);
        assert_eq!(result.files_matched, 1);
        assert_eq!(result.matches[0].path, "src/main.rs");
        assert_eq!(result.matches[0].line, 1);
        let sensitive = ContentSearchOptions {
            case_sensitive: true,
            regex: false,
        };
        let exact = workspace
            .search_content("hello", &sensitive)
            .expect("recherche");
        assert_eq!(exact.matches.len(), 1);
        assert_eq!(exact.matches[0].line, 2);
        let regex = ContentSearchOptions {
            case_sensitive: true,
            regex: true,
        };
        let regex_result = workspace
            .search_content(r"fn\s+Hello", &regex)
            .expect("regex");
        assert_eq!(regex_result.matches.len(), 1);
        assert!(workspace
            .replace_content("hello", "bye", &insensitive, &["src/main.rs".into()], false)
            .is_err());
        let replaced = workspace
            .replace_content("hello", "bye", &insensitive, &["src/main.rs".into()], true)
            .expect("remplacement");
        assert_eq!(replaced.replacements, 2);
        assert_eq!(replaced.files, vec!["src/main.rs".to_string()]);
        let content = std::fs::read_to_string(directory.path().join("src/main.rs")).expect("read");
        assert_eq!(content, "fn bye() {}\nlet bye = 1;\n");
        assert!(workspace
            .replace_content("bye", "x", &insensitive, &[".env".into()], true)
            .is_err());
    }
    #[tokio::test]
    async fn git_stage_commit_amend_refuse_secrets_et_hooks() {
        let Some((directory, workspace)) = temp_repo() else {
            return;
        };
        std::fs::write(directory.path().join("a.txt"), "un\ndeux\ntrois\n").expect("write");
        std::fs::write(directory.path().join("nouveau.txt"), "nouveau").expect("write");
        assert!(stage_paths(&workspace, &["a.txt".into()], true, false)
            .await
            .is_err());
        let status = stage_paths(
            &workspace,
            &["a.txt".into(), "nouveau.txt".into()],
            true,
            true,
        )
        .await
        .expect("stage");
        assert!(status
            .files
            .iter()
            .any(|file| file.path == "a.txt" && file.staged));
        assert!(status
            .files
            .iter()
            .any(|file| file.path == "nouveau.txt" && file.staged));
        // Un fichier sensible ne peut jamais être indexé ni committé.
        std::fs::write(directory.path().join(".env"), "TOKEN=secret").expect("env");
        assert!(stage_paths(&workspace, &[".env".into()], true, true)
            .await
            .is_err());
        assert!(
            stage_paths(&workspace, &["../evasion.txt".into()], true, true)
                .await
                .is_err()
        );
        // Désindexer puis réindexer.
        let unstaged = stage_paths(&workspace, &["nouveau.txt".into()], false, true)
            .await
            .expect("unstage");
        assert!(!unstaged
            .files
            .iter()
            .any(|file| file.path == "nouveau.txt" && file.staged));
        stage_paths(&workspace, &["nouveau.txt".into()], true, true)
            .await
            .expect("restage");
        // Commit sans approbation refusé.
        assert!(commit(&workspace, "Message", false, false).await.is_err());
        assert!(commit(&workspace, "   ", false, true).await.is_err());
        let result = commit(&workspace, "Ajout supervisé", false, true)
            .await
            .expect("commit");
        assert_eq!(result.subject, "Ajout supervisé");
        assert!(!result.amended);
        assert!(result.files.contains(&"a.txt".to_string()));
        assert_eq!(result.hash.len(), 40);
        let clean = status_view(&workspace).await.expect("status");
        assert!(clean.clean);
        // Amend : remplace le dernier commit sans nouveau fichier indexé.
        let amended = commit(&workspace, "Ajout supervisé (amendé)", true, true)
            .await
            .expect("amend");
        assert!(amended.amended);
        assert_eq!(amended.subject, "Ajout supervisé (amendé)");
        assert_ne!(amended.hash, result.hash);
        // Hook en échec : erreur Git remontée, pas de commit.
        std::fs::write(directory.path().join("a.txt"), "encore\n").expect("write");
        stage_paths(&workspace, &["a.txt".into()], true, true)
            .await
            .expect("stage hook");
        let hook = directory.path().join(".git/hooks/pre-commit");
        std::fs::write(&hook, "#!/bin/sh\necho 'hook refuse' >&2\nexit 1\n").expect("hook");
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let error = commit(&workspace, "Bloqué par hook", false, true)
            .await
            .expect_err("hook");
        assert!(error.contains("hook refuse"), "erreur hook : {error}");
        let status = status_view(&workspace).await.expect("status après hook");
        assert!(status
            .files
            .iter()
            .any(|file| file.path == "a.txt" && file.staged));
    }
}
