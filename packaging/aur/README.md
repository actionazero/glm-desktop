# AUR — notes de publication

Ce dossier contient le `PKGBUILD` **source** destiné à l'AUR (archive du tag
GitHub `v2.7.2`), distinct du `PKGBUILD` racine qui construit depuis un
checkout local.

## Avant de soumettre

1. La somme SHA256 de l'archive du tag `v2.7.2` est encore `SKIP` : publier
   le tag, puis la générer avant toute soumission :
   ```bash
   cd packaging/aur
   updpkgsums
   makepkg --printsrcinfo > .SRCINFO
   ```
2. Vérifier le build dans une machine propre :
   ```bash
   makepkg -si
   glm --version        # doit afficher la version publiée
   glm doctor
   ```
3. Créer le dépôt AUR `glm-desktop` et pousser `PKGBUILD` + `.SRCINFO` :
   ```bash
   git clone ssh://aur@aur.archlinux.org/glm-desktop.git
   cp PKGBUILD .SRCINFO glm-desktop/
   cd glm-desktop && git add PKGBUILD .SRCINFO && git commit -m "2.7.2-1" && git push
   ```

**État réel :** aucune soumission AUR n'a été effectuée (pas de compte AUR dans
cet environnement). Le `.SRCINFO` est régénéré avec `makepkg --printsrcinfo` ;
la somme de l'archive du tag reste à calculer après publication (`updpkgsums`)
et le build `makepkg` depuis l'archive n'a pas été rejoué.

## Relation avec le PKGBUILD racine

- `packaging/aur/PKGBUILD` : source tarball GitHub, sommes, destiné à l'AUR.
- `PKGBUILD` (racine) : `source=()` et build depuis le checkout courant ;
  utilisé pour produire l'AppImage et le paquet local. Il n'est pas dupliqué ici.
