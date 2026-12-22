# Packaging de GLM Desktop 2.22.2

Distribution officielle : **paquet Arch local** + **AppImage**, rien d'autre.

| Canal | Emplacement | État |
|---|---|---|
| Arch local | `PKGBUILD` racine | construit depuis le checkout courant (`source=()`) ; `makepkg` vérifié |
| AppImage | `pnpm tauri build --bundles appimage` | `GLM-Desktop_2.22.2_amd64.AppImage` signée et publiée avec chaque release |

## PKGBUILD racine et AppImage

Le `PKGBUILD` à la racine du dépôt :

- utilise `source=()` et construit depuis le checkout courant ;
- produit le paquet Arch local `glm-desktop-2.22.2-1-x86_64.pkg.tar.zst` ;
- sert de base à l'AppImage (`pnpm tauri build --bundles appimage`).

`tauri.conf.json` déclare les bundles `deb` et `appimage` ; le paquet Arch est
produit par `makepkg`, pas par Tauri.

## Vérifications réellement effectuées

- `PKGEXT=.pkg.tar.zst makepkg -f --nodeps` construit le paquet Arch local ;
  installation via `pkexec pacman -U` vérifiée pour 2.22.2 : `2.22.2-1`,
  23 fichiers / 0 fichier modifié, base v35 (aucune migration).
- `pnpm tauri build --bundles appimage` produit l'AppImage 2.22.2 (bundling
  final via `linuxdeploy` avec `APPIMAGE_EXTRACT_AND_RUN=1` et `umask 022`
  dans l'environnement de build), signée GPG et Minisign. Elle n'a pas été
  lancée pour cette release afin d'éviter l'intégration automatique
  AppImageLauncher ; le paquet Arch est le canal installé et vérifié.
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (345/76), `cargo fmt`,
  `cargo clippy`, `cargo test --workspace` (660/24), `pnpm build`,
  `pnpm e2e` (40/11, axe 0), `pnpm audit --prod --audit-level=high`,
  `cargo audit` et `cargo deny check` sans vulnérabilité.

## Identifiant d'application

`apps/desktop/src-tauri/tauri.conf.json` déclare
`io.github.actionazero.GlmDesktop`, aligné sur le lanceur `.desktop` et les
icônes. Cet identifiant est autorisé pour un projet GitHub sans preuve de
propriété d'un domaine.
