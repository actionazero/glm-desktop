//! Générateur procédural d'avatars Dots (même seed = même Dot).
//!
//! La v1 du rendu vit côté UI (`apps/desktop/src/lib/dot.ts`) ; ce crate
//! accueillera l'export PNG/SVG et les packs au jalon M2.

/// Version du format de seed.
pub const SEED_VERSION: u8 = 1;
