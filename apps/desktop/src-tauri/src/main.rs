// Empêche l'ouverture d'une console supplémentaire sous Windows (sans effet sous Linux).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    glm_desktop_lib::run()
}
