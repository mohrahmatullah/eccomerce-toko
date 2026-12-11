#!/usr/bin/env bash
# hardening-release-C07 (NFR-01): median cold start < 3000 ms (am start -W x5) untuk kedua APK debug flavor dev.
# Butuh emulator/perangkat (adb). TODO(verify): belum dijalankan; tanpa adb skrip SKIP (77), CI_STRICT=1 menjadikannya gagal.
source "$(dirname "$0")/lib.sh"
ADB="${ADB:-$(command -v adb || echo "$HOME/Android/Sdk/platform-tools/adb")}"
[ -x "$ADB" ] || skip "adb tidak ada"
"$ADB" get-state >/dev/null 2>&1 || skip "tidak ada emulator/perangkat terhubung"
median_ms() { # paket, aktivitas
  local t=() i
  for i in 1 2 3 4 5; do
    "$ADB" shell am force-stop "$1" >/dev/null
    t+=("$("$ADB" shell am start -W -n "$1/$2" | awk -F': ' '/TotalTime/ {gsub(/\r/,"",$2); print $2}')")
  done
  printf '%s\n' "${t[@]}" | sort -n | sed -n 3p
}
for p in com.daridanke.buyer com.daridanke.seller; do
  "$ADB" shell pm list packages | grep -q "$p" || skip "$p belum terpasang (adb install -r APK debug dev)"
  m="$(median_ms "$p" .MainActivity)"
  [ -n "$m" ] && [ "$m" -lt "${COLD_START_BUDGET_MS:-3000}" ] || fail "$p median cold start ${m:-?} ms >= ${COLD_START_BUDGET_MS:-3000}"
  ok "$p median cold start ${m} ms"
done
