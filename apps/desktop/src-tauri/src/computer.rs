//! Computer Use Wayland : capture Spectacle (KDE Plasma/BigLinux) ou grim
//! (Hyprland/wlroots), clavier wtype et pointeur wlrctl (wlroots uniquement).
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

/// Validation d'environnement pour la capture d'écran (pure, testable).
/// Sous KDE Plasma (BigLinux), la capture passe par Spectacle ; sous
/// Hyprland/wlroots, par grim.
pub fn screenshot_environment_error(
    wayland: bool,
    kde: bool,
    spectacle: bool,
    grim: bool,
) -> Option<String> {
    if !wayland {
        return Some("Computer Use nécessite une session Wayland (X11 non pris en charge).".into());
    }
    if kde {
        if !spectacle {
            return Some(
                "spectacle introuvable : installez-le (pacman -S spectacle) pour les captures sous KDE Plasma."
                    .into(),
            );
        }
        return None;
    }
    if !grim {
        return Some("grim introuvable : installez-le (pacman -S grim).".into());
    }
    None
}

/// Validation d'environnement pour le clavier et le pointeur (pure, testable).
/// wtype et wlrctl reposent sur des protocoles wlroots absents de KWin.
pub fn input_environment_error(
    wayland: bool,
    kde: bool,
    wtype: bool,
    wlrctl: bool,
) -> Option<String> {
    if !wayland {
        return Some("Computer Use nécessite une session Wayland (X11 non pris en charge).".into());
    }
    if kde {
        return Some(
            "Clavier et pointeur Computer Use indisponibles sous KDE Plasma (BigLinux) : wtype et wlrctl nécessitent un compositeur wlroots (Hyprland/Omarchy). La capture d'écran via Spectacle reste disponible."
                .into(),
        );
    }
    if !wtype {
        return Some("wtype introuvable : installez-le (pacman -S wtype).".into());
    }
    if !wlrctl {
        return Some(
            "wlrctl introuvable pour le pointeur : installez-le (pacman -S wlrctl).".into(),
        );
    }
    None
}

/// Commande de capture plein écran adaptée au compositeur courant.
pub fn screenshot_command(output: &str) -> (String, Vec<String>) {
    glm_core::platform::screenshot_command(output)
}

pub fn validate_screenshot_environment() -> Result<(), String> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let kde = glm_core::platform::is_kde_plasma();
    if let Some(error) =
        screenshot_environment_error(wayland, kde, has_binary("spectacle"), has_binary("grim"))
    {
        return Err(error);
    }
    Ok(())
}

fn validate_input_environment() -> Result<(), String> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let kde = glm_core::platform::is_kde_plasma();
    if let Some(error) =
        input_environment_error(wayland, kde, has_binary("wtype"), has_binary("wlrctl"))
    {
        return Err(error);
    }
    Ok(())
}

pub async fn execute(action: ComputerAction) -> Result<String, String> {
    validate_input_environment()?;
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
        assert!(input_environment_error(true, false, true, true).is_none());
        assert!(input_environment_error(false, false, true, true)
            .expect("x11")
            .contains("Wayland"));
        assert!(input_environment_error(true, false, false, true)
            .expect("wtype")
            .contains("wtype"));
        assert!(input_environment_error(true, false, true, false)
            .expect("wlrctl")
            .contains("wlrctl"));
        assert!(screenshot_environment_error(true, false, false, true).is_none());
        assert!(screenshot_environment_error(true, false, false, false)
            .expect("grim")
            .contains("grim"));
    }

    #[test]
    fn adapts_kde_plasma_capture_and_limits_input() {
        // KDE Plasma / BigLinux : capture Spectacle, clavier/pointeur non pris en charge.
        assert!(screenshot_environment_error(true, true, true, false).is_none());
        assert!(screenshot_environment_error(true, true, false, true)
            .expect("spectacle")
            .contains("spectacle"));
        let error = input_environment_error(true, true, true, true).expect("kde input");
        assert!(error.contains("KDE Plasma"));
        assert!(error.contains("Spectacle"));
        assert_eq!(
            screenshot_command_for_test(true, "/tmp/out.png"),
            (
                "spectacle".to_string(),
                vec![
                    "-b".to_string(),
                    "-n".to_string(),
                    "-f".to_string(),
                    "-o".to_string(),
                    "/tmp/out.png".to_string()
                ]
            )
        );
    }

    fn screenshot_command_for_test(kde: bool, output: &str) -> (String, Vec<String>) {
        glm_core::platform::screenshot_command_for(kde, output)
    }

    #[test]
    fn computer_tools_are_recognized() {
        for tool in ["screenshot", "cursor_move", "click", "type_text"] {
            assert!(is_computer_tool(tool));
        }
        assert!(!is_computer_tool("read_file"));
    }
}
