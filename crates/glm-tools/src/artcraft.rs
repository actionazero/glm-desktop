//! Registre des applications ArtCraft et politique d'exposition des outils MCP.
//!
//! Les interfaces officielles sont les serveurs MCP stdio livrés par chaque
//! CLI (`<app>-cli mcp`). Ce module ne lance aucun processus : il fournit la
//! table des applications, la construction des arguments MCP confinés au
//! dossier de travail, la classification de sécurité des outils exposés et la
//! validation des noms d'outils OpenAI.

use crate::security::SecurityClass;
use serde_json::Value;

/// Style de confinement des racines pour `mcp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootArgs {
    /// Aucune option de racine : le CLI travaille dans son dossier courant.
    None,
    /// `--automation-read-root DIR --automation-write-root DIR`.
    Automation,
    /// `--read-root DIR --write-root DIR`.
    ReadWrite,
}

/// Description statique d'une application Crafting installable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CraftApp {
    pub id: &'static str,
    pub name: &'static str,
    pub binary: &'static str,
    pub cli: &'static str,
    pub category: &'static str,
    pub install_url: &'static str,
    pub roots: RootArgs,
    pub headless_flag: bool,
}

impl CraftApp {
    pub const ALL: [CraftApp; 17] = [
        CraftApp {
            id: "photocraft",
            name: "PhotoCraft",
            binary: "photocraft",
            cli: "photocraft-cli",
            category: "image",
            install_url: "https://getartcraft.com/apps/photocraft",
            roots: RootArgs::Automation,
            headless_flag: true,
        },
        CraftApp {
            id: "vectorcraft",
            name: "VectorCraft",
            binary: "vectorcraft",
            cli: "vectorcraft-cli",
            category: "vector",
            install_url: "https://getartcraft.com/apps/vectorcraft",
            roots: RootArgs::Automation,
            headless_flag: true,
        },
        CraftApp {
            id: "filmcraft",
            name: "FilmCraft",
            binary: "filmcraft",
            cli: "filmcraft-cli",
            category: "video",
            install_url: "https://getartcraft.com/apps/filmcraft",
            roots: RootArgs::None,
            headless_flag: false,
        },
        CraftApp {
            id: "lightcraft",
            name: "LightCraft",
            binary: "lightcraft",
            cli: "lightcraft-cli",
            category: "photo",
            install_url: "https://getartcraft.com/apps/lightcraft",
            roots: RootArgs::None,
            headless_flag: true,
        },
        CraftApp {
            id: "pdfcraft",
            name: "PdfCraft",
            binary: "pdfcraft",
            cli: "pdfcraft-cli",
            category: "document",
            install_url: "https://getartcraft.com/apps/pdfcraft",
            roots: RootArgs::Automation,
            headless_flag: false,
        },
        CraftApp {
            id: "effectcraft",
            name: "EffectCraft",
            binary: "effectcraft",
            cli: "effectcraft-cli",
            category: "motion",
            install_url: "https://getartcraft.com/apps/effectcraft",
            roots: RootArgs::None,
            headless_flag: false,
        },
        CraftApp {
            id: "anicraft",
            name: "AniCraft",
            binary: "anicraft",
            cli: "anicraft-cli",
            category: "animation",
            install_url: "https://getartcraft.com/apps/anicraft",
            roots: RootArgs::Automation,
            headless_flag: false,
        },
        CraftApp {
            id: "designcraft",
            name: "DesignCraft",
            binary: "designcraft",
            cli: "designcraft-cli",
            category: "layout",
            install_url: "https://getartcraft.com/apps/designcraft",
            roots: RootArgs::Automation,
            headless_flag: false,
        },
        CraftApp {
            id: "figcraft",
            name: "FigCraft",
            binary: "figcraft",
            cli: "figcraft-cli",
            category: "design",
            install_url: "https://getartcraft.com/apps/figcraft",
            roots: RootArgs::Automation,
            headless_flag: true,
        },
        CraftApp {
            id: "texturecraft",
            name: "TextureCraft",
            binary: "texturecraft",
            cli: "texturecraft-cli",
            category: "texture",
            install_url: "https://getartcraft.com/apps/texturecraft",
            roots: RootArgs::ReadWrite,
            headless_flag: true,
        },
        CraftApp {
            id: "materialcraft",
            name: "MaterialCraft",
            binary: "materialcraft",
            cli: "materialcraft-cli",
            category: "material",
            install_url: "https://getartcraft.com/apps/materialcraft",
            roots: RootArgs::ReadWrite,
            headless_flag: true,
        },
        CraftApp {
            id: "soundcraft",
            name: "SoundCraft",
            binary: "soundcraft",
            cli: "soundcraft-cli",
            category: "audio",
            install_url: "https://getartcraft.com/apps/soundcraft",
            roots: RootArgs::Automation,
            headless_flag: false,
        },
        CraftApp {
            id: "wordcraft",
            name: "WordCraft",
            binary: "wordcraft",
            cli: "wordcraft-cli",
            category: "word",
            install_url: "https://getartcraft.com/apps/wordcraft",
            roots: RootArgs::Automation,
            headless_flag: true,
        },
        CraftApp {
            id: "deckcraft",
            name: "DeckCraft",
            binary: "deckcraft",
            cli: "deckcraft-cli",
            category: "slides",
            install_url: "https://getartcraft.com/apps/deckcraft",
            roots: RootArgs::Automation,
            headless_flag: false,
        },
        CraftApp {
            id: "cadcraft",
            name: "CADCraft",
            binary: "cadcraft",
            cli: "cadcraft-cli",
            category: "cad",
            install_url: "https://getartcraft.com/apps/cadcraft",
            roots: RootArgs::Automation,
            headless_flag: false,
        },
        CraftApp {
            id: "gridcraft",
            name: "GridCraft",
            binary: "gridcraft",
            cli: "gridcraft-cli",
            category: "spreadsheet",
            install_url: "https://getartcraft.com/apps/gridcraft",
            roots: RootArgs::None,
            headless_flag: false,
        },
        CraftApp {
            id: "craft-anything",
            name: "Craft Anything",
            binary: "craft-anything",
            cli: "craft-anything-cli",
            category: "investigation",
            install_url: "https://getartcraft.com/apps/craft-anything",
            roots: RootArgs::None,
            headless_flag: false,
        },
    ];

