//! Notifications proactives opt-in via notify-send (dunst/mako d'Omarchy).

use std::process::Command;

use glm_memory::Db;

pub fn notify_if_enabled(db: &Db, title: &str, body: &str) {
    let enabled = db
        .get_setting("notifications.enabled")
        .ok()
        .flatten()
        .map(|value| value == "true")
        .unwrap_or(false);
    if !enabled {
        return;
    }
    let _ = Command::new("notify-send")
        .args(["-a", "GLM Desktop", "-i", "glm-desktop", title, body])
        .spawn();
}
