#!/usr/bin/env bash
# E2E fraud-reputation di emulator (butuh adb, Maestro, backend E2E di :8080, psql, node; `source ~/development/env.sh`).
#   scripts/e2e-fraud.sh all | <C06|C06E|C07|C08>
# Seller APK untuk C06/C06E, buyer APK untuk C07/C08 (API_BASE_URL=http://10.0.2.2:8080/api/v1).
set -euo pipefail
cd "$(dirname "$0")/.."
FLOWS=.maestro/flows/fraud-reputation
BASE_LNG=106.8166; BASE_LAT=-6.2001
declare -A STAGE=([C06]=strikes [C06E]=strikes-empty [C07]=cod-blocked [C08]=cod-ok)
declare -A FILE=([C06]=C06 [C06E]=C06-empty [C07]=C07 [C08]=C08)

run_one() {
  local id="$1" envs=() line
  adb emu geo fix "$BASE_LNG" "$BASE_LAT" >/dev/null; sleep 2
  while IFS= read -r line; do envs+=(-e "$line"); done < <(node e2e/support/seed-fraud.mjs "${STAGE[$id]}")
  maestro test "${envs[@]}" "$FLOWS/fraud-reputation-${FILE[$id]}.yaml"
}

case "${1:-}" in
  all) for id in C06 C06E C07 C08; do run_one "$id"; done ;;
  C06|C06E|C07|C08) run_one "$1" ;;
  *) echo "pakai: $0 all|C06|C06E|C07|C08" >&2; exit 2 ;;
esac
