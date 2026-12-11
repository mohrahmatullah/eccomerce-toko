#!/usr/bin/env bash
# hardening-release-C21 (SEC-39): FLAG_SECURE aktif pada layar KYC penjual (dumpsys window). Butuh emulator dengan APK seller
# terpasang dan layar onboarding KYC terbuka (alur Maestro). TODO(verify): belum dijalankan; tanpa adb SKIP (77).
# Logika sisi Dart/Kotlin diuji lewat flutter test (mobile-seller/test/core/secure_screen_test.dart).
source "$(dirname "$0")/lib.sh"
ADB="${ADB:-$(command -v adb || echo "$HOME/Android/Sdk/platform-tools/adb")}"
[ -x "$ADB" ] || skip "adb tidak ada"
"$ADB" get-state >/dev/null 2>&1 || skip "tidak ada emulator/perangkat terhubung"
"$ADB" shell dumpsys window windows | grep -A40 "com.daridanke.seller" | grep -qE "FLAG_SECURE|isSecure=true|SECURE" \
  || fail "FLAG_SECURE tidak terlihat pada jendela seller (buka layar KYC lebih dulu)"
ok "C21 FLAG_SECURE aktif pada jendela seller"
