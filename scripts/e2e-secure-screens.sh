#!/usr/bin/env bash
# hardening-release-C21 di emulator: FLAG_SECURE pada layar KYC penjual dan layar PIN pembeli (dumpsys window).
# Butuh backend E2E :8080, emulator + APK dev kedua app, psql, node; `source ~/development/env.sh`.
set -euo pipefail
cd "$(dirname "$0")/.."
docker exec "${E2E_REDIS_CONTAINER:-daridanke-redis-1}" redis-cli -n 5 flushdb >/dev/null
maestro test .maestro/flows/hardening-release/hardening-release-C21.yaml >/dev/null
PKG=com.daridanke.seller bash scripts/checks/hardening-release-C21.sh
adb emu geo fix 106.8166 -6.2001 >/dev/null
envs=(); while IFS= read -r l; do envs+=(-e "$l"); done < <(node e2e/support/seed-order.mjs out)
maestro test "${envs[@]}" .maestro/flows/hardening-release/hardening-release-C21-buyer.yaml >/dev/null
PKG=com.daridanke.buyer bash scripts/checks/hardening-release-C21.sh
