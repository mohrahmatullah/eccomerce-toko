#!/usr/bin/env bash
# E2E seller-landing-dashboard di emulator (butuh adb, Maestro, backend E2E di :8080, psql, node; `source ~/development/env.sh`).
#   scripts/e2e-workspace.sh all | <C06|C07|C08>
# Seller APK dibangun dengan API_BASE_URL=http://10.0.2.2:8080/api/v1 dan terpasang di emulator.
set -euo pipefail
cd "$(dirname "$0")/.."
FLOWS=.maestro/flows/seller-landing-dashboard
declare -A STAGE=([C06]=dashboard [C07]=dashboard [C08]=notifications)

run_one() {
  local id="$1" envs=() line
  while IFS= read -r line; do envs+=(-e "$line"); done < <(node e2e/support/seed-workspace.mjs "${STAGE[$id]}")
  maestro test "${envs[@]}" "$FLOWS/seller-landing-dashboard-${id}.yaml"
}

case "${1:-}" in
  all) for id in C06 C07 C08; do run_one "$id"; done ;;
  C06|C07|C08) run_one "$1" ;;
  *) echo "pakai: $0 all|C06|C07|C08" >&2; exit 2 ;;
esac
