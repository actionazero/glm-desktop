#!/usr/bin/env bash
# Signe un bundle UI de plugin avec la clé Minisign du projet (Secret Service)
# et écrit une signature Minisign brute à côté du fichier (`<fichier>.sig`).
# Usage : scripts/sign-plugin-ui.sh plugins-optionnels/gallery/ui/build/gallery.js
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "usage: $0 fichier.js" >&2
  exit 2
fi
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
FILE="$(realpath "$1")"
if [ ! -f "$FILE" ]; then
  echo "fichier introuvable : $FILE" >&2
  exit 1
fi
TMP_KEY="$(mktemp /tmp/glm-plugin-key.XXXXXX)"
chmod 600 "$TMP_KEY"
cleanup() { rm -f "$TMP_KEY" "$FILE.sig.b64"; }
trap cleanup EXIT
secret-tool lookup service glm-desktop account signing/updater-key > "$TMP_KEY"
if [ ! -s "$TMP_KEY" ]; then
  echo "clé de signature updater absente du trousseau" >&2
  exit 1
fi
rm -f "$FILE.sig"
TAURI_SIGNING_PRIVATE_KEY_PATH="$TMP_KEY" pnpm --filter @glm/desktop tauri signer sign "$FILE" >/dev/null
if grep -q "untrusted comment:" "$FILE.sig"; then
  mv "$FILE.sig" "$FILE.sig.raw"
else
  base64 -d "$FILE.sig" > "$FILE.sig.raw"
fi
mv "$FILE.sig.raw" "$FILE.sig"
echo "bundle UI signé : $FILE.sig"
