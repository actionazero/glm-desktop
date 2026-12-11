# Journal des changements

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) · SemVer.

## [0.2.0] — M1 : chat local

### Ajouté

- Streaming Ollama token par token (`/api/chat` en NDJSON), annulation propre,
  persistance du texte partiel toutes les 900 ms et à l'arrêt.
- Rendu markdown complet : GFM (tableaux, listes, citations), KaTeX, blocs de
  code **shiki** chargés à la demande, copier + retour à la ligne, Mermaid.
- Sessions et messages en SQLite (WAL, clés étrangères, migrations versionnées)
  dans `~/.local/share/glm-desktop/glm.db` — la conversation survit au redémarrage.
- Barre latérale réelle : sessions groupées (aujourd'hui / hier / plus tôt),
  filtre, suppression avec confirmation.
- Actions message : copier, régénérer, éditer et renvoyer, brancher.
- Raisonnement affiché dans un accordéon pendant la génération.
- Sélecteur de modèles locaux (`/api/tags`), modèle mémorisé, rafraîchissement.
- Export Markdown et HTML via la boîte de dialogue système.
- Raccourci Ctrl+L (focus composer).
- Tests : 12 tests `glm-core`, 10 `glm-llm` (dont un test live Ollama ignoré par
  défaut), 8 `glm-memory`, 2 `glm-desktop` ; 16 tests UI.

### Notes

- La liste des messages n'est pas encore virtualisée (M2) : le rendu reste fluide
  grâce au buffer de tokens à une frame et aux composants mémoïsés.
- Fichiers joints, voix, MCP et flotte d'agents : jalons M3–M5.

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
