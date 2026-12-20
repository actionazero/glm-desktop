//! Computer Use Wayland : capture Spectacle (KDE Plasma/BigLinux) ou grim
//! (Hyprland/wlroots), clavier/pointeur wtype+wlrctl (wlroots) ou ydotool
//! (KDE Plasma).
//! Désactivé par défaut ; chaque outil reste soumis à approbation.

use std::time::Duration;

use glm_memory::Db;
use tokio::io::AsyncWriteExt;

pub const SETTING_ENABLED: &str = "computer.enabled";
pub const SETTING_SCOPE: &str = "computer.scope";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputerAction {
    CursorMove { x: i64, y: i64 },
    Click { button: String },
    TypeText { text: String },
    PressKey { keys: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InputBackend {
    Wlroots,
    Ydotool,
}

pub fn is_computer_tool(name: &str) -> bool {
    matches!(
        name,
        "screenshot" | "cursor_move" | "click" | "type_text" | "press_key"
    )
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
#[cfg(test)]
pub fn build_command(action: &ComputerAction) -> Result<(String, Vec<String>), String> {
    let (program, args, _stdin) = build_command_for(action, InputBackend::Wlroots)?;
    Ok((program, args))
}

fn build_command_for(
    action: &ComputerAction,
    backend: InputBackend,
) -> Result<(String, Vec<String>, Option<String>), String> {
    match backend {
        InputBackend::Wlroots => build_wlroots_command(action),
        InputBackend::Ydotool => build_ydotool_command(action),
    }
}

fn build_wlroots_command(
    action: &ComputerAction,
) -> Result<(String, Vec<String>, Option<String>), String> {
    match action {
        ComputerAction::TypeText { text } => {
            if text.is_empty() {
                return Err("Texte vide.".into());
            }
            // `--` empêche toute interprétation des mots commençant par '-'.
            Ok((
                "wtype".to_string(),
                vec!["--".to_string(), text.clone()],
                None,
            ))
        }
        ComputerAction::CursorMove { x, y } => Ok((
            "wlrctl".to_string(),
            vec![
                "pointer".to_string(),
                "move".to_string(),
                x.to_string(),
                y.to_string(),
            ],
            None,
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
                None,
            ))
        }
        ComputerAction::PressKey { keys } => {
            let (modifiers, key) = parse_combo(keys)?;
            let mut args = Vec::new();
            for modifier in &modifiers {
                args.push("-M".to_string());
                args.push(wlroots_modifier(modifier).to_string());
            }
            args.push("-k".to_string());
            args.push(wlroots_key(&key)?);
            for modifier in modifiers.iter().rev() {
                args.push("-m".to_string());
                args.push(wlroots_modifier(modifier).to_string());
            }
            Ok(("wtype".to_string(), args, None))
        }
    }
}

fn build_ydotool_command(
    action: &ComputerAction,
) -> Result<(String, Vec<String>, Option<String>), String> {
    match action {
        ComputerAction::TypeText { text } => {
            if text.is_empty() {
                return Err("Texte vide.".into());
            }
            Ok((
                "ydotool".to_string(),
                vec!["type".to_string(), "-f".to_string(), "-".to_string()],
                Some(text.clone()),
            ))
        }
        ComputerAction::CursorMove { x, y } => Ok((
            "ydotool".to_string(),
            vec![
                "mousemove".to_string(),
                "--absolute".to_string(),
                x.to_string(),
                y.to_string(),
            ],
            None,
        )),
        ComputerAction::Click { button } => {
            let code = match button.trim().to_ascii_lowercase().as_str() {
                "right" => "0xC1",
                "middle" => "0xC2",
                _ => "0xC0",
            };
            Ok((
                "ydotool".to_string(),
                vec!["click".to_string(), code.to_string()],
                None,
            ))
        }
        ComputerAction::PressKey { keys } => {
            let (modifiers, key) = parse_combo(keys)?;
            let mut args = vec!["key".to_string()];
            let mut codes = Vec::new();
            for modifier in &modifiers {
                codes.push(
                    ydotool_modifier(modifier)
                        .ok_or_else(|| format!("Modificateur non pris en charge : {modifier}"))?,
                );
            }
            let main =
                ydotool_key(&key).ok_or_else(|| format!("Touche non prise en charge : {key}"))?;
            for code in &codes {
                args.push(format!("{code}:1"));
            }
            args.push(format!("{main}:1"));
            args.push(format!("{main}:0"));
            for code in codes.iter().rev() {
                args.push(format!("{code}:0"));
            }
            Ok(("ydotool".to_string(), args, None))
        }
    }
}

fn parse_combo(keys: &str) -> Result<(Vec<String>, String), String> {
    let parts: Vec<String> = keys
        .split('+')
        .map(|part| part.trim().to_ascii_lowercase())
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return Err("Combinaison de touches vide.".into());
    }
    let mut modifiers = Vec::new();
    let mut main = Vec::new();
    for part in parts {
        if is_modifier(&part) {
            modifiers.push(part);
        } else {
            main.push(part);
        }
    }
    if main.len() != 1 {
        return Err(
            "Combinaison invalide : une seule touche principale est attendue (ex. `ctrl+l`)."
                .into(),
        );
    }
    Ok((modifiers, main.remove(0)))
}

fn is_modifier(part: &str) -> bool {
    matches!(
        part,
        "ctrl" | "control" | "shift" | "alt" | "altgr" | "super" | "meta" | "win" | "logo"
    )
}

fn wlroots_modifier(modifier: &str) -> &'static str {
    match modifier {
        "control" => "ctrl",
        "super" | "meta" | "win" | "logo" => "logo",
        "altgr" => "altgr",
        "shift" => "shift",
        "alt" => "alt",
        _ => "ctrl",
    }
}

