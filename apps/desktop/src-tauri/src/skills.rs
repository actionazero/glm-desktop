//! Compétences (skills) locales : dossiers `skills/<id>/SKILL.md`.
//!
//! Une bibliothèque de compétences est embarquée dans le binaire. Elle est
//! copiée au démarrage uniquement si la compétence est absente : une
//! compétence existante (modifiée ou non) n'est jamais écrasée.
//!
//! Le moteur de correspondance ne lit que le nom, la description et les
//! keywords (jamais le corps), puis n'injecte le corps que des compétences
//! retenues.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Taille maximale d'une compétence téléchargée (512 Kio).
pub const SKILL_URL_MAX_BYTES: usize = 512 * 1024;
/// Taille maximale du contenu d'une compétence importée.
pub const SKILL_CONTENT_MAX_CHARS: usize = 40_000;
/// Nombre maximal de redirections suivies.
pub const SKILL_URL_MAX_REDIRECTS: usize = 3;

/// Bibliothèque intégrée : identifiant stable + document SKILL.md complet.
pub const BUILTIN_SKILLS: &[(&str, &str)] = &[
    (
        "revue-code",
        include_str!("../builtin-skills/revue-code/SKILL.md"),
    ),
    (
        "debogage-systematique",
        include_str!("../builtin-skills/debogage-systematique/SKILL.md"),
    ),
    (
        "refactorisation-sure",
        include_str!("../builtin-skills/refactorisation-sure/SKILL.md"),
    ),
    (
        "maitre-git",
        include_str!("../builtin-skills/maitre-git/SKILL.md"),
    ),
    (
        "artcraft-suite",
        include_str!("../builtin-skills/artcraft-suite/SKILL.md"),
    ),
    (
        "generateur-tests",
        include_str!("../builtin-skills/generateur-tests/SKILL.md"),
    ),
    (
        "revue-securite",
        include_str!("../builtin-skills/revue-securite/SKILL.md"),
    ),
    (
        "redaction-pro",
        include_str!("../builtin-skills/redaction-pro/SKILL.md"),
    ),
    (
        "relecture-correction",
        include_str!("../builtin-skills/relecture-correction/SKILL.md"),
    ),
    (
        "traduction-pro",
        include_str!("../builtin-skills/traduction-pro/SKILL.md"),
    ),
    (
        "resume-structure",
        include_str!("../builtin-skills/resume-structure/SKILL.md"),
    ),
    (
        "recherche-profonde",
        include_str!("../builtin-skills/recherche-profonde/SKILL.md"),
    ),
    (
        "analyse-comparative",
        include_str!("../builtin-skills/analyse-comparative/SKILL.md"),
    ),
    (
        "matrice-decision",
        include_str!("../builtin-skills/matrice-decision/SKILL.md"),
    ),
    (
        "analyse-donnees",
        include_str!("../builtin-skills/analyse-donnees/SKILL.md"),
    ),
    (
        "estimation-calculs",
        include_str!("../builtin-skills/estimation-calculs/SKILL.md"),
    ),
    (
        "rapport-html",
        include_str!("../builtin-skills/rapport-html/SKILL.md"),
    ),
    (
        "diagrammes-mermaid",
        include_str!("../builtin-skills/diagrammes-mermaid/SKILL.md"),
    ),
    (
        "plan-presentation",
        include_str!("../builtin-skills/plan-presentation/SKILL.md"),
    ),
    (
        "conversion-documents",
        include_str!("../builtin-skills/conversion-documents/SKILL.md"),
    ),
    (
        "extraction-donnees",
        include_str!("../builtin-skills/extraction-donnees/SKILL.md"),
    ),
    (
        "tuteur-feynman",
        include_str!("../builtin-skills/tuteur-feynman/SKILL.md"),
    ),
    (
        "preparation-entretien",
        include_str!("../builtin-skills/preparation-entretien/SKILL.md"),
    ),
    (
        "ecriture-creative",
        include_str!("../builtin-skills/ecriture-creative/SKILL.md"),
    ),
    (
        "audit-ui",
        include_str!("../builtin-skills/audit-ui/SKILL.md"),
    ),
    (
        "youtube-manager",
        include_str!("../builtin-skills/youtube-manager/SKILL.md"),
    ),
    (
        "video-producer",
        include_str!("../builtin-skills/video-producer/SKILL.md"),
    ),
    (
        "sql-optimisation",
        include_str!("../builtin-skills/sql-optimisation/SKILL.md"),
    ),
    (
        "regex-maitre",
        include_str!("../builtin-skills/regex-maitre/SKILL.md"),
    ),
    (
        "performance-web",
        include_str!("../builtin-skills/performance-web/SKILL.md"),
    ),
    (
        "api-rest",
        include_str!("../builtin-skills/api-rest/SKILL.md"),
    ),
    (
        "conteneurs-docker",
        include_str!("../builtin-skills/conteneurs-docker/SKILL.md"),
    ),
    (
        "seo-audit",
        include_str!("../builtin-skills/seo-audit/SKILL.md"),
    ),
    (
        "accessibilite-web",
        include_str!("../builtin-skills/accessibilite-web/SKILL.md"),
    ),
    (
        "veille-concurrentielle",
        include_str!("../builtin-skills/veille-concurrentielle/SKILL.md"),
    ),
    (
        "plan-formation",
        include_str!("../builtin-skills/plan-formation/SKILL.md"),
    ),
    (
        "automatisation-cli",
        include_str!("../builtin-skills/automatisation-cli/SKILL.md"),
    ),
    (
        "maths-resolution",
        include_str!("../builtin-skills/maths-resolution/SKILL.md"),
    ),
    (
        "veille-technologique",
        include_str!("../builtin-skills/veille-technologique/SKILL.md"),
    ),
];

const MATCH_THRESHOLD: f64 = 4.0;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub content: String,
    pub path: String,
    pub keywords: Vec<String>,
    pub category: String,
    pub version: String,
    pub requires: Vec<String>,
    pub builtin: bool,
    /// Plugin d'origine si la compétence a été ajoutée par un plugin.
    pub plugin: Option<String>,
}

/// Compétence retenue par le moteur, avec un score normalisé (0–1).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkillMatch {
    pub skill: Skill,
    pub score: f64,
}

pub fn skills_root() -> PathBuf {
    glm_core::data_dir().join("skills")
}