    pub fn find(id: &str) -> Option<&'static CraftApp> {
        Self::ALL.iter().find(|app| app.id == id)
    }

    /// Arguments du serveur MCP officiel, confinés au dossier `root` quand le
    /// CLI accepte des racines. `root` est créé par l'appelant.
    pub fn mcp_args(&self, root: &str) -> Vec<String> {
        let mut args = vec!["mcp".to_string()];
        if self.headless_flag {
            args.push("--headless".into());
        }
        match self.roots {
            RootArgs::None => {}
            RootArgs::Automation => {
                args.push("--automation-read-root".into());
                args.push(root.to_string());
                args.push("--automation-write-root".into());
                args.push(root.to_string());
            }
            RootArgs::ReadWrite => {
                args.push("--read-root".into());
                args.push(root.to_string());
                args.push("--write-root".into());
                args.push(root.to_string());
            }
        }
        args
    }
}

/// Métadonnées de l'application ArtCraft Studio (hors des 17 apps natives).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioApp {
    pub id: &'static str,
    pub name: &'static str,
    pub binaries: &'static [&'static str],
    pub install_url: &'static str,
}

pub const STUDIO: StudioApp = StudioApp {
    id: "artcraft-studio",
    name: "ArtCraft Studio",
    binaries: &["artcraft-studio", "artcraft"],
    install_url: "https://getartcraft.com/download",
};

/// Nom d'outil OpenAI sans caractère invalide, limité à 64 caractères.
pub fn tool_name(app_id: &str, tool: &str) -> String {
    let sanitize = |value: &str| -> String {
        value
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || character == '_' || character == '-' {
                    character
                } else {
                    '_'
                }
            })
            .collect()
    };
    let base = format!("artcraft__{}__{}", sanitize(app_id), sanitize(tool));
    if base.chars().count() <= 64 {
        return base;
    }
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    base.hash(&mut hasher);
    let suffix = format!("_{:08x}", hasher.finish() as u32);
    let prefix: String = base.chars().take(64 - suffix.len()).collect::<String>();
    format!("{prefix}{suffix}")
}

