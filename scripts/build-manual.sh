#!/usr/bin/env bash
# Régénère le mode d'emploi PDF et sa couverture PNG depuis docs/manuel.html.
#
# Usage : scripts/build-manual.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SOURCE="$ROOT/docs/manuel.html"
OUTPUT="$ROOT/docs/GLM-Desktop-Mode-d-emploi-complet.pdf"
COVER="$ROOT/docs/assets/manuel-cover.png"

BROWSER=""
for candidate in google-chrome-stable google-chrome /opt/google/chrome/google-chrome /usr/bin/chromium chromium; do
  if command -v "$candidate" >/dev/null 2>&1; then
    BROWSER="$(command -v "$candidate")"
    break
  fi
done
if [ -z "$BROWSER" ]; then
  echo "Chrome/Chromium est requis pour générer le mode d'emploi PDF." >&2
  exit 1
fi
TMP_PROFILE="$(mktemp -d /tmp/glm-manual-chromium.XXXXXX)"
cleanup() { rm -rf "$TMP_PROFILE"; }
trap cleanup EXIT

"$BROWSER" \
  --headless=new \
  --no-sandbox \
  --disable-gpu \
  --disable-dev-shm-usage \
  --user-data-dir="$TMP_PROFILE" \
  --no-pdf-header-footer \
  --run-all-compositor-stages-before-draw \
  --virtual-time-budget=5000 \
  --print-to-pdf="$OUTPUT" \
  "file://$SOURCE" >/dev/null 2>&1

chmod 644 "$OUTPUT"

if command -v pdftoppm >/dev/null 2>&1; then
  pdftoppm -png -r 90 -f 1 -l 1 -singlefile "$OUTPUT" "${COVER%.png}" >/dev/null 2>&1
  chmod 644 "$COVER"
fi

echo "Mode d'emploi prêt : $OUTPUT"
