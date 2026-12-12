#!/usr/bin/env bash
# buyer-profile-reviews-privacy-C03 di emulator: menyemai pesanan terkirim lalu menjalankan flow Maestro.
# Butuh backend E2E di :8080, psql, node, adb dan APK buyer dev terpasang; `source ~/development/env.sh`.
set -euo pipefail
cd "$(dirname "$0")/.."
adb emu geo fix 106.8166 -6.2001 >/dev/null; sleep 2
envs=(); while IFS= read -r line; do envs+=(-e "$line"); done < <(node e2e/support/seed-order.mjs delivered)
maestro test "${envs[@]}" .maestro/flows/buyer-profile-reviews-privacy/buyer-profile-reviews-privacy-C03.yaml
