//! Computer Use Wayland : capture grim, clavier wtype, pointeur wlrctl.
//! Désactivé par défaut ; chaque outil reste soumis à approbation.

use std::time::Duration;

use glm_memory::Db;

pub const SETTING_ENABLED: &str = "computer.enabled";
pub const SETTING_SCOPE: &str = "computer.scope";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputerAction {
    CursorMove { x: i64, y: i64 },
    Click { button: String },
    TypeText { text: String },
}

pub fn is_computer_tool(name: &str) -> bool {
    matches!(name, "screenshot" | "cursor_move" | "click" | "type_text")
}

pub fn enabled(db: &Db) -> bool {
    db.get_setting(SETTING_ENABLED)
        .ok()
        .flatten()
        .map(|value| value == "true")
        .unwrap_or(false)
}

/// Portée configurée : `ask` (approbation à chaque appel) ou `always`.
pub fn scope(db: &Db) -> String {
    db.get_setting(SETTING_SCOPE)
        .ok()
        .flatten()
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_else(|| "ask".to_string())
}

fn has_binary(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).any(|entry| entry.join(name).is_file()))
        .unwrap_or(false)
}

/// Construit la commande Wayland à exécuter (pure, testable sans session).
pub fn build_command(action: &ComputerAction) -> Result<(String, Vec<String>), String> {
    match action {
        ComputerAction::TypeText { text } => {
            if text.is_empty() {
                return Err("Texte vide.".into());
            }
            // `--` empêche toute interprétation des mots commençant par '-'.
            Ok(("wtype".to_string(), vec!["--".to_string(), text.clone()]))
        }
        ComputerAction::CursorMove { x, y } => Ok((
            "wlrctl".to_string(),
            vec![
                "pointer".to_string(),
                "move".to_string(),
                x.to_string(),
                y.to_string(),
            ],
        )),
        ComputerAction::Click { button } => {
            let button = match button.trim().to_ascii_lowercase().as_str() {
                "right" => "right",
                "middle" => "middle",
                _ => "left",
            };
            Ok((
                "wlrctl".to_string(),
                vec![
                    "pointer".to_string(),
                    "click".to_string(),
                    button.to_string(),
                ],
            ))
        }
    }
}

/// Validation d'environnement testable (Wayland + binaires requis).
pub fn environment_error(wayland: bool, wtype: bool, wlrctl: bool, grim: bool) -> Option<String> {
    if !wayland {
        return Some("Computer Use nécessite une session Wayland (X11 non pris en charge).".into());
    }
    if !wtype {
        return Some("wtype introuvable : installez-le (pacman -S wtype).".into());
    }
    if !wlrctl {
        return Some(
            "wlrctl introuvable pour le pointeur : installez-le (pacman -S wlrctl).".into(),
        );
    }
    if !grim {
        return Some("grim introuvable : installez-le (pacman -S grim).".into());
    }
    None
}

fn validate_environment() -> Result<(), String> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    if let Some(error) = environment_error(
        wayland,
        has_binary("wtype"),
        has_binary("wlrctl"),
        has_binary("grim"),
    ) {
        return Err(error);
    }
    Ok(())
}

pub async fn execute(action: ComputerAction) -> Result<String, String> {
    validate_environment()?;
    let (program, args) = build_command(&action)?;
    let mut process = tokio::process::Command::new(&program);
    process
        .args(&args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(5), process.output())
        .await
        .map_err(|_| format!("{program} interrompu après 5 s (timeout)."))?
        .map_err(|error| format!("Exécution {program} impossible : {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "{program} a échoué (code {:?}) : {}",
            output.status.code(),
            stderr.chars().take(300).collect::<String>()
        ));
    }
    Ok(match action {
        ComputerAction::TypeText { text } => {
            format!("Texte saisi ({} caractère(s)).", text.chars().count())
        }
        ComputerAction::CursorMove { x, y } => format!("Curseur déplacé vers ({x}, {y})."),
        ComputerAction::Click { button } => format!("Clic {button} envoyé."),
    })
}

/// Chemin de capture par défaut dans les données de l'application.
pub fn default_screenshot_path() -> String {
    let dir = glm_core::data_dir().join("screenshots");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("computer-{}.png", glm_memory::now_ms()))
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_wtype_and_pointer_commands() {
        assert_eq!(
            build_command(&ComputerAction::TypeText {
                text: "bonjour le monde".into()
            })
            .expect("wtype"),
            (
                "wtype".to_string(),
                vec!["--".to_string(), "bonjour le monde".to_string()]
            )
        );
        assert_eq!(
            build_command(&ComputerAction::TypeText {
                text: "-option".into()
            })
            .expect("wtype option"),
            (
                "wtype".to_string(),
                vec!["--".to_string(), "-option".to_string()]
            )
        );
        assert_eq!(
            build_command(&ComputerAction::CursorMove { x: 120, y: 340 }).expect("move"),
            (
                "wlrctl".to_string(),
                vec![
                    "pointer".to_string(),
                    "move".to_string(),
                    "120".to_string(),
                    "340".to_string()
                ]
            )
        );
        assert_eq!(
            build_command(&ComputerAction::Click {
                button: "right".into()
            })
            .expect("click"),
            (
                "wlrctl".to_string(),
                vec![
                    "pointer".to_string(),
                    "click".to_string(),
                    "right".to_string()
                ]
            )
        );
        assert_eq!(
            build_command(&ComputerAction::Click {
                button: "inconnu".into()
            })
            .expect("click"),
            (
                "wlrctl".to_string(),
                vec![
                    "pointer".to_string(),
                    "click".to_string(),
                    "left".to_string()
                ]
            )
        );
        assert!(build_command(&ComputerAction::TypeText {
            text: String::new()
        })
        .is_err());
    }

    #[tokio::test]
    async fn execute_rejects_x11_with_clear_error_before_spawning() {
        let previous = std::env::var_os("WAYLAND_DISPLAY");
        std::env::remove_var("WAYLAND_DISPLAY");
        let error = execute(ComputerAction::Click {
            button: "left".into(),
        })
        .await
        .expect_err("X11 doit être refusé");
        if let Some(previous) = previous {
            std::env::set_var("WAYLAND_DISPLAY", previous);
        }
        assert_eq!(
            error,
            "Computer Use nécessite une session Wayland (X11 non pris en charge)."
        );
        println!("PREUVE computer x11: {error}");
    }

    #[test]
    fn reports_x11_and_missing_tools_clearly() {
        assert!(environment_error(true, true, true, true).is_none());
        assert!(environment_error(false, true, true, true)
            .expect("x11")
            .contains("Wayland"));
        assert!(environment_error(true, false, true, true)
            .expect("wtype")
            .contains("wtype"));
        assert!(environment_error(true, true, false, true)
            .expect("wlrctl")
            .contains("wlrctl"));
        assert!(environment_error(true, true, true, false)
            .expect("grim")
            .contains("grim"));
    }

    #[test]
    fn computer_tools_are_recognized() {
        for tool in ["screenshot", "cursor_move", "click", "type_text"] {
            assert!(is_computer_tool(tool));
        }
        assert!(!is_computer_tool("read_file"));
    }
}
