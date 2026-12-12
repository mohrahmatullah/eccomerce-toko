#!/usr/bin/env bash
# hardening-release-N05: *.jks palsu di pohon kerja -> pemeriksaan gagal dan melaporkan path berkas.
source "$(dirname "$0")/lib.sh"
dir="$(mktemp -d)"; trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir/mobile-buyer/android"
head -c 64 /dev/urandom > "$dir/mobile-buyer/android/buyer.jks"
out="$(python3 "$ROOT/scripts/scan_secrets.py" "$dir" 2>&1)" && fail "pemindai meloloskan keystore"
grep -q 'mobile-buyer/android/buyer.jks' <<<"$out" || fail "path keystore tidak dilaporkan: $out"
# Aturan .gitignore harus mencakup keystore agar tidak ikut ter-commit
for pat in '*.jks' '*.keystore' 'key.properties'; do grep -qxF "$pat" "$ROOT/.gitignore" || fail ".gitignore tidak memuat $pat"; done
ok "N05 keystore palsu terdeteksi; .gitignore memuat aturan keystore"
