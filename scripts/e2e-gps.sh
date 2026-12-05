#!/usr/bin/env bash
# Bantuan E2E gps-integrity di emulator Android (butuh adb dan Maestro; `source ~/development/env.sh`).
#   scripts/e2e-gps.sh off|on                 matikan/nyalakan layanan lokasi
#   scripts/e2e-gps.sh toggle-on              C03: GPS mati -> jalankan flow -> GPS dinyalakan setelah gate terlihat
#   scripts/e2e-gps.sh toggle-off             E06: GPS menyala -> jalankan flow -> GPS dimatikan setelah app terbuka
#   scripts/e2e-gps.sh build-mock             APK buyer dev dengan FORCE_MOCK_FLAG=true (untuk N07)
set -euo pipefail
cd "$(dirname "$0")/.."
FLOWS=.maestro/flows/gps-integrity
api_url="${API_BASE_URL:-http://10.0.2.2:8080/api/v1}"

gps() { adb shell cmd location set-location-enabled "$1"; }

case "${1:-}" in
  off) gps false ;;
  on) gps true ;;
  toggle-on)
    gps false
    maestro test "$FLOWS/gps-integrity-C03.yaml" & pid=$!
    sleep 25; gps true
    wait "$pid"
    ;;
  toggle-off)
    gps true
    maestro test "$FLOWS/gps-integrity-E06.yaml" & pid=$!
    sleep 25; gps false
    wait "$pid"; gps true
    ;;
  build-mock)
    (cd mobile-buyer && flutter build apk --debug --flavor dev \
      --dart-define=API_BASE_URL="$api_url" --dart-define=FORCE_MOCK_FLAG=true)
    ;;
  *) echo "pakai: $0 off|on|toggle-on|toggle-off|build-mock" >&2; exit 2 ;;
esac
