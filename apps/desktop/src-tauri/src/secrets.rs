//! Stockage des clés API dans le Secret Service (secret-tool).
//!
//! L'implémentation vit dans `glm_core::secrets`, partagée avec la CLI `glm`
//! (serveur local et commandes headless). Aucune clé n'est écrite en SQLite,
//! dans les logs ou dans un fichier de configuration.

#[allow(unused_imports)]
pub use glm_core::secrets::{available, delete, hint, load, store};
