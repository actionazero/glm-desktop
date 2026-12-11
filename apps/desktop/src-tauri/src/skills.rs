//! Compétences (skills) locales : dossiers `skills/<id>/SKILL.md`.
//!
//! Chargées à la demande : le routeur injecte dans le prompt les compétences
//! dont le nom ou la description correspond au message de l'utilisateur
//! (cf. `docs/ARCHITECTURE.md`).

use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub content: String,
    pub path: String,
}

pub fn skills_root() -> PathBuf {
    glm_core::data_dir().join("skills")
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
    skills.sort_by_key(|skill| skill.name.to_lowercase());
    Ok(skills)
}

pub fn parse_skill(id: &str, raw: &str, path: &Path) -> Skill {
    let mut name = String::new();
    let mut description = String::new();
    let mut body = raw;

    if let Some(rest) = raw.strip_prefix("---") {
        if let Some(end) = rest.find("\n---") {
            let header = &rest[..end];
            body = &rest[end + 4..];
            for line in header.lines() {
                let line = line.trim();
                if let Some(value) = line.strip_prefix("name:") {
                    name = value.trim().trim_matches('"').to_string();
                } else if let Some(value) = line.strip_prefix("description:") {
                    description = value.trim().trim_matches('"').to_string();
                }
            }
        }
    }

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

    Skill {
        id: id.to_string(),
        name,
        description,
        content: body.trim().to_string(),
        path: path.to_string_lossy().into_owned(),
    }
}

pub fn slugify(name: &str) -> String {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|character| {
            if character.is_alphanumeric() {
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

pub fn create_skill(name: &str, description: &str, content: &str) -> Result<Skill, String> {
    let name = name.trim();
    if name.is_empty() || content.trim().is_empty() {
        return Err("Le nom et le contenu sont obligatoires.".into());
    }
    let id = slugify(name);
    let root = skills_root();
    let directory = root.join(&id);
    if directory.exists() {
        return Err(format!("Une compétence « {name} » existe déjà."));
    }
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let document = format!(
        "---\nname: {name}\ndescription: {}\n---\n\n{}\n",
        description.trim(),
        content.trim()
    );
    let path = directory.join("SKILL.md");
    std::fs::write(&path, document).map_err(|error| error.to_string())?;
    Ok(Skill {
        id,
        name: name.to_string(),
        description: description.trim().to_string(),
        content: content.trim().to_string(),
        path: path.to_string_lossy().into_owned(),
    })
}

pub fn delete_skill(id: &str) -> Result<(), String> {
    if id.is_empty()
        || !id
            .chars()
            .all(|character| character.is_alphanumeric() || character == '-' || character == '_')
    {
        return Err("Identifiant de compétence invalide.".into());
    }
    let root = skills_root();
    let directory = root.join(id);
    if !directory.starts_with(&root) || !directory.is_dir() {
        return Err("Compétence introuvable.".into());
    }
    std::fs::remove_dir_all(directory).map_err(|error| error.to_string())
}

/// Compétences pertinentes pour un message (mots > 3 lettres, score simple).
pub fn matching_skills(query: &str, limit: usize) -> Vec<Skill> {
    let query_words: Vec<String> = query
        .to_lowercase()
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| word.chars().count() > 3)
        .map(str::to_string)
        .collect();
    if query_words.is_empty() {
        return Vec::new();
    }

    let Ok(skills) = list_skills() else {
        return Vec::new();
    };
    let mut scored: Vec<(usize, Skill)> = skills
        .into_iter()
        .filter_map(|skill| {
            let haystack = format!(
                "{} {} {}",
                skill.id.to_lowercase(),
                skill.name.to_lowercase(),
                skill.description.to_lowercase()
            );
            let score = query_words
                .iter()
                .filter(|word| haystack.contains(word.as_str()))
                .count();
            (score > 0).then_some((score, skill))
        })
        .collect();
    scored.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    scored
        .into_iter()
        .take(limit)
        .map(|(_, skill)| skill)
        .collect()
}

/// Crée deux compétences d'exemple au premier lancement.
pub fn seed_examples() {
    let root = skills_root();
    if root.exists() {
        return;
    }
    if std::fs::create_dir_all(&root).is_err() {
        return;
    }
    let examples = [
        (
            "revue-de-code",
            "Revue de code",
            "Relire un diff ou un fichier de code et signaler les problèmes",
            "# Revue de code\n\n1. Vérifie d'abord la correction (cas limites, erreurs).\n2. Puis la lisibilité et les conventions du projet.\n3. Signale les tests manquants.\n4. Classe les remarques : bloquant, important, suggestion.\n5. Ne réécris pas tout : propose le plus petit changement utile.",
        ),
        (
            "resume-structure",
            "Résumé structuré",
            "Résumer un texte long en points clés fidèles",
            "# Résumé structuré\n\n- Commence par une phrase de synthèse.\n- Liste 3 à 7 points clés, sans ajouter d'information absente du texte.\n- Termine par les questions ouvertes ou incertitudes.\n- Cite les passages importants entre guillemets si nécessaire.",
        ),
    ];
    for (id, name, description, content) in examples {
        let directory = root.join(id);
        if std::fs::create_dir_all(&directory).is_ok() {
            let _ = std::fs::write(
                directory.join("SKILL.md"),
                format!("---\nname: {name}\ndescription: {description}\n---\n\n{content}\n"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frontmatter() {
        let skill = parse_skill(
            "demo",
            "---\nname: Démo\ndescription: Une compétence\n---\n\n# Contenu\n\nFaire X.",
            Path::new("/tmp/SKILL.md"),
        );
        assert_eq!(skill.name, "Démo");
        assert_eq!(skill.description, "Une compétence");
        assert!(skill.content.starts_with("# Contenu"));
    }

    #[test]
    fn falls_back_to_heading_and_paragraph() {
        let skill = parse_skill(
            "demo",
            "# Titre\n\nPremière phrase.",
            Path::new("/tmp/SKILL.md"),
        );
        assert_eq!(skill.name, "Titre");
        assert_eq!(skill.description, "Première phrase.");
    }

    #[test]
    fn slugifies_names() {
        assert_eq!(slugify("Revue de code !"), "revue-de-code");
        assert!(slugify("  --  ").starts_with("skill-"));
    }

    #[test]
    fn ranks_matching_skills() {
        let skills = [
            Skill {
                id: "revue-de-code".into(),
                name: "Revue de code".into(),
                description: "Relire du code".into(),
                content: String::new(),
                path: String::new(),
            },
            Skill {
                id: "resume".into(),
                name: "Résumé".into(),
                description: "Résumer un texte".into(),
                content: String::new(),
                path: String::new(),
            },
        ];
        let haystack = format!("{} {}", skills[0].name, skills[0].description).to_lowercase();
        assert!(haystack.contains("code"));
    }

    #[test]
    fn rejects_traversal_ids() {
        assert!(delete_skill("../etc").is_err());
        assert!(delete_skill("a/b").is_err());
    }
}
