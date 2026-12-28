//! Instructions de projet (`AGENTS.md` / `.glm/AGENTS.md`) : lecture, édition
//! et injection dans le prompt système du chat et le planificateur de missions.

use std::path::{Path, PathBuf};

use glm_memory::Db;
use serde::Serialize;

/// Taille maximale lue/écrite pour un fichier d'instructions de projet.
pub const MAX_BYTES: usize = 32_000;
/// Longueur maximale injectée dans un prompt (le reste est tronqué).
pub const MAX_INJECT_CHARS: usize = 16_000;
pub const GLM_RELATIVE_PATH: &str = ".glm/AGENTS.md";
pub const ROOT_RELATIVE_PATH: &str = "AGENTS.md";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectInstructions {
    /// Chemin relatif du fichier actif (`.glm/AGENTS.md` ou `AGENTS.md`).
    pub relative_path: String,
    pub path: PathBuf,
    pub content: String,
    pub bytes: usize,
    pub updated_at: Option<i64>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInstructionsView {
    pub directory: String,
    pub relative_path: String,
    pub exists: bool,
    pub content: String,
    pub bytes: usize,
    pub updated_at: Option<i64>,
    pub truncated: bool,
}

fn modified_ms(metadata: &std::fs::Metadata) -> Option<i64> {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
}

fn truncate_chars(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    value.chars().take(max).collect()
}

fn read_candidate(
    directory: &Path,
    relative_path: &str,
) -> Result<Option<ProjectInstructions>, String> {
    let path = directory.join(relative_path);
    let metadata = match std::fs::metadata(&path) {
        Ok(metadata) if metadata.is_file() => metadata,
        Ok(_) => return Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Lecture de {relative_path} impossible : {error}")),
    };
    let raw = std::fs::read(&path)
        .map_err(|error| format!("Lecture de {relative_path} impossible : {error}"))?;
    let truncated = raw.len() > MAX_BYTES;
    let slice = if truncated {
        &raw[..MAX_BYTES]
    } else {
        &raw[..]
    };
    let content = String::from_utf8_lossy(slice).into_owned();
    Ok(Some(ProjectInstructions {
        relative_path: relative_path.to_string(),
        path,
        content,
        bytes: metadata.len() as usize,
        updated_at: modified_ms(&metadata),
        truncated,
    }))
}

/// Cherche les instructions actives : `.glm/AGENTS.md` prioritaire, puis
/// `AGENTS.md` à la racine du dossier.
pub fn active_instructions(directory: &Path) -> Result<Option<ProjectInstructions>, String> {
    if !directory.is_dir() {
        return Err(format!(
            "Dossier de travail introuvable : {}",
            directory.display()
        ));
    }
    if let Some(found) = read_candidate(directory, GLM_RELATIVE_PATH)? {
        return Ok(Some(found));
    }
    read_candidate(directory, ROOT_RELATIVE_PATH)
}

/// Vue UI : fichier actif ou cible par défaut (`.glm/AGENTS.md`, absent).
pub fn view_for_directory(directory: &Path) -> Result<ProjectInstructionsView, String> {
    if let Some(active) = active_instructions(directory)? {
        return Ok(ProjectInstructionsView {
            directory: directory.to_string_lossy().into_owned(),
            relative_path: active.relative_path,
            exists: true,
            content: active.content,
            bytes: active.bytes,
            updated_at: active.updated_at,
            truncated: active.truncated,
        });
    }
    Ok(ProjectInstructionsView {
        directory: directory.to_string_lossy().into_owned(),
        relative_path: GLM_RELATIVE_PATH.to_string(),
        exists: false,
        content: String::new(),
        bytes: 0,
        updated_at: None,
        truncated: false,
    })
}

/// Enregistre les instructions dans le fichier actif (ou `.glm/AGENTS.md`).
pub fn save_for_directory(
    directory: &Path,
    content: &str,
) -> Result<ProjectInstructionsView, String> {
    if !directory.is_dir() {
        return Err(format!(
            "Dossier de travail introuvable : {}",
            directory.display()
        ));
    }
    if content.len() > MAX_BYTES {
        return Err(format!(
            "Instructions trop volumineuses ({} octets, maximum {MAX_BYTES}).",
            content.len()
        ));
    }
    let relative_path = active_instructions(directory)?
        .map(|active| active.relative_path)
        .unwrap_or_else(|| GLM_RELATIVE_PATH.to_string());
    let target = directory.join(&relative_path);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Création du dossier d'instructions impossible : {error}"))?;
    }
    if content.trim().is_empty() {
        // Un contenu vide retire le fichier actif pour désactiver l'injection.
        if target.exists() {
            std::fs::remove_file(&target)
                .map_err(|error| format!("Suppression des instructions impossible : {error}"))?;
        }
        return view_for_directory(directory);
    }
    std::fs::write(&target, content)
        .map_err(|error| format!("Écriture des instructions impossible : {error}"))?;
    view_for_directory(directory)
}

