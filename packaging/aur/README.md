# AUR — recette locale (non publiée)

Ce dossier contient le `PKGBUILD` **source** correspondant à l'archive du tag
GitHub `v2.10.0`, distinct du `PKGBUILD` racine qui construit depuis un
checkout local.

**État réel :** aucune publication AUR n'a été effectuée et **aucune
publication AUR n'est prévue** (décision explicite de l'utilisateur). Aucun
`git push` vers `aur.archlinux.org` ne doit être fait. La recette locale est
conservée pour référence avec la somme SHA256 réelle de l'archive du tag.

## Somme du tag

La somme SHA256 de l'archive GitHub `v2.10.0` est renseignée dans `PKGBUILD`
et `.SRCINFO`. Après toute nouvelle release, la régénérer :

```bash
cd packaging/aur
updpkgsums
makepkg --printsrcinfo > .SRCINFO
```

## Relation avec le PKGBUILD racine

- `packaging/aur/PKGBUILD` : archive tarball GitHub, somme réelle, recette
  locale non publiée.
- `PKGBUILD` (racine) : `source=()`, build depuis le checkout courant, utilisé
  pour le paquet Arch local et l'AppImage.
