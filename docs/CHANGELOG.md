# Journal des changements

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) · SemVer.

## [0.1.0] — M0 : socle

### Ajouté

- Monorepo pnpm + workspace Cargo (8 crates, application Tauri 2).
- Shell UI React 19 : barre latérale repliable (272/64 px), topbar verre 48 px,
  colonne de chat 760 px, composer auto-size 56→240 px, panneau droit 420 px.
- Design system « Graphite Aurora » : tokens CSS complets, thèmes dark / light /
  OLED, typographie Inter + JetBrains Mono embarquées.
- Avatars **Dots** procéduraux (SVG + CSS) : génération déterministe depuis un
  seed, états `idle` / `thinking` / `speaking` / `happy` / `error`.
- i18n fr (défaut) / en, bascule instantanée.
- Commande Tauri `app_info` + panneau « Doctor » (version, Tauri, données,
  plateforme, mode).
- Sélection Wayland native sans écraser `GDK_BACKEND`.
- Tests : vitest (16 tests UI), tests unitaires Rust (`glm-core`).
- CI GitHub Actions : typecheck, tests, build UI, fmt, clippy, tests Rust.
- Documentation : README, ARCHITECTURE, DESIGN, ADAPTERS, OMARCHY, DECISIONS.
- PKGBUILD (base) + fichier `.desktop`.

### Notes

- Le composer n'envoie rien : le streaming local arrive au jalon M1.
- Voir `docs/DECISIONS.md` pour les choix non imposés.
