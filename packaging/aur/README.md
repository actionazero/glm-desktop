# AUR — notes de publication

Ce dossier contient le `PKGBUILD` **source** destiné à l'AUR (archive du tag
GitHub `v2.8.0`), distinct du `PKGBUILD` racine qui construit depuis un
checkout local.

## Somme du tag

La somme SHA256 de l’archive GitHub `v2.8.0` est renseignée dans
`PKGBUILD` et `.SRCINFO` (plus de `SKIP`). Après toute nouvelle release, la
régénérer :

```bash
cd packaging/aur
updpkgsums
makepkg --printsrcinfo > .SRCINFO
makepkg -f --nodeps       # vérification du build depuis l’archive
glm --version
glm doctor
```

## Soumettre sur AUR (après accord explicite)

1. Créer le dépôt AUR `glm-desktop` (nécessite un compte AUR et une clé SSH
   enregistrée — absents de l’environnement de build actuel).
2. Pousser `PKGBUILD` + `.SRCINFO` :

```bash
git clone ssh://aur@aur.archlinux.org/glm-desktop.git
cp PKGBUILD .SRCINFO glm-desktop/
cd glm-desktop && git add PKGBUILD .SRCINFO && git commit -m "2.8.0-1" && git push
```

**État réel :** aucune soumission AUR n'a été effectuée (pas de compte AUR dans
cet environnement). Le `.SRCINFO` est régénéré avec `makepkg --printsrcinfo`,
la somme de l'archive du tag `v2.8.0` est réelle, et le build `makepkg` depuis
l'archive a été rejoué ; le detail est dans `docs/CHANGELOG.md`.

## Relation avec le PKGBUILD racine

- `packaging/aur/PKGBUILD` : source tarball GitHub, somme réelle, destiné à
  l'AUR.
- `PKGBUILD` (racine) : `source=()` et build depuis le checkout courant ;
  utilisé pour produire le paquet local et l'AppImage. Il n'est pas dupliqué
  ici.
