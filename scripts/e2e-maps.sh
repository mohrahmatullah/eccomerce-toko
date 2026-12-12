#!/usr/bin/env bash
# E2E mobile-maps di emulator (butuh adb, Maestro, backend E2E di :8080, psql, node; `source ~/development/env.sh`).
#   scripts/e2e-maps.sh all | <C01|C02|C03|E01|C07|C08|C09|C10>
# APK dev buyer dan seller dibangun dengan API_BASE_URL=http://10.0.2.2:8080/api/v1 dan terpasang. Tile OSM butuh internet,
# tetapi assertion memakai id semantik sehingga flow tidak bergantung pada gambar tile. Redis db 5 dikosongkan (batas OTP 10/jam/IP).
set -uo pipefail
cd "$(dirname "$0")/.."
FLOWS=.maestro/flows/mobile-maps
BASE_LNG=106.8166; BASE_LAT=-6.2001
REDIS_C="${E2E_REDIS_CONTAINER:-daridanke-redis-1}"
declare -A STAGE=([C01]=out [C02]=out [C03]=out [E01]=pending [C07]=out [C08]=pending [C09]=pending [C10]=pending)
FAILED=()

run_one() {
  local id="$1" envs=() line log
  docker exec "$REDIS_C" redis-cli -n 5 flushdb >/dev/null
  adb emu geo fix "$BASE_LNG" "$BASE_LAT" >/dev/null; sleep 2
  while IFS= read -r line; do envs+=(-e "$line"); done < <(node e2e/support/seed-order.mjs "${STAGE[$id]}")
  # E01: pindah ke area tanpa toko (Semarang) setelah semai
  [ "$id" = E01 ] && { adb emu geo fix 110.4203 -6.9932 >/dev/null; sleep 2; }
  [ "$id" = C09 ] && { adb emu geo fix 106.8190 -6.1980 >/dev/null; sleep 2; }
  log="$(mktemp)"
  if maestro test "${envs[@]}" "$FLOWS/mobile-maps-$id.yaml" >"$log" 2>&1; then echo "PASS $id"; else echo "FAIL $id: $(grep -E 'Assertion|Element not|timed out' "$log" | head -1)"; FAILED+=("$id"); fi
  rm -f "$log"
  adb emu geo fix "$BASE_LNG" "$BASE_LAT" >/dev/null
}

case "${1:-all}" in
  all) for id in C01 C02 C03 E01 C07 C08 C09 C10; do run_one "$id"; done ;;
  C01|C02|C03|E01|C07|C08|C09|C10) run_one "$1" ;;
  *) echo "pakai: $0 all|C01|C02|C03|E01|C07|C08|C09|C10" >&2; exit 2 ;;
esac
[ ${#FAILED[@]} -eq 0 ] || { echo "GAGAL: ${FAILED[*]}" >&2; exit 1; }