pub fn is_builtin(id: &str) -> bool {
    BUILTIN_SKILLS
        .iter()
        .any(|(builtin_id, _)| *builtin_id == id)
}

/// Copie chaque compétence intégrée absente du dossier utilisateur.
/// Ne remplace jamais un fichier existant, même identique.
pub fn seed_builtin_skills() -> Result<usize, String> {
    let root = skills_root();
    std::fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    let mut restored = 0;
    for (id, document) in BUILTIN_SKILLS {
        let directory = root.join(id);
        let file = directory.join("SKILL.md");
        if file.is_file() {
            continue;
        }
        std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
        std::fs::write(&file, document).map_err(|error| error.to_string())?;
        restored += 1;
    }
    Ok(restored)
}

pub fn list_skills() -> Result<Vec<Skill>, String> {
    let root = skills_root();
    if !root.exists() {
        return Ok(Vec::new());
    }
    let entries = std::fs::read_dir(&root).map_err(|error| error.to_string())?;
    let mut skills = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let file = path.join("SKILL.md");
        if !file.is_file() {
            continue;
        }
        let raw = std::fs::read_to_string(&file).map_err(|error| error.to_string())?;
        let id = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        skills.push(parse_skill(&id, &raw, &file));
    }
    skills.sort_by(|left, right| {
        left.category
            .cmp(&right.category)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    Ok(skills)
}

fn frontmatter(raw: &str) -> (Vec<(String, String)>, &str) {
    if let Some(rest) = raw.strip_prefix("---") {
        if let Some(end) = rest.find("\n---") {
            let header = &rest[..end];
            let body = &rest[end + 4..];
            let mut fields = Vec::new();
            for line in header.lines() {
                let line = line.trim();
                if let Some((key, value)) = line.split_once(':') {
                    fields.push((key.trim().to_lowercase(), value.trim().to_string()));
                }
            }
            return (fields, body);
        }
    }
    (Vec::new(), raw)
}

fn field(fields: &[(String, String)], key: &str) -> Option<String> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.trim_matches('"').trim_matches('\'').to_string())
}

fn list_field(fields: &[(String, String)], key: &str) -> Vec<String> {
    field(fields, key)
        .map(|value| {
            value
                .trim_start_matches('[')
                .trim_end_matches(']')
                .split(',')
                .map(|entry| {
                    entry
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_lowercase()
                })
                .filter(|entry| !entry.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_skill(id: &str, raw: &str, path: &Path) -> Skill {
    let (fields, body) = frontmatter(raw);
    let mut name = field(&fields, "name").unwrap_or_default();
    let mut description = field(&fields, "description").unwrap_or_default();

    if name.is_empty() {
        name = body
            .lines()
            .find_map(|line| line.strip_prefix("# ").map(str::trim))
            .unwrap_or(id)
            .to_string();
    }
    if description.is_empty() {
        description = body
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with('#'))
            .unwrap_or("")
            .to_string();
    }

    let mut requires = list_field(&fields, "requires");
    requires.retain(|entry| matches!(entry.as_str(), "web" | "vision" | "tools" | "artifacts"));

    Skill {
        id: id.to_string(),
        name,
        description,
        content: body.trim().to_string(),
        path: path.to_string_lossy().into_owned(),
        keywords: list_field(&fields, "keywords"),
        category: field(&fields, "category").unwrap_or_else(|| "other".to_string()),
        version: field(&fields, "version").unwrap_or_else(|| "1.0".to_string()),
        requires,
        builtin: is_builtin(id),
        plugin: field(&fields, "plugin").filter(|value| !value.is_empty()),
    }
}

pub fn slugify(name: &str) -> String {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' {
                character
            } else {
                '-'
            }
        })
        .collect();
    let slug = slug
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        format!("skill-{}", glm_memory::now_ms())
    } else {
        slug
    }
}

#[allow(clippy::too_many_arguments)]
fn write_skill(
    id: &str,
    name: &str,
    description: &str,
    content: &str,
    keywords: &str,
    category: &str,
    requires: &str,
    version: &str,
) -> Result<Skill, String> {
    let directory = skills_root().join(id);
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let document = format!(
        "---\nname: {name}\ndescription: {}\nkeywords: {}\ncategory: {}\nversion: {}\nrequires: {}\n---\n\n{}\n",
        description.trim(),
        keywords.trim(),
        category.trim(),
        version.trim(),
        requires.trim(),
        content.trim()
    );
    let path = directory.join("SKILL.md");
    std::fs::write(&path, &document).map_err(|error| error.to_string())?;
    Ok(parse_skill(id, &document, &path))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        })
}

#[allow(clippy::too_many_arguments)]
pub fn create_skill(
    name: &str,
    description: &str,
    content: &str,
    keywords: &str,
    category: &str,
    requires: &str,
) -> Result<Skill, String> {
    let name = name.trim();
    if name.is_empty() || content.trim().is_empty() {
        return Err("Le nom et le contenu sont obligatoires.".into());
    }
    let id = slugify(name);
    if skills_root().join(&id).exists() {
        return Err(format!("Une compétence « {name} » existe déjà."));
    }
    write_skill(
        &id,
        name,
        description,
        content,
        keywords,
        category,
        requires,
        "1.0",
    )
}

#[allow(clippy::too_many_arguments)]
pub fn update_skill(
    id: &str,
    name: &str,
    description: &str,
    content: &str,
    keywords: &str,
    category: &str,
    requires: &str,
) -> Result<Skill, String> {
    if !valid_id(id) {
        return Err("Identifiant de compétence invalide.".into());
    }
    let path = skills_root().join(id).join("SKILL.md");
    if !path.is_file() {
        return Err("Compétence introuvable.".into());
    }
    let raw = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
    let existing = parse_skill(id, &raw, &path);
    write_skill(
        id,
        name.trim(),
        description,
        content,
        keywords,
        category,
        requires,
        &existing.version,
    )
}

pub fn duplicate_skill(id: &str) -> Result<Skill, String> {
    let skills = list_skills()?;
    let source = skills
        .into_iter()
        .find(|skill| skill.id == id)
        .ok_or_else(|| "Compétence introuvable.".to_string())?;
    let mut name = format!("{} (copie)", source.name);
    let mut candidate = slugify(&name);
    let mut index = 2;
    while skills_root().join(&candidate).exists() {
        name = format!("{} (copie {index})", source.name);
        candidate = slugify(&name);
        index += 1;
    }
    write_skill(
        &candidate,
        &name,
        &source.description,
        &source.content,
        &source.keywords.join(", "),
        &source.category,
        &source.requires.join(", "),
        &source.version,
    )
}

