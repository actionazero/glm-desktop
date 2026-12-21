#!/usr/bin/env bash
# Signe un paquet pour l'updater Tauri avec la clé Minisign du projet stockée
# dans le Secret Service. Produit <fichier>.minisig (extension distincte de
# la signature PGP .sig attendue par pacman). La clé privée n'est écrite
# sur disque que temporairement (0600) puis supprimée.
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "usage: $0 fichier.pkg.tar.zst" >&2
  exit 2
fi
FILE="$1"
FILE="$(realpath "$FILE")"
if [ ! -f "$FILE" ]; then
  echo "fichier introuvable : $FILE" >&2
  exit 1
fi

TMP_KEY="$(mktemp /tmp/glm-updater-key.XXXXXX)"
chmod 600 "$TMP_KEY"
cleanup() { rm -f "$TMP_KEY"; }
trap cleanup EXIT
secret-tool lookup service glm-desktop account signing/updater-key > "$TMP_KEY"
if [ ! -s "$TMP_KEY" ]; then
  echo "clé de signature updater absente du trousseau" >&2
  exit 1
fi
rm -f "$FILE.sig" "$FILE.minisig"
TAURI_SIGNING_PRIVATE_KEY_PATH="$TMP_KEY" pnpm tauri signer sign "$FILE"
mv "$FILE.sig" "$FILE.minisig"
echo "signé pour l'updater : $FILE.minisig"
