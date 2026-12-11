#!/usr/bin/env bash
# Mesure le démarrage (jusqu'à l'interface prête) et la RAM idle de GLM Desktop.
# Usage : scripts/measure-startup.sh [binaire] [attente_secondes]
set -euo pipefail

BIN="${1:-/usr/bin/glm-desktop}"
WAIT="${2:-6}"
LOG="$(mktemp /tmp/glm-startup-XXXXXX.log)"

"$BIN" >"$LOG" 2>&1 &
PID=$!

for _ in $(seq 1 200); do
  if grep -q 'GLM_STARTUP_MS=' "$LOG" 2>/dev/null; then
    break
  fi
  if ! kill -0 "$PID" 2>/dev/null; then
    echo "L'application s'est arrêtée." >&2
    cat "$LOG" >&2
    exit 1
  fi
  sleep 0.05
done

STARTUP="$(grep -o 'GLM_STARTUP_MS=[0-9]*' "$LOG" | tail -1 | cut -d= -f2 || true)"
if [[ -z "${STARTUP:-}" ]]; then
  echo "Marqueur de démarrage introuvable." >&2
  cat "$LOG" >&2
  kill "$PID" 2>/dev/null || true
  exit 1
fi

sleep "$WAIT"

collect_tree() {
  local parent="$1"
  echo "$parent"
  local child
  while IFS= read -r child; do
    [[ -n "$child" ]] && collect_tree "$child"
  done < <(pgrep -P "$parent" 2>/dev/null || true)
}

TREE="$(collect_tree "$PID" | tr '\n' ' ')"
RSS_KB="$(ps -o rss= -p $TREE 2>/dev/null | awk '{sum += $1} END {print sum + 0}')"
RSS_MIB="$(awk -v kb="$RSS_KB" 'BEGIN {printf "%.0f", kb/1024}')"

PSS_KB=0
for process in $TREE; do
  value="$(awk '/^Pss:/{print $2}' "/proc/$process/smaps_rollup" 2>/dev/null || true)"
  if [[ -n "$value" ]]; then
    PSS_KB=$((PSS_KB + value))
  fi
done
PSS_MIB="$(awk -v kb="$PSS_KB" 'BEGIN {printf "%.0f", kb/1024}')"

echo "démarrage_interface_ms=$STARTUP"
echo "ram_idle_rss_mib=$RSS_MIB"
echo "ram_idle_pss_mib=$PSS_MIB"
echo "processus=$(echo "$TREE" | wc -w)"

kill "$PID" 2>/dev/null || true
rm -f "$LOG"
