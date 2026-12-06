#!/usr/bin/env bash
# E2E disputes-refunds di emulator (butuh adb, Maestro, backend E2E di :8080, psql, node; `source ~/development/env.sh`).
#   scripts/e2e-disputes.sh all | <C02|C03|N06|E07>
# Buyer APK untuk C02/N06/E07, seller APK untuk C03 (API_BASE_URL=http://10.0.2.2:8080/api/v1).
set -euo pipefail
cd "$(dirname "$0")/.."
FLOWS=.maestro/flows/disputes-refunds
BASE_LNG=106.8166; BASE_LAT=-6.2001
DB="${E2E_DATABASE_URL:-postgres://daridanke:daridanke@localhost:5433/daridanke_e2e}"
declare -A STAGE=([C02]=delivered [C03]=disputed [N06]=delivered [E07]=delivered)

run_one() {
  local id="$1"
  adb emu geo fix "$BASE_LNG" "$BASE_LAT" >/dev/null; sleep 2
  local envs=() line oid=""
  while IFS= read -r line; do
    envs+=(-e "$line"); [[ "$line" == ORDER_ID=* ]] && oid="${line#ORDER_ID=}"
  done < <(node e2e/support/seed-order.mjs "${STAGE[$id]}")
  if [[ "$id" == C03 ]]; then
    envs+=(-e "DISPUTE_ID=$(psql "$DB" -tAqc "SELECT id FROM disputes WHERE order_id='$oid'")")
  fi
  maestro test "${envs[@]}" "$FLOWS/disputes-refunds-$id.yaml"
  case "$id" in
    C02) [[ "$(psql "$DB" -tAqc "SELECT status FROM disputes WHERE order_id='$oid'")" == OPEN ]] || { echo "C02: sengketa OPEN tidak ada" >&2; exit 1; } ;;
    N06) [[ "$(psql "$DB" -tAqc "SELECT count(*) FROM disputes WHERE order_id='$oid'")" == 0 ]] || { echo "N06: request terkirim" >&2; exit 1; } ;;
    C03) [[ "$(psql "$DB" -tAqc "SELECT status FROM disputes WHERE order_id='$oid'")" == SELLER_RESPONDED ]] || { echo "C03: status salah" >&2; exit 1; } ;;
  esac
}

case "${1:-}" in
  all) for id in C02 N06 E07 C03; do run_one "$id"; done ;;
  C02|C03|N06|E07) run_one "$1" ;;
  *) echo "pakai: $0 all|C02|C03|N06|E07" >&2; exit 2 ;;
esac
