//! Plugins de capacité déclaratifs : manifeste `plugin.json`, validation
//! stricte, skills et serveurs MCP, `bin/` exposé via PATH, et bundles UI
//! optionnels chargés dynamiquement par l'hôte.
//!
//! Aucun code n'est exécuté au chargement du plugin : seuls les fichiers du
//! manifeste, les SKILL.md, les bundles UI (lus et servis à la demande) et
//! l'existence des binaires sont lus.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use glm_memory::Db;
use serde::{Deserialize, Serialize};

/// Permissions connues d'un plugin (mappées vers les scopes d'approbation).
pub const KNOWN_PERMISSIONS: &[&str] = &[
    "skills",
    "mcp",
    "read",
    "write",
    "shell",
    "network",
    "outbound",
    "youtube",
    "studio",
    "image-generation",
    "computer",
    "gallery",
    "storage",
];

/// Identifiants de compétences intégrées réservés (collision refusée).
pub const RESERVED_SKILL_IDS: &[&str] = &[
    "revue-code",
    "debogage-systematique",
    "refactorisation-sure",
    "maitre-git",
    "generateur-tests",
    "revue-securite",
    "redaction-pro",
    "relecture-correction",
    "traduction-pro",
    "resume-structure",
    "recherche-profonde",
    "analyse-comparative",
    "matrice-decision",
    "analyse-donnees",
    "estimation-calculs",
    "rapport-html",
    "diagrammes-mermaid",
    "plan-presentation",
    "conversion-documents",
    "extraction-donnees",
    "tuteur-feynman",
    "preparation-entretien",
    "ecriture-creative",
    "audit-ui",
];

/// Origine d'un plugin découvert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginSource {
    User,
    Example,
}

impl PluginSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "utilisateur",
            Self::Example => "exemple",
        }
    }
}

/// Erreurs explicites du chargeur de plugins.
#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("E/S plugin : {0}")]
    Io(#[from] std::io::Error),
    #[error("manifeste JSON invalide : {0}")]
    Json(String),
    #[error("manifeste invalide : {0}")]
    Invalid(String),
    #[error("collision : {0}")]
    Collision(String),
    #[error("plugin introuvable : {0}")]
    NotFound(String),
    #[error("base de données : {0}")]
    Database(String),
}

impl From<glm_memory::MemoryError> for PluginError {
    fn from(error: glm_memory::MemoryError) -> Self {
        Self::Database(error.to_string())
    }
}

/// Serveur MCP déclaré par un plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpServerManifest {
    pub id: String,
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default = "default_transport")]
    pub transport: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_transport() -> String {
    "stdio".to_string()
}

fn default_enabled() -> bool {
    true
}

/// Interface graphique optionnelle apportée par un plugin (bundle JS autonome
/// chargé dynamiquement par l'hôte dans un emplacement déclaré).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginUiManifest {
    /// Bundle JS (ES module) relatif au dossier du plugin.
    pub entry: String,
    /// Feuille de style CSS optionnelle, relative au dossier du plugin.
    #[serde(default)]
    pub css: Option<String>,
    /// Signature Minisign détachée du bundle JS (relative au dossier).
    pub signature: String,
    #[serde(default)]
    pub views: Vec<PluginUiView>,
}

/// Clé publique Minisign du projet pour les bundles UI de plugins.
pub const PLUGIN_UI_PUBLIC_KEY: &str = "untrusted comment: minisign public key: 261A6BEF927A2A7B\nRWR7KnqS72saJoDW7S1Bfil6OXPujj6jWXXS5PbUHW7ylXv6gHMkm7n5";

/// Emplacement UI fourni par un plugin (vue principale et/ou section Réglages).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginUiView {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub title_en: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub settings: bool,
}

/// Vue UI exposée à l'hôte avec son plugin propriétaire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PluginUiViewInfo {
    pub plugin: String,
    pub id: String,
    pub title: String,
    pub title_en: Option<String>,
    pub icon: Option<String>,
    pub settings: bool,
}

/// Manifeste `plugin.json` strict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    pub description: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub mcp_servers: Vec<McpServerManifest>,
    #[serde(default)]
    pub bin: Vec<String>,
    #[serde(default)]
    pub ui: Option<PluginUiManifest>,
}

/// Compétence portée par un plugin (document SKILL.md brut).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PluginSkill {
    pub id: String,
    pub path: String,
    pub document: String,
}

/// Plugin validé et chargé en mémoire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LoadedPlugin {
    pub manifest: PluginManifest,
    pub root: String,
    pub source: PluginSource,
    pub skills: Vec<PluginSkill>,
    pub bin_dirs: Vec<String>,
    pub approval_scopes: Vec<String>,
}

impl LoadedPlugin {
    /// Vues UI déclarées par le plugin.
    pub fn ui_views(&self) -> Vec<PluginUiViewInfo> {
        self.manifest
            .ui
            .iter()
            .flat_map(|ui| {
                ui.views.iter().map(|view| PluginUiViewInfo {
                    plugin: self.manifest.name.clone(),
                    id: view.id.clone(),
                    title: view.title.clone(),
                    title_en: view.title_en.clone(),
                    icon: view.icon.clone(),
                    settings: view.settings,
                })
            })
            .collect()
    }

    /// Lit le bundle JS et le CSS optionnel d'une vue UI après revalidation
    /// des chemins et de la taille.
    pub fn read_ui_bundle(&self, view_id: &str) -> Result<(String, Option<String>), PluginError> {
        let ui =
            self.manifest.ui.as_ref().ok_or_else(|| {
                PluginError::NotFound(format!("UI du plugin {}", self.manifest.name))
            })?;
        if !ui.views.iter().any(|view| view.id == view_id) {
            return Err(PluginError::NotFound(format!(
                "vue UI {view_id} du plugin {}",
                self.manifest.name
            )));
        }
        let root = Path::new(&self.root);
        let read = |relative: &str, label: &str| -> Result<String, PluginError> {
            if !safe_relative(relative) {
                return Err(PluginError::Invalid(format!("ui.{label}: chemin invalide")));
            }
            let path = root.join(relative);
            let metadata = std::fs::metadata(&path)?;
            if !metadata.is_file() || metadata.len() > MAX_UI_BUNDLE_BYTES {
                return Err(PluginError::Invalid(format!(
                    "ui.{label}: fichier invalide ou trop volumineux"
                )));
            }
            std::fs::read_to_string(&path).map_err(PluginError::from)
        };
        let js = read(&ui.entry, "entry")?;
        let signature_text = read(&ui.signature, "signature")?;
        verify_ui_signature(&js, &signature_text).map_err(PluginError::Invalid)?;
        let css = match &ui.css {
            Some(path) => Some(read(path, "css")?),
            None => None,
        };
        Ok((js, css))
    }

