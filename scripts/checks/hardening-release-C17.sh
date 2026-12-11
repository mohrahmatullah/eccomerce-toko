#!/usr/bin/env bash
# hardening-release-C17: error_codes.json = katalog AppError terkini, dan mapper Dart (2 APK) + TS memuat tiap kode.
source "$(dirname "$0")/lib.sh"
cd "$ROOT/backend"
fresh="$(mktemp)"; trap 'rm -f "$fresh"' EXIT
cargo run -q -p api -- error-codes > "$fresh"
diff -q "$fresh" "$ROOT/openapi/error_codes.json" >/dev/null || fail "openapi/error_codes.json usang: jalankan 'cargo run -p api -- error-codes > openapi/error_codes.json'"
python3 "$ROOT/openapi/gen_error_mappers.py" --check
python3 "$ROOT/scripts/check_error_mappers.py"
ok "C17 semua kode galat terpetakan di Dart dan TS"
