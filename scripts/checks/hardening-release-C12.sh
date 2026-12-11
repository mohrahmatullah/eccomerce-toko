#!/usr/bin/env bash
# hardening-release-C12 (NFR-11): alur rilis membangun dua AAB dengan keystore berbeda dari secret CI, gagal tanpa keystore,
# tanpa fallback kunci debug, dan memverifikasi sertifikat berbeda. Pemeriksaan statis atas workflow; build nyata = CI + secret.
source "$(dirname "$0")/lib.sh"
wf="$ROOT/.github/workflows/release-android.yml"
[ -f "$wf" ] || fail "$wf tidak ada"
for needle in 'ANDROID_BUYER_KEYSTORE_B64' 'ANDROID_SELLER_KEYSTORE_B64' 'ANDROID_BUYER_STORE_PASSWORD' 'ANDROID_SELLER_STORE_PASSWORD' \
  'flutter build appbundle --release --flavor prod' '--obfuscate' '--split-debug-info' 'SPKI_PINS' 'hardening-release-C05.sh' 'scan_secrets.py' 'maestro'; do
  grep -q -- "$needle" "$wf" || fail "workflow tidak memuat '$needle'"
done
! grep -qiE 'signingConfig.*debug|debug\.keystore' "$wf" || fail "workflow memakai kunci debug"
! grep -E 'appbundle' "$wf" | grep -q -- '--debug' || fail "AAB rilis tidak boleh mode debug"
# Build rilis tanpa key.properties harus gagal (tidak ada fallback ke kunci debug)
for app in mobile-buyer mobile-seller; do
  [ -f "$ROOT/$app/android/key.properties" ] && fail "$app/android/key.properties ada di pohon kerja (harus dari CI)"
  grep -q 'getByName("release")' "$ROOT/$app/android/app/build.gradle.kts" || fail "$app: signingConfig rilis tidak diatur"
done
grep -qiE 'workflow_dispatch|tags:' "$wf" || fail "rilis harus dipicu manual/tag, bukan tiap push"
ok "C12 workflow rilis: dua keystore terpisah, wajib secret, obfuscate, tanpa fallback debug (build nyata butuh secret CI)"