fn ydotool_modifier(modifier: &str) -> Option<u32> {
    Some(match modifier {
        "ctrl" | "control" => 29,
        "shift" => 42,
        "alt" | "altgr" => 56,
        "super" | "meta" | "win" | "logo" => 125,
        _ => return None,
    })
}

fn wlroots_key(key: &str) -> Result<String, String> {
    Ok(match key {
        "enter" | "return" => "Return".to_string(),
        "tab" => "Tab".to_string(),
        "esc" | "escape" => "Escape".to_string(),
        "backspace" => "BackSpace".to_string(),
        "delete" | "del" => "Delete".to_string(),
        "space" => "space".to_string(),
        "up" => "Up".to_string(),
        "down" => "Down".to_string(),
        "left" => "Left".to_string(),
        "right" => "Right".to_string(),
        "home" => "Home".to_string(),
        "end" => "End".to_string(),
        "pageup" | "pgup" => "Prior".to_string(),
        "pagedown" | "pgdn" => "Next".to_string(),
        "insert" => "Insert".to_string(),
        "capslock" => "Caps_Lock".to_string(),
        key if key.chars().count() == 1 => key.to_string(),
        key if key.starts_with('f') && key[1..].parse::<u8>().is_ok() => {
            let number: u8 = key[1..].parse().map_err(|_| "touche F invalide")?;
            if (1..=12).contains(&number) {
                format!("F{number}")
            } else {
                return Err(format!("Touche non prise en charge : {key}"));
            }
        }
        _ => return Err(format!("Touche non prise en charge : {key}")),
    })
}

