//! Domaine de GLM Desktop : identité de l'application, chemins de données,
//! et (aux jalons suivants) bots, sessions et routage.

use serde::Serialize;
use std::path::PathBuf;

pub const APP_NAME: &str = "GLM Desktop";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Nom du répertoire de données, sous `$XDG_DATA_HOME`.
pub const DATA_DIR_NAME: &str = "glm-desktop";

/// Informations exposées à l'UI via la commande `app_info`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub tauri_version: String,
    pub data_dir: String,
    pub platform: String,
    pub arch: String,
    pub debug: bool,
}

impl AppInfo {
    pub fn current(tauri_version: &str) -> Self {
        Self {
            name: APP_NAME.to_string(),
            version: APP_VERSION.to_string(),
            tauri_version: tauri_version.to_string(),
            data_dir: data_dir().to_string_lossy().into_owned(),
            platform: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            debug: cfg!(debug_assertions),
        }
    }
}

/// Répertoire de données de l'application (`~/.local/share/glm-desktop`).
///
/// Respecte `XDG_DATA_HOME` ; sinon retombe sur `$HOME/.local/share`.
pub fn data_dir() -> PathBuf {
    data_dir_from(
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
    )
}

fn data_dir_from(xdg_data_home: Option<PathBuf>, home: Option<PathBuf>) -> PathBuf {
    match xdg_data_home {
        Some(path) if path.is_absolute() => path.join(DATA_DIR_NAME),
        _ => home
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join(".local")
            .join("share")
            .join(DATA_DIR_NAME),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_respects_xdg_data_home() {
        let path = data_dir_from(
            Some(PathBuf::from("/xdg/data")),
            Some(PathBuf::from("/home/t")),
        );
        assert_eq!(path, PathBuf::from("/xdg/data/glm-desktop"));
    }

    #[test]
    fn data_dir_falls_back_to_home() {
        let path = data_dir_from(None, Some(PathBuf::from("/home/t")));
        assert_eq!(path, PathBuf::from("/home/t/.local/share/glm-desktop"));
    }

    #[test]
    fn data_dir_ignores_relative_xdg() {
        let path = data_dir_from(
            Some(PathBuf::from("relative")),
            Some(PathBuf::from("/home/t")),
        );
        assert_eq!(path, PathBuf::from("/home/t/.local/share/glm-desktop"));
    }

    #[test]
    fn app_info_is_camel_case_json() {
        let info = AppInfo::current("2.0.0");
        let json = serde_json::to_value(&info).expect("sérialisation");
        assert_eq!(json["tauriVersion"], "2.0.0");
        assert_eq!(json["name"], "GLM Desktop");
        assert!(json.get("tauri_version").is_none());
    }
}
