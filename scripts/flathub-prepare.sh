#!/usr/bin/env bash
# Prépare le manifeste Flatpak pour une version publiée.
#
# Le manifeste référence le tag Git et son commit (sans hash d'archive à
# maintenir). À relancer après chaque release pour mettre à jour le manifeste
# à soumettre à Flathub :
#   scripts/flathub-prepare.sh 2.22.23
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${1:-$(node -p "require('./package.json').version")}"
TAG="v${VERSION}"
if ! COMMIT="$(git rev-parse "${TAG}^{commit}" 2>/dev/null)"; then
  echo "Tag ${TAG} introuvable : créez et poussez la release avant de préparer Flathub." >&2
  exit 1
fi

TEMPLATE="packaging/flathub/io.github.actionazero.glm-desktop.yml.in"
MANIFEST="packaging/flathub/io.github.actionazero.glm-desktop.yml"
sed -e "s/@VERSION@/${VERSION}/g" -e "s/@COMMIT@/${COMMIT}/g" "$TEMPLATE" > "$MANIFEST"

python3 - "$MANIFEST" <<'PY'
import json, sys
from pathlib import Path
for path in ["packaging/flathub/cargo-sources.json", "packaging/flathub/node-sources.json"]:
    data = json.loads(Path(path).read_text())
    if not isinstance(data, list) or not data:
        raise SystemExit(f"sources invalides : {path}")
print(f"manifeste généré : {sys.argv[1]}")
PY

if command -v appstreamcli >/dev/null 2>&1; then
  appstreamcli validate --no-net "packaging/flathub/io.github.actionazero.glm-desktop.metainfo.xml"
fi
if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "packaging/flathub/io.github.actionazero.glm-desktop.desktop"
fi
LINT="${FLATPAK_BUILDER_LINT:-flatpak-builder-lint}"
if command -v "$LINT" >/dev/null 2>&1; then
  "$LINT" manifest "$MANIFEST"
fi

cat <<MSG

Manifeste prêt : ${MANIFEST} (tag ${TAG}, commit ${COMMIT})
Pour soumettre à Flathub, voir packaging/flathub/README.md.
MSG