pub fn restore_builtin_skills() -> Result<usize, String> {
    seed_builtin_skills()
}

pub fn restore_builtin_skill(id: &str) -> Result<Skill, String> {
    let Some((_, document)) = BUILTIN_SKILLS
        .iter()
        .find(|(builtin_id, _)| *builtin_id == id)
    else {
        return Err("Cette compétence n'est pas intégrée.".into());
    };
    let directory = skills_root().join(id);
    let file = directory.join("SKILL.md");
    if file.is_file() {
        return Err("La compétence existe déjà.".into());
    }
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    std::fs::write(&file, document).map_err(|error| error.to_string())?;
    Ok(parse_skill(id, document, &file))
}

pub fn delete_skill(id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("Identifiant de compétence invalide.".into());
    }
    let root = skills_root();
    let directory = root.join(id);
    if !directory.starts_with(&root) || !directory.is_dir() {
        return Err("Compétence introuvable.".into());
    }
    std::fs::remove_dir_all(directory).map_err(|error| error.to_string())
}

// ---- Import par URL (M13) ----------------------------------------------

/// Compétence téléchargée, validée et prête à être confirmée.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkillDraft {
    pub source_url: String,
    pub id: String,
    pub name: String,
    pub description: String,
    pub content: String,
    pub keywords: Vec<String>,
    pub category: String,
    pub version: String,
    pub requires: Vec<String>,
    /// `true` si la source était un manifeste JSON, `false` pour un SKILL.md.
    pub manifest: bool,
}

