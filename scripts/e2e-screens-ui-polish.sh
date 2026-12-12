#!/usr/bin/env bash
# E2E mobile-screens-ui-polish di emulator (butuh adb, Maestro, backend E2E di :8080, node; `source ~/development/env.sh`).
#   scripts/e2e-screens-ui-polish.sh all | <C01>
# APK dev buyer terpasang (API_BASE_URL=http://10.0.2.2:8080/api/v1). Redis db 5 dikosongkan per flow (batas OTP).
set -uo pipefail
cd "$(dirname "$0")/.."
FLOWS=.maestro/flows/mobile-screens-ui-polish
BASE_LNG=106.8166; BASE_LAT=-6.2001
REDIS_C="${E2E_REDIS_CONTAINER:-daridanke-redis-1}"
declare -A STAGE=([C01]=out)
FAILED=()

run_one() {
  local id="$1" envs=() line log
  docker exec "$REDIS_C" redis-cli -n 5 flushdb >/dev/null
  adb emu geo fix "$BASE_LNG" "$BASE_LAT" >/dev/null; sleep 2
  while IFS= read -r line; do envs+=(-e "$line"); done < <(node e2e/support/seed-order.mjs "${STAGE[$id]}")
  log="$(mktemp)"
  if maestro test "${envs[@]}" "$FLOWS/mobile-screens-ui-polish-$id.yaml" >"$log" 2>&1; then echo "PASS $id"; else echo "FAIL $id: $(grep -E 'Assertion|Element not|timed out' "$log" | head -1)"; FAILED+=("$id"); fi
  rm -f "$log"
}

case "${1:-all}" in
  all) for id in C01; do run_one "$id"; done ;;
  C01) run_one "$1" ;;
  *) echo "pakai: $0 all|C01" >&2; exit 2 ;;
esac
[ ${#FAILED[@]} -eq 0 ] || { echo "GAGAL: ${FAILED[*]}" >&2; exit 1; }
