#!/usr/bin/env bash
# Exécute la campagne « 4 dépôts réels » de `glm benchmark agents`.
# Prérequis : benchmarks/fleet-real-repos/prepare.sh a préparé les clones,
# et `glm` (ou GLM_BIN) contient la commande benchmark.
#
# Usage : benchmarks/fleet-real-repos/run.sh [répertoire_dépôts] [répertoire_sortie]
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
REPOS="${1:-/tmp/opencode/fleet-real-repos}"
OUT="${2:-$ROOT/benchmarks/results}"
GLM_BIN="${GLM_BIN:-glm}"
mkdir -p "$OUT"

status=0
run_repo() {
  local name="$1"
  local goal="$2"
  local verify="$3"
  local protect="$4"
  echo "=== Dépôt réel : $name ==="
  if ! "$GLM_BIN" benchmark agents \
    --repo "$REPOS/$name" \
    --goal "$goal" \
    --verify "$verify" \
    --protect "$protect" \
    --timeout 180 \
    --output "$OUT/fleet-real-$name.json"; then
    status=1
  fi
}

run_repo itsdangerous \
  "Corrige le contrôle de max_age dans TimestampSigner.unsign : une signature dont l'âge est exactement égal à max_age doit être acceptée ; seules les signatures plus anciennes (ou datées du futur) doivent expirer. Ne modifie pas check_max_age.py." \
  "PYTHONPATH=src python3 check_max_age.py" \
  "check_max_age.py"

run_repo more-itertools \
  "Corrige windowed dans more_itertools lorsque la fenêtre est plus grande que l'itérable : elle doit compléter avec fillvalue autant de fois que nécessaire (n - len(window)). Ne modifie pas check_windowed_padding.py." \
  "python3 check_windowed_padding.py" \
  "check_windowed_padding.py"

run_repo sqlparse \
  "Corrige strip_semicolon=True de sqlparse.split : tous les points-virgules et espaces finaux doivent être retirés, y compris quand le point-virgule est suivi d'espaces. Ne modifie pas check_strip_semicolon.py." \
  "python3 check_strip_semicolon.py" \
  "check_strip_semicolon.py"

run_repo chalk \
  "Corrige la gestion des fins de ligne CRLF (\\r\\n) dans les chaînes stylées multi-lignes : le \\r ne doit pas être perdu ou déplacé et les styles doivent se fermer/rouvrir correctement autour de la ligne. Ne modifie pas check_chalk.mjs." \
  "node check_chalk.mjs" \
  "check_chalk.mjs"

exit "$status"
