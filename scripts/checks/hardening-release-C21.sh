#!/usr/bin/env bash
# hardening-release-C21 (SEC-39): FLAG_SECURE aktif pada layar KYC penjual (dumpsys window). Butuh emulator dengan APK seller
# terpasang dan layar onboarding KYC terbuka (alur Maestro). Tanpa adb SKIP (77). Dijalankan setelah `.maestro/flows/hardening-release/hardening-release-C21.yaml` (membuka wizard KYC).
# Logika sisi Dart/Kotlin diuji lewat flutter test (mobile-seller/test/core/secure_screen_test.dart).
source "$(dirname "$0")/lib.sh"
PKG="${PKG:-com.daridanke.seller}"   # PKG=com.daridanke.buyer setelah layar PIN pembeli terbuka
ADB="${ADB:-$(command -v adb || echo "$HOME/Android/Sdk/platform-tools/adb")}"
[ -x "$ADB" ] || skip "adb tidak ada"
"$ADB" get-state >/dev/null 2>&1 || skip "tidak ada emulator/perangkat terhubung"
# Simpan keluaran dulu: `grep -q` yang menutup pipa lebih awal memicu SIGPIPE dan membuat pipeline gagal (pipefail).
win="$("$ADB" shell dumpsys window windows | grep -A40 "$PKG" || true)"
grep -qE "FLAG_SECURE|isSecure=true|[ =]SECURE " <<<"$win" \
  || fail "FLAG_SECURE tidak terlihat pada jendela $PKG (buka layar KYC lebih dulu)"
ok "C21 FLAG_SECURE aktif pada jendela $PKG"
