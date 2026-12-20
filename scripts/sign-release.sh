#!/usr/bin/env bash
# Signe des assets de release avec la clé OpenPGP du projet (signature détachée
# ASCII .asc). Usage : scripts/sign-release.sh fichier [fichier...]
set -euo pipefail

if [ "$#" -eq 0 ]; then
  echo "usage: $0 fichier [fichier...]" >&2
  exit 2
fi

KEY="${GLM_GPG_KEY:-166A0B192E8AD055CAFF87104E658590796DC912}"
for file in "$@"; do
  if [ ! -f "$file" ]; then
    echo "fichier introuvable : $file" >&2
    exit 1
  fi
  gpg --batch --yes --local-user "$KEY" --detach-sign --armor "$file"
  echo "signé : $file.asc"
done