    /// Environnement injecté dans les serveurs MCP du plugin (PATH bin/ +
    /// origine + permissions/scopes d'approbation).
    pub fn mcp_env(&self, base: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        let mut env = base.clone();
        env.insert("GLM_PLUGIN_NAME".into(), self.manifest.name.clone());
        env.insert(
            "GLM_PLUGIN_PERMISSIONS".into(),
            self.manifest.permissions.join(","),
        );
        env.insert(
            "GLM_PLUGIN_APPROVAL_SCOPES".into(),
            self.approval_scopes.join(","),
        );
        if !self.bin_dirs.is_empty() {
            let existing = base
                .get("PATH")
                .cloned()
                .or_else(|| std::env::var("PATH").ok())
                .unwrap_or_default();
            let mut path_entries = self.bin_dirs.clone();
            if !existing.is_empty() {
                path_entries.push(existing);
            }
            env.insert("PATH".into(), path_entries.join(":"));
        }
        env
    }
}

/// Mappe les permissions déclarées vers les scopes d'approbation existants.
pub fn approval_scopes(permissions: &[String]) -> Vec<String> {
    let mut scopes = Vec::new();
    for permission in permissions {
        let scope = match permission.as_str() {
            "read" => "read",
            "write" => "write",
            "shell" => "shell",
            "network" | "outbound" => "outbound",
            "image-generation" => "image-generation",
            "computer" => "computer",
            "gallery" => "gallery",
            "skills" => "skill",
            "mcp" | "youtube" | "studio" => "mcp",
            _ => continue,
        };
        if !scopes.iter().any(|existing| existing == scope) {
            scopes.push(scope.to_string());
        }
    }
    scopes
}

fn valid_plugin_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 48
        && name.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        })
        && !name.starts_with('-')
        && !name.ends_with('-')
}

fn valid_semver(version: &str) -> bool {
    let parts: Vec<&str> = version.trim().split('.').collect();
    parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty() && part.chars().all(|character| character.is_ascii_digit())
        })
}

fn valid_identifier(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

fn safe_relative(path: &str) -> bool {
    let candidate = Path::new(path);
    !candidate.is_absolute()
        && candidate
            .components()
            .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
        && candidate
            .components()
            .any(|component| matches!(component, Component::Normal(_)))
}

fn skill_document_has_origin(document: &str, plugin: &str) -> bool {
    document.lines().any(|line| {
        line.trim()
            .strip_prefix("plugin:")
            .map(|value| value.trim() == plugin)
            .unwrap_or(false)
    })
}

/// Injecte `plugin: <name>` dans le frontmatter (s'il est absent).
pub fn inject_skill_origin(document: &str, plugin: &str) -> String {
    if skill_document_has_origin(document, plugin) {
        return document.to_string();
    }
    if let Some(rest) = document.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---") {
            let (front, after) = rest.split_at(end);
            return format!("---\n{front}\nplugin: {plugin}{after}");
        }
    }
    format!("---\nplugin: {plugin}\n---\n\n{document}")
}

/// Valide un dossier de plugin et charge son manifeste, ses skills et son bin.
pub const MAX_UI_BUNDLE_BYTES: u64 = 8 * 1024 * 1024;

