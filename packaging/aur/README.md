# AUR — notes de publication

Ce dossier contient le `PKGBUILD` **source** destiné à l'AUR (archive du tag
GitHub `v2.0.0`), distinct du `PKGBUILD` racine qui construit depuis un
checkout local.

## Avant de soumettre

1. Publier le tag `v2.0.0` sur GitHub.
2. Remplacer `sha256sums=('SKIP')` par la somme réelle :
   ```bash
   cd packaging/aur
   updpkgsums
   makepkg --printsrcinfo > .SRCINFO
   ```
3. Vérifier le build dans une machine propre :
   ```bash
   makepkg -si
   glm --version        # doit afficher 2.0.0
   glm doctor
   ```
4. Créer le dépôt AUR `glm-desktop` et pousser `PKGBUILD` + `.SRCINFO` :
   ```bash
   git clone ssh://aur@aur.archlinux.org/glm-desktop.git
   cp PKGBUILD .SRCINFO glm-desktop/
   cd glm-desktop && git add PKGBUILD .SRCINFO && git commit -m "2.0.0-1" && git push
   ```

**État réel :** aucune soumission AUR n'a été effectuée (pas de compte AUR dans
cet environnement) et la somme SHA256 n'a pas pu être calculée avant la
publication du tag. Le `.SRCINFO` a été généré localement avec
`makepkg --printsrcinfo`.

## Relation avec le PKGBUILD racine

- `packaging/aur/PKGBUILD` : source tarball GitHub, sommes, destiné à l'AUR.
- `PKGBUILD` (racine) : `source=()` et build depuis le checkout courant ;
  utilisé pour produire l'AppImage et le paquet local. Il n'est pas dupliqué ici.