fn sanitize_frontmatter(value: &str) -> String {
    value
        .replace(['\r', '\n'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn normalize_category(raw: &str) -> String {
    let category = raw.trim().to_lowercase();
    match category.as_str() {
        "development" | "writing" | "analysis" | "productivity" | "learning" | "system"
        | "other" => category,
        _ => "other".into(),
    }
}

fn normalize_keywords(raw: &[String]) -> Vec<String> {
    let mut keywords: Vec<String> = raw
        .iter()
        .map(|keyword| sanitize_frontmatter(keyword).to_lowercase())
        .filter(|keyword| !keyword.is_empty())
        .collect();
    keywords.sort();
    keywords.dedup();
    keywords.truncate(20);
    keywords
}

fn looks_binary(bytes: &[u8]) -> bool {
    if bytes.contains(&0) {
        return true;
    }
    let control = bytes
        .iter()
        .filter(|byte| **byte < 0x09 || (**byte > 0x0d && **byte < 0x20))
        .count();
    control > 0 && control * 100 > bytes.len()
}

fn skill_id_from_url(source_url: &str, fallback: &str) -> String {
    let parsed = reqwest::Url::parse(source_url).ok();
    let candidate = parsed
        .as_ref()
        .and_then(|url| url.path_segments())
        .and_then(|mut segments| segments.rfind(|segment| !segment.is_empty()))
        .map(|segment| segment.trim_end_matches(".md").to_string())
        .filter(|segment| !segment.is_empty())
        .unwrap_or_else(|| slugify(fallback));
    let id = slugify(&candidate);
    if id.is_empty() {
        slugify(fallback)
    } else {
        id
    }
}

/// Valide un document de compétence : SKILL.md (frontmatter ou titre) ou
/// manifeste JSON `{name, content, description?, keywords?, category?}`.
pub fn parse_skill_draft(source_url: &str, raw: &str) -> Result<SkillDraft, String> {
    let text = raw.trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Err("Le document téléchargé est vide.".into());
    }
    if text.len() > SKILL_URL_MAX_BYTES {
        return Err(format!(
            "Compétence trop volumineuse ({} octets, maximum {}).",
            text.len(),
            SKILL_URL_MAX_BYTES
        ));
    }
    if text.starts_with('{') {
        let value: serde_json::Value = serde_json::from_str(text)
            .map_err(|error| format!("Manifeste JSON invalide : {error}"))?;
        if value.get("files").is_some() {
            return Err(
                "Les manifestes multi-fichiers ne sont pas pris en charge : fournissez un \
                 SKILL.md ou un manifeste avec un contenu inline."
                    .into(),
            );
        }
        let name = value
            .get("name")
            .and_then(|value| value.as_str())
            .map(sanitize_frontmatter)
            .filter(|name| !name.is_empty())
            .ok_or("Le manifeste doit contenir un champ « name ».")?;
        let content = value
            .get("content")
            .or_else(|| value.get("skill"))
            .or_else(|| value.get("body"))
            .and_then(|value| value.as_str())
            .map(str::trim)
            .filter(|content| !content.is_empty())
            .ok_or("Le manifeste doit contenir un champ « content » non vide.")?
            .to_string();
        if content.chars().count() > SKILL_CONTENT_MAX_CHARS {
            return Err(format!(
                "Contenu limité à {SKILL_CONTENT_MAX_CHARS} caractères."
            ));
        }
        let description = value
            .get("description")
            .and_then(|value| value.as_str())
            .map(sanitize_frontmatter)
            .unwrap_or_default();
        let keywords = match value.get("keywords") {
            Some(serde_json::Value::Array(items)) => items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect::<Vec<_>>(),
            Some(serde_json::Value::String(items)) => items
                .split(',')
                .map(|item| item.trim().to_string())
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        let requires = match value.get("requires") {
            Some(serde_json::Value::Array(items)) => items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .filter(|item| matches!(item.as_str(), "web" | "vision" | "tools" | "artifacts"))
                .collect::<Vec<_>>(),
            Some(serde_json::Value::String(items)) => items
                .split(',')
                .map(|item| item.trim().to_lowercase())
                .filter(|item| matches!(item.as_str(), "web" | "vision" | "tools" | "artifacts"))
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        return Ok(SkillDraft {
            source_url: source_url.to_string(),
            id: skill_id_from_url(source_url, &name),
            name,
            description,
            content,
            keywords: normalize_keywords(&keywords),
            category: normalize_category(
                value
                    .get("category")
                    .and_then(|value| value.as_str())
                    .unwrap_or("other"),
            ),
            version: value
                .get("version")
                .and_then(|value| value.as_str())
                .map(sanitize_frontmatter)
                .filter(|version| !version.is_empty())
                .unwrap_or_else(|| "1.0".into()),
            requires,
            manifest: true,
        });
    }

    let has_frontmatter = text.starts_with("---");
    let has_heading = text.lines().any(|line| line.trim_start().starts_with("# "));
    if !has_frontmatter && !has_heading {
        return Err(
            "Format de compétence invalide : SKILL.md doit commencer par un frontmatter ou un \
             titre Markdown (# Titre), ou fournissez un manifeste JSON."
                .into(),
        );
    }
    let fallback = text
        .lines()
        .find_map(|line| line.strip_prefix("# ").map(str::trim))
        .filter(|heading| !heading.is_empty())
        .unwrap_or("competence-importee");
    let id = skill_id_from_url(source_url, fallback);
    let skill = parse_skill(&id, text, Path::new(source_url));
    if skill.content.chars().count() > SKILL_CONTENT_MAX_CHARS {
        return Err(format!(
            "Contenu limité à {SKILL_CONTENT_MAX_CHARS} caractères."
        ));
    }
    Ok(SkillDraft {
        source_url: source_url.to_string(),
        id,
        name: skill.name,
        description: skill.description,
        content: skill.content,
        keywords: normalize_keywords(&skill.keywords),
        category: normalize_category(&skill.category),
        version: skill.version,
        requires: skill.requires,
        manifest: false,
    })
}

/// Télécharge une compétence depuis une URL http(s), avec timeout, taille
/// maximale et redirections limitées. Aucun secret n'est journalisé.
pub async fn fetch_skill_url(url: &str) -> Result<SkillDraft, String> {
    let parsed = reqwest::Url::parse(url.trim())
        .map_err(|_| "URL invalide : fournissez une adresse http(s) complète.".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Schéma refusé : seules les URL http(s) sont autorisées pour l'import.".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URL refusée : identifiants intégrés à l'adresse.".into());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(SKILL_URL_MAX_REDIRECTS))
        .user_agent("glm-desktop-skill-import/1.23")
        .build()
        .map_err(|error| format!("Client HTTP indisponible : {error}"))?;
    let mut response = client
        .get(parsed)
        .send()
        .await
        .map_err(|error| format!("Téléchargement impossible : {error}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!(
            "Le serveur a répondu {} : import impossible.",
            status.as_u16()
        ));
    }
    if let Some(length) = response.content_length() {
        if length > SKILL_URL_MAX_BYTES as u64 {
            return Err(format!(
                "Compétence trop volumineuse ({length} octets, maximum {SKILL_URL_MAX_BYTES})."
            ));
        }
    }
    let mut body: Vec<u8> = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("Lecture interrompue : {error}"))?
    {
        if body.len() + chunk.len() > SKILL_URL_MAX_BYTES {
            return Err(format!(
                "Compétence trop volumineuse (maximum {SKILL_URL_MAX_BYTES} octets)."
            ));
        }
        body.extend_from_slice(&chunk);
    }
    if looks_binary(&body) {
        return Err("Contenu binaire refusé : une compétence doit être du texte UTF-8.".into());
    }
    let text = String::from_utf8(body)
        .map_err(|_| "Contenu non UTF-8 refusé : une compétence doit être du texte.".to_string())?;
    parse_skill_draft(url, &text)
}

fn unique_skill_id(base: &str) -> String {
    let mut candidate = slugify(base);
    let mut index = 2;
    while skills_root().join(&candidate).exists() {
        candidate = format!("{}-{index}", slugify(base));
        index += 1;
    }
    candidate
}

/// Écrit une compétence validée dans `~/.local/share/glm-desktop/skills/<id>/`.
pub fn import_skill_draft(draft: &SkillDraft) -> Result<Skill, String> {
    let name = sanitize_frontmatter(&draft.name);
    let content = draft.content.trim();
    if name.is_empty() || content.is_empty() {
        return Err("Le nom et le contenu de la compétence sont obligatoires.".into());
    }
    if content.chars().count() > SKILL_CONTENT_MAX_CHARS {
        return Err(format!(
            "Contenu limité à {SKILL_CONTENT_MAX_CHARS} caractères."
        ));
    }
    let id = unique_skill_id(if draft.id.trim().is_empty() {
        &name
    } else {
        &draft.id
    });
    if !valid_id(&id) {
        return Err("Identifiant de compétence invalide.".into());
    }
    write_skill(
        &id,
        &name,
        &sanitize_frontmatter(&draft.description),
        content,
        &normalize_keywords(&draft.keywords).join(", "),
        &normalize_category(&draft.category),
        &draft.requires.join(", "),
        &sanitize_frontmatter(&draft.version),
    )
}

// ---- Moteur de correspondance ------------------------------------------

/// Normalise pour la comparaison : minuscules, sans accents, ponctuation
/// remplacée par des espaces.
pub fn normalize(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut previous_space = true;
    for character in input.to_lowercase().chars() {
        let mapped = match character {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ÿ' | 'ý' => 'y',
            'ñ' => 'n',
            'œ' => 'o',
            'æ' => 'a',
            other => other,
        };
        if mapped.is_alphanumeric() {
            output.push(mapped);
            previous_space = false;
        } else if !previous_space {
            output.push(' ');
            previous_space = true;
        }
    }
    output.trim().to_string()
}

const STOPWORDS: &[&str] = &[
    "les", "des", "une", "que", "qui", "pour", "avec", "dans", "sur", "par", "pas", "plus", "est",
    "sont", "the", "and", "for", "with", "from", "this", "that", "are", "was", "not", "but", "you",
    "your", "can", "will", "aux", "du", "au", "le", "la", "un", "et", "ou", "en", "de", "ce",
    "cet", "cette", "ces", "mon", "ma", "mes", "ton", "ta", "tes", "son", "sa", "ses", "notre",
    "nos", "votre", "vos", "leur", "leurs", "je", "tu", "il", "elle", "on", "nous", "vous", "ils",
    "elles", "me", "te", "se", "moi", "toi", "lui", "eux", "tout", "tous", "toute", "toutes",
    "autre", "autres", "meme", "aussi", "bien", "peu", "beaucoup", "trop", "assez", "ne", "ni",
    "car", "donc", "mais", "si", "quand", "comment", "pourquoi", "quoi", "dont", "sans", "sous",
    "chez", "vers", "entre", "comme", "faire", "fait", "fais", "veux", "veut", "peux", "peut",
    "suis", "sommes", "etes", "etre", "avoir", "avons", "avez", "ont", "cela", "ca", "ceci",
    "celui", "celle", "ceux", "celles", "ici", "alors", "apres", "avant", "deja", "encore",
    "jamais", "toujours", "rien", "chose", "choses", "an", "of", "to", "in", "on", "at", "by",
    "it", "is", "be", "as", "or", "if", "we", "they", "he", "she", "his", "her", "its", "our",
    "their", "my", "me", "do", "does", "did", "have", "has", "had", "into", "about", "over",
    "under", "after", "before", "just", "like", "need", "want", "please", "using", "used", "use",
    "make", "made", "get", "got", "all", "any", "some", "more", "most", "than", "then", "there",
    "here", "what", "when", "where", "which", "who", "why", "how", "also", "very", "too", "so",
    "up", "down", "out", "off", "only", "own", "same", "such", "both", "each", "few", "others",
];

fn is_generic_keyword(normalized: &str) -> bool {
    let parts: Vec<&str> = normalized.split_whitespace().collect();
    parts.is_empty() || parts.iter().all(|part| STOPWORDS.contains(part))
}

fn tokens(input: &str) -> BTreeSet<String> {
    normalize(input)
        .split_whitespace()
        .filter(|token| token.chars().count() >= 3 && !STOPWORDS.contains(token))
        .map(str::to_string)
        .collect()
}

/// Score brut d'une compétence sur une requête. Le corps n'est jamais lu.
pub fn score_skill(skill: &Skill, query: &str) -> f64 {
    let query_norm = format!(" {} ", normalize(query));
    if query_norm.trim().is_empty() {
        return 0.0;
    }
    let query_tokens = tokens(query);
    let mut score = 0.0f64;

    let name_norm = normalize(&skill.name);

    if !name_norm.is_empty() && query_norm.contains(&format!(" {name_norm} ")) {
        score += 8.0;
    }
    for keyword in &skill.keywords {
        let keyword_norm = normalize(keyword);
        if keyword_norm.is_empty() || is_generic_keyword(&keyword_norm) {
            continue;
        }
        if query_norm.contains(&format!(" {keyword_norm} ")) {
            score += 5.0 + (keyword_norm.split_whitespace().count() as f64).min(2.0);
        }
    }

    let name_tokens = tokens(&skill.name);
    let id_tokens = tokens(&skill.id.replace('-', " "));
    let description_tokens = tokens(&skill.description);
    for token in &query_tokens {
        if name_tokens.contains(token) {
            score += 2.0;
        }
        if id_tokens.contains(token) {
            score += 1.5;
        }
        if description_tokens.contains(token) {
            score += 2.0;
        }
    }
    score
}

/// Retourne la meilleure compétence, ou deux si elles sont quasi ex æquo.
/// Le seuil évite les déclenchements sur un mot isolé sans rapport.
#[allow(dead_code)]
pub fn match_skills(query: &str, limit: usize) -> Vec<SkillMatch> {
    match_skills_allowed(query, limit, None)
}

/// Matching limité à l'allowlist d'un bot (vide = toutes, `__none__` = aucune).
pub fn match_skills_allowed(
    query: &str,
    limit: usize,
    allowed: Option<&[String]>,
) -> Vec<SkillMatch> {
    let Ok(skills) = list_skills() else {
        return Vec::new();
    };
    let skills: Vec<Skill> = skills
        .into_iter()
        .filter(|skill| {
            allowed
                .map(|list| glm_core::allowlist_allows(list, &skill.id))
                .unwrap_or(true)
        })
        .collect();
    let mut scored: Vec<(f64, Skill)> = skills
        .into_iter()
        .map(|skill| {
            let raw = score_skill(&skill, query);
            (raw, skill)
        })
        .filter(|(raw, _)| *raw >= MATCH_THRESHOLD)
        .collect();
    scored.sort_by(|left, right| {
        right
            .0
            .partial_cmp(&left.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let Some((best_score, _)) = scored.first() else {
        return Vec::new();
    };
    let best_score = *best_score;

    scored
        .into_iter()
        .filter(|(score, _)| *score >= MATCH_THRESHOLD)
        .take(limit.clamp(1, 2))
        .enumerate()
        .filter(|(index, (score, _))| *index == 0 || *score >= best_score * 0.85)
        .map(|(_, (raw, skill))| SkillMatch {
            skill,
            score: (raw / 14.0).min(1.0),
        })
        .collect()
}

/// Résolution explicite (`/skill id`) : pas de seuil, ordre fourni.
#[allow(dead_code)]
pub fn skills_by_ids(ids: &[String]) -> Vec<SkillMatch> {
    skills_by_ids_allowed(ids, None)
}

/// Résolution explicite `/skill id` limitée à l'allowlist du bot.
pub fn skills_by_ids_allowed(ids: &[String], allowed: Option<&[String]>) -> Vec<SkillMatch> {
    let Ok(skills) = list_skills() else {
        return Vec::new();
    };
    let mut selected = Vec::new();
    for id in ids.iter().take(2) {
        if !allowed
            .map(|list| glm_core::allowlist_allows(list, id))
            .unwrap_or(true)
        {
            continue;
        }
        if let Some(skill) = skills.iter().find(|skill| &skill.id == id) {
            selected.push(SkillMatch {
                skill: skill.clone(),
                score: 1.0,
            });
        }
    }
    selected
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn demo(id: &str, name: &str, description: &str, keywords: &str) -> Skill {
        parse_skill(
            id,
            &format!(
                "---\nname: {name}\ndescription: {description}\nkeywords: {keywords}\ncategory: development\nversion: 2.3\nrequires: tools, web\n---\n\n# Corps\n\nÉtape secrète quantum."
            ),
            Path::new("/tmp/SKILL.md"),
        )
    }

    #[test]
    fn parses_extended_frontmatter() {
        let skill = demo(
            "revue-code",
            "Revue de code",
            "Relire du code",
            "revue de code, code review, sécurité",
        );
        assert_eq!(skill.keywords.len(), 3);
        assert_eq!(skill.category, "development");
        assert_eq!(skill.version, "2.3");
        assert_eq!(skill.requires, vec!["tools", "web"]);
        assert!(skill.builtin);
        assert!(skill.content.starts_with("# Corps"));
    }

    #[test]
    fn falls_back_for_personal_skills() {
        let skill = parse_skill("perso", "# Titre\n\nPremière phrase.", Path::new("/tmp"));
        assert_eq!(skill.name, "Titre");
        assert!(!skill.builtin);
        assert_eq!(skill.category, "other");
        assert!(skill.keywords.is_empty());
    }

    #[test]
    fn normalizes_accents_and_case() {
        assert_eq!(normalize("Sécurité  ÉLECTRIQUE !"), "securite electrique");
        assert_eq!(normalize("Révision-de-code"), "revision de code");
    }

    #[test]
    fn scores_name_keywords_and_description_but_never_the_body() {
        let skill = demo(
            "revue-securite",
            "Revue de sécurité",
            "Audite les entrées et les secrets",
            "securite, security, owasp",
        );
        assert!(score_skill(&skill, "fais une revue de securite") >= 10.0);
        assert!(score_skill(&skill, "security audit") >= 5.0);
        assert!(score_skill(&skill, "audite les secrets") >= 4.0);
        assert_eq!(score_skill(&skill, "quantum"), 0.0);
        assert_eq!(score_skill(&skill, "étape secrète quantum"), 0.0);
    }

    #[test]
    fn matching_respects_bot_allowlist() {
        let _guard = env_lock();
        let directory = tempfile::tempdir().expect("tempdir");
        let previous = std::env::var_os("XDG_DATA_HOME");
        std::env::set_var("XDG_DATA_HOME", directory.path());
        seed_builtin_skills().expect("seed");
        let query = "fais une revue de code avec audit de securite";
        let all = match_skills_allowed(query, 2, None);
        assert!(!all.is_empty());
        let restricted = match_skills_allowed(query, 2, Some(&["traduction-pro".to_string()]));
        assert!(
            restricted.is_empty(),
            "matching hors allowlist: {restricted:?}"
        );
        let revue = match_skills_allowed(
            query,
            2,
            Some(&["revue-code".to_string(), "revue-securite".to_string()]),
        );
        assert!(!revue.is_empty());
        assert!(revue
            .iter()
            .all(|entry| ["revue-code", "revue-securite"].contains(&entry.skill.id.as_str())));
        assert!(
            skills_by_ids_allowed(&["revue-code".into()], Some(&["traduction-pro".into()]))
                .is_empty()
        );
        assert_eq!(
            skills_by_ids_allowed(&["revue-code".into()], Some(&["revue-code".into()])).len(),
            1
        );
        assert!(match_skills_allowed(query, 2, Some(&["__none__".into()])).is_empty());
        match previous {
            Some(value) => std::env::set_var("XDG_DATA_HOME", value),
            None => std::env::remove_var("XDG_DATA_HOME"),
        }
    }

    #[test]
    fn threshold_avoids_weak_matches() {
        let low = demo("x", "X", "Chose", "outil");
        assert!(score_skill(&low, "chose") < MATCH_THRESHOLD);
    }

    #[test]
    fn artcraft_skill_matches_without_generic_false_positives() {
        let _guard = env_lock();
        let directory = tempfile::tempdir().expect("tempdir");
        let previous = std::env::var_os("XDG_DATA_HOME");
        std::env::set_var("XDG_DATA_HOME", directory.path());
        seed_builtin_skills().expect("seed");
        let query = "j'ai installé la suite ArtCraft sur mon système je veux que tu connectes tous les outils que possède la suite pour ton usage";
        let matches = match_skills_allowed(query, 2, None);
        assert_eq!(
            matches.first().map(|entry| entry.skill.id.as_str()),
            Some("artcraft-suite"),
            "matches: {matches:?}"
        );
        assert!(matches
            .iter()
            .all(|entry| entry.skill.id == "artcraft-suite"));
        let generic = demo(
            "redaction-pro",
            "Rédaction professionnelle",
            "Produit rapports, emails, notes et lettres structurés, au bon ton, prêts à envoyer.",
            "ton, rapport",
        );
        assert!(
            score_skill(&generic, "je veux que tu fasses cela pour ton usage") < MATCH_THRESHOLD
        );
        let (_, document) = BUILTIN_SKILLS
            .iter()
            .find(|(id, _)| *id == "artcraft-suite")
            .expect("skill artcraft-suite");
        for marker in [
            "mcp__artcraft__craft_list_apps",
            "mcp__artcraft__craft_find_tools",
            "mcp__artcraft__craft_describe_tool",
            "mcp__artcraft__craft_call_tool",
            "pas de `craft-ai-mcp` en shell",
            "VectorCraft",
        ] {
            assert!(document.contains(marker), "marqueur manquant : {marker}");
        }
        match previous {
            Some(value) => std::env::set_var("XDG_DATA_HOME", value),
            None => std::env::remove_var("XDG_DATA_HOME"),
        }
    }

    #[test]
    fn builtin_library_is_complete_and_dense() {
        assert_eq!(BUILTIN_SKILLS.len(), 39);
        for (id, document) in BUILTIN_SKILLS {
            let skill = parse_skill(id, document, Path::new(id));
            assert!(!skill.name.is_empty(), "{id}");
            assert!(skill.description.chars().count() > 20, "{id}");
            assert!(document.lines().count() >= 60, "{id}");
            assert!(!skill.keywords.is_empty(), "{id}");
            assert!(
                [
                    "development",
                    "writing",
                    "analysis",
                    "productivity",
                    "learning",
                    "system"
                ]
                .contains(&skill.category.as_str()),
                "{id}: catégorie {}",
                skill.category
            );
        }
    }

    #[test]
    fn youtube_manager_skill_documents_required_workflow() {
        let (id, document) = BUILTIN_SKILLS
            .iter()
            .find(|(id, _)| *id == "youtube-manager")
            .expect("skill youtube-manager");
        assert!(is_builtin("youtube-manager"));
        let skill = parse_skill(id, document, Path::new("youtube-manager/SKILL.md"));
        assert!(skill
            .keywords
            .iter()
            .any(|keyword| keyword.contains("youtube")));
        assert_eq!(skill.category, "productivity");
        for marker in [
            "Google Cloud",
            "YouTube Data API v3",
            "YouTube Analytics API",
            "glm youtube login --client",
            "glm youtube status",
            "100 caractères",
            "chapitres horodatés",
            "privé",
            "confirmed_by_user=true",
            "publish_at",
            "RFC 3339",
            "youtube_playlist_create",
            "youtube_list_comments",
            "youtube_reply_comment",
            "youtube_moderate_comment",
            "youtube_analytics_report",
            "subscribersGained",
            "search.list",
            "10 000 unités",
            "80 %",
            "quotaExceeded",
            "invalid_grant",
        ] {
            assert!(document.contains(marker), "section manquante : {marker}");
        }
    }

    #[test]
    fn video_producer_skill_references_exact_studio_tools() {
        let (id, document) = BUILTIN_SKILLS
            .iter()
            .find(|(id, _)| *id == "video-producer")
            .expect("skill video-producer");
        assert!(is_builtin("video-producer"));
        let skill = parse_skill(id, document, Path::new("video-producer/SKILL.md"));
        assert!(skill
            .keywords
            .iter()
            .any(|keyword| keyword.contains("vidéo") || keyword.contains("video")));
        for marker in [
            "une seule question groupée",
            "8 à 12 secondes",
            "35 mots maximum",
            "Hook en ouverture",
            "appel à l'action",
            "docs/STORYBOARD.md",
            "studio_create_video",
            "studio_job_status",
            "studio_list_jobs",
            "studio_cancel_job",
            "studio_render_thumbnail",
            "images d'outil",
            "ffmpeg",
            "rsvg-convert",
            "musique fournie par l'utilisateur",
            "youtube_upload_video",
            "youtube_set_thumbnail",
            "privé",
            "confirmed_by_user=true",
        ] {
            assert!(document.contains(marker), "élément manquant : {marker}");
        }
    }

    #[test]
    fn exposes_plugin_origin_from_frontmatter() {
        let raw = "---\nname: Hello\ndescription: Compétence de plugin\nplugin: plugin-hello\n---\n\n# Hello\n\nContenu.";
        let skill = parse_skill("hello-skill", raw, Path::new("/tmp/SKILL.md"));
        assert_eq!(skill.plugin.as_deref(), Some("plugin-hello"));
        assert!(!skill.builtin);
        let builtin = parse_skill(
            "revue-code",
            "---\nname: Revue\n---\n\n# Revue",
            Path::new("x"),
        );
        assert!(builtin.plugin.is_none());
    }

    #[test]
    fn seed_is_idempotent_and_never_overwrites() {
        let _guard = env_lock();
        let directory = tempfile::tempdir().expect("tempdir");
        std::env::set_var("XDG_DATA_HOME", directory.path());
        let first = seed_builtin_skills().expect("seed");
        assert_eq!(first, 39);
        let second = seed_builtin_skills().expect("seed 2");
        assert_eq!(second, 0);

        let target = skills_root().join("revue-code").join("SKILL.md");
        std::fs::write(&target, "---\nname: Perso\n---\n\nContenu personnel.\n").expect("write");
        let third = seed_builtin_skills().expect("seed 3");
        assert_eq!(third, 0);
        let content = std::fs::read_to_string(&target).expect("read");
        assert!(content.contains("Contenu personnel"));
        std::env::remove_var("XDG_DATA_HOME");
    }

    #[test]
    fn restores_only_a_missing_builtin() {
        let _guard = env_lock();
        let directory = tempfile::tempdir().expect("tempdir");
        std::env::set_var("XDG_DATA_HOME", directory.path());
        seed_builtin_skills().expect("seed");
        delete_skill("maitre-git").expect("delete");
        assert!(!skills_root().join("maitre-git").exists());
        let restored = restore_builtin_skills().expect("restore");
        assert_eq!(restored, 1);
        let skills = list_skills().expect("list");
        assert!(skills.iter().any(|skill| skill.id == "maitre-git"));
        std::env::remove_var("XDG_DATA_HOME");
    }

    #[test]
    fn duplicates_and_updates_skills() {
        let _guard = env_lock();
        let directory = tempfile::tempdir().expect("tempdir");
        std::env::set_var("XDG_DATA_HOME", directory.path());
        seed_builtin_skills().expect("seed");
        let copy = duplicate_skill("revue-code").expect("duplicate");
        assert!(copy.name.ends_with("(copie)"));
        assert!(!copy.builtin);
        let updated = update_skill(
            "revue-code",
            "Revue de code",
            "Description modifiée",
            "# Nouveau corps\n\nÉtapes.",
            "revue, review",
            "development",
            "tools",
        )
        .expect("update");
        assert_eq!(updated.description, "Description modifiée");
        assert!(updated.content.contains("Nouveau corps"));
        std::env::remove_var("XDG_DATA_HOME");
    }

    #[test]
    fn returns_two_skills_on_a_tie_and_never_scores_the_body() {
        let _guard = env_lock();
        let directory = tempfile::tempdir().expect("tempdir");
        std::env::set_var("XDG_DATA_HOME", directory.path());
        seed_builtin_skills().expect("seed");
        for (id, name) in [("test-a", "Alpha"), ("test-b", "Beta")] {
            write_skill(
                id,
                name,
                "Méthode identique",
                "# Corps

Contenu.",
                "zebre, xylophone",
                "development",
                "",
                "1.0",
            )
            .expect("skill");
        }
        write_skill(
            "corps-secret",
            "Corps secret",
            "Description sans rapport",
            "# Corps

zebre xylophone",
            "aucun",
            "other",
            "",
            "1.0",
        )
        .expect("skill");
        let matches = match_skills("zebre xylophone", 2);
        assert_eq!(matches.len(), 2);
        assert!(matches.iter().all(|entry| entry.skill.id != "corps-secret"));
        assert!(matches.iter().all(|entry| entry.score <= 1.0));
        std::env::remove_var("XDG_DATA_HOME");
    }

    #[test]
    fn rejects_traversal_ids() {
        assert!(delete_skill("../etc").is_err());
        assert!(delete_skill("a/b").is_err());
    }

    // ---- Import par URL ------------------------------------------------

    fn draft_markdown() -> &'static str {
        "---\nname: Revue ciblée\ndescription: Relit un diff court\nkeywords: revue, diff\ncategory: development\nversion: 1.2\nrequires: tools\n---\n\n# Méthode\n\n1. Lire le diff.\n"
    }

    #[test]
    fn parses_markdown_and_manifest_drafts() {
        let draft = parse_skill_draft(
            "https://exemple.test/skills/revue/SKILL.md",
            draft_markdown(),
        )
        .expect("SKILL.md");
        assert_eq!(draft.id, "skill");
        assert_eq!(draft.name, "Revue ciblée");
        assert_eq!(draft.keywords, vec!["diff", "revue"]);
        assert_eq!(draft.category, "development");
        assert!(!draft.manifest);
        assert!(draft.content.starts_with("# Méthode"));

        let manifest = r##"{
            "name": "Rédaction claire",
            "content": "# Méthode\n\n1. Écrire court.",
            "description": "Rédige des messages",
            "keywords": "email, clair",
            "category": "writing",
            "requires": ["tools", "inconnu"],
            "version": "2.0"
        }"##;
        let draft =
            parse_skill_draft("https://exemple.test/manifest.json", manifest).expect("manifeste");
        assert!(draft.manifest);
        assert_eq!(draft.id, "manifest-json");
        assert_eq!(draft.keywords, vec!["clair", "email"]);
        assert_eq!(draft.requires, vec!["tools"]);
    }

    #[test]
    fn rejects_invalid_skill_documents() {
        assert!(parse_skill_draft("https://x.test/a", "").is_err());
        assert!(parse_skill_draft("https://x.test/a", "du texte sans titre").is_err());
        assert!(parse_skill_draft("https://x.test/a", "{").is_err());
        assert!(parse_skill_draft("https://x.test/a", r#"{"name":"Sans contenu"}"#).is_err());
        assert!(
            parse_skill_draft("https://x.test/a", r#"{"name":"Multi","files":["a.md"]}"#).is_err()
        );
        assert!(parse_skill_draft(
            "https://x.test/a",
            &format!(
                "{{\"name\":\"Long\",\"content\":\"{}\"}}",
                "x".repeat(SKILL_CONTENT_MAX_CHARS + 1)
            )
        )
        .is_err());
    }

    #[test]
    fn imports_a_valid_draft_into_the_skills_folder() {
        let _guard = env_lock();
        let directory = tempfile::tempdir().expect("tempdir");
        std::env::set_var("XDG_DATA_HOME", directory.path());
        let draft = parse_skill_draft("https://exemple.test/revue.md", draft_markdown())
            .expect("brouillon");
        let skill = import_skill_draft(&draft).expect("import");
        assert!(skill.id.starts_with("revue"));
        assert!(!skill.builtin);
        assert_eq!(skill.name, "Revue ciblée");
        assert!(skills_root().join(&skill.id).join("SKILL.md").is_file());
        // Une seconde importation ne remplace pas la première.
        let second = import_skill_draft(&draft).expect("import 2");
        assert_ne!(second.id, skill.id);
        std::env::remove_var("XDG_DATA_HOME");
    }

    struct LocalServer {
        url: String,
        handle: Option<std::thread::JoinHandle<()>>,
    }

    impl LocalServer {
        fn respond(status: &str, body: &str) -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
            let address = listener.local_addr().expect("adresse");
            let status = status.to_string();
            let body = body.to_string();
            let handle = std::thread::spawn(move || {
                if let Ok((mut stream, _)) = listener.accept() {
                    use std::io::{Read, Write};
                    let mut buffer = [0u8; 2048];
                    let _ = stream.read(&mut buffer);
                    let response = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(response.as_bytes());
                }
            });
            Self {
                url: format!("http://{address}/SKILL.md"),
                handle: Some(handle),
            }
        }

        fn redirect_loop() -> Self {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
            let address = listener.local_addr().expect("adresse");
            let handle = std::thread::spawn(move || {
                use std::io::{Read, Write};
                for _ in 0..10 {
                    let Ok((mut stream, _)) = listener.accept() else {
                        break;
                    };
                    let mut buffer = [0u8; 2048];
                    let _ = stream.read(&mut buffer);
                    let response = format!(
                        "HTTP/1.1 302 Found\r\nLocation: http://{address}/boucle\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    let _ = stream.write_all(response.as_bytes());
                }
            });
            Self {
                url: format!("http://{address}/boucle"),
                handle: Some(handle),
            }
        }

        fn finish(mut self) {
            // Le thread s'arrête seul après sa réponse (ou reste en attente
            // pour un serveur de redirection) : on ne bloque jamais le test.
            let _ = self.handle.take();
        }
    }

    #[tokio::test]
    async fn fetches_markdown_over_http_and_writes_it() {
        let directory = tempfile::tempdir().expect("tempdir");
        let server = LocalServer::respond("200 OK", draft_markdown());
        let url = server.url.clone();
        let draft = fetch_skill_url(&url).await.expect("téléchargement");
        assert_eq!(draft.name, "Revue ciblée");
        assert_eq!(draft.source_url, url);
        server.finish();
        let _guard = env_lock();
        std::env::set_var("XDG_DATA_HOME", directory.path());
        let skill = import_skill_draft(&draft).expect("écriture");
        assert!(skill.path.ends_with("SKILL.md"));
        std::env::remove_var("XDG_DATA_HOME");
    }

    #[tokio::test]
    async fn surfaces_http_errors_and_refusals() {
        let server = LocalServer::respond("404 Not Found", "absent");
        let url = server.url.clone();
        let error = fetch_skill_url(&url).await.expect_err("404");
        assert!(error.contains("404"), "{error}");
        server.finish();

        let server = LocalServer::respond("200 OK", "pas un format de compétence");
        let url = server.url.clone();
        let error = fetch_skill_url(&url).await.expect_err("format");
        assert!(error.contains("Format"), "{error}");
        server.finish();

        let big = "x".repeat(SKILL_URL_MAX_BYTES + 1024);
        let server = LocalServer::respond("200 OK", &big);
        let url = server.url.clone();
        let error = fetch_skill_url(&url).await.expect_err("taille");
        assert!(error.contains("volumineuse"), "{error}");
        server.finish();

        let error = fetch_skill_url("file:///etc/passwd")
            .await
            .expect_err("schéma");
        assert!(error.contains("http"), "{error}");

        let server = LocalServer::redirect_loop();
        let url = server.url.clone();
        let error = fetch_skill_url(&url).await.expect_err("redirections");
        assert!(error.contains("Téléchargement impossible"), "{error}");
        server.finish();
    }
}
