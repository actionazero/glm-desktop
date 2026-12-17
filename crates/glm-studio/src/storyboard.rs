//! Storyboard JSON strict : validation complète avec liste d'erreurs.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::StudioError;

/// Schéma du storyboard supporté.
pub const STORYBOARD_VERSION: u32 = 1;
pub const MAX_SCENES: usize = 40;
pub const MAX_BULLETS: usize = 8;
pub const MAX_TITLE_CHARS: usize = 120;
pub const MAX_BULLET_CHARS: usize = 160;
pub const MAX_NARRATION_CHARS: usize = 1000;

/// Mise en page d'une scène.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    Title,
    Bullets,
    Quote,
    Image,
    Split,
}

impl Layout {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Bullets => "bullets",
            Self::Quote => "quote",
            Self::Image => "image",
            Self::Split => "split",
        }
    }
}

/// Palette de couleurs (hexadécimal `#RRGGBB`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Palette {
    pub background: String,
    pub surface: String,
    pub accent: String,
    pub text: String,
    pub muted: String,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            background: "#0F172A".into(),
            surface: "#1E293B".into(),
            accent: "#38BDF8".into(),
            text: "#F8FAFC".into(),
            muted: "#94A3B8".into(),
        }
    }
}

/// Scène du storyboard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub id: String,
    pub layout: Layout,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub bullets: Option<Vec<String>>,
    pub narration: String,
    #[serde(default)]
    pub background_color: Option<String>,
    #[serde(default)]
    pub background_image_path: Option<String>,
    #[serde(default)]
    pub duration_hint_s: Option<f64>,
}

/// Storyboard complet, version 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Storyboard {
    pub version: u32,
    pub title: String,
    pub language: String,
    pub fps: u32,
    pub scenes: Vec<Scene>,
    #[serde(default)]
    pub music_path: Option<String>,
    #[serde(default)]
    pub palette: Option<Palette>,
}

fn valid_hex_color(value: &str) -> bool {
    let Some(rest) = value.trim().strip_prefix('#') else {
        return false;
    };
    rest.len() == 6 && rest.chars().all(|character| character.is_ascii_hexdigit())
}

fn valid_scene_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