fn ydotool_key(key: &str) -> Option<u32> {
    let code = match key {
        "esc" | "escape" => 1,
        "1" => 2,
        "2" => 3,
        "3" => 4,
        "4" => 5,
        "5" => 6,
        "6" => 7,
        "7" => 8,
        "8" => 9,
        "9" => 10,
        "0" => 11,
        "minus" => 12,
        "equal" => 13,
        "backspace" => 14,
        "tab" => 15,
        "q" => 16,
        "w" => 17,
        "e" => 18,
        "r" => 19,
        "t" => 20,
        "y" => 21,
        "u" => 22,
        "i" => 23,
        "o" => 24,
        "p" => 25,
        "leftbrace" | "[" => 26,
        "rightbrace" | "]" => 27,
        "enter" | "return" => 28,
        "a" => 30,
        "s" => 31,
        "d" => 32,
        "f" => 33,
        "g" => 34,
        "h" => 35,
        "j" => 36,
        "k" => 37,
        "l" => 38,
        "semicolon" | ";" => 39,
        "apostrophe" | "'" => 40,
        "grave" | "`" => 41,
        "backslash" | "\\" => 43,
        "z" => 44,
        "x" => 45,
        "c" => 46,
        "v" => 47,
        "b" => 48,
        "n" => 49,
        "m" => 50,
        "comma" | "," => 51,
        "dot" | "." => 52,
        "slash" | "/" => 53,
        "space" => 57,
        "capslock" => 58,
        "f1" => 59,
        "f2" => 60,
        "f3" => 61,
        "f4" => 62,
        "f5" => 63,
        "f6" => 64,
        "f7" => 65,
        "f8" => 66,
        "f9" => 67,
        "f10" => 68,
        "f11" => 87,
        "f12" => 88,
        "home" => 102,
        "up" => 103,
        "pageup" | "pgup" => 104,
        "left" => 105,
        "right" => 106,
        "end" => 107,
        "down" => 108,
        "pagedown" | "pgdn" => 109,
        "insert" => 110,
        "delete" | "del" => 111,
        _ => return None,
    };
    Some(code)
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
/// wtype/wlrctl reposent sur des protocoles wlroots absents de KWin ; KDE
/// passe par ydotool.
pub fn input_environment_error(
    wayland: bool,
    kde: bool,
    wtype: bool,
    wlrctl: bool,
    ydotool: bool,
) -> Option<String> {
    if !wayland {
        return Some("Computer Use nécessite une session Wayland (X11 non pris en charge).".into());
    }
    if kde {
        if !ydotool {
            return Some(
                "ydotool introuvable : installez-le (pacman -S ydotool) pour le clavier et le pointeur sous KDE Plasma. Il faut aussi autoriser /dev/uinput (groupe input ou règle udev) et lancer ydotoold."
                    .into(),
            );
        }
        return None;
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

fn input_backend() -> Result<InputBackend, String> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let kde = glm_core::platform::is_kde_plasma();
    if let Some(error) = input_environment_error(
        wayland,
        kde,
        has_binary("wtype"),
        has_binary("wlrctl"),
        has_binary("ydotool"),
    ) {
        return Err(error);
    }
    Ok(if kde {
        InputBackend::Ydotool
    } else {
        InputBackend::Wlroots
    })
}

pub async fn execute(action: ComputerAction) -> Result<String, String> {
    let backend = input_backend()?;
    let (program, args, stdin_text) = build_command_for(&action, backend)?;
    let mut process = tokio::process::Command::new(&program);
    process
        .args(&args)
        .stdin(if stdin_text.is_some() {
            std::process::Stdio::piped()
        } else {
            std::process::Stdio::null()
        })
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let mut child = process
        .spawn()
        .map_err(|error| format!("Exécution {program} impossible : {error}"))?;
    if let Some(text) = stdin_text {
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(text.as_bytes())
                .await
                .map_err(|error| format!("Écriture stdin {program} : {error}"))?;
        }
    }
    let output = tokio::time::timeout(Duration::from_secs(5), child.wait_with_output())
        .await
        .map_err(|_| format!("{program} interrompu après 5 s (timeout)."))?
        .map_err(|error| format!("Exécution {program} impossible : {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let hint = if program == "ydotool" {
            " — vérifie que ydotoold est lancé et que /dev/uinput est accessible (groupe input ou règle udev)."
        } else {
            ""
        };
        return Err(format!(
            "{program} a échoué (code {:?}) : {}{hint}",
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
        ComputerAction::PressKey { keys } => format!("Touches envoyées : {keys}."),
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
        assert!(input_environment_error(true, false, true, true, false).is_none());
        assert!(input_environment_error(false, false, true, true, false)
            .expect("x11")
            .contains("Wayland"));
        assert!(input_environment_error(true, false, false, true, false)
            .expect("wtype")
            .contains("wtype"));
        assert!(input_environment_error(true, false, true, false, false)
            .expect("wlrctl")
            .contains("wlrctl"));
        assert!(screenshot_environment_error(true, false, false, true).is_none());
        assert!(screenshot_environment_error(true, false, false, false)
            .expect("grim")
            .contains("grim"));
    }

    #[test]
    fn adapts_kde_plasma_capture_and_requires_ydotool() {
        // KDE Plasma / BigLinux : capture Spectacle, input via ydotool.
        assert!(screenshot_environment_error(true, true, true, false).is_none());
        assert!(screenshot_environment_error(true, true, false, true)
            .expect("spectacle")
            .contains("spectacle"));
        assert!(input_environment_error(true, true, false, false, true).is_none());
        let error = input_environment_error(true, true, false, false, false).expect("ydotool");
        assert!(error.contains("ydotool"));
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

    #[test]
    fn builds_ydotool_commands_for_kde() {
        let (program, args, stdin) = build_command_for(
            &ComputerAction::TypeText {
                text: "bonjour\nmonde".into(),
            },
            InputBackend::Ydotool,
        )
        .expect("type ydotool");
        assert_eq!(program, "ydotool");
        assert_eq!(args, vec!["type", "-f", "-"]);
        assert_eq!(stdin.as_deref(), Some("bonjour\nmonde"));

        let (_, args, stdin) = build_command_for(
            &ComputerAction::CursorMove { x: 120, y: 340 },
            InputBackend::Ydotool,
        )
        .expect("move ydotool");
        assert_eq!(args, vec!["mousemove", "--absolute", "120", "340"]);
        assert!(stdin.is_none());

        let (_, args, _) = build_command_for(
            &ComputerAction::Click {
                button: "right".into(),
            },
            InputBackend::Ydotool,
        )
        .expect("click ydotool");
        assert_eq!(args, vec!["click", "0xC1"]);

        let (_, args, _) = build_command_for(
            &ComputerAction::PressKey {
                keys: "ctrl+shift+t".into(),
            },
            InputBackend::Ydotool,
        )
        .expect("combo ydotool");
        assert_eq!(
            args,
            vec!["key", "29:1", "42:1", "20:1", "20:0", "42:0", "29:0"]
        );
    }

    #[test]
    fn builds_wtype_key_combinations() {
        let (program, args, stdin) = build_command_for(
            &ComputerAction::PressKey {
                keys: "ctrl+l".into(),
            },
            InputBackend::Wlroots,
        )
        .expect("combo wtype");
        assert_eq!(program, "wtype");
        assert_eq!(args, vec!["-M", "ctrl", "-k", "l", "-m", "ctrl"]);
        assert!(stdin.is_none());
        assert!(build_command(&ComputerAction::PressKey {
            keys: "ctrl+shift+a+b".into()
        })
        .is_err());
    }

    fn screenshot_command_for_test(kde: bool, output: &str) -> (String, Vec<String>) {
        glm_core::platform::screenshot_command_for(kde, output)
    }

    #[test]
    fn computer_tools_are_recognized() {
        for tool in [
            "screenshot",
            "cursor_move",
            "click",
            "type_text",
            "press_key",
        ] {
            assert!(is_computer_tool(tool));
        }
        assert!(!is_computer_tool("read_file"));
    }
}
