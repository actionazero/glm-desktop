//! Détection légère de l'environnement de bureau : Omarchy/Hyprland (wlroots)
//! et BigLinux/KDE Plasma (KWin). Sert à adapter l'affichage, les captures
//! d'écran et le diagnostic sans imposer un compositeur précis.

/// Vrai si une valeur `XDG_CURRENT_DESKTOP` désigne KDE Plasma.
pub fn is_kde_value(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower
        .split(':')
        .any(|part| matches!(part.trim(), "kde" | "plasma") || part.trim().contains("plasma"))
}

/// Vrai si la session courante est KDE Plasma (BigLinux, KDE neon, etc.).
pub fn is_kde_plasma() -> bool {
    std::env::var_os("KDE_FULL_SESSION").is_some()
        || is_kde_value(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
}

/// Vrai si une valeur `XDG_CURRENT_DESKTOP` désigne Hyprland.
pub fn is_hyprland_value(value: &str) -> bool {
    value
        .split(':')
        .any(|part| part.trim().eq_ignore_ascii_case("hyprland"))
}

/// Vrai si la session courante est Hyprland (Omarchy).
pub fn is_hyprland() -> bool {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
        || is_hyprland_value(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
}

/// Vrai si le contenu de `/etc/os-release` correspond à BigLinux.
pub fn is_biglinux_os_release(content: &str) -> bool {
    content.lines().any(|line| {
        let Some((key, value)) = line.split_once('=') else {
            return false;
        };
        key.trim() == "ID"
            && value
                .trim()
                .trim_matches('"')
                .eq_ignore_ascii_case("biglinux")
    })
}

/// Vrai si la distribution courante est BigLinux.
pub fn is_biglinux() -> bool {
    std::fs::read_to_string("/etc/os-release")
        .map(|content| is_biglinux_os_release(&content))
        .unwrap_or(false)
}

/// Libellé court du bureau courant pour `glm doctor`.
pub fn desktop_label() -> String {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if is_kde_plasma() {
        "KDE Plasma".to_string()
    } else if is_hyprland() {
        "Hyprland".to_string()
    } else if !desktop.trim().is_empty() {
        desktop.trim().to_string()
    } else {
        "Linux".to_string()
    }
}

/// Outil de capture d'écran adapté au compositeur de la session :
/// `spectacle` sous KDE Plasma/KWin (BigLinux), `grim` sous Hyprland/wlroots.
pub fn screenshot_tool() -> &'static str {
    if is_kde_plasma() {
        "spectacle"
    } else {
        "grim"
    }
}

/// Construit la commande de capture plein écran vers `output` selon le
/// compositeur (pure, testable sans session graphique).
pub fn screenshot_command_for(kde: bool, output: &str) -> (String, Vec<String>) {
    if kde {
        (
            "spectacle".to_string(),
            vec![
                "-b".to_string(),
                "-n".to_string(),
                "-f".to_string(),
                "-o".to_string(),
                output.to_string(),
            ],
        )
    } else {
        ("grim".to_string(), vec![output.to_string()])
    }
}

/// Commande de capture d'écran pour la session courante.
pub fn screenshot_command(output: &str) -> (String, Vec<String>) {
    screenshot_command_for(is_kde_plasma(), output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_kde_desktop_values() {
        for value in ["KDE", "KDE:Plasma", "plasma", "kde-plasma"] {
            assert!(is_kde_value(value), "{value}");
        }
        for value in ["Hyprland", "GNOME", "sway", ""] {
            assert!(!is_kde_value(value), "{value}");
        }
    }

    #[test]
    fn detects_hyprland_desktop_values() {
        assert!(is_hyprland_value("Hyprland"));
        assert!(is_hyprland_value("Hyprland:wlroots"));
        assert!(!is_hyprland_value("KDE"));
        assert!(!is_hyprland_value(""));
    }

    #[test]
    fn detects_biglinux_os_release() {
        assert!(is_biglinux_os_release(
            "NAME=\"BigLinux based on Manjaro Linux\"\nID=biglinux\nID_LIKE=arch\n"
        ));
        assert!(is_biglinux_os_release("ID=\"BigLinux\"\n"));
        assert!(!is_biglinux_os_release("NAME=Arch Linux\nID=arch\n"));
        assert!(!is_biglinux_os_release(""));
    }

    #[test]
    fn builds_capture_commands_for_kde_and_wlroots() {
        assert_eq!(
            screenshot_command_for(true, "/tmp/capture.png"),
            (
                "spectacle".to_string(),
                vec![
                    "-b".to_string(),
                    "-n".to_string(),
                    "-f".to_string(),
                    "-o".to_string(),
                    "/tmp/capture.png".to_string()
                ]
            )
        );
        assert_eq!(
            screenshot_command_for(false, "/tmp/capture.png"),
            ("grim".to_string(), vec!["/tmp/capture.png".to_string()])
        );
    }
}
