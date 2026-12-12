#!/usr/bin/env bash
# hardening-release-C05 (DOD-08): kedua artefak punya applicationId berbeda dan SHA-256 sertifikat penandatangan berbeda.
# Pakai: BUYER_APK=... SELLER_APK=... (APK) atau BUYER_AAB=... SELLER_AAB=... (AAB; memakai keytool -printcert -jarfile).
# Tanpa artefak: SKIP (APK rilis butuh keystore; di CI dari secret). SELFTEST=1 memverifikasi logika dengan keystore sementara.
source "$(dirname "$0")/lib.sh"
sdk="$(ls -d "$HOME"/Android/Sdk/build-tools/* 2>/dev/null | tail -1 || true)"
apksigner="${sdk:+$sdk/apksigner}"; [ -x "${apksigner:-}" ] || apksigner="$(command -v apksigner || true)"
aapt2="${sdk:+$sdk/aapt2}"; [ -x "${aapt2:-}" ] || aapt2="$(command -v aapt2 || true)"

cert_sha() { # artefak -> SHA-256 sertifikat (huruf kecil, tanpa titik dua)
  case "$1" in
    *.aab) keytool -printcert -jarfile "$1" | awk -F'SHA256: ' '/SHA256:/ {print tolower($2); exit}' | tr -d ': ' ;;
    *) "$apksigner" verify --print-certs "$1" | awk -F': ' '/certificate SHA-256 digest/ {print $2; exit}' ;;
  esac
}
app_id() { case "$1" in *.aab) echo ""; ;; *) "$aapt2" dump badging "$1" | sed -n "s/^package: name='\([^']*\)'.*/\1/p" ;; esac; }
compare() { # buyer, seller
  local sb ss ib is
  sb="$(cert_sha "$1")"; ss="$(cert_sha "$2")"
  [ -n "$sb" ] && [ -n "$ss" ] || fail "sertifikat tidak terbaca"
  [ "$sb" != "$ss" ] || fail "sertifikat buyer dan seller SAMA ($sb)"
  ib="$(app_id "$1")"; is="$(app_id "$2")"
  if [ -n "$ib" ] || [ -n "$is" ]; then [ "$ib" != "$is" ] || fail "applicationId sama ($ib)"; fi
  ok "applicationId berbeda (${ib:-AAB}/${is:-AAB}) dan sertifikat berbeda (${sb:0:12}.../${ss:0:12}...)"
}

if [ "${SELFTEST:-0}" = 1 ]; then
  [ -x "${apksigner:-}" ] || skip "apksigner tidak ada"
  base="${SELFTEST_APK:-$ROOT/mobile-buyer/build/app/outputs/flutter-apk/app-dev-debug.apk}"
  [ -f "$base" ] || skip "tidak ada APK contoh untuk selftest"
  work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
  for n in a b; do keytool -genkeypair -keystore "$work/$n.jks" -storepass uji-sementara -keypass uji-sementara -alias k -dname "CN=$n" -keyalg RSA -keysize 2048 -validity 30 >/dev/null 2>&1; cp "$base" "$work/$n.apk"; "$apksigner" sign --ks "$work/$n.jks" --ks-pass pass:uji-sementara "$work/$n.apk"; done
  # applicationId sama (APK yang sama) namun kunci berbeda -> harus ditolak karena applicationId sama
  out="$(compare "$work/a.apk" "$work/b.apk" 2>&1)" && fail "selftest: applicationId sama lolos"
  grep -q 'applicationId sama' <<<"$out" || fail "selftest: alasan salah: $out"
  # kunci sama -> ditolak
  cp "$work/a.apk" "$work/c.apk"; out="$(compare "$work/a.apk" "$work/c.apk" 2>&1)" && fail "selftest: sertifikat sama lolos"
  grep -q 'sertifikat buyer dan seller SAMA' <<<"$out" || fail "selftest: alasan salah: $out"
  ok "C05 selftest: kunci sama dan applicationId sama sama-sama ditolak"
  exit 0
fi
if [ -n "${BUYER_AAB:-}" ] && [ -n "${SELLER_AAB:-}" ]; then compare "$BUYER_AAB" "$SELLER_AAB"
elif [ -n "${BUYER_APK:-}" ] && [ -n "${SELLER_APK:-}" ]; then compare "$BUYER_APK" "$SELLER_APK"
else skip "BUYER_APK/SELLER_APK (atau _AAB) tidak diberikan; dijalankan di CI setelah build rilis"; fi
ok "C05 identitas kedua artefak berbeda"
