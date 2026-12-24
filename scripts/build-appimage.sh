#!/usr/bin/env bash
# Construit l'AppImage de façon reproductible :
# - umask 022 pour que tous les fichiers de l'AppDir soient lisibles ;
# - permissions des icônes normalisées (le bundler Tauri copie leurs modes) ;
# - nettoyage des dossiers de travail AppDir/appimage_deb (les fichiers
#   résiduels à 0600/0700 feraient échouer appimagetool) ;
# - bundling Tauri/linuxdeploy sans contournement manuel.
#
# Usage : scripts/build-appimage.sh [destination]
# Par défaut : release/GLM-Desktop_<version>_amd64.AppImage
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

umask 022
export APPIMAGE_EXTRACT_AND_RUN=1
# Horodatage reproductible ancré sur le commit courant (surchargeable).
if [ -z "${SOURCE_DATE_EPOCH:-}" ] && git rev-parse --git-dir >/dev/null 2>&1; then
  export SOURCE_DATE_EPOCH="$(git log -1 --format=%ct)"
fi

VERSION="$(node -p "require('./package.json').version")"
if [ -z "$VERSION" ] || [ "$VERSION" = "undefined" ]; then
  echo "Version introuvable dans package.json" >&2
  exit 1
fi
DEST="${1:-$ROOT/release/GLM-Desktop_${VERSION}_amd64.AppImage}"

chmod a+r apps/desktop/src-tauri/icons/*
chmod a+r packaging/glm-desktop.desktop

rm -rf target/release/bundle/appimage target/release/bundle/appimage_deb

pnpm tauri build --bundles appimage

OUTPUT="target/release/bundle/appimage/GLM Desktop_${VERSION}_amd64.AppImage"
if [ ! -f "$OUTPUT" ]; then
  OUTPUT="$(find target/release/bundle/appimage -maxdepth 1 -type f -name "*_${VERSION}_amd64.AppImage" | head -n 1)"
fi
if [ -z "$OUTPUT" ] || [ ! -f "$OUTPUT" ]; then
  echo "AppImage introuvable dans target/release/bundle/appimage" >&2
  exit 1
fi

mkdir -p "$(dirname "$DEST")"
install -m 755 "$OUTPUT" "$DEST"
echo "AppImage prête : $DEST"
