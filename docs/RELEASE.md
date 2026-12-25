# Procédure de publication et de vérification

## Clés

| Usage | Clé | Emplacement |
|---|---|---|
| Signature des tags et des assets (OpenPGP) | `80BFCF2C57ECCA6EC728531552DB0B50708621F0` (`Action Azero <actionazero@gmail.com>`, rotation du 25/12/2026) | trousseau GPG local ; clés publiques (courante + anciennes `1FD5F719C223D0FCA930786D876CA28A37D4704A` pour 2.22.1–2.23.0, `166A0B192E8AD055CAFF87104E658590796DC912` pour 2.17–2.22.0, `46FCE34AF0175C79A90B3D75821961D28AC97C4C` pour 2.11.3–2.16.8 et `ED67AB3D65E2C7A572B9BA4F2D88547EB61A7D92` pour ≤ 2.11.2) dans `packaging/glm-desktop-signing.asc` |
| Signature des paquets pour l'updater intégré (Minisign) | `261A6BEF927A2A7B` (rotation du 25/12/2026 ; ancienne `54160B0A4907BB1F` pour 2.22.1–2.23.0, `DAE756E4A10391AB` pour 2.17–2.22.0 et `7FB346E3F413B8C1` pour ≤ 2.16.8) | clé publique embarquée dans `apps/desktop/src-tauri/src/updater.rs` ; clé privée dans le Secret Service (`service=glm-desktop`, `account=signing/updater-key`) |

Aucune clé privée n'est présente dans le dépôt.

## Préparer une release

1. Mettre à jour la version dans `package.json`, `apps/desktop/package.json`,
   `Cargo.toml`, `tauri.conf.json`, `PKGBUILD`, `packaging/` et la documentation.
2. Vérifier `pnpm check` et les audits :
   ```bash
   cargo audit
   cargo deny check
   pnpm audit --prod --audit-level=high
   ```
3. Construire les artefacts (paquet Arch via `makepkg`, AppImage via
   `scripts/build-appimage.sh`), générer le SBOM CycloneDX, puis les placer
   dans un répertoire de publication avec `SHA256SUMS` :
   ```bash
   PKGEXT='.pkg.tar.zst' makepkg -f --nodeps
   scripts/build-appimage.sh release/GLM-Desktop_X.Y.Z_amd64.AppImage
   cp glm-desktop-X.Y.Z-1-x86_64.pkg.tar.zst release/
   node scripts/generate-sbom.mjs
   (cd release && sha256sum glm-desktop-*.pkg.tar.zst GLM-Desktop_*_amd64.AppImage glm-desktop-*.cdx.json > SHA256SUMS)
   ```
4. Signer chaque asset avec OpenPGP et signer le paquet pour l'updater :
   ```bash
   scripts/sign-release.sh SHA256SUMS glm-desktop-*.pkg.tar.zst GLM-Desktop_*_amd64.AppImage glm-desktop-*.cdx.json
   scripts/sign-updater.sh glm-desktop-*.pkg.tar.zst
   ```
5. Commiter proprement, créer le tag signé puis pousser :
   ```bash
   git tag -s vX.Y.Z -m "GLM Desktop X.Y.Z"
   git push origin main vX.Y.Z
   ```
6. Publier la release GitHub avec les assets, leurs `.asc` et `SHA256SUMS`
   (plus `SHA256SUMS.asc`) :
   ```bash
   gh release create vX.Y.Z --title "GLM Desktop X.Y.Z" --notes-file notes.md \
     release/*.pkg.tar.zst release/*.pkg.tar.zst.minisig \
     release/GLM-Desktop_*_amd64.AppImage \
     release/glm-desktop-*.cdx.json \
     release/SHA256SUMS release/SHA256SUMS.asc \
     release/*.asc
   ```

Voir aussi [`REPRODUCIBLE.md`](REPRODUCIBLE.md) (SBOM, horodatage
`SOURCE_DATE_EPOCH`, vérification des builds).

Distribution officielle : paquet Arch local et AppImage. Flathub est préparé
dans `packaging/flathub/` (manifeste, AppStream, desktop, sources hors ligne,
script `scripts/flathub-prepare.sh`) mais n'est publié qu'après revue Flathub
avec le compte GitHub du mainteneur. Après le tag, régénérer le manifeste
Flatpak (`scripts/flathub-prepare.sh X.Y.Z`), vérifier l'installation du paquet
local via `pkexec pacman -U` et consigner les preuves dans le CHANGELOG.

## Vérifier un téléchargement

```bash
gpg --import packaging/glm-desktop-signing.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum -c SHA256SUMS
gpg --verify glm-desktop-2.26.0-1-x86_64.pkg.tar.zst.asc \
  glm-desktop-2.26.0-1-x86_64.pkg.tar.zst
```

L'updater intégré vérifie en plus la signature Minisign `.pkg.tar.zst.minisig`
avec la clé publique embarquée avant d'accepter le paquet, puis contrôle le
SHA256.
