#!/usr/bin/env bash
# hardening-release-N01: rahasia palsu ditanam -> pemindai gagal dan menyebut berkasnya.
source "$(dirname "$0")/lib.sh"
dir="$(mktemp -d)"; trap 'rm -rf "$dir"' EXIT
fake="ghp_$(printf 'a%.0s' $(seq 1 36))"   # dirakit saat jalan agar skrip ini sendiri tidak terdeteksi
printf 'TOKEN=%s\n' "$fake" > "$dir/leak.env"
out="$(python3 "$ROOT/scripts/scan_secrets.py" "$dir" 2>&1)" && fail "pemindai meloloskan rahasia palsu"
grep -q 'leak.env' <<<"$out" || fail "keluaran tidak menyebut berkas: $out"
ok "N01 rahasia palsu terdeteksi dan berkas disebut"
