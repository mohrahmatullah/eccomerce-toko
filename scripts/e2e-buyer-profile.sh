#!/usr/bin/env bash
# E2E buyer-profile-reviews-privacy di emulator, satu perintah (menyemai/mengatur prasyarat tiap flow dan memulihkannya).
#   scripts/e2e-buyer-profile.sh [all|C01|C02|C03|C06|C07|C08|C09|E07]
# Butuh: backend E2E di :8080 (`bash e2e/support/start-api.sh &`), emulator + APK buyer dan seller dev (API_BASE_URL=http://10.0.2.2:8080/api/v1),
# docker (Redis infra), psql, node; `source ~/development/env.sh`. Batas OTP 10/jam/IP: Redis db 5 dikosongkan sebelum tiap flow.
set -uo pipefail
cd "$(dirname "$0")/.."
F=.maestro/flows/buyer-profile-reviews-privacy/buyer-profile-reviews-privacy
REDIS_C="${E2E_REDIS_CONTAINER:-daridanke-redis-1}"
flush() { docker exec "$REDIS_C" redis-cli -n 5 flushdb >/dev/null; }
setting() { bash e2e/support/set-setting.sh "$1" "$2" >/dev/null; }
FAILED=()
restore() { setting min_app_version.buyer '"1.0.0"'; setting min_app_version.seller '"1.0.0"'; setting privacy_version '"1"'; setting dpo_contact '""'; }
trap restore EXIT

run() { # id, prasyarat setting (key json) atau kosong
  local id="$1" key="${2:-}" val="${3:-}" envs=() line
  flush
  [ -n "$key" ] && setting "$key" "$val"
  if [ "$id" = C03 ]; then
    adb emu geo fix 106.8166 -6.2001 >/dev/null
    while IFS= read -r line; do envs+=(-e "$line"); done < <(node e2e/support/seed-order.mjs delivered)
  fi
  local log; log="$(mktemp)"
  if maestro test "${envs[@]}" "$F-$id.yaml" >"$log" 2>&1; then echo "PASS $id"; else echo "FAIL $id: $(grep -E 'Assertion|Element not|timed out' "$log" | head -1)"; FAILED+=("$id"); fi
  rm -f "$log"
  restore
}

case "${1:-all}" in
  all)
    run C01; run C02; run C03; run E07
    run C06 min_app_version.buyer '"9.9.9"'
    run C07 min_app_version.seller '"9.9.9"'
    run C08 privacy_version '"2"'
    run C09 dpo_contact '"dpo@daridanke.test"' ;;
  C01|C02|C03|E07) run "$1" ;;
  C06) run C06 min_app_version.buyer '"9.9.9"' ;;
  C07) run C07 min_app_version.seller '"9.9.9"' ;;
  C08) run C08 privacy_version '"2"' ;;
  C09) run C09 dpo_contact '"dpo@daridanke.test"' ;;
  *) echo "pakai: $0 [all|C01|C02|C03|C06|C07|C08|C09|E07]" >&2; exit 2 ;;
esac
[ ${#FAILED[@]} -eq 0 ] || { echo "GAGAL: ${FAILED[*]}" >&2; exit 1; }
