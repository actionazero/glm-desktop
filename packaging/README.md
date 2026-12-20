# Packaging de GLM Desktop 2.16.10

Distribution officielle : **paquet Arch local** + **AppImage**, rien d'autre.

| Canal | Emplacement | État |
|---|---|---|
| Arch local | `PKGBUILD` racine | construit depuis le checkout courant (`source=()`) ; `makepkg` vérifié |
| AppImage | `pnpm tauri build --bundles appimage` | `GLM-Desktop_2.16.10_amd64.AppImage` signée et publiée avec chaque release |

## PKGBUILD racine et AppImage

Le `PKGBUILD` à la racine du dépôt :

- utilise `source=()` et construit depuis le checkout courant ;
- produit le paquet Arch local `glm-desktop-2.16.10-1-x86_64.pkg.tar.zst` ;
- sert de base à l'AppImage (`pnpm tauri build --bundles appimage`).

`tauri.conf.json` déclare les bundles `deb` et `appimage` ; le paquet Arch est
produit par `makepkg`, pas par Tauri.

## Vérifications réellement effectuées

- `makepkg -f --nodeps` construit le paquet Arch local ; installation via
  `pkexec pacman -U`.
- `pnpm tauri build --bundles appimage` produit l'AppImage, lancée et vérifiée.
- `pnpm check` vert, audits Rust/npm sans vulnérabilité, release signée GPG et
  Minisign.

## Identifiant d'application

`apps/desktop/src-tauri/tauri.conf.json` déclare
`io.github.actionazero.GlmDesktop`, aligné sur le lanceur `.desktop` et les
icônes. Cet identifiant est autorisé pour un projet GitHub sans preuve de
propriété d'un domaine.