fn decode_ui_signature(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.contains("untrusted comment:") {
        return Ok(trimmed.to_string());
    }
    // Signature base64 produite par `tauri signer sign`.
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in trimmed.bytes().filter(|byte| !byte.is_ascii_whitespace()) {
        if byte == b'=' {
            break;
        }
        let value = alphabet
            .iter()
            .position(|candidate| *candidate == byte)
            .ok_or_else(|| "signature UI base64 invalide".to_string())? as u32;
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            output.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    String::from_utf8(output).map_err(|_| "signature UI illisible".to_string())
}

fn verify_ui_signature(js: &str, signature_text: &str) -> Result<(), String> {
    use minisign_verify::{PublicKey, Signature};

    let public_key = PublicKey::decode(PLUGIN_UI_PUBLIC_KEY)
        .map_err(|error| format!("clé publique UI plugin invalide : {error}"))?;
    let decoded = decode_ui_signature(signature_text)?;
    let signature = Signature::decode(&decoded)
        .map_err(|error| format!("signature UI plugin invalide : {error}"))?;
    let mut verifier = public_key
        .verify_stream(&signature)
        .map_err(|error| format!("signature UI plugin non vérifiable : {error}"))?;
    verifier.update(js.as_bytes());
    verifier
        .finalize()
        .map_err(|error| format!("signature UI plugin invalide : {error}"))
}

fn validate_ui_asset(dir: &Path, relative: &str, label: &str, errors: &mut Vec<String>) -> bool {
    if !safe_relative(relative) {
        errors.push(format!("ui.{label}: chemin relatif attendu « {relative} »"));
        return false;
    }
    let path = dir.join(relative);
    let Ok(metadata) = std::fs::metadata(&path) else {
        errors.push(format!("ui.{label}: fichier introuvable « {relative} »"));
        return false;
    };
    if !metadata.is_file() {
        errors.push(format!("ui.{label}: « {relative} » n'est pas un fichier"));
        return false;
    }
    if metadata.len() > MAX_UI_BUNDLE_BYTES {
        errors.push(format!(
            "ui.{label}: « {relative} » dépasse {} octets",
            MAX_UI_BUNDLE_BYTES
        ));
        return false;
    }
    true
}

pub fn load_plugin_dir(dir: &Path, source: PluginSource) -> Result<LoadedPlugin, PluginError> {
    let manifest_path = dir.join("plugin.json");
    let raw = std::fs::read_to_string(&manifest_path).map_err(|error| {
        PluginError::Invalid(format!(
            "plugin.json illisible dans {} : {error}",
            dir.display()
        ))
    })?;
    let manifest: PluginManifest = serde_json::from_str(&raw)
        .map_err(|error| PluginError::Json(format!("{} : {error}", manifest_path.display())))?;
    validate_manifest(dir, manifest, source)
}

fn validate_manifest(
    dir: &Path,
    manifest: PluginManifest,
    source: PluginSource,
) -> Result<LoadedPlugin, PluginError> {
    let mut errors: Vec<String> = Vec::new();
    if !valid_plugin_name(&manifest.name) {
        errors.push(format!(
            "name: identifiant invalide « {} » (a-z, 0-9, tirets, 1–48 caractères)",
            manifest.name
        ));
    }
    if !valid_semver(&manifest.version) {
        errors.push(format!(
            "version: « {} » n'est pas une version x.y.z",
            manifest.version
        ));
    }
    if manifest.description.trim().is_empty() || manifest.description.chars().count() > 500 {
        errors.push("description: vide ou supérieure à 500 caractères".into());
    }
    let mut seen_permissions = HashSet::new();
    for permission in &manifest.permissions {
        let custom_command = permission.strip_prefix("commands:").map(str::trim);
        let valid_command = custom_command.is_some_and(|command| {
            !command.is_empty()
                && command.len() <= 64
                && command
                    .chars()
                    .next()
                    .is_some_and(|character| character.is_ascii_lowercase())
                && command.chars().all(|character| {
                    character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
                })
        });
        let known = KNOWN_PERMISSIONS.contains(&permission.as_str()) || valid_command;
        if !known {
            if custom_command.is_some() {
                errors.push(format!(
                    "permission commands invalide : « {permission} » (format commands:nom_en_minuscules)"
                ));
            } else {
                errors.push(format!("permission inconnue : « {permission} »"));
            }
        } else if !seen_permissions.insert(permission.clone()) {
            errors.push(format!("permission dupliquée : « {permission} »"));
        }
    }
    let mut bin_dirs: Vec<String> = Vec::new();
    for bin in &manifest.bin {
        if !safe_relative(bin) {
            errors.push(format!("bin: chemin relatif attendu « {bin} »"));
            continue;
        }
        let bin_path = dir.join(bin);
        if !bin_path.exists() {
            errors.push(format!("bin: chemin introuvable « {bin} »"));
            continue;
        }
        let directory = if bin_path.is_dir() {
            bin_path
        } else {
            bin_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| dir.to_path_buf())
        };
        let canonical = directory.to_string_lossy().into_owned();
        if !bin_dirs.contains(&canonical) {
            bin_dirs.push(canonical);
        }
    }
    if let Some(ui) = &manifest.ui {
        validate_ui_asset(dir, &ui.entry, "entry", &mut errors);
        if let Some(css) = &ui.css {
            validate_ui_asset(dir, css, "css", &mut errors);
        }
        let signature = Path::new(&ui.signature);
        if !safe_relative(&ui.signature) {
            errors.push("ui.signature: chemin relatif attendu".into());
        } else {
            let path = dir.join(signature);
            match std::fs::metadata(&path) {
                Ok(metadata) if metadata.is_file() && metadata.len() <= 16 * 1024 => {}
                Ok(_) => errors.push("ui.signature: signature invalide ou trop volumineuse".into()),
                Err(_) => errors.push(format!(
                    "ui.signature: fichier introuvable « {} »",
                    ui.signature
                )),
            }
        }
        if ui.views.is_empty() {
            errors.push("ui.views: au moins une vue est requise".into());
        }
        let mut seen_views = HashSet::new();
        for (index, view) in ui.views.iter().enumerate() {
            let prefix = format!("ui.views[{index}]");
            if !valid_identifier(&view.id) {
                errors.push(format!("{prefix}.id: identifiant invalide"));
            } else if !seen_views.insert(view.id.clone()) {
                errors.push(format!("{prefix}.id: vue dupliquée « {} »", view.id));
            }
            if view.title.chars().count() > 80 {
                errors.push(format!("{prefix}.title: 80 caractères maximum"));
            }
            if let Some(icon) = &view.icon {
                if icon.chars().count() > 32 || !valid_identifier(icon) {
                    errors.push(format!("{prefix}.icon: identifiant invalide"));
                }
            }
        }
    }
    let mut skills: Vec<PluginSkill> = Vec::new();
    let mut seen_skill_ids = HashSet::new();
    for entry in &manifest.skills {
        if !safe_relative(entry) {
            errors.push(format!("skills: chemin relatif attendu « {entry} »"));
            continue;
        }
        let candidate = dir.join(entry);
        let skill_file = if candidate.is_dir() {
            candidate.join("SKILL.md")
        } else {
            candidate.clone()
        };
        if !skill_file.is_file() {
            errors.push(format!("skills: SKILL.md introuvable pour « {entry} »"));
            continue;
        }
        let Some(parent) = skill_file.parent() else {
            errors.push(format!("skills: dossier introuvable pour « {entry} »"));
            continue;
        };
        let id = parent
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !valid_identifier(&id) {
            errors.push(format!("skills: identifiant invalide « {id} »"));
            continue;
        }
        if RESERVED_SKILL_IDS.contains(&id.as_str()) {
            errors.push(format!(
                "skills: collision avec la compétence intégrée « {id} »"
            ));
            continue;
        }
        if !seen_skill_ids.insert(id.clone()) {
            errors.push(format!("skills: identifiant dupliqué « {id} »"));
            continue;
        }
        let document = std::fs::read_to_string(&skill_file)?;
        if document.trim().is_empty() || !document.starts_with("---") {
            errors.push(format!(
                "skills: « {entry} » doit contenir un frontmatter YAML et un corps"
            ));
            continue;
        }
        skills.push(PluginSkill {
            id,
            path: skill_file.to_string_lossy().into_owned(),
            document,
        });
    }
    let mut seen_servers = HashSet::new();
    for (index, server) in manifest.mcp_servers.iter().enumerate() {
        let prefix = format!("mcp_servers[{index}]");
        if !valid_identifier(&server.id) {
            errors.push(format!("{prefix}.id: identifiant invalide"));
        } else if !seen_servers.insert(server.id.clone()) {
            errors.push(format!(
                "{prefix}.id: identifiant dupliqué « {} »",
                server.id
            ));
        }
        if server.name.trim().is_empty() {
            errors.push(format!("{prefix}.name: nom vide"));
        }
        if server.command.trim().is_empty() {
            errors.push(format!("{prefix}.command: commande vide"));
        } else if !matches!(server.transport.as_str(), "stdio" | "http" | "sse") {
            errors.push(format!(
                "{prefix}.transport: « {} » invalide (stdio, http ou sse)",
                server.transport
            ));
        } else if server.transport == "stdio" {
            let command = Path::new(&server.command);
            let found_in_bin = command
                .file_name()
                .and_then(|name| {
                    bin_dirs.iter().find_map(|directory| {
                        let candidate = Path::new(directory).join(name);
                        candidate.is_file().then(|| candidate.clone())
                    })
                })
                .is_some();
            let found_in_path = std::env::var_os("PATH")
                .map(|path| {
                    std::env::split_paths(&path).any(|directory| directory.join(command).is_file())
                })
                .unwrap_or(false);
            let absolute = command.is_file();
            if !found_in_bin && !found_in_path && !absolute {
                errors.push(format!(
                    "{prefix}.command: commande introuvable « {} » (ni dans bin/ ni dans PATH)",
                    server.command
                ));
            }
        }
    }
    if !errors.is_empty() {
        return Err(PluginError::Invalid(format!(
            "{} ({}) :\n - {}",
            manifest.name,
            dir.display(),
            errors.join("\n - ")
        )));
    }
    let scopes = approval_scopes(&manifest.permissions);
    Ok(LoadedPlugin {
        manifest,
        root: dir.to_string_lossy().into_owned(),
        source,
        skills,
        bin_dirs,
        approval_scopes: scopes,
    })
}

