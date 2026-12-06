#!/usr/bin/env bash
# E2E order-lifecycle-handover di emulator (butuh adb, Maestro, backend E2E di :8080, psql, node; `source ~/development/env.sh`).
#   scripts/e2e-orders.sh all          semua flow (satu pesanan baru per flow, lokasi emulator = titik toko)
#   scripts/e2e-orders.sh <C02|C03|N06|N07|E06|E07|E08>
# Tiap flow butuh APK dev: buyer untuk C02/N06/E06/E07, seller untuk C03/N07/E08 (API_BASE_URL=http://10.0.2.2:8080/api/v1).
set -euo pipefail
cd "$(dirname "$0")/.."
FLOWS=.maestro/flows/order-lifecycle-handover
BASE_LNG=106.8166; BASE_LAT=-6.2001
DB="${E2E_DATABASE_URL:-postgres://daridanke:daridanke@localhost:5433/daridanke_e2e}"

declare -A STAGE=([C02]=out [C03]=pending [N06]=accepted400 [N07]=out [E06]=preparing [E07]=out-expired [E08]=out-wait5)

run_one() {
  local id="$1"
  adb emu geo fix "$BASE_LNG" "$BASE_LAT" >/dev/null; sleep 2
  local envs=() line
  while IFS= read -r line; do envs+=(-e "$line"); done < <(node e2e/support/seed-order.mjs "${STAGE[$id]}")
  maestro test "${envs[@]}" "$FLOWS/order-lifecycle-handover-$id.yaml"
  if [[ "$id" == C02 ]]; then
    local oid; for line in "${envs[@]}"; do [[ "$line" == ORDER_ID=* ]] && oid="${line#ORDER_ID=}"; done
    local views; views=$(psql "$DB" -tAqc "SELECT view_count FROM order_handovers WHERE order_id='$oid'")
    [[ "$views" -ge 2 ]] || { echo "C02: view_count=$views (harus >= 2)" >&2; exit 1; }
  fi
}

case "${1:-}" in
  all) for id in C02 C03 N06 N07 E06 E07 E08; do run_one "$id"; done ;;
  C02|C03|N06|N07|E06|E07|E08) run_one "$1" ;;
  *) echo "pakai: $0 all|C02|C03|N06|N07|E06|E07|E08" >&2; exit 2 ;;
esac