impl Storyboard {
    /// Valide strictement le storyboard et renvoie toutes les erreurs.
    pub fn validate(&self) -> Result<(), StudioError> {
        let mut errors: Vec<String> = Vec::new();
        if self.version != STORYBOARD_VERSION {
            errors.push(format!(
                "version: {STORYBOARD_VERSION} attendu, reçu {}",
                self.version
            ));
        }
        let title = self.title.trim();
        if title.is_empty() {
            errors.push("title: titre vide".into());
        } else if title.chars().count() > MAX_TITLE_CHARS {
            errors.push(format!(
                "title: {} caractères (maximum {MAX_TITLE_CHARS})",
                title.chars().count()
            ));
        }
        let language = self.language.trim();
        if language.is_empty()
            || !(2..=12).contains(&language.chars().count())
            || !language
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '-')
        {
            errors.push(format!(
                "language: code langue invalide « {} » (ex. fr, en-US)",
                self.language
            ));
        }
        if !(15..=60).contains(&self.fps) {
            errors.push(format!("fps: {} hors plage 15–60", self.fps));
        }
        if self.scenes.is_empty() {
            errors.push("scenes: au moins une scène est requise".into());
        } else if self.scenes.len() > MAX_SCENES {
            errors.push(format!(
                "scenes: {} scènes (maximum {MAX_SCENES})",
                self.scenes.len()
            ));
        }
        if let Some(music_path) = self.music_path.as_deref() {
            if music_path.trim().is_empty() {
                errors.push("music_path: chemin vide".into());
            }
        }
        if let Some(palette) = &self.palette {
            for (name, value) in [
                ("palette.background", &palette.background),
                ("palette.surface", &palette.surface),
                ("palette.accent", &palette.accent),
                ("palette.text", &palette.text),
                ("palette.muted", &palette.muted),
            ] {
                if !valid_hex_color(value) {
                    errors.push(format!("{name}: couleur hexadécimale invalide « {value} »"));
                }
            }
        }
        let mut seen_ids = HashSet::new();
        for (index, scene) in self.scenes.iter().enumerate() {
            let prefix = format!("scenes[{index}]");
            let id = scene.id.trim();
            if !valid_scene_id(id) {
                errors.push(format!(
                    "{prefix}.id: identifiant invalide « {} » (a-z, 0-9, - et _)",
                    scene.id
                ));
            } else if !seen_ids.insert(id.to_string()) {
                errors.push(format!("{prefix}.id: identifiant dupliqué « {id} »"));
            }
            if scene.narration.trim().is_empty() {
                errors.push(format!("{prefix}.narration: narration vide"));
            } else if scene.narration.chars().count() > MAX_NARRATION_CHARS {
                errors.push(format!(
                    "{prefix}.narration: {} caractères (maximum {MAX_NARRATION_CHARS})",
                    scene.narration.chars().count()
                ));
            }
            let title = scene.title.as_deref().map(str::trim).unwrap_or("");
            let bullets = scene
                .bullets
                .as_deref()
                .map(|items| {
                    items
                        .iter()
                        .map(|item| item.trim().to_string())
                        .filter(|item| !item.is_empty())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if let Some(raw_bullets) = &scene.bullets {
                if raw_bullets.len() > MAX_BULLETS {
                    errors.push(format!(
                        "{prefix}.bullets: {} puces (maximum {MAX_BULLETS})",
                        raw_bullets.len()
                    ));
                }
                for (bullet_index, bullet) in raw_bullets.iter().enumerate() {
                    if bullet.trim().is_empty() {
                        errors.push(format!("{prefix}.bullets[{bullet_index}]: puce vide"));
                    } else if bullet.chars().count() > MAX_BULLET_CHARS {
                        errors.push(format!(
                            "{prefix}.bullets[{bullet_index}]: {} caractères (maximum {MAX_BULLET_CHARS})",
                            bullet.chars().count()
                        ));
                    }
                }
            }
            let image = scene
                .background_image_path
                .as_deref()
                .map(str::trim)
                .unwrap_or("");
            match scene.layout {
                Layout::Title | Layout::Bullets | Layout::Quote => {
                    if title.is_empty() {
                        errors.push(format!(
                            "{prefix}.title: titre requis pour le layout {}",
                            scene.layout.as_str()
                        ));
                    }
                }
                Layout::Image => {
                    if image.is_empty() {
                        errors.push(format!(
                            "{prefix}.background_image_path: requis pour le layout image"
                        ));
                    }
                }
                Layout::Split => {
                    if image.is_empty() {
                        errors.push(format!(
                            "{prefix}.background_image_path: requis pour le layout split"
                        ));
                    }
                    if title.is_empty() && bullets.is_empty() {
                        errors.push(format!(
                            "{prefix}: le layout split exige un title ou des bullets"
                        ));
                    }
                }
            }
            if scene.layout == Layout::Bullets && bullets.is_empty() {
                errors.push(format!(
                    "{prefix}.bullets: au moins une puce requise pour le layout bullets"
                ));
            }
            if let Some(color) = scene.background_color.as_deref() {
                if !valid_hex_color(color) {
                    errors.push(format!(
                        "{prefix}.background_color: couleur invalide « {color} »"
                    ));
                }
            }
            if let Some(hint) = scene.duration_hint_s {
                if !hint.is_finite() || !(1.0..=90.0).contains(&hint) {
                    errors.push(format!(
                        "{prefix}.duration_hint_s: {hint} hors plage 1–90 s"
                    ));
                }
            }
            if let Some(image_path) = scene.background_image_path.as_deref() {
                if image_path.trim().is_empty() {
                    errors.push(format!("{prefix}.background_image_path: chemin vide"));
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(StudioError::Storyboard(errors))
        }
    }

    pub fn palette(&self) -> Palette {
        self.palette.clone().unwrap_or_default()
    }
}

/// Analyse et valide un storyboard JSON.
pub fn parse_storyboard(raw: &str) -> Result<Storyboard, StudioError> {
    let storyboard: Storyboard = serde_json::from_str(raw).map_err(|error| {
        StudioError::InvalidInput(format!("JSON storyboard invalide : {error}"))
    })?;
    storyboard.validate()?;
    Ok(storyboard)
}

/// Charge un storyboard depuis un fichier JSON.
pub fn load_storyboard(path: &Path) -> Result<Storyboard, StudioError> {
    let raw = std::fs::read_to_string(path)?;
    parse_storyboard(&raw)
}

/// Slug de dossier dérivé du titre.
pub fn slugify_title(title: &str) -> String {
    let slug: String = title
        .to_lowercase()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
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
        "video".to_string()
    } else {
        slug.chars().take(64).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> Storyboard {
        Storyboard {
            version: 1,
            title: "Présentation GLM".into(),
            language: "fr".into(),
            fps: 30,
            scenes: vec![
                Scene {
                    id: "intro".into(),
                    layout: Layout::Title,
                    title: Some("Bienvenue".into()),
                    bullets: None,
                    narration: "Bonjour et bienvenue dans cette présentation.".into(),
                    background_color: None,
                    background_image_path: None,
                    duration_hint_s: Some(4.0),
                },
                Scene {
                    id: "points".into(),
                    layout: Layout::Bullets,
                    title: Some("Points clés".into()),
                    bullets: Some(vec!["Premier point".into(), "Second point".into()]),
                    narration: "Voici les deux points essentiels.".into(),
                    background_color: Some("#111827".into()),
                    background_image_path: None,
                    duration_hint_s: None,
                },
            ],
            music_path: None,
            palette: None,
        }
    }

    #[test]
    fn accepts_the_canonical_storyboard() {
        let storyboard = valid();
        storyboard.validate().expect("valide");
        let raw = serde_json::to_string(&storyboard).expect("json");
        let parsed = parse_storyboard(&raw).expect("parse");
        assert_eq!(parsed.title, "Présentation GLM");
        assert_eq!(
            slugify_title("Présentation GLM : démo!"),
            "pr-sentation-glm-d-mo"
        );
    }

    #[test]
    fn rejects_invalid_storyboard_with_an_explicit_error_list() {
        let mut storyboard = valid();
        storyboard.version = 2;
        storyboard.title = String::new();
        storyboard.fps = 5;
        storyboard.language = "fr_FR!".into();
        storyboard.scenes[0].id = "intro".into();
        storyboard.scenes[1].id = "intro".into();
        storyboard.scenes[1].bullets = Some(vec![]);
        storyboard.scenes[1].background_color = Some("bleu".into());
        let error = storyboard.validate().expect_err("invalide");
        let text = error.to_string();
        for expected in [
            "version",
            "title",
            "fps",
            "language",
            "dupliqué",
            "bullets",
            "background_color",
        ] {
            assert!(
                text.contains(expected),
                "erreur attendue {expected}: {text}"
            );
        }
        assert!(matches!(error, StudioError::Storyboard(items) if items.len() >= 6));
    }

    #[test]
    fn rejects_unknown_fields_strictly() {
        let mut value = serde_json::to_value(valid()).expect("json");
        value["inconnu"] = serde_json::json!(true);
        let error = parse_storyboard(&value.to_string()).expect_err("champ inconnu");
        assert!(error.to_string().contains("inconnu"));
    }

    #[test]
    fn canonical_docs_example_is_valid() {
        let raw = include_str!("../../../docs/examples/storyboard-demo.json");
        let storyboard = parse_storyboard(raw).expect("exemple canonique valide");
        assert_eq!(storyboard.version, 1);
        assert_eq!(storyboard.scenes.len(), 3);
        assert!(storyboard.palette.is_some());
    }

    #[test]
    fn validates_layout_specific_requirements() {
        let mut storyboard = valid();
        storyboard.scenes.push(Scene {
            id: "photo".into(),
            layout: Layout::Image,
            title: None,
            bullets: None,
            narration: "Une image.".into(),
            background_color: None,
            background_image_path: None,
            duration_hint_s: None,
        });
        storyboard.scenes.push(Scene {
            id: "split".into(),
            layout: Layout::Split,
            title: None,
            bullets: None,
            narration: "Un split.".into(),
            background_color: None,
            background_image_path: Some("image.png".into()),
            duration_hint_s: None,
        });
        let error = storyboard.validate().expect_err("layouts invalides");
        let text = error.to_string();
        assert!(text.contains("background_image_path"));
        assert!(text.contains("split"));
    }
}
