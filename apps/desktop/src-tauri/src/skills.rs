//! Compétences (skills) locales : dossiers `skills/<id>/SKILL.md`.
//!
//! Une bibliothèque de 24 compétences est embarquée dans le binaire. Elle est
//! copiée au démarrage uniquement si la compétence est absente : une
//! compétence existante (modifiée ou non) n'est jamais écrasée.
//!
//! Le moteur de correspondance ne lit que le nom, la description et les
//! keywords (jamais le corps), puis n'injecte le corps que des compétences
//! retenues.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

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

const STOPWORDS: [&str; 32] = [
    "les", "des", "une", "que", "qui", "pour", "avec", "dans", "sur", "par", "pas", "plus", "est",
    "sont", "the", "and", "for", "with", "from", "this", "that", "are", "was", "not", "but", "you",
    "your", "can", "will", "aux", "du", "au",
];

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
        if keyword_norm.is_empty() {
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
pub fn match_skills(query: &str, limit: usize) -> Vec<SkillMatch> {
    let Ok(skills) = list_skills() else {
        return Vec::new();
    };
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
pub fn skills_by_ids(ids: &[String]) -> Vec<SkillMatch> {
    let Ok(skills) = list_skills() else {
        return Vec::new();
    };
    let mut selected = Vec::new();
    for id in ids.iter().take(2) {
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
    fn threshold_avoids_weak_matches() {
        let low = demo("x", "X", "Chose", "outil");
        assert!(score_skill(&low, "chose") < MATCH_THRESHOLD);
    }

    #[test]
    fn builtin_library_is_complete_and_dense() {
        assert_eq!(BUILTIN_SKILLS.len(), 24);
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
    fn seed_is_idempotent_and_never_overwrites() {
        let _guard = env_lock();
        let directory = tempfile::tempdir().expect("tempdir");
        std::env::set_var("XDG_DATA_HOME", directory.path());
        let first = seed_builtin_skills().expect("seed");
        assert_eq!(first, 24);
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
}
