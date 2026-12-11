//! Point d'entrée Tauri de GLM Desktop.
//!
//! M1 : chat local streamé (Ollama), sessions SQLite, export, arrêt et
//! régénération. Les bots et la flotte arrivent aux jalons suivants.

mod chat;
mod commands;
mod state;

use glm_core::AppInfo;
use tauri::Manager;

use commands::{
    add_memory, branch_session, create_bot, create_session, delete_bot, delete_memory,
    delete_session, edit_message, export_session, hardware_info, list_bots, list_memories,
    list_messages, list_sessions, ollama_models, regenerate, rename_session, search_memories,
    search_messages, send_message, set_session_bot, stop_generation, update_bot,
};
use state::AppState;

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
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = glm_core::data_dir();
            std::fs::create_dir_all(&data_dir)?;
            let db = glm_memory::Db::open(data_dir.join(glm_memory::DATABASE_FILE))?;
            app.manage(AppState::new(db));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_sessions,
            create_session,
            rename_session,
            delete_session,
            list_messages,
            branch_session,
            send_message,
            stop_generation,
            regenerate,
            edit_message,
            ollama_models,
            export_session,
            list_bots,
            create_bot,
            update_bot,
            delete_bot,
            set_session_bot,
            list_memories,
            add_memory,
            delete_memory,
            search_memories,
            search_messages,
            hardware_info
        ])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer GLM Desktop");
}
