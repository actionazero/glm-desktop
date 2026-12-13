# Packaging de GLM Desktop 2.2.0

Trois canaux distincts, chacun avec ses notes détaillées :

| Dossier | Cible | État |
|---|---|---|
| `aur/` | Arch Linux / Omarchy (AUR, build système) | `PKGBUILD` + `.SRCINFO` prêts, non soumis, somme du tag v2.1.0 vérifiée, AUR volontairement en 2.1.0 pour cette étape |
| `nix/` | NixOS et flake `nix run` | dérivation écrite, **non construite** (`nix` absent) |
| `flathub/` | Flathub (Flatpak GNOME) | manifeste + metainfo + desktop + icônes, **non construits** (`flatpak` absent) |

## PKGBUILD racine et AppImage

Le `PKGBUILD` à la racine du dépôt n'est **pas** dupliqué ici :

- il utilise `source=()` et construit **depuis le checkout courant** ;
- il produit le paquet Arch local et sert de base à l'AppImage
  (`pnpm tauri build --bundles appimage`) ;
- `packaging/aur/PKGBUILD` télécharge l'archive du tag GitHub et porte les
  sommes, pour une publication AUR.

`tauri.conf.json` déclare les bundles `deb` et `appimage` ; le paquet Arch est
produit par `makepkg`, pas par Tauri.

## Vérifications réellement effectuées

- `makepkg --printsrcinfo` a généré `packaging/aur/.SRCINFO`.
- Le manifeste Flathub a été analysé (YAML) et le metainfo XML parsé
  (`xml.etree`) ; `appstreamcli`, `flatpak-builder` et `nix` n'étaient pas
  disponibles.
- Aucun paquet n'a été construit ni publié dans cet environnement.

## Identifiant d'application

`apps/desktop/src-tauri/tauri.conf.json` déclare `com.glm.desktop` et le
manifeste Flathub utilise le même identifiant, de sorte que le lanceur, les
icônes et l'AppStream désignent une seule application. Flathub exige la preuve
de propriété du domaine inverse ; à défaut, `flathub/README.md` documente le
repli `io.github.actionazero.GlmDesktop` (avec changement simultané de
l'identifiant Tauri).