/// Classification d'un outil ArtCraft à partir des annotations MCP et du nom.
pub fn classify_tool(name: &str, description: &str, annotations: Option<&Value>) -> SecurityClass {
    let read_only = annotations
        .and_then(|value| value.get("readOnlyHint"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let destructive_hint = annotations
        .and_then(|value| value.get("destructiveHint"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let lower = name.to_ascii_lowercase();
    let detail = description.to_ascii_lowercase();

    // Les opérations qui installent, publient ou exécutent du code arbitraire
    // sont classées PRIVILEGED (bloquées par la boucle d'outils standard).
    if lower.contains("install")
        || lower.contains("uninstall")
        || lower.contains("plugin_publish")
        || lower.contains("plugin_install")
        || (lower.contains("publish") && lower.contains("plugin"))
    {
        return SecurityClass::Privileged;
    }
    if destructive_hint
        || lower.contains("delete")
        || lower.contains("remove")
        || lower.contains("truncate")
        || lower.contains("erase")
        || lower.contains("wipe")
        || lower.contains("destroy")
        || lower.contains("reset")
        || lower.contains("clear")
        || lower.contains("cleanup")
    {
        return SecurityClass::Destructive;
    }
    if read_only {
        return SecurityClass::Safe;
    }
    // Lecture évidente sans annotation.
    let safe_prefixes = [
        "list",
        "info",
        "inspect",
        "get_",
        "read_",
        "query_",
        "search",
        "find_",
        "describe",
        "commands",
        "capabilities",
        "doctor",
        "probe",
        "status",
        "session_",
        "agent_folders",
        "core_targets_list",
        "core_session_show",
        "core_evidence_show",
        "core_unknowns_show",
    ];
    if safe_prefixes
        .iter()
        .any(|prefix| lower == *prefix || lower.starts_with(prefix))
    {
        return SecurityClass::Safe;
    }
    // Toute action restante (écriture, export, rendu, exécution de commande)
    // exige une approbation UI explicite.
    let _ = detail;
    SecurityClass::Write
}

/// Vérifie que les arguments MCP sont un objet JSON (schéma racine attendu).
pub fn validate_arguments(arguments: &Value) -> bool {
    arguments.is_object()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn registre_couvre_les_dix_sept_apps_artcraft() {
        assert_eq!(CraftApp::ALL.len(), 17);
        let mut ids: Vec<_> = CraftApp::ALL.iter().map(|app| app.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 17);
        assert!(CraftApp::find("photocraft").is_some());
        assert!(CraftApp::find("craft-anything").is_some());
        assert!(CraftApp::find("artcraft-studio").is_none());
        assert_eq!(STUDIO.id, "artcraft-studio");
    }

    #[test]
    fn arguments_mcp_par_app() {
        let photo = CraftApp::find("photocraft").expect("photo");
        let args = photo.mcp_args("/tmp/work");
        assert_eq!(
            args,
            vec![
                "mcp",
                "--headless",
                "--automation-read-root",
                "/tmp/work",
                "--automation-write-root",
                "/tmp/work"
            ]
        );
        let texture = CraftApp::find("texturecraft").expect("texture");
        assert_eq!(
            texture.mcp_args("/tmp/w"),
            vec![
                "mcp",
                "--headless",
                "--read-root",
                "/tmp/w",
                "--write-root",
                "/tmp/w"
            ]
        );
        let film = CraftApp::find("filmcraft").expect("film");
        assert_eq!(film.mcp_args("/tmp/w"), vec!["mcp"]);
        let anicraft = CraftApp::find("anicraft").expect("anicraft");
        assert_eq!(
            anicraft.mcp_args("/tmp/w"),
            vec![
                "mcp",
                "--automation-read-root",
                "/tmp/w",
                "--automation-write-root",
                "/tmp/w"
            ]
        );
    }

    #[test]
    fn noms_outils_valides_et_courts() {
        let name = tool_name("craft-anything", "core_report.write");
        assert!(name.starts_with("artcraft__craft-anything__"));
        assert!(name
            .chars()
            .all(|character| character.is_ascii_alphanumeric()
                || character == '_'
                || character == '-'));
        assert!(name.len() <= 64);
        let long = tool_name("photocraft", &"x".repeat(100));
        assert!(long.len() <= 64);
        assert_ne!(long, tool_name("photocraft", &"y".repeat(100)));
    }

    #[test]
    fn classification_selon_annotations_et_nom() {
        assert_eq!(
            classify_tool("doc_inspect", "", Some(&json!({"readOnlyHint": true}))),
            SecurityClass::Safe
        );
        assert_eq!(
            classify_tool("doc_save", "", Some(&json!({"destructiveHint": true}))),
            SecurityClass::Destructive
        );
        assert_eq!(
            classify_tool("export_png", "", Some(&json!({"readOnlyHint": false}))),
            SecurityClass::Write
        );
        assert_eq!(
            classify_tool("page_delete", "", None),
            SecurityClass::Destructive
        );
        assert_eq!(
            classify_tool("plugin_install", "", None),
            SecurityClass::Privileged
        );
        assert_eq!(
            classify_tool("list_commands", "", None),
            SecurityClass::Safe
        );
    }
}
