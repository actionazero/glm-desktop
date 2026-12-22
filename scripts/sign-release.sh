#!/usr/bin/env bash
# Signe des assets de release avec la clé OpenPGP du projet (signature détachée
# ASCII .asc). Usage : scripts/sign-release.sh fichier [fichier...]
set -euo pipefail

if [ "$#" -eq 0 ]; then
  echo "usage: $0 fichier [fichier...]" >&2
  exit 2
fi

KEY="${GLM_GPG_KEY:-1FD5F719C223D0FCA930786D876CA28A37D4704A}"
for file in "$@"; do
  if [ ! -f "$file" ]; then
    echo "fichier introuvable : $file" >&2
    exit 1
  fi
  gpg --batch --yes --local-user "$KEY" --detach-sign --armor "$file"
  echo "signé : $file.asc"
done