/// Répertoire des plugins utilisateur pour un dossier de données donné.
pub fn user_plugins_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("plugins")
}

/// Cherche le dossier `examples/` du dépôt (variable, cwd ou chemin de build).
pub fn default_examples_dir() -> Option<PathBuf> {
    if let Some(raw) = std::env::var_os("GLM_EXAMPLES_DIR") {
        let path = PathBuf::from(raw);
        if path.is_dir() {
            return Some(path);
        }
    }
    if let Ok(current) = std::env::current_dir() {
        for candidate in [current.join("examples"), current.join("../../examples")] {
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
    }
    let compile_time = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    compile_time.is_dir().then_some(compile_time)
}

fn scan_root(
    root: &Path,
    source: PluginSource,
    out: &mut Vec<LoadedPlugin>,
) -> Result<(), PluginError> {
    if !root.is_dir() {
        return Ok(());
    }
    let mut directories: Vec<PathBuf> = std::fs::read_dir(root)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && path.join("plugin.json").is_file())
        .collect();
    directories.sort();
    for directory in directories {
        out.push(load_plugin_dir(&directory, source)?);
    }
    Ok(())
}

/// Charge tous les plugins : utilisateur d'abord (prioritaires), puis
/// exemples. Refuse les collisions de nom ou de compétence entre plugins.
pub fn load_plugins(
    data_dir: &Path,
    examples_dir: Option<&Path>,
) -> Result<Vec<LoadedPlugin>, PluginError> {
    let mut plugins: Vec<LoadedPlugin> = Vec::new();
    scan_root(
        &user_plugins_dir(data_dir),
        PluginSource::User,
        &mut plugins,
    )?;
    let mut names: HashSet<String> = HashSet::new();
    let mut skill_owners: HashMap<String, String> = HashMap::new();
    for plugin in &plugins {
        if !names.insert(plugin.manifest.name.clone()) {
            return Err(PluginError::Collision(format!(
                "plusieurs plugins utilisateur portent le nom « {} »",
                plugin.manifest.name
            )));
        }
        for skill in &plugin.skills {
            if let Some(owner) = skill_owners.insert(skill.id.clone(), plugin.manifest.name.clone())
            {
                return Err(PluginError::Collision(format!(
                    "compétence « {} » déclarée par « {} » et « {} »",
                    skill.id, owner, plugin.manifest.name
                )));
            }
        }
    }
    let mut examples: Vec<LoadedPlugin> = Vec::new();
    if let Some(examples_dir) = examples_dir {
        scan_root(examples_dir, PluginSource::Example, &mut examples)?;
    }
    for plugin in examples {
        if names.contains(&plugin.manifest.name) {
            // Un plugin utilisateur du même nom masque l'exemple.
            continue;
        }
        for skill in &plugin.skills {
            if let Some(owner) = skill_owners.get(&skill.id) {
                return Err(PluginError::Collision(format!(
                    "compétence « {} » déclarée par « {} » et « {} »",
                    skill.id, owner, plugin.manifest.name
                )));
            }
        }
        names.insert(plugin.manifest.name.clone());
        for skill in &plugin.skills {
            skill_owners.insert(skill.id.clone(), plugin.manifest.name.clone());
        }
        plugins.push(plugin);
    }
    Ok(plugins)
}

fn gallery_permission_enabled(plugins: &[LoadedPlugin]) -> bool {
    plugins.iter().any(|plugin| {
        plugin
            .manifest
            .permissions
            .iter()
            .any(|permission| permission == "gallery")
    })
}

fn sync_gallery_setting(db: &Db, data_dir: &Path, plugins: &[LoadedPlugin]) {
    let mut enabled = gallery_permission_enabled(plugins);
    if !enabled {
        if let Ok(installed) = load_plugins(data_dir, None) {
            enabled = gallery_permission_enabled(&installed);
        }
    }
    let _ = db.set_setting(
        "plugins.galleryEnabled",
        if enabled { "true" } else { "false" },
    );
}

