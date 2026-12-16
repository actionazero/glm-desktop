# Packaging de GLM Desktop 2.9.1

Trois canaux distincts, chacun avec ses notes détaillées :

| Dossier | Cible | État |
|---|---|---|
| `aur/` | Arch Linux / Omarchy (AUR, build système) | `PKGBUILD` + `.SRCINFO` avec somme SHA256 réelle de l’archive du tag `v2.9.1` ; build `makepkg` vérifié ; **non poussé sur AUR** (pas de compte/clé SSH) |
| `nix/` | NixOS et flake `nix run` | flake racine `flake.nix` + `flake.lock`, hachage `pnpmDeps` réel, `nix build` vérifié |
| `flathub/` | Flathub (Flatpak GNOME) | ID `io.github.actionazero.GlmDesktop`, runtime GNOME 51, sources hors ligne Cargo/pnpm générées, build local `flatpak-builder` vérifié ; **non soumis** (pas de compte Flathub) |

## PKGBUILD racine et AppImage

Le `PKGBUILD` à la racine du dépôt n'est **pas** dupliqué ici :

- il utilise `source=()` et construit **depuis le checkout courant** ;
- il produit le paquet Arch local et sert de base à l'AppImage
  (`pnpm tauri build --bundles appimage`) ;
- `packaging/aur/PKGBUILD` télécharge l'archive du tag GitHub et porte sa
  somme SHA256 réelle, pour une publication AUR.

`tauri.conf.json` déclare les bundles `deb` et `appimage` ; le paquet Arch est
produit par `makepkg`, pas par Tauri.

## Vérifications réellement effectuées

- `makepkg --printsrcinfo` a régénéré `packaging/aur/.SRCINFO` ; la somme de
  l’archive du tag `v2.9.1` est calculée et vérifiée.
- Le manifeste Flathub est construit localement avec `flatpak-builder`
  (runtime GNOME 51 et sources hors ligne Cargo/pnpm).
- `nix build .#glm-desktop` est exécuté avec le flake racine et les hachages
  réels (`pnpmDeps`), `nix run` peut être testé depuis le checkout.
- Aucune publication AUR ou Flathub n'a été effectuée sans compte et accord
  explicite ; les procédures de soumission sont dans chaque dossier.

## Identifiant d'application

`apps/desktop/src-tauri/tauri.conf.json` déclare
`io.github.actionazero.GlmDesktop`, aligné sur le manifeste Flathub, le
metainfo AppStream, le lanceur `.desktop` et les icônes. Cet identifiant est
autorisé pour un projet GitHub sans preuve de propriété d’un domaine.
