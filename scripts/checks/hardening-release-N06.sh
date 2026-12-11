#!/usr/bin/env bash
# hardening-release-N06: satu entri mapper dihapus -> pemeriksaan gagal dan menyebut kode yang hilang.
source "$(dirname "$0")/lib.sh"
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
mkdir -p "$work/openapi" "$work/mobile-buyer/lib/core/network" "$work/mobile-seller/lib/core/network" "$work/web/src/lib/api"
cp "$ROOT/openapi/error_codes.json" "$work/openapi/"
for f in mobile-buyer/lib/core/network/error_messages.dart mobile-seller/lib/core/network/error_messages.dart web/src/lib/api/error-messages.ts; do cp "$ROOT/$f" "$work/$f"; done
sed -i "/NOT_FOUND/d" "$work/mobile-buyer/lib/core/network/error_messages.dart"
out="$(python3 "$ROOT/scripts/check_error_mappers.py" "$work" 2>&1)" && fail "pemeriksaan meloloskan mapper yang kehilangan entri"
grep -q 'NOT_FOUND' <<<"$out" || fail "kode yang hilang tidak disebut: $out"
ok "N06 entri hilang terdeteksi (NOT_FOUND disebut)"