/// Enregistre les plugins chargés : skills dans le registre (origin plugin)
/// et serveurs MCP dans la configuration (activés par défaut). Active aussi
/// la Galerie uniquement si un plugin déclare la permission `gallery`.
pub fn register_plugins(
    db: &Db,
    data_dir: &Path,
    plugins: &[LoadedPlugin],
) -> Result<(), PluginError> {
    let skills_root = data_dir.join("skills");
    std::fs::create_dir_all(&skills_root)?;
    for plugin in plugins {
        let plugin_name = &plugin.manifest.name;
        for skill in &plugin.skills {
            let directory = skills_root.join(&skill.id);
            let file = directory.join("SKILL.md");
            if file.is_file() {
                let existing = std::fs::read_to_string(&file).unwrap_or_default();
                if !skill_document_has_origin(&existing, plugin_name) {
                    return Err(PluginError::Collision(format!(
                        "la compétence « {} » existe déjà et n'appartient pas au plugin {plugin_name}",
                        skill.id
                    )));
                }
            } else if directory.exists() {
                return Err(PluginError::Collision(format!(
                    "le dossier de compétence « {} » existe déjà",
                    skill.id
                )));
            }
            std::fs::create_dir_all(&directory)?;
            let document = inject_skill_origin(&skill.document, plugin_name);
            std::fs::write(&file, document)?;
        }
        for server in &plugin.manifest.mcp_servers {
            if let Some(existing) = db.get_mcp_server(&server.id)? {
                let owner = existing.env.get("GLM_PLUGIN_NAME").map(String::as_str);
                if owner != Some(plugin_name.as_str()) {
                    return Err(PluginError::Collision(format!(
                        "le serveur MCP « {} » existe déjà et n'appartient pas au plugin {plugin_name}",
                        server.id
                    )));
                }
            }
            let env = plugin.mcp_env(&server.env);
            db.save_mcp_server(
                Some(&server.id),
                &server.name,
                &server.command,
                &server.args,
                &env,
                &server.transport,
                server.enabled,
            )?;
        }
    }
    sync_gallery_setting(db, data_dir, plugins);
    Ok(())
}

/// Désenregistre un plugin (skills marqués par son origin, serveurs MCP
/// portant `GLM_PLUGIN_NAME`).
pub fn unregister_plugin(db: &Db, data_dir: &Path, plugin_name: &str) -> Result<(), PluginError> {
    let skills_root = data_dir.join("skills");
    if skills_root.is_dir() {
        for entry in std::fs::read_dir(&skills_root)?.flatten() {
            let file = entry.path().join("SKILL.md");
            if !file.is_file() {
                continue;
            }
            let document = std::fs::read_to_string(&file).unwrap_or_default();
            if skill_document_has_origin(&document, plugin_name) {
                std::fs::remove_dir_all(entry.path())?;
            }
        }
    }
    for server in db.list_mcp_servers()? {
        if server
            .env
            .get("GLM_PLUGIN_NAME")
            .map(|owner| owner == plugin_name)
            .unwrap_or(false)
        {
            db.delete_mcp_server(&server.id)?;
        }
    }
    Ok(())
}

fn copy_dir(source: &Path, target: &Path) -> Result<(), PluginError> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            return Err(PluginError::Invalid(format!(
                "lien symbolique refusé dans le plugin : {}",
                entry.path().display()
            )));
        }
        let target_path = target.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir(&entry.path(), &target_path)?;
        } else {
            std::fs::copy(entry.path(), &target_path)?;
        }
    }
    Ok(())
}

/// Installe un plugin dans `<data_dir>/plugins/<nom>` et l'enregistre.
pub fn install_plugin(
    source: &Path,
    data_dir: &Path,
    db: &Db,
) -> Result<LoadedPlugin, PluginError> {
    let plugin = load_plugin_dir(source, PluginSource::User)?;
    let root = user_plugins_dir(data_dir);
    std::fs::create_dir_all(&root)?;
    let target = root.join(&plugin.manifest.name);
    if target.exists() {
        return Err(PluginError::Collision(format!(
            "le plugin « {} » est déjà installé",
            plugin.manifest.name
        )));
    }
    if source.canonicalize().ok() == target.canonicalize().ok() {
        return Err(PluginError::Invalid(
            "la source est déjà le dossier d'installation".into(),
        ));
    }
    copy_dir(source, &target)?;
    let installed = load_plugin_dir(&target, PluginSource::User)?;
    register_plugins(db, data_dir, std::slice::from_ref(&installed))?;
    Ok(installed)
}

/// Crée un squelette de plugin déclaratif dans `parent/name` (manifeste +
/// compétence d'exemple) sans l'installer.
pub fn scaffold_plugin(parent: &Path, name: &str) -> Result<PathBuf, PluginError> {
    if !valid_plugin_name(name) {
        return Err(PluginError::Invalid(format!(
            "nom de plugin invalide « {name} » (a-z, 0-9, tirets)"
        )));
    }
    let target = parent.join(name);
    if target.exists() {
        return Err(PluginError::Collision(format!(
            "le dossier {} existe déjà",
            target.display()
        )));
    }
    let skill_id = format!("{name}-skill");
    let skill_dir = target.join("skills").join(&skill_id);
    std::fs::create_dir_all(&skill_dir)?;
    let manifest = PluginManifest {
        name: name.to_string(),
        version: "1.0.0".to_string(),
        description: format!("Plugin {name} : à personnaliser."),
        permissions: vec!["skills".to_string()],
        skills: vec![format!("skills/{skill_id}")],
        mcp_servers: Vec::new(),
        bin: Vec::new(),
        ui: None,
    };
    std::fs::write(
        target.join("plugin.json"),
        serde_json::to_string_pretty(&manifest)
            .map_err(|error| PluginError::Json(error.to_string()))?,
    )?;
    std::fs::write(
        skill_dir.join("SKILL.md"),
        format!(
            "---\nname: {skill_id}\ndescription: Méthode fournie par le plugin {name}.\n---\n\n# {name}\n\nDécris ici la méthode ou les règles fournies par ce plugin.\n"
        ),
    )?;
    Ok(target)
}

