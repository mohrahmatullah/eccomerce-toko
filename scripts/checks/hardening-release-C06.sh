#!/usr/bin/env bash
# hardening-release-C06 (SEC-40): hardening manifest dan build kedua APK.
# Mode sumber (selalu): allowBackup=false, cleartext off di main dan hanya dev yang menyalakannya, minSdk 26, R8 pada rilis,
# FLAG_SECURE terdaftar, alur rilis memakai --obfuscate --split-debug-info.
# Mode artefak (bila BUYER_APK / SELLER_APK diberikan): aapt2 badging (applicationId, minSdk) dan flag manifest pada APK jadi.
source "$(dirname "$0")/lib.sh"
cd "$ROOT"
for app in mobile-buyer mobile-seller; do
  man="$app/android/app/src/main/AndroidManifest.xml"
  grep -q 'android:allowBackup="false"' "$man" || fail "$man: allowBackup harus false"
  grep -q 'android:usesCleartextTraffic="false"' "$man" || fail "$man: cleartext harus false"
  for m in "$app"/android/app/src/*/AndroidManifest.xml; do
    case "$m" in */main/*|*/dev/*|*/debug/*|*/profile/*) ;; *) grep -q 'usesCleartextTraffic="true"' "$m" && fail "$m: cleartext aktif di luar dev" ;; esac
  done
  grep -q 'usesCleartextTraffic="true"' "$app"/android/app/src/dev/AndroidManifest.xml || fail "$app: flavor dev tanpa cleartext (backend throwaway tidak terjangkau)"
  gradle="$app/android/app/build.gradle.kts"
  grep -q 'minSdk = 26' "$gradle" || fail "$gradle: minSdk harus 26"
  grep -q 'isMinifyEnabled = true' "$gradle" || fail "$gradle: R8 (isMinifyEnabled) belum aktif pada rilis"
  [ -f "$app/android/app/proguard-rules.pro" ] || fail "$app: proguard-rules.pro hilang"
  grep -q 'getByName("release")' "$gradle" && ! grep -q 'debug' <(grep -n 'signingConfig' "$gradle") || fail "$gradle: rilis tidak boleh jatuh ke kunci debug"
  ls "$app"/android/app/src/main/kotlin/com/daridanke/*/SecureScreenChannel.kt >/dev/null 2>&1 || fail "$app: SecureScreenChannel (FLAG_SECURE) tidak ada"
  grep -rq 'SecureScreenChannel.register' "$app"/android/app/src/main/kotlin || fail "$app: SecureScreenChannel tidak didaftarkan"
  [ -f "$app/lib/core/network/cert_pinning.dart" ] || fail "$app: cert_pinning.dart hilang"
done
wf=.github/workflows/release-android.yml
[ -f "$wf" ] && grep -q -- '--obfuscate' "$wf" && grep -q -- '--split-debug-info' "$wf" || fail "$wf tidak memakai --obfuscate --split-debug-info"

# Mode artefak
aapt2="$(ls "$HOME"/Android/Sdk/build-tools/*/aapt2 2>/dev/null | tail -1 || true)"; aapt2="${aapt2:-$(command -v aapt2 || true)}"
check_apk() { # nama, apk, applicationId
  [ -f "$2" ] || return 0
  [ -n "$aapt2" ] || skip "aapt2 tidak ada untuk memeriksa $2"
  badging="$("$aapt2" dump badging "$2")"
  grep -q "package: name='$3'" <<<"$badging" || fail "$1: applicationId bukan $3"
  grep -q "sdkVersion:'26'" <<<"$badging" || fail "$1: minSdk bukan 26"
  tree="$("$aapt2" dump xmltree --file AndroidManifest.xml "$2")"
  grep -Eq 'allowBackup.*=(false|0x0)' <<<"$tree" || fail "$1: allowBackup bukan false"
  if [ "${ALLOW_CLEARTEXT:-0}" != 1 ]; then ! grep -Eq 'usesCleartextTraffic.*=(true|0xffffffff)' <<<"$tree" || fail "$1: cleartext aktif"; fi
  ok "$1: APK memenuhi applicationId, minSdk 26, allowBackup=false"
}
check_apk buyer "${BUYER_APK:-}" com.daridanke.buyer
check_apk seller "${SELLER_APK:-}" com.daridanke.seller
ok "C06 hardening sumber (dan artefak bila diberikan) terpenuhi"
