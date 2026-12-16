# Packaging de GLM Desktop 2.10.0

Distribution officielle : **paquet Arch local** + **AppImage**, rien d'autre.
Nix et Flatpak/Flathub sont **annulés et retirés** du dépôt (aucune recette ni
promesse de distribution Nix/Flatpak).

| Canal | Emplacement | État |
|---|---|---|
| Arch local | `PKGBUILD` racine | construit depuis le checkout courant (`source=()`) ; sert aussi de base à l'AppImage ; `makepkg` vérifié |
| AppImage | `pnpm tauri build --bundles appimage` | `GLM-Desktop_2.10.0_amd64.AppImage` signée et publiée avec chaque release |
| AUR (recette locale) | `packaging/aur/` | `PKGBUILD` source + `.SRCINFO` avec la somme SHA256 réelle de l'archive du tag `v2.10.0` ; **aucune publication AUR** (décision explicite, pas de push) |

## PKGBUILD racine et AppImage

Le `PKGBUILD` à la racine du dépôt :

- utilise `source=()` et construit depuis le checkout courant ;
- produit le paquet Arch local `glm-desktop-2.10.0-1-x86_64.pkg.tar.zst` ;
- sert de base à l'AppImage (`pnpm tauri build --bundles appimage`).

`tauri.conf.json` déclare les bundles `deb` et `appimage` ; le paquet Arch est
produit par `makepkg`, pas par Tauri.

## Vérifications réellement effectuées

- `makepkg --printsrcinfo` régénère `packaging/aur/.SRCINFO`.
- `makepkg -f --nodeps` construit le paquet Arch local ; installation via
  `pkexec pacman -U`.
- `pnpm tauri build --bundles appimage` produit l'AppImage, lancée et vérifiée.
- La somme de l'archive du tag `v2.10.0` est calculée après création du tag et
  reportée dans `packaging/aur/PKGBUILD` et `.SRCINFO` (sans publication AUR).

## Identifiant d'application

`apps/desktop/src-tauri/tauri.conf.json` déclare
`io.github.actionazero.GlmDesktop`, aligné sur le lanceur `.desktop` et les
icônes. Cet identifiant est autorisé pour un projet GitHub sans preuve de
propriété d'un domaine.
