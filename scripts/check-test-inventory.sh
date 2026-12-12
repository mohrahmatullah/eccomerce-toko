#!/usr/bin/env bash
# DOD-10: tiap jenis pengujian wajib punya minimal satu berkas. Pemakaian: check-test-inventory.sh [ROOT]
# Catatan: spesifikasi menyebut `integration_test` Flutter; proyek memakai Maestro untuk E2E mobile (CLAUDE.md), jadi
# jenis itu dipenuhi oleh .maestro/flows dan tes widget Flutter (test/), bukan direktori integration_test (frd-review A93).
set -uo pipefail
ROOT="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$ROOT"
fails=0
need() { # nama, perintah-pencarian
  local n; n="$(eval "$2" 2>/dev/null | wc -l | tr -d ' ')"
  if [ "$n" -ge 1 ]; then printf 'ok   %-28s %s berkas\n' "$1" "$n"; else printf 'FAIL %-28s tidak ada\n' "$1" >&2; fails=$((fails+1)); fi
}
need "unit Rust"                 "grep -rl '#\[cfg(test)\]' backend/crates --include=*.rs"
need "integrasi API + Postgres"  "grep -rl 'sqlx::test' backend/tests backend/crates --include=*.rs"
need "properti state machine"    "grep -rlE 'proptest|state_machine_props' backend --include=*.rs --include=*.toml"
need "uji balapan/konkurensi"    "grep -rlE 'Barrier|join_all|try_join|SKIP LOCKED|concurrency' backend/tests --include=*.rs"
need "uji IDOR/RBAC"             "grep -rlE 'IDOR|NOT_FOUND|AUDIENCE_MISMATCH' backend/tests e2e/tests --include=*.rs --include=*.ts"
need "unit TypeScript (vitest)"  "find web/src -name '*.test.ts'"
need "E2E Playwright"            "find e2e/tests -name '*.spec.ts'"
need "tes Dart (widget/unit)"    "find mobile-buyer/test mobile-seller/test -name '*_test.dart'"
need "E2E Maestro"               "find .maestro/flows -name '*.yaml'"
need "k6 beban"                  "find infra/k6 -name '*.js'"
need "skrip CI hardening"        "find scripts/checks -name 'hardening-release-*.sh'"
[ "$fails" -eq 0 ] || { echo "FAIL: $fails jenis pengujian belum punya berkas" >&2; exit 1; }
echo "inventaris uji OK"