/// Bloc d'instructions prêt à injecter dans un prompt pour un dossier donné.
pub fn prompt_block_for_directory(directory: &Path) -> Option<String> {
    let active = active_instructions(directory).ok().flatten()?;
    let content = active.content.trim();
    if content.is_empty() {
        return None;
    }
    Some(format!(
        "\n\n## Instructions du projet ({})\nLes règles suivantes proviennent du dossier de travail : respecte-les pour cette tâche.\n{}\n",
        active.relative_path,
        truncate_chars(content, MAX_INJECT_CHARS)
    ))
}

/// Bloc d'instructions pour le dossier de travail courant enregistré en base.
pub fn prompt_block_for_db(db: &Db) -> Option<String> {
    let directory = db
        .get_setting(crate::commands_settings::WORKING_DIR_KEY)
        .ok()
        .flatten()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())?;
    prompt_block_for_directory(Path::new(&directory))
}

/// Ajoute les instructions de projet actives au prompt système du chat.
pub fn append_to_prompt(db: &Db, prompt: &mut String) {
    if let Some(block) = prompt_block_for_db(db) {
        prompt.push_str(&block);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_project() -> PathBuf {
        let directory = std::env::temp_dir().join(format!("glm-project-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&directory).expect("dossier temporaire");
        directory
    }

    #[test]
    fn reads_glm_then_root_and_saves_active_target() {
        let directory = temp_project();
        let empty = view_for_directory(&directory).expect("vue vide");
        assert!(!empty.exists);
        assert_eq!(empty.relative_path, GLM_RELATIVE_PATH);

        std::fs::write(directory.join("AGENTS.md"), "Règles racine").expect("écriture racine");
        let root = active_instructions(&directory)
            .expect("lecture")
            .expect("actif");
        assert_eq!(root.relative_path, ROOT_RELATIVE_PATH);
        assert_eq!(root.content, "Règles racine");

        // Le fichier actif existant (ici la racine) est modifié en place.
        let saved =
            save_for_directory(&directory, "Règles racine modifiées").expect("enregistrement");
        assert_eq!(saved.relative_path, ROOT_RELATIVE_PATH);
        assert!(saved.exists);
        assert_eq!(saved.content, "Règles racine modifiées");

        // Vider retire le fichier actif.
        let cleared = save_for_directory(&directory, "   ").expect("vidage");
        assert!(!cleared.exists);
        assert!(active_instructions(&directory).expect("lecture").is_none());

        // Sans fichier actif, l'enregistrement crée .glm/AGENTS.md, prioritaire
        // sur un AGENTS.md racine réapparu.
        let created = save_for_directory(&directory, "Règles .glm").expect("création");
        assert_eq!(created.relative_path, GLM_RELATIVE_PATH);
        std::fs::write(directory.join("AGENTS.md"), "Règles racine").expect("écriture racine");
        let active = active_instructions(&directory)
            .expect("lecture")
            .expect("actif");
        assert_eq!(active.relative_path, GLM_RELATIVE_PATH);
        assert_eq!(active.content, "Règles .glm");

        let block = prompt_block_for_directory(&directory).expect("bloc");
        assert!(block.contains(".glm/AGENTS.md"));
        assert!(block.contains("Règles .glm"));

        // Vider le fichier prioritaire réactive la racine.
        let cleared = save_for_directory(&directory, "   ").expect("vidage");
        assert_eq!(cleared.relative_path, ROOT_RELATIVE_PATH);
        assert_eq!(cleared.content, "Règles racine");

        std::fs::remove_dir_all(&directory).expect("nettoyage");
    }

    #[test]
    fn append_to_prompt_uses_working_directory_setting() {
        let directory = temp_project();
        save_for_directory(&directory, "Règles injectées dans le chat.").expect("enregistrement");
        let db = Db::open_in_memory().expect("base");
        db.set_setting(
            crate::commands_settings::WORKING_DIR_KEY,
            &directory.to_string_lossy(),
        )
        .expect("réglage");
        let mut prompt = String::from("Prompt de base");
        append_to_prompt(&db, &mut prompt);
        assert!(prompt.contains("Instructions du projet (.glm/AGENTS.md)"));
        assert!(prompt.contains("Règles injectées dans le chat."));
        // Sans dossier de travail, aucun ajout.
        let empty_db = Db::open_in_memory().expect("base");
        let mut untouched = String::from("Prompt de base");
        append_to_prompt(&empty_db, &mut untouched);
        assert_eq!(untouched, "Prompt de base");
        std::fs::remove_dir_all(&directory).expect("nettoyage");
    }

    #[test]
    fn rejects_oversized_instructions_and_truncates_injection() {
        let directory = temp_project();
        let oversized = "x".repeat(MAX_BYTES + 1);
        assert!(save_for_directory(&directory, &oversized).is_err());

        let long = "z".repeat(MAX_INJECT_CHARS + 50);
        save_for_directory(&directory, &long).expect("enregistrement");
        let block = prompt_block_for_directory(&directory).expect("bloc");
        let injected_chars = block.matches('z').count();
        assert_eq!(injected_chars, MAX_INJECT_CHARS);

        std::fs::remove_dir_all(&directory).expect("nettoyage");
    }
}
