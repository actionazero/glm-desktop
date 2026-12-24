# Reproductibilité et SBOM

GLM Desktop verrouille ses dépendances et publie un SBOM CycloneDX signé avec
chaque release. La reproductibilité **bit à bit** des binaires dépend encore
de la chaîne d'outils (versions exactes de Rust, Node, pnpm, Tauri CLI,
linuxdeploy/AppImage, paquets Arch ou runtime Flatpak) ; le SBOM, lui, est
déterministe pour un commit donné.

## Dépendances verrouillées

- Rust : `Cargo.lock`, builds avec `--locked` (et `--offline` dans Flatpak).
- Front : `pnpm-lock.yaml`, installations avec `--frozen-lockfile` (et
  `--offline --trust-lockfile` dans Flatpak).
- Flatpak : hashes SHA256 de tous les crates, paquets npm, archives `pnpm` et
  sources dans `packaging/flathub/{cargo,node}-sources.json`.

## SBOM CycloneDX

```bash
node scripts/generate-sbom.mjs
# → release/glm-desktop-<version>.cdx.json
```

Le script agrège :

- les composants Rust de `cargo metadata --format-version 1 --locked` (purl
  `pkg:cargo/...`, licences, dépôt, source) ;
- les composants npm/pnpm de `pnpm list -r --json --depth Infinity` (purl
  `pkg:npm/...`, URL de distribution, licence, marqueur dev/prod) ;
- le composant applicatif racine (licence MIT, références site/dépôt/release).

Propriétés de reproductibilité :

- `serialNumber` UUID v5 déterministe dérivé de l'URL du projet et de la version ;
- horodatage `metadata.timestamp` dérivé de `SOURCE_DATE_EPOCH` s'il est défini,
  sinon de la date du commit Git courant ;
- composants triés par purl, sortie JSON stable (2 espaces, saut de ligne final).

Vérification effectuée en 2.22.24 : deux exécutions consécutives produisent le
même SHA256 ; le document est validé sans erreur contre le schéma officiel
CycloneDX 1.5 (`bom-1.5.schema.json`, `spdx.schema.json`,
`jsf-0.82.schema.json`).

Le SBOM est inclus dans `SHA256SUMS`, signé GPG (`.asc`) et joint aux assets
de la release GitHub.

## Horodatage des builds

`PKGBUILD` et `scripts/build-appimage.sh` exportent automatiquement
`SOURCE_DATE_EPOCH` depuis la date du commit Git courant s'il n'est pas déjà
défini. Pour forcer un instant précis :

```bash
SOURCE_DATE_EPOCH=$(git log -1 --format=%ct) PKGEXT=.pkg.tar.zst makepkg -f --nodeps
SOURCE_DATE_EPOCH=$(git log -1 --format=%ct) scripts/build-appimage.sh
```

## Vérifier une release

```bash
gpg --import packaging/glm-desktop-signing.asc
gpg --verify release/SHA256SUMS.asc release/SHA256SUMS
(cd release && sha256sum -c SHA256SUMS)
gpg --verify release/glm-desktop-2.22.24.cdx.json.asc release/glm-desktop-2.22.24.cdx.json
```

Pour comparer deux builds d'une même version :

```bash
sha256sum release/glm-desktop-*-1-x86_64.pkg.tar.zst release/GLM-Desktop_*_amd64.AppImage
node scripts/generate-sbom.mjs --output /tmp/sbom-a.json
# reconstruire, puis :
node scripts/generate-sbom.mjs --output /tmp/sbom-b.json
cmp /tmp/sbom-a.json /tmp/sbom-b.json
```

Sur une même machine et avec les mêmes versions d'outils, comparer les SHA256
des paquets/AppImage ; en cas de différence, comparer le contenu extrait
(`tar -tvf`, `bsdtar`) et le SBOM pour identifier l'horodatage ou l'outil en
cause. Les releases publiées restent vérifiables par GPG, SHA256 et Minisign.

## Limites connues

- Les builds AppImage/Tauri embarquent des métadonnées et bibliothèques
  dépendant de la distribution hôte ; un build Arch et un build Flatpak ne
  produisent pas le même binaire.
- Les versions d'outils ne sont pas épinglées par un fichier de toolchain
  (rust-toolchain.toml) ni par un lockfile de linuxdeploy ; utiliser les mêmes
  versions pour une comparaison stricte.
- Le SBOM décrit les dépendances logicielles, pas les binaires hôtes optionnels
  (Ollama, git, whisper, piper, ydotool).