/// Met à jour un plugin utilisateur déjà installé depuis un dossier source,
/// en conservant une sauvegarde roulante en cas d'échec.
pub fn update_plugin(source: &Path, data_dir: &Path, db: &Db) -> Result<LoadedPlugin, PluginError> {
    let plugin = load_plugin_dir(source, PluginSource::User)?;
    let target = user_plugins_dir(data_dir).join(&plugin.manifest.name);
    if !target.is_dir() {
        return Err(PluginError::NotFound(plugin.manifest.name));
    }
    if source.canonicalize().ok() == target.canonicalize().ok() {
        return Err(PluginError::Invalid(
            "la source est déjà le dossier d'installation".into(),
        ));
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let backup = target.with_file_name(format!(".{}.backup-{stamp}", plugin.manifest.name));
    let _ = std::fs::remove_dir_all(&backup);
    std::fs::rename(&target, &backup)?;
    let restore = |target: &Path, backup: &Path| {
        let _ = std::fs::remove_dir_all(target);
        let _ = std::fs::rename(backup, target);
    };
    if let Err(error) = copy_dir(source, &target) {
        restore(&target, &backup);
        return Err(error);
    }
    let installed = match load_plugin_dir(&target, PluginSource::User) {
        Ok(installed) => installed,
        Err(error) => {
            restore(&target, &backup);
            return Err(error);
        }
    };
    unregister_plugin(db, data_dir, &installed.manifest.name)?;
    if let Err(error) = register_plugins(db, data_dir, std::slice::from_ref(&installed)) {
        restore(&target, &backup);
        let previous = load_plugin_dir(&target, PluginSource::User).ok();
        if let Some(previous) = previous {
            let _ = register_plugins(db, data_dir, std::slice::from_ref(&previous));
        }
        return Err(error);
    }
    let _ = std::fs::remove_dir_all(&backup);
    sync_gallery_setting(db, data_dir, std::slice::from_ref(&installed));
    Ok(installed)
}

/// Désinstalle un plugin utilisateur et nettoie ses skills/serveurs MCP.
pub fn remove_plugin(name: &str, data_dir: &Path, db: &Db) -> Result<(), PluginError> {
    if !valid_plugin_name(name) {
        return Err(PluginError::Invalid(format!(
            "nom de plugin invalide : {name}"
        )));
    }
    let directory = user_plugins_dir(data_dir).join(name);
    if !directory.is_dir() {
        return Err(PluginError::NotFound(name.to_string()));
    }
    unregister_plugin(db, data_dir, name)?;
    std::fs::remove_dir_all(directory)?;
    let remaining = load_plugins(data_dir, default_examples_dir().as_deref()).unwrap_or_default();
    sync_gallery_setting(db, data_dir, &remaining);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn examples_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
    }

    fn write_manifest(dir: &Path, value: &serde_json::Value) {
        fs::create_dir_all(dir).expect("dir");
        fs::write(
            dir.join("plugin.json"),
            serde_json::to_string_pretty(value).expect("json"),
        )
        .expect("manifest");
    }

    fn simple_manifest(name: &str) -> serde_json::Value {
        serde_json::json!({
            "name": name,
            "version": "1.0.0",
            "description": "Plugin de test déclaratif",
            "permissions": ["skills", "mcp"],
            "skills": ["skills/test-skill"],
            "mcp_servers": [],
            "bin": []
        })
    }

    fn write_skill(dir: &Path, id: &str, content: &str) {
        let skill_dir = dir.join("skills").join(id);
        fs::create_dir_all(&skill_dir).expect("skill dir");
        fs::write(
            skill_dir.join("SKILL.md"),
            format!("---\nname: {id}\ndescription: Compétence de test\n---\n\n{content}\n"),
        )
        .expect("skill");
    }

    #[test]
    fn rejects_invalid_json_manifest_and_unknown_permission() {
        let temp = tempfile::tempdir().expect("tempdir");
        let bad_json = temp.path().join("bad");
        fs::create_dir_all(&bad_json).expect("dir");
        fs::write(bad_json.join("plugin.json"), "{ pas du json").expect("write");
        let error = load_plugin_dir(&bad_json, PluginSource::User).expect_err("json");
        assert!(matches!(error, PluginError::Json(_)));

        let bad_perm = temp.path().join("bad-perm");
        let mut manifest = simple_manifest("bad-perm");
        manifest["permissions"] = serde_json::json!(["skills", "telepathie"]);
        write_manifest(&bad_perm, &manifest);
        write_skill(&bad_perm, "test-skill", "Contenu");
        let error = load_plugin_dir(&bad_perm, PluginSource::User).expect_err("permission");
        let text = error.to_string();
        assert!(text.contains("permission inconnue"));
        assert!(text.contains("telepathie"));
    }

    #[test]
    fn rejects_missing_skill_mcp_command_and_builtin_collision() {
        let temp = tempfile::tempdir().expect("tempdir");
        let missing_skill = temp.path().join("missing-skill");
        write_manifest(&missing_skill, &simple_manifest("missing-skill"));
        let error = load_plugin_dir(&missing_skill, PluginSource::User).expect_err("skill");
        assert!(error.to_string().contains("SKILL.md introuvable"));

        let missing_cmd = temp.path().join("missing-cmd");
        let mut manifest = simple_manifest("missing-cmd");
        manifest["skills"] = serde_json::json!([]);
        manifest["mcp_servers"] = serde_json::json!([{
            "id": "plugin-x", "name": "Test", "command": "binaire-inexistant-xyz"
        }]);
        write_manifest(&missing_cmd, &manifest);
        let error = load_plugin_dir(&missing_cmd, PluginSource::User).expect_err("commande");
        assert!(error.to_string().contains("introuvable"));

        let builtin_collision = temp.path().join("builtin-collision");
        let mut manifest = simple_manifest("builtin-collision");
        manifest["skills"] = serde_json::json!(["skills/revue-code"]);
        write_manifest(&builtin_collision, &manifest);
        write_skill(&builtin_collision, "revue-code", "Contenu");
        let error = load_plugin_dir(&builtin_collision, PluginSource::User).expect_err("collision");
        assert!(error.to_string().contains("collision"));
    }

    #[test]
    fn rejects_duplicate_plugin_names_and_cross_plugin_skill_collisions() {
        let temp = tempfile::tempdir().expect("tempdir");
        let data_dir = temp.path().join("data");
        let plugins_dir = user_plugins_dir(&data_dir);
        let first = plugins_dir.join("first");
        let mut manifest = simple_manifest("first");
        manifest["skills"] = serde_json::json!(["skills/shared"]);
        write_manifest(&first, &manifest);
        write_skill(&first, "shared", "Un");
        let loaded = load_plugins(&data_dir, None).expect("load");
        assert_eq!(loaded.len(), 1);

        let second = plugins_dir.join("second");
        let mut manifest = simple_manifest("second");
        manifest["skills"] = serde_json::json!(["skills/shared"]);
        write_manifest(&second, &manifest);
        write_skill(&second, "shared", "Deux");
        let error = load_plugins(&data_dir, None).expect_err("collision skills");
        assert!(error.to_string().contains("shared"));

        // Doublon de nom entre deux plugins utilisateur (dossiers différents).
        fs::remove_dir_all(&second).expect("remove second");
        let duplicate = plugins_dir.join("first-copy");
        let mut manifest = simple_manifest("first");
        manifest["skills"] = serde_json::json!(["skills/other-skill"]);
        write_manifest(&duplicate, &manifest);
        write_skill(&duplicate, "other-skill", "Un");
        let error = load_plugins(&data_dir, None).expect_err("collision nom");
        assert!(error.to_string().contains("portent le nom"));
    }

    #[test]
    fn example_plugin_hello_loads_and_is_listed() {
        let temp = tempfile::tempdir().expect("tempdir");
        let plugins = load_plugins(temp.path(), Some(&examples_dir())).expect("load examples");
        let hello = plugins
            .iter()
            .find(|plugin| plugin.manifest.name == "plugin-hello")
            .expect("plugin-hello");
        assert_eq!(hello.source, PluginSource::Example);
        assert!(!hello.skills.is_empty());
        assert_eq!(hello.skills[0].id, "hello-skill");
        assert!(!hello.manifest.mcp_servers.is_empty());
        assert!(!hello.bin_dirs.is_empty());
        assert!(hello.approval_scopes.contains(&"skill".to_string()));
        assert!(hello.approval_scopes.contains(&"mcp".to_string()));
        let env = hello.mcp_env(&BTreeMap::new());
        assert_eq!(
            env.get("GLM_PLUGIN_NAME").map(String::as_str),
            Some("plugin-hello")
        );
        assert!(env
            .get("PATH")
            .map(|path| path.contains("plugin-hello/bin"))
            .unwrap_or(false));
    }

    #[test]
    fn install_register_and_remove_roundtrip_with_origin_and_mcp_env() {
        let temp = tempfile::tempdir().expect("tempdir");
        let data_dir = temp.path().join("data");
        let db = Db::open_in_memory().expect("db");
        let installed =
            install_plugin(&examples_dir().join("plugin-hello"), &data_dir, &db).expect("install");
        assert_eq!(installed.manifest.name, "plugin-hello");
        let skill_file = data_dir.join("skills/hello-skill/SKILL.md");
        assert!(skill_file.is_file());
        let document = fs::read_to_string(&skill_file).expect("skill");
        assert!(document.contains("plugin: plugin-hello"));

        let servers = db.list_mcp_servers().expect("servers");
        let server = servers
            .iter()
            .find(|server| server.id == "plugin-hello")
            .expect("serveur MCP plugin");
        assert_eq!(
            server.env.get("GLM_PLUGIN_NAME").map(String::as_str),
            Some("plugin-hello")
        );
        assert!(server
            .env
            .get("PATH")
            .map(|path| path.contains("plugin-hello/bin"))
            .unwrap_or(false));

        let loaded = load_plugins(&data_dir, Some(&examples_dir())).expect("load");
        let names: Vec<&str> = loaded
            .iter()
            .map(|plugin| plugin.manifest.name.as_str())
            .collect();
        assert!(names.contains(&"plugin-hello"));
        assert_eq!(
            names.iter().filter(|name| **name == "plugin-hello").count(),
            1,
            "l'exemple est masqué par l'installation utilisateur"
        );

        // Réinstallation refusée (collision).
        let error = install_plugin(&examples_dir().join("plugin-hello"), &data_dir, &db)
            .expect_err("déjà installé");
        assert!(error.to_string().contains("déjà installé"));

        remove_plugin("plugin-hello", &data_dir, &db).expect("remove");
        assert!(!skill_file.exists());
        assert!(db
            .list_mcp_servers()
            .expect("servers")
            .iter()
            .all(|server| server.id != "plugin-hello"));
        assert!(remove_plugin("plugin-hello", &data_dir, &db).is_err());
    }

    #[test]
    fn register_refuses_existing_unowned_skill_or_server_collision() {
        let temp = tempfile::tempdir().expect("tempdir");
        let data_dir = temp.path().join("data");
        let db = Db::open_in_memory().expect("db");
        fs::create_dir_all(data_dir.join("skills/hello-skill")).expect("dir");
        fs::write(
            data_dir.join("skills/hello-skill/SKILL.md"),
            "---\nname: Perso\n---\n\nContenu",
        )
        .expect("write");
        let plugins = load_plugins(&data_dir, Some(&examples_dir())).expect("load");
        let hello: Vec<LoadedPlugin> = plugins
            .into_iter()
            .filter(|plugin| plugin.manifest.name == "plugin-hello")
            .collect();
        let error = register_plugins(&db, &data_dir, &hello).expect_err("collision skill");
        assert!(error.to_string().contains("existe déjà"));
    }

    #[test]
    fn ui_manifest_validates_assets_and_serves_bundles() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path().join("plugin-ui");
        let mut manifest = simple_manifest("plugin-ui");
        manifest["skills"] = serde_json::json!([]);
        manifest["permissions"] = serde_json::json!(["read"]);
        manifest["ui"] = serde_json::json!({
            "entry": "ui/app.js",
            "css": "ui/app.css",
            "signature": "ui/app.js.sig",
            "views": [{"id": "images", "title": "Galerie", "title_en": "Gallery", "icon": "images", "settings": true}]
        });
        write_manifest(&dir, &manifest);
        fs::create_dir_all(dir.join("ui")).expect("ui dir");
        fs::write(dir.join("ui/app.js"), "export function mount() {}").expect("js");
        fs::write(dir.join("ui/app.css"), ".app {}").expect("css");
        // Signature absente : refus explicite.
        let error = load_plugin_dir(&dir, PluginSource::User).expect_err("signature manquante");
        assert!(error.to_string().contains("ui.signature"), "{error}");
        fs::write(dir.join("ui/app.js.sig"), "pas une signature").expect("sig");
        let loaded = load_plugin_dir(&dir, PluginSource::User).expect("plugin ui");
        let views = loaded.ui_views();
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].plugin, "plugin-ui");
        assert_eq!(views[0].id, "images");
        assert_eq!(views[0].title_en.as_deref(), Some("Gallery"));
        assert!(views[0].settings);
        // Signature invalide : le bundle n'est jamais servi.
        let error = loaded
            .read_ui_bundle("images")
            .expect_err("signature invalide");
        assert!(error.to_string().contains("signature"), "{error}");
        assert!(loaded.read_ui_bundle("inconnue").is_err());

        // Asset manquant : refus explicite au chargement.
        fs::remove_file(dir.join("ui/app.js")).expect("remove js");
        let error = load_plugin_dir(&dir, PluginSource::User).expect_err("asset manquant");
        assert!(error.to_string().contains("ui.entry"), "{error}");

        // Traversée de chemin refusée.
        let traversal = temp.path().join("plugin-traversal");
        let mut manifest = simple_manifest("plugin-traversal");
        manifest["skills"] = serde_json::json!([]);
        manifest["ui"] = serde_json::json!({
            "entry": "../evil.js",
            "signature": "ui/app.js.sig",
            "views": [{"id": "x", "title": "X"}]
        });
        write_manifest(&traversal, &manifest);
        let error = load_plugin_dir(&traversal, PluginSource::User).expect_err("traversée");
        assert!(error.to_string().contains("chemin relatif attendu"));
    }

    #[test]
    fn gallery_permission_toggles_the_gallery_setting() {
        let temp = tempfile::tempdir().expect("tempdir");
        let data_dir = temp.path().join("data");
        let db = Db::open_in_memory().expect("db");
        let source =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins-optionnels/gallery");
        assert!(source.join("plugin.json").is_file());
        install_plugin(&source, &data_dir, &db).expect("install gallery");
        assert_eq!(
            db.get_setting("plugins.galleryEnabled")
                .expect("setting")
                .as_deref(),
            Some("true")
        );
        let plugins = load_plugins(&data_dir, Some(&examples_dir())).expect("load");
        let gallery = plugins
            .iter()
            .find(|plugin| plugin.manifest.name == "plugin-gallery")
            .expect("plugin-gallery");
        assert!(gallery.manifest.permissions.iter().any(|p| p == "gallery"));
        assert_eq!(gallery.ui_views().len(), 1);
        assert_eq!(gallery.ui_views()[0].id, "images");
        let (js, css) = gallery.read_ui_bundle("images").expect("bundle UI");
        assert!(js.len() > 1_000, "bundle JS trop petit");
        assert!(css.unwrap_or_default().contains(".gallery-view"));
        // Toute altération du bundle invalide la signature Minisign.
        let tampered = temp.path().join("tampered-gallery");
        copy_dir(&source, &tampered).expect("copy");
        let js_path = tampered.join("ui/build/gallery.js");
        let mut js_bytes = fs::read(&js_path).expect("js");
        js_bytes.extend_from_slice(b"\n// tampered");
        fs::write(&js_path, js_bytes).expect("tamper");
        let tampered_plugin = load_plugin_dir(&tampered, PluginSource::Example).expect("load");
        assert!(tampered_plugin.read_ui_bundle("images").is_err());
        remove_plugin("plugin-gallery", &data_dir, &db).expect("remove gallery");
        assert_eq!(
            db.get_setting("plugins.galleryEnabled")
                .expect("setting")
                .as_deref(),
            Some("false")
        );
    }

    #[test]
    fn scaffolds_installs_and_updates_a_plugin() {
        let temp = tempfile::tempdir().expect("tempdir");
        let data_dir = temp.path().join("data");
        let db = Db::open_in_memory().expect("db");
        let scaffold = scaffold_plugin(temp.path(), "plugin-demo").expect("scaffold");
        let mut manifest: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(scaffold.join("plugin.json")).expect("json"))
                .expect("value");
        assert_eq!(manifest["name"], "plugin-demo");
        assert_eq!(manifest["version"], "1.0.0");
        install_plugin(&scaffold, &data_dir, &db).expect("install");
        manifest["version"] = serde_json::json!("2.0.0");
        manifest["description"] = serde_json::json!("Plugin mis à jour");
        fs::write(
            scaffold.join("plugin.json"),
            serde_json::to_string_pretty(&manifest).expect("json"),
        )
        .expect("write");
        let updated = update_plugin(&scaffold, &data_dir, &db).expect("update");
        assert_eq!(updated.manifest.version, "2.0.0");
        assert_eq!(updated.manifest.description, "Plugin mis à jour");
        assert!(scaffold_plugin(temp.path(), "plugin-demo").is_err());
    }

    #[tokio::test]
    async fn example_plugin_mcp_server_answers_over_stdio() {
        let server = examples_dir().join("plugin-hello/bin/hello-mcp");
        let client = glm_mcp::McpClient::connect(&server.to_string_lossy(), &[], &[])
            .await
            .expect("connexion hello-mcp");
        assert_eq!(client.server_name, "plugin-hello");
        let result = client
            .call_tool("hello_world", serde_json::json!({}))
            .await
            .expect("appel hello_world");
        assert!(!result.is_error);
        assert!(result.text.contains("Hello"));
        client.close().await;
    }
}
