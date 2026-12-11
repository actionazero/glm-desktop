//! Point d'entrée Tauri de GLM Desktop.
//!
//! M0 expose une seule commande (`app_info`) : l'UI vérifie ainsi que le
//! backend Rust est bien connecté. Les commandes de chat, de bots et de
//! flotte arrivent aux jalons suivants.

use glm_core::AppInfo;

/// Informations de l'application, affichées par le panneau « Doctor ».
#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo::current(tauri::VERSION)
}

/// Démarre l'application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Wayland natif par défaut sur Hyprland, sans écraser un choix explicite.
    if std::env::var_os("GDK_BACKEND").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_some() {
        std::env::set_var("GDK_BACKEND", "wayland");
    }

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer GLM Desktop");
}
